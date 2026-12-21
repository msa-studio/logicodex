
#[derive(Debug, Clone, Copy)]
struct LoopTarget<'ctx> {
    continue_block: BasicBlock<'ctx>,
    break_block: BasicBlock<'ctx>,
}

pub struct LlvmCompiler<'ctx> {
    context: &'ctx Context,
    module: Module<'ctx>,
    builder: Builder<'ctx>,
    i64_type: IntType<'ctx>,
    bool_type: IntType<'ctx>,
    variables: Vec<HashMap<String, PointerValue<'ctx>>>,
    loop_targets: Vec<LoopTarget<'ctx>>,
    print_fn: FunctionValue<'ctx>,
    // CallableRegistry integration for function-call codegen
    callables: Option<CallableRegistry>,
    types: Option<TypeRegistry>,
    declared_funcs: HashMap<String, FunctionValue<'ctx>>,
    // HIR codegen support — local allocations and callable resolution
    hir_local_allocs: HashMap<u32, PointerValue<'ctx>>,
    // Declared type of each HIR local, for fixed-width wrapping on assignment.
    hir_local_types: HashMap<u32, crate::types::TypeRef>,
    hir_callable_funcs: HashMap<u32, FunctionValue<'ctx>>,
    // Struct registry — symbol_id → LLVM struct type
    hir_struct_types: HashMap<u32, inkwell::types::StructType<'ctx>>,
    hir_struct_names: HashMap<String, u32>, // name → symbol_id
    /// Frozen language-level callable authority (call routing). The FFI
    /// registry remains a separate binding domain and never replaces it.
    callable_signatures: HashMap<crate::types::CallableId, crate::hir::HirCallableSignature>,
    // CallableRegistry predeclaration tracking
    callables_predeclared: bool,
    // Hardware zone depth counter (MMIO volatile semantics)
    hw_zone_depth: u32,
    // HIR local id -> fixed MMIO address (inttoptr-backed).
    hw_decl_addrs: HashMap<u32, i64>,
    // sret: caller-provided return buffer + its LLVM type, for the current
    // struct-returning function (None when the function returns a scalar).
    current_sret: Option<(PointerValue<'ctx>, inkwell::types::StructType<'ctx>)>,
    // LG-001: hidden destination pointer + array type of the current
    // array-returning function (None otherwise). The LLVM function returns void.
    current_array_ret: Option<(PointerValue<'ctx>, inkwell::types::ArrayType<'ctx>)>,
    // Declared return type of the function being emitted, for fixed-width
    // wrapping of returned scalar values.
    current_return_ty: Option<crate::types::TypeRef>,
    // Actor handle slots (ABI-1 join-by-handle): actor name -> alloca holding
    // the i64 handle returned by logicodex_spawn. Codegen OWNS this mapping;
    // the C runtime never sees a name. JOIN loads the stored handle. A JOIN
    // with no prior SPAWN finds no slot and lowers to logicodex_join(0), which
    // the runtime rejects as INVALID_HANDLE (no UB, honest failure).
    actor_handles: HashMap<String, PointerValue<'ctx>>,
    // Compilation target; selects the D1 runtime failure action for guards.
    target: CompilationTarget,
}

impl<'ctx> LlvmCompiler<'ctx> {
    fn new(context: &'ctx Context, module_name: &str) -> Self {
        let module = context.create_module(module_name);
        let builder = context.create_builder();
        let i64_type = context.i64_type();
        let bool_type = context.bool_type();
        let print_type = context.void_type().fn_type(&[i64_type.into()], false);
        let print_fn = module.add_function("logicodex_print_i64", print_type, None);
        Self {
            context,
            module,
            builder,
            i64_type,
            bool_type,
            variables: vec![HashMap::new()],
            loop_targets: Vec::new(),
            print_fn,
            callables: None,
            types: None,
            declared_funcs: HashMap::new(),
            hir_local_allocs: HashMap::new(),
            hir_local_types: HashMap::new(),
            hir_callable_funcs: HashMap::new(),
            hir_struct_types: HashMap::new(),
            hir_struct_names: HashMap::new(),
            callable_signatures: HashMap::new(),
            callables_predeclared: false,
            hw_zone_depth: 0,
            hw_decl_addrs: HashMap::new(),
            current_sret: None,
            current_array_ret: None,
            current_return_ty: None,
            actor_handles: HashMap::new(),
            target: CompilationTarget::Native,
        }
    }

    /// Select the compilation target (drives the runtime failure action).
    pub fn with_target(mut self, target: CompilationTarget) -> Self {
        self.target = target;
        self
    }

    /// Attach a CallableRegistry for FFI function resolution.
    pub fn with_callables(mut self, callables: CallableRegistry, types: TypeRegistry) -> Self {
        self.callables = Some(callables);
        self.types = Some(types);
        self
    }

    /// Attach the frozen callable metadata carried by `LoweredModule`.
    pub fn with_callable_signatures(
        mut self,
        signatures: HashMap<crate::types::CallableId, crate::hir::HirCallableSignature>,
    ) -> Self {
        self.callable_signatures = signatures;
        self
    }

    fn current_block_has_terminator(&self) -> bool {
        self.builder
            .get_insert_block()
            .and_then(|block| block.get_terminator())
            .is_some()
    }

    fn create_entry_alloca(&self, function: FunctionValue<'ctx>, name: &str) -> PointerValue<'ctx> {
        let entry_builder = self.context.create_builder();
        let entry = function
            .get_first_basic_block()
            .expect("function has entry block");
        match entry.get_first_instruction() {
            Some(first) => entry_builder.position_before(&first),
            None => entry_builder.position_at_end(entry),
        }
        entry_builder
            .build_alloca(self.i64_type, name)
            .expect("alloca in entry block is valid")
    }

    /// Create an alloca of a specific type (for struct construction).
    fn create_entry_alloca_typed(
        &self,
        function: FunctionValue<'ctx>,
        name: &str,
        ty: inkwell::types::BasicTypeEnum<'ctx>,
    ) -> PointerValue<'ctx> {
        let entry_builder = self.context.create_builder();
        let entry = function
            .get_first_basic_block()
            .expect("function has entry block");
        match entry.get_first_instruction() {
            Some(first) => entry_builder.position_before(&first),
            None => entry_builder.position_at_end(entry),
        }
        entry_builder
            .build_alloca(ty, name)
            .expect("typed alloca in entry block is valid")
    }

    // ─── HIR Block / Statement / Expression Emitters ───
    /// Resolve a HIR local's backing pointer: an MMIO address (inttoptr) for
    /// hardware-declared registers, otherwise its stack alloca.
    fn local_ptr(&self, local_id: u32) -> Result<PointerValue<'ctx>> {
        if let Some(&addr) = self.hw_decl_addrs.get(&local_id) {
            let addr_val = self.i64_type.const_int(addr as u64, false);
            self.builder
                .build_int_to_ptr(
                    addr_val,
                    self.i64_type.ptr_type(AddressSpace::default()),
                    "mmio_ptr",
                )
                .context("mmio inttoptr")
        } else {
            self.hir_local_allocs
                .get(&local_id)
                .copied()
                .ok_or_else(|| anyhow!("local {} not allocated", local_id))
        }
    }
}
