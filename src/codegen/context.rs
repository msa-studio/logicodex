//! LlvmCompiler state: LLVM context, module, builder, registries and construction. Shared by every codegen submodule; add new per-compilation state here.
use super::*;

#[derive(Debug, Clone, Copy)]
pub(super) struct LoopTarget<'ctx> {
    pub(super) continue_block: BasicBlock<'ctx>,
    pub(super) break_block: BasicBlock<'ctx>,
}

pub struct LlvmCompiler<'ctx> {
    pub(super) context: &'ctx Context,
    pub(super) module: Module<'ctx>,
    pub(super) builder: Builder<'ctx>,
    pub(super) i64_type: IntType<'ctx>,
    pub(super) bool_type: IntType<'ctx>,
    pub(super) variables: Vec<HashMap<String, PointerValue<'ctx>>>,
    pub(super) loop_targets: Vec<LoopTarget<'ctx>>,
    pub(super) print_fn: FunctionValue<'ctx>,
    // CallableRegistry integration for function-call codegen
    pub(super) callables: Option<CallableRegistry>,
    pub(super) types: Option<TypeRegistry>,
    pub(super) declared_funcs: HashMap<String, FunctionValue<'ctx>>,
    /// LLVM type of each struct already built: a struct can hold the same one twice.
    pub(super) struct_types: std::cell::RefCell<HashMap<TypeId, StructType<'ctx>>>,
    /// Copy function of each struct type that is too large to copy in line.
    pub(super) struct_copies: Vec<(StructType<'ctx>, FunctionValue<'ctx>)>,
    /// What the compiler itself adds to the module. It is found here and never by
    /// its name: a program may use the same name, and LLVM then changes this one.
    pub(super) failure_fns: HashMap<&'static str, FunctionValue<'ctx>>,
    pub(super) actor_wrappers: HashMap<String, FunctionValue<'ctx>>,
    pub(super) actor_counts: HashMap<String, PointerValue<'ctx>>,
    // HIR codegen support — local allocations and callable resolution
    pub(super) hir_local_allocs: HashMap<u32, PointerValue<'ctx>>,
    // Run-time length of each view parameter `[]T`; its alloca holds the address.
    pub(super) view_lens: HashMap<u32, IntValue<'ctx>>,
    /// `UBAH STR[]` parameters: the two words are storage address and capacity.
    pub(super) writable_text_views: std::collections::HashSet<u32>,
    // Declared type of each HIR local, for fixed-width wrapping on assignment.
    pub(super) hir_local_types: HashMap<u32, crate::types::TypeRef>,
    pub(super) hir_callable_funcs: HashMap<u32, FunctionValue<'ctx>>,
    // Struct registry — symbol_id → LLVM struct type
    pub(super) hir_struct_types: HashMap<u32, inkwell::types::StructType<'ctx>>,
    pub(super) hir_struct_names: HashMap<String, u32>, // name → symbol_id
    /// Frozen language-level callable authority (call routing). The FFI
    /// registry remains a separate binding domain and never replaces it.
    pub(super) callable_signatures:
        HashMap<crate::types::CallableId, crate::hir::HirCallableSignature>,
    // CallableRegistry predeclaration tracking
    pub(super) callables_predeclared: bool,
    // Hardware zone depth counter (MMIO volatile semantics)
    pub(super) hw_zone_depth: u32,
    // HIR local id -> fixed MMIO address (inttoptr-backed).
    pub(super) hw_decl_addrs: HashMap<u32, i64>,
    // sret: caller-provided return buffer + its LLVM type, for the current
    // struct-returning function (None when the function returns a scalar).
    pub(super) current_sret: Option<(PointerValue<'ctx>, inkwell::types::StructType<'ctx>)>,
    // LG-001: hidden destination pointer + array type of the current
    // array-returning function (None otherwise). The LLVM function returns void.
    pub(super) current_array_ret: Option<(PointerValue<'ctx>, inkwell::types::ArrayType<'ctx>)>,
    // Declared return type of the function being emitted, for fixed-width
    // wrapping of returned scalar values.
    pub(super) current_return_ty: Option<crate::types::TypeRef>,
    // Compilation target; selects the D1 runtime failure action for guards.
    pub(super) target: CompilationTarget,
    // The next `let` allocates in the entry block (the hidden local of a `?`).
    pub(super) entry_alloca_next: bool,
}

impl<'ctx> LlvmCompiler<'ctx> {
    pub(super) fn new(context: &'ctx Context, module_name: &str) -> Self {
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
            struct_types: Default::default(),
            struct_copies: Vec::new(),
            failure_fns: HashMap::new(),
            actor_wrappers: HashMap::new(),
            actor_counts: HashMap::new(),
            hir_local_allocs: HashMap::new(),
            view_lens: HashMap::new(),
            writable_text_views: Default::default(),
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
            target: CompilationTarget::Native,
            entry_alloca_next: false,
        }
    }

    /// Select the compilation target (drives the runtime failure action).
    pub(super) fn with_target(mut self, target: CompilationTarget) -> Self {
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
    pub(super) fn with_callable_signatures(
        mut self,
        signatures: HashMap<crate::types::CallableId, crate::hir::HirCallableSignature>,
    ) -> Self {
        self.callable_signatures = signatures;
        self
    }

    pub(super) fn current_block_has_terminator(&self) -> bool {
        self.builder
            .get_insert_block()
            .and_then(|block| block.get_terminator())
            .is_some()
    }

    pub(super) fn create_entry_alloca(
        &self,
        function: FunctionValue<'ctx>,
        name: &str,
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
            .build_alloca(self.i64_type, name)
            .expect("alloca in entry block is valid")
    }

    /// Create an alloca of a specific type (for struct construction).
    pub(super) fn create_entry_alloca_typed(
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
    pub(super) fn local_ptr(&self, local_id: u32) -> Result<PointerValue<'ctx>> {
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
