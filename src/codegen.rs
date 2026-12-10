// =========================================================================
// Project: Logicodex Language Engine
// Pipeline: single HIR compilation engine (.ldx -> AST -> HIR -> LLVM)
// Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
// Copyright (c) 2026. All Rights Reserved.
// Licensed under permissive dual-license: MIT & Apache License 2.0
// =========================================================================

use crate::ffi::{CallableRegistry, CallableSignature};
use crate::os::target::{
    build_target_machine, build_target_machine_with_arch, CompilationTarget, OutputKind,
};
use crate::types::{PrimitiveType, TypeId, TypeKind, TypeRegistry};
use anyhow::{anyhow, Context as AnyhowContext, Result};
use inkwell::basic_block::BasicBlock;
use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::module::Module;
use inkwell::types::{BasicType, BasicTypeEnum, IntType};
use inkwell::values::{BasicValue, BasicValueEnum, FunctionValue, IntValue, PointerValue};
use inkwell::AddressSpace;
use inkwell::IntPredicate;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct MemoryIntegrityPlan {
    pub golden_hash_symbol: &'static str,
    pub text_segment_symbol: &'static str,
    pub uses_sha_aes_intrinsics: bool,
    pub panic_strategy: &'static str,
}

impl MemoryIntegrityPlan {
    pub fn hardened_default() -> Self {
        Self {
            golden_hash_symbol: "__logicodex_golden_text_hash",
            text_segment_symbol: "__logicodex_text_segment_bounds",
            uses_sha_aes_intrinsics: true,
            panic_strategy: "clear_sensitive_registers_and_target_specific_fail_stop",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PhysicalMemoryAccessPlan {
    pub raw_pointer_type: &'static str,
    pub vga_text_buffer: u64,
    pub serial_uart_port: u16,
    pub requires_unsafe_backend_gate: bool,
}

impl PhysicalMemoryAccessPlan {
    pub fn freestanding_default() -> Self {
        Self {
            raw_pointer_type: "*int",
            vga_text_buffer: 0xB8000,
            serial_uart_port: 0x3F8,
            requires_unsafe_backend_gate: true,
        }
    }
}

pub struct CodegenOptions {
    pub module_name: String,
    pub emit_ir: bool,
    pub secure: bool,
    pub target: CompilationTarget,
}

pub struct CodegenArtifact {
    pub object_path: std::path::PathBuf,
    pub ir_path: Option<std::path::PathBuf>,
}

/// Process status of the D1 hosted failure action (Linux x86_64).
pub const HOSTED_RUNTIME_FAILURE_STATUS: i64 = 70;

/// Name of the per-module noreturn function every array bounds guard calls.
pub const INDEX_OOB_FAILURE_FN: &str = "__logicodex_index_oob";

/// Name of the per-module noreturn function every text capacity guard calls.
pub const TEXT_CAPACITY_FAILURE_FN: &str = "__logicodex_text_capacity";

/// Runtime failures that share the D1 failure action (hosted exit 70 plus an
/// emergency record, freestanding `llvm.trap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RuntimeFailure {
    IndexOutOfBounds,
    TextCapacityExceeded,
    TextRangeOutOfBounds,
    TextScalarBoundary,
    TextInvalidByte,
}

impl RuntimeFailure {
    fn code(self) -> crate::span::DiagnosticCode {
        match self {
            Self::IndexOutOfBounds => crate::span::DiagnosticCode::IndexOutOfBounds,
            Self::TextCapacityExceeded => crate::span::DiagnosticCode::TextCapacityExceeded,
            Self::TextRangeOutOfBounds => crate::span::DiagnosticCode::TextRangeOutOfBounds,
            Self::TextScalarBoundary => crate::span::DiagnosticCode::TextScalarBoundary,
            Self::TextInvalidByte => crate::span::DiagnosticCode::TextInvalidByte,
        }
    }

    fn function_name(self) -> &'static str {
        match self {
            Self::IndexOutOfBounds => INDEX_OOB_FAILURE_FN,
            Self::TextCapacityExceeded => TEXT_CAPACITY_FAILURE_FN,
            Self::TextRangeOutOfBounds => "__logicodex_text_range",
            Self::TextScalarBoundary => "__logicodex_text_scalar_boundary",
            Self::TextInvalidByte => "__logicodex_text_invalid_byte",
        }
    }

    fn record_global_name(self) -> &'static str {
        match self {
            Self::IndexOutOfBounds => "ldx_index_oob_record",
            Self::TextCapacityExceeded => "ldx_text_capacity_record",
            Self::TextRangeOutOfBounds => "ldx_text_range_record",
            Self::TextScalarBoundary => "ldx_text_scalar_boundary_record",
            Self::TextInvalidByte => "ldx_text_invalid_byte_record",
        }
    }

    /// (failure description, rejected feature) for the unsupported-target error.
    fn unsupported_subject(self) -> (&'static str, &'static str) {
        match self {
            Self::IndexOutOfBounds => ("array bounds", "dynamic array indexing"),
            Self::TextCapacityExceeded => ("text capacity", "text_append"),
            Self::TextRangeOutOfBounds => ("text range", "text_slice"),
            Self::TextScalarBoundary => ("text scalar boundary", "text_slice"),
            Self::TextInvalidByte => ("text byte", "text_push_byte"),
        }
    }
}

const LINUX_X86_64_SYS_WRITE: u64 = 1;
const LINUX_X86_64_SYS_RT_SIGPROCMASK: u64 = 14;
const LINUX_X86_64_SYS_EXIT_GROUP: u64 = 231;
const LINUX_SIG_BLOCK: u64 = 0;
const LINUX_KERNEL_SIGSET_BYTES: u64 = 8;
/// Bit for SIGPIPE (signal 13) in the kernel sigset: `1 << (13 - 1)`.
const LINUX_X86_64_SIGPIPE_MASK: u64 = 1 << 12;

/// D1 failure action selected for a codegen target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IndexFailureAction {
    /// Freestanding: `llvm.trap`.
    Trap,
    /// Hosted Linux x86_64: block SIGPIPE, raw `write(2, ..)`, `exit_group(70)`.
    LinuxX86_64Syscall,
}

/// Route the D1 failure action from the codegen target. `native_triple` is
/// the LLVM triple of the hosted `Native` target; it, not Rust `cfg`, decides
/// hosted support. Only Linux x86_64 is defined; every other hosted triple and
/// wasm fail closed. This does not imply cross-compilation support.
fn index_failure_action(
    target: CompilationTarget,
    native_triple: &str,
) -> Result<IndexFailureAction> {
    runtime_failure_action(target, native_triple, RuntimeFailure::IndexOutOfBounds)
}

fn runtime_failure_action(
    target: CompilationTarget,
    native_triple: &str,
    failure: RuntimeFailure,
) -> Result<IndexFailureAction> {
    let (what, feature) = failure.unsupported_subject();
    match target {
        CompilationTarget::Freestanding { .. } => Ok(IndexFailureAction::Trap),
        CompilationTarget::Native => {
            let mut parts = native_triple.split('-');
            let arch = parts.next().unwrap_or("");
            let linux = parts.any(|p| p == "linux");
            if arch == "x86_64" && linux {
                Ok(IndexFailureAction::LinuxX86_64Syscall)
            } else {
                // Class I (PR-26b-2a): `semantic_gate` rejects every source form
                // that needs a failure action on this target (LG-006).
                Err(anyhow!(
                    "runtime {what} failure action requested for hosted target `{native_triple}` \
                     (only Linux x86_64 is defined): {feature} reached LLVM lowering without \
                     passing the semantic gate for this target"
                ))
            }
        }
        CompilationTarget::Wasm => Err(anyhow!(
            "runtime {what} failure action requested for the wasm target: {feature} reached \
             LLVM lowering without passing the semantic gate for this target"
        )),
    }
}

/// D1 minimum emergency record for an index failure: stable numeric identity
/// in decimal ASCII, one line, written with a single `write` to fd 2. Detailed
/// encoding is deferred to OD-DIAG-7.
pub fn index_oob_emergency_record() -> String {
    runtime_emergency_record(crate::span::DiagnosticCode::IndexOutOfBounds)
}

/// D1 minimum emergency record for a runtime failure code (`1001`..`1005`).
pub fn runtime_emergency_record(code: crate::span::DiagnosticCode) -> String {
    format!(
        "logicodex-rt:{}\n",
        code.runtime_id()
            .expect("runtime emergency record requires a runtime failure code")
    )
}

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

/// Backend trait for HIR-based codegen (the single compilation engine).
pub trait CodegenBackend {
    fn compile_hir_module(
        &mut self,
        module: &crate::hir::HirModule,
        options: &CodegenOptions,
    ) -> Result<CodegenArtifact>;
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

    /// Map a Logicodex TypeId to an LLVM BasicTypeEnum.
    fn type_id_to_llvm(&self, type_id: TypeId) -> Result<BasicTypeEnum<'ctx>> {
        let types = self.types.as_ref().ok_or_else(|| {
            anyhow!("type_id_to_llvm: TypeRegistry not attached — call with_callables()")
        })?;
        match types.resolve(type_id) {
            TypeKind::Primitive(PrimitiveType::Bool) => Ok(self.bool_type.into()),
            TypeKind::Primitive(prim) if prim.int_bits().is_some() => {
                Ok(self.int_llvm_type(*prim)?.into())
            }
            TypeKind::Primitive(PrimitiveType::F32) => Ok(self.context.f32_type().into()),
            TypeKind::Primitive(PrimitiveType::F64) => Ok(self.context.f64_type().into()),
            TypeKind::Primitive(PrimitiveType::Unit) => Ok(self.context.i8_type().into()), // void represented as i8
            TypeKind::Pointer { .. } => Ok(self
                .context
                .i8_type()
                .ptr_type(inkwell::AddressSpace::default())
                .into()),
            other => Err(anyhow!(
                "type {other:?} is not lowered in callable signatures; the semantic gate rejects it at the extern declaration"
            )),
        }
    }

    /// Declare an extern function in the LLVM module (or retrieve existing declaration).
    fn declare_extern_func(
        &mut self,
        signature: &CallableSignature,
    ) -> Result<FunctionValue<'ctx>> {
        let name = &signature.name;
        if let Some(func) = self.declared_funcs.get(name) {
            return Ok(*func);
        }
        // Convert param types
        let mut llvm_param_types: Vec<BasicTypeEnum<'ctx>> =
            Vec::with_capacity(signature.params.len());
        for param_id in &signature.params {
            llvm_param_types.push(self.type_id_to_llvm(*param_id)?);
        }
        let ret_type = self.type_id_to_llvm(signature.return_type)?;
        let fn_type =
            self.basic_type_fn_type(ret_type, &llvm_param_types, signature.is_variadic)?;
        let func =
            self.module
                .add_function(name, fn_type, Some(inkwell::module::Linkage::External));
        self.declared_funcs.insert(name.clone(), func);
        Ok(func)
    }

    /// Declare a runtime function (for threading primitives).
    /// Caches the declaration to avoid duplicates.
    fn declare_runtime_func(
        &mut self,
        name: &str,
        fn_type: inkwell::types::FunctionType<'ctx>,
    ) -> FunctionValue<'ctx> {
        if let Some(func) = self.declared_funcs.get(name) {
            return *func;
        }
        let func =
            self.module
                .add_function(name, fn_type, Some(inkwell::module::Linkage::External));
        self.declared_funcs.insert(name.to_string(), func);
        func
    }

    /// Detect if a callee name is a struct constructor (e.g., "Color" → packed u32).
    fn compare_to_i64(
        &self,
        predicate: IntPredicate,
        left: IntValue<'ctx>,
        right: IntValue<'ctx>,
        name: &str,
    ) -> Result<IntValue<'ctx>> {
        let cmp = self
            .builder
            .build_int_compare(predicate, left, right, name)
            .context("failed to build comparison")?;
        Ok(self.bool_to_i64(cmp))
    }

    fn i64_to_bool(&self, value: IntValue<'ctx>, name: &str) -> Result<IntValue<'ctx>> {
        self.builder
            .build_int_compare(IntPredicate::NE, value, self.i64_type.const_zero(), name)
            .context("failed to normalize integer to bool")
    }

    fn bool_to_i64(&self, value: IntValue<'ctx>) -> IntValue<'ctx> {
        self.builder
            .build_int_z_extend(value, self.i64_type, "booltoint")
            .expect("zext from i1 to i64 is valid")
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

    fn basic_type_fn_type(
        &self,
        ret_type: BasicTypeEnum<'ctx>,
        param_types: &[BasicTypeEnum<'ctx>],
        is_variadic: bool,
    ) -> Result<inkwell::types::FunctionType<'ctx>> {
        basic_type_fn_type(ret_type, param_types, is_variadic)
    }
}

/// Build an LLVM function type for a basic return type.
///
/// Public only so LLVM API compatibility regressions can exercise it; it
/// declares no function and adds no Logicodex type semantics.
pub fn basic_type_fn_type<'ctx>(
    ret_type: BasicTypeEnum<'ctx>,
    param_types: &[BasicTypeEnum<'ctx>],
    is_variadic: bool,
) -> Result<inkwell::types::FunctionType<'ctx>> {
    let meta_params: Vec<inkwell::types::BasicMetadataTypeEnum<'ctx>> =
        param_types.iter().map(|t| (*t).into()).collect();
    match ret_type {
        BasicTypeEnum::IntType(t) => Ok(t.fn_type(&meta_params, is_variadic)),
        BasicTypeEnum::FloatType(t) => Ok(t.fn_type(&meta_params, is_variadic)),
        BasicTypeEnum::PointerType(t) => Ok(t.fn_type(&meta_params, is_variadic)),
        BasicTypeEnum::StructType(t) => Ok(t.fn_type(&meta_params, is_variadic)),
        BasicTypeEnum::ArrayType(t) => Ok(t.fn_type(&meta_params, is_variadic)),
        BasicTypeEnum::VectorType(t) => Ok(t.fn_type(&meta_params, is_variadic)),
        // Logicodex has no scalable-vector type semantics; this arm exists
        // only because Inkwell 0.11 made the enum match exhaustive. Fail
        // closed so no function (and no object) is emitted for it.
        BasicTypeEnum::ScalableVectorType(_) => Err(anyhow!(
            "unsupported codegen path: scalable vector types are not supported"
        )),
    }
}

/// Resolve the narrow LLVM integer type used by fixed-width wrapping.
///
/// Public only so LLVM API compatibility regressions can exercise it. A zero
/// or over-limit width fails closed with a deterministic diagnostic.
pub fn wrap_width_int_type(context: &Context, bits: u32) -> Result<IntType<'_>> {
    std::num::NonZeroU32::new(bits)
        .ok_or_else(|| anyhow!("wrap_to_width: invalid integer bit width 0"))
        .and_then(|nz| {
            context
                .custom_width_int_type(nz)
                .map_err(|e| anyhow!("wrap_to_width: invalid integer bit width {}: {}", bits, e))
        })
}

/// Stable rejection for the retired plain-HIR codegen entry point.
pub const PLAIN_HIR_CODEGEN_RETIRED: &str = "plain-HIR codegen entry `compile_v130` is retired: \
     callable-bearing HIR requires frozen callable metadata; lower with \
     `*_with_metadata` and call `compile_v130_lowered` with the `LoweredModule` artifact";

/// Retired plain-HIR entry point. A bare `HirModule` carries no frozen
/// callable metadata, so it is rejected before any LLVM construction instead
/// of being compiled against an empty or reconstructed metadata map.
pub fn compile_v130(
    _hir_module: &crate::hir::HirModule,
    _object_path: &Path,
    _options: &CodegenOptions,
    _callables: CallableRegistry,
    _types: TypeRegistry,
    _callable_names: HashMap<u32, String>,
) -> Result<CodegenArtifact> {
    Err(anyhow!(PLAIN_HIR_CODEGEN_RETIRED))
}

/// Canonical entry point for HIR-to-object compilation (.ldx -> object file).
/// The frozen callable metadata, FFI registry, and capability policy are
/// revalidated by `semantic_gate` immediately before LLVM construction; any
/// semantic failure is fatal. LLVM call, spawn, constructor, and user-extern
/// emission then consume the same frozen artifact.
pub fn compile_v130_lowered(
    lowered: &crate::hir::LoweredModule,
    object_path: &Path,
    options: &CodegenOptions,
    callables: CallableRegistry,
    types: TypeRegistry,
    policy: crate::ffi::CapabilityPolicy,
) -> Result<CodegenArtifact> {
    compile_v130_lowered_with_gate(
        lowered,
        object_path,
        options,
        callables,
        types,
        policy,
        crate::semantic_gate::IoGate::deny_all(),
    )
}

/// `compile_v130_lowered` with the I/O gate the production check used (A17-1).
/// The gate is only forwarded to the defensive revalidation; codegen decides
/// nothing about I/O availability.
pub fn compile_v130_lowered_with_gate(
    lowered: &crate::hir::LoweredModule,
    object_path: &Path,
    options: &CodegenOptions,
    callables: CallableRegistry,
    types: TypeRegistry,
    policy: crate::ffi::CapabilityPolicy,
    io_gate: crate::semantic_gate::IoGate,
) -> Result<CodegenArtifact> {
    crate::semantic_gate::validate_lowered_module_with_gate(
        lowered,
        types.clone(),
        callables.clone(),
        policy,
        io_gate,
    )
    .map_err(|diagnostics| {
        // Class I (PR-26b-2a): the production path validates before lowering, so
        // this defensive revalidation fires only for direct library callers.
        anyhow!(
            "semantic gate rejected lowered codegen input:\n{}",
            diagnostics
                .iter()
                .map(|d| format!("[{:?}] {}", d.code, d.message_en()))
                .collect::<Vec<_>>()
                .join("\n")
        )
    })?;
    let hir_module = &lowered.module;

    let context = Context::create();
    let mut compiler = LlvmCompiler::new(&context, &options.module_name)
        .with_callables(callables, types)
        .with_callable_signatures(lowered.callable_signatures.clone())
        .with_target(options.target);

    // Phase 1: register every HIR struct type before any callable
    // predeclaration or declaration, so struct-bearing parameters/returns
    // never depend on source order. Struct layouts come from the TypeRegistry
    // produced upstream; codegen computes no layout of its own. A failed
    // registration is fatal.
    for item in &hir_module.items {
        if let crate::hir::HirItem::Struct(struct_decl) = &item.node {
            compiler.register_hir_struct(struct_decl)?;
        }
    }

    // Pre-declare all callable functions so they're available during HIR
    // codegen. A predeclaration failure is fatal, never a warning.
    compiler.predeclare_callables()?;

    // Phase 2: declare every user function and user extern (in source order)
    // under its exact frozen identity before emitting bodies, so forward calls
    // resolve.
    for item in &hir_module.items {
        match &item.node {
            crate::hir::HirItem::Function(function) => {
                compiler.declare_v130_function(function)?;
            }
            crate::hir::HirItem::ExternFunction(extern_fn) => {
                compiler.emit_v130_extern_function(extern_fn)?;
            }
            crate::hir::HirItem::Struct(_) | crate::hir::HirItem::Enum(_) => {}
        }
    }

    // Phase 3: emit function bodies.
    for item in &hir_module.items {
        match &item.node {
            crate::hir::HirItem::Function(function) => {
                compiler.emit_v130_function(function, options.target)?;
            }
            crate::hir::HirItem::Enum(_) => {
                eprintln!("logicodex: enum items are processed at semantic time");
            }
            // Registered in phase 1 / declared in phase 2.
            crate::hir::HirItem::Struct(_) | crate::hir::HirItem::ExternFunction(_) => {}
        }
    }

    if matches!(options.target, CompilationTarget::Native) {
        compiler.wrap_native_entry_point()?;
    }

    // Class I (A19-2 1.3): invalid IR for a checked program is a compiler defect,
    // reported under the ICE header. Known reproducer: LG-001.
    compiler
        .module
        .verify()
        .map_err(|e| anyhow!("LLVM module verification failed:\n{e}"))?;

    let output_kind = if options.target.is_freestanding() {
        OutputKind::FreestandingObject
    } else if options.target.is_wasm() {
        OutputKind::WasmModule
    } else {
        OutputKind::Object
    };
    // Use architecture-specific target machine for freestanding
    let target_machine = if let Some(arch) = options.target.arch() {
        build_target_machine_with_arch(output_kind, arch)?
    } else {
        build_target_machine(output_kind)?
    };
    let emit_key = if options.target.is_wasm() {
        "codegen.emit_wasm_failed"
    } else {
        "codegen.emit_object_failed"
    };
    target_machine
        .write_to_file(
            &compiler.module,
            inkwell::targets::FileType::Object,
            object_path,
        )
        .map_err(|e| output_write_error(emit_key, object_path, &e.to_string()))?;

    let ir_path = if options.emit_ir {
        let mut ir_path = object_path.to_path_buf();
        ir_path.set_extension("ll");
        compiler
            .module
            .print_to_file(&ir_path)
            .map_err(|e| output_write_error("codegen.write_ir_failed", &ir_path, &e.to_string()))?;
        Some(ir_path)
    } else {
        None
    };

    Ok(CodegenArtifact {
        object_path: object_path.to_path_buf(),
        ir_path,
    })
}

/// Class U (A19-2 1.3): an output file the environment would not let us write
/// (read-only or missing directory, full disk). The OS error text is passed
/// as a field and is not translated.
fn output_write_error(key: &str, path: &Path, os_error: &str) -> anyhow::Error {
    anyhow::Error::new(crate::messages::CatalogError::new(
        key,
        &[
            ("path", path.display().to_string()),
            ("os_error", os_error.to_string()),
        ],
    ))
}

// =========================================================================
// HIR Function Codegen — Full LLVM IR Emission (A1 Critical)
//
// Replaces previous stubs with complete HIR → LLVM lowering for:
//   - Functions with parameters and return values
//   - Local variables (Let/Assign)
//   - Control flow (If/While/Loop/Break/Continue)
//   - Expressions (Literal, Local, Call, Binary, Unary, Cast)
//   - Extern function declarations
// =========================================================================
impl<'ctx> LlvmCompiler<'ctx> {
    /// Emit a HIR function definition into the LLVM module.
    /// If `ty` is a struct, rebuild its LLVM struct type from the registry layout.
    fn resolve_struct_llvm(
        &self,
        ty: crate::types::TypeRef,
    ) -> Result<Option<inkwell::types::StructType<'ctx>>> {
        // Owned text returns through the same hidden sret buffer as structs.
        if let Some(capacity) = self.text_capacity_of(ty.id) {
            return Ok(Some(self.text_struct_type(capacity)));
        }
        let layout = match self.types.as_ref() {
            Some(t) => match t.resolve(ty.id) {
                crate::types::TypeKind::Struct(lid) => t.get_struct_layout(*lid).cloned(),
                _ => None,
            },
            None => None,
        };
        let layout = match layout {
            Some(l) => l,
            None => return Ok(None),
        };
        let mut field_llvm: Vec<BasicTypeEnum<'ctx>> = Vec::with_capacity(layout.fields.len());
        for f in &layout.fields {
            field_llvm.push(self.aggregate_field_llvm(crate::types::TypeRef { id: f.ty })?);
        }
        Ok(Some(self.context.struct_type(&field_llvm, false)))
    }

    /// Fail-closed defensive check that the frozen signature indexed by a
    /// carried CallableId is the expected Function of the expected name and
    /// shape. `semantic_gate` has already enforced this; codegen only refuses
    /// to emit if the invariant is broken.
    fn expect_frozen_function(
        &self,
        callable: crate::types::CallableId,
        name: &str,
        params: Option<&[TypeId]>,
        return_type: TypeId,
    ) -> Result<()> {
        let matches = self
            .callable_signatures
            .get(&callable)
            .is_some_and(|signature| {
                signature.callable == callable
                    && signature.kind == crate::hir::HirCallableKind::Function
                    && signature.name == name
                    && params.is_none_or(|params| signature.params == params)
                    && signature.return_type == return_type
                    && !signature.is_variadic
            });
        if matches {
            Ok(())
        } else {
            Err(anyhow!(
                "[CallableMetadataIntegrity] `{name}`: frozen metadata for exact CallableId {} \
                 is missing or inconsistent at LLVM entry",
                callable.0
            ))
        }
    }

    /// Declare a HIR function's LLVM signature and bind it to the exact frozen
    /// CallableId it carries, so forward and recursive calls resolve before
    /// any body is emitted.
    fn declare_v130_function(
        &mut self,
        function: &crate::hir::HirFunction,
    ) -> Result<FunctionValue<'ctx>> {
        let callable = function.callable;
        let params: Vec<TypeId> = function.params.iter().map(|param| param.ty.id).collect();
        self.expect_frozen_function(
            callable,
            &function.name,
            Some(&params),
            function.return_type.id,
        )?;
        if let Some(func) = self.hir_callable_funcs.get(&callable.0) {
            return Ok(*func);
        }

        // 1. Determine LLVM parameter types
        let mut param_types: Vec<BasicTypeEnum<'ctx>> = Vec::new();
        // `inout` is an ABI detail: a pointer to the caller's storage. It is
        // never a HIR type.
        for param in &function.params {
            if param.mode == crate::ast::ParamMode::Inout {
                param_types.push(self.i64_type.ptr_type(AddressSpace::default()).into());
            } else if self.array_llvm_type(param.ty)?.is_some() {
                // LG-001: a by-value fixed array arrives as a pointer to the
                // caller's storage; the callee copies it in its entry block.
                param_types.push(self.i64_type.ptr_type(AddressSpace::default()).into());
            } else {
                param_types.push(self.hir_type_to_llvm(param.ty)?);
            }
        }

        // 1b. Struct-return ABI (sret): a struct-returning function takes a
        // hidden leading pointer to a caller-allocated buffer, fills it, and
        // returns that pointer (as i64).
        let sret_struct = self.resolve_struct_llvm(function.return_type)?;
        if let Some(st) = sret_struct {
            param_types.insert(0, st.ptr_type(AddressSpace::default()).into());
        }

        // 2. Determine return type. A Unit-returning function must be an LLVM
        // `void` function (not i8) so the implicit `ret void` terminator below
        // matches the declared type and passes module verification.
        let array_return = self.array_llvm_type(function.return_type)?;
        if array_return.is_some() {
            // LG-001: hidden destination pointer first; the function returns void.
            param_types.insert(0, self.i64_type.ptr_type(AddressSpace::default()).into());
        }
        let is_unit_return =
            function.return_type.id == self.unit_type_id() || array_return.is_some();
        let fn_type = if is_unit_return {
            let meta_params: Vec<inkwell::types::BasicMetadataTypeEnum<'ctx>> =
                param_types.iter().map(|t| (*t).into()).collect();
            self.context.void_type().fn_type(&meta_params, false)
        } else {
            let ret_type = self.hir_type_to_llvm(function.return_type)?;
            self.basic_type_fn_type(ret_type, &param_types, false)?
        };

        // 3. Create LLVM function and register it under its frozen identity so
        // calls to it (incl. forward and recursive calls) resolve to it.
        let func = self.module.add_function(&function.name, fn_type, None);
        self.hir_callable_funcs.insert(callable.0, func);
        Ok(func)
    }

    fn emit_v130_function(
        &mut self,
        function: &crate::hir::HirFunction,
        _target: CompilationTarget,
    ) -> Result<()> {
        use crate::hir::HirParam;

        let func = self.declare_v130_function(function)?;
        let sret_struct = self.resolve_struct_llvm(function.return_type)?;
        let entry = self.context.append_basic_block(func, "entry");
        self.builder.position_at_end(entry);

        // Record the sret buffer pointer (param 0) for the return handler.
        self.current_sret = sret_struct.map(|st| {
            let pv = func.get_nth_param(0).unwrap().into_pointer_value();
            (pv, st)
        });
        self.current_array_ret = match self.array_llvm_type(function.return_type)? {
            Some(array_ty) => Some((
                func.get_nth_param(0).unwrap().into_pointer_value(),
                array_ty,
            )),
            None => None,
        };
        self.current_return_ty = Some(function.return_type);
        let param_offset = if self.current_sret.is_some() || self.current_array_ret.is_some() {
            1
        } else {
            0
        };

        // 4. Clear locals from previous function
        self.hir_local_allocs.clear();

        // 5. Allocate parameters as local variables
        for (idx, HirParam { local, ty, mode }) in function.params.iter().enumerate() {
            let param_val = func
                .get_nth_param((idx + param_offset) as u32)
                .ok_or_else(|| anyhow!("function param {} out of range", idx))?;
            if *mode == crate::ast::ParamMode::Inout {
                // The incoming pointer is the caller's alloca: bind it as this
                // local's storage so reads and writes go through it.
                self.hir_local_types.insert(local.0, *ty);
                self.hir_local_allocs
                    .insert(local.0, param_val.into_pointer_value());
                continue;
            }
            if let Some(array_ty) = self.array_llvm_type(*ty)? {
                // LG-001 callee copy: the incoming pointer is read-only by
                // contract. Copy it into the callee's own alloca; every later
                // read and write uses that alloca.
                let copy = self.create_entry_alloca_typed(
                    func,
                    &format!("param_{}_copy", idx),
                    array_ty.into(),
                );
                self.emit_array_copy(copy, param_val.into_pointer_value(), array_ty, func)?;
                self.hir_local_types.insert(local.0, *ty);
                self.hir_local_allocs.insert(local.0, copy);
                continue;
            }
            // Float parameters arrive as native floats and are kept as their bit pattern.
            let param_val = match param_val {
                BasicValueEnum::FloatValue(fv) => {
                    let bits = if fv.get_type() == self.context.f32_type() {
                        self.builder
                            .build_bit_cast(fv, self.context.i32_type(), "param_f32_bits")
                    } else {
                        self.builder
                            .build_bit_cast(fv, self.i64_type, "param_f64_bits")
                    }
                    .context("float parameter bits")?;
                    bits
                }
                other => other,
            };
            // Fixed-width parameters arrive and are stored at their real width.
            let alloca = match param_val {
                BasicValueEnum::IntValue(iv)
                    if self.narrow_int_primitive(*ty).is_some() || self.is_bool_type(*ty) =>
                {
                    self.create_entry_alloca_typed(
                        func,
                        &format!("param_{}", idx),
                        iv.get_type().into(),
                    )
                }
                _ => self.create_entry_alloca(func, &format!("param_{}", idx)),
            };
            self.builder
                .build_store(alloca, param_val)
                .context("failed to store parameter")?;
            self.hir_local_types.insert(local.0, *ty);
            self.hir_local_allocs.insert(local.0, alloca);
        }

        // 6. Emit function body
        self.emit_hir_block(&function.body, func)?;

        // 7. Ensure the function has a terminator (implicit return if needed)
        if !self.current_block_has_terminator() {
            // A non-entry block with no LLVM uses is a dead merge block (e.g.
            // the continuation of an `if/else` whose branches both return).
            // Blocks reachable only from other dead blocks are conservatively
            // treated as live.
            let block = self
                .builder
                .get_insert_block()
                .ok_or_else(|| anyhow!("no insertion block at function end"))?;
            let is_entry = func.get_first_basic_block() == Some(block);
            if !is_entry && block.get_first_use().is_none() {
                self.builder
                    .build_unreachable()
                    .context("failed to build unreachable terminator for dead block")?;
            } else if function.return_type.id == self.unit_type_id() {
                self.builder
                    .build_return(None)
                    .context("failed to build implicit void return")?;
            } else if let Some((sret_ptr, _)) = self.current_sret {
                let ret = self
                    .builder
                    .build_ptr_to_int(sret_ptr, self.i64_type, "sret_ret")
                    .context("sret implicit return")?;
                self.builder
                    .build_return(Some(&ret))
                    .context("failed to build implicit sret return")?;
            } else {
                self.current_sret = None;
                self.current_return_ty = None;
                return Err(anyhow!(
                    "[ImplicitReturnFallthrough] `{}`: non-Unit function body reaches its end without an explicit return",
                    function.name
                ));
            }
        }

        self.current_sret = None;
        self.current_array_ret = None;
        self.current_return_ty = None;
        Ok(())
    }

    /// Native CLI entry only: the synthesized top-level `main` is a `void`
    /// function, so the process status was whatever happened to be in the
    /// return register. Rename it and emit a C-ABI `i32 main()` that calls it
    /// and returns 0. Ordinary function return semantics are untouched.
    fn wrap_native_entry_point(&mut self) -> Result<()> {
        let Some(body) = self.module.get_function("main") else {
            return Ok(());
        };
        // Only a zero-parameter, Unit-returning `main` is wrapped; a user
        // `main` with parameters or a value return keeps its own signature.
        if body.count_params() != 0 || body.get_type().get_return_type().is_some() {
            return Ok(());
        }
        body.as_global_value().set_name("__ldx_user_main");
        let i32_ty = self.context.i32_type();
        let entry_fn = self
            .module
            .add_function("main", i32_ty.fn_type(&[], false), None);
        let block = self.context.append_basic_block(entry_fn, "entry");
        self.builder.position_at_end(block);
        self.builder
            .build_call(body, &[], "")
            .context("failed to call top-level body")?;
        self.builder
            .build_return(Some(&i32_ty.const_zero()))
            .context("failed to build entry return 0")?;
        Ok(())
    }

    /// Declare a HIR extern function in the LLVM module.
    fn emit_v130_extern_function(
        &mut self,
        extern_fn: &crate::hir::HirExternFunction,
    ) -> Result<()> {
        // Build the signature from the HIR extern node itself. Do NOT look the
        // CallableId up in the FFI CallableRegistry: user externs live in the
        // SymbolTable, and that id-space is independent of the registry's, so a
        // lookup would alias an unrelated registered fn (e.g. a Raylib symbol).
        let signature = CallableSignature {
            name: extern_fn.name.clone(),
            params: extern_fn.params.clone(),
            return_type: extern_fn.return_type,
            abi: crate::ffi::CallingConvention::C,
            safety: crate::ffi::CallableSafety::UnsafeRequired,
            is_extern: true,
            is_variadic: extern_fn.is_variadic,
        };
        let func = self.declare_extern_func(&signature)?;
        self.hir_callable_funcs.insert(extern_fn.callable.0, func);
        Ok(())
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

    /// emit a hardware (MMIO) zone. Increments the zone depth so
    /// that memory operations inside the body are emitted as *volatile*
    /// (the optimizer must not elide or reorder MMIO accesses).
    fn emit_hardware_zone(
        &mut self,
        block: &crate::hir::HirBlock,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        self.hw_zone_depth += 1;
        let r = self.emit_hir_block(block, func);
        self.hw_zone_depth -= 1;
        r
    }

    /// volatile store for MMIO (used when hw_zone_depth > 0).
    fn emit_mmio_volatile_write(
        &self,
        ptr: PointerValue<'ctx>,
        val: BasicValueEnum<'ctx>,
    ) -> Result<()> {
        let store = self
            .builder
            .build_store(ptr, val)
            .context("mmio volatile store")?;
        store
            .set_volatile(true)
            .map_err(|_| anyhow!("failed to set store volatile"))?;
        Ok(())
    }

    /// volatile load for MMIO (used when hw_zone_depth > 0).
    fn emit_mmio_volatile_read(
        &self,
        ty: BasicTypeEnum<'ctx>,
        ptr: PointerValue<'ctx>,
        name: &str,
    ) -> Result<BasicValueEnum<'ctx>> {
        let val = self
            .builder
            .build_load(ty, ptr, name)
            .context("mmio volatile load")?;
        val.as_instruction_value()
            .ok_or_else(|| anyhow!("load produced no instruction"))?
            .set_volatile(true)
            .map_err(|_| anyhow!("failed to set load volatile"))?;
        Ok(val)
    }

    fn emit_hir_block(
        &mut self,
        block: &crate::hir::HirBlock,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        for stmt in &block.statements {
            if self.current_block_has_terminator() {
                break;
            }
            self.emit_hir_stmt(&stmt.node, func)?;
        }
        Ok(())
    }

    fn emit_hir_stmt(
        &mut self,
        stmt: &crate::hir::HirStmt,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        use crate::hir::HirStmt;
        match stmt {
            HirStmt::Let { local, ty, value } => {
                let alloca_ty = self.hir_type_to_llvm(*ty)?;
                let alloca = self
                    .builder
                    .build_alloca(alloca_ty, &format!("local_{}", local.0))
                    .context("failed to allocate local")?;

                if let Some(capacity) = self.text_capacity_of(ty.id) {
                    let storage =
                        self.new_text_storage(func, capacity, &format!("text_{}", local.0))?;
                    if let Some(val_expr) = value {
                        self.emit_text_into(storage, capacity, val_expr, func)?;
                    }
                    let address = self
                        .builder
                        .build_ptr_to_int(storage, self.i64_type, "text_addr")
                        .context("text local address")?;
                    self.builder
                        .build_store(alloca, address)
                        .context("failed to store text local address")?;
                } else if let Some(val_expr) = value {
                    if let crate::hir::HirExprKind::ArrayLiteral { elements } = &val_expr.kind {
                        self.emit_hir_array_literal_init(*ty, alloca, elements, func)?;
                    } else if let Some(array_ty) = self.array_llvm_type(*ty)? {
                        // LG-001: `let a: [T; N] = <array value>` copies the source.
                        let address = self.emit_hir_expr(val_expr, func)?;
                        let src = self.int_to_array_ptr(address, array_ty)?;
                        self.emit_array_copy(alloca, src, array_ty, func)?;
                    } else {
                        let val = self.emit_hir_expr(val_expr, func)?;
                        let val = self.wrap_to_width(val, *ty)?;
                        let val = self.narrow_for_storage(val, *ty)?;
                        self.builder
                            .build_store(alloca, val)
                            .context("failed to store let value")?;
                    }
                }

                self.hir_local_allocs.insert(local.0, alloca);
                self.hir_local_types.insert(local.0, *ty);
                Ok(())
            }
            HirStmt::Assign { target, value } => {
                if let Some(array_ty) = self.array_llvm_type(target.ty)? {
                    // LG-001: whole-array assignment copies the source into the place.
                    let address = self.emit_hir_expr(value, func)?;
                    let src = self.int_to_array_ptr(address, array_ty)?;
                    let dst = match &target.kind {
                        crate::hir::HirExprKind::Local(local_id) => self.local_ptr(local_id.0)?,
                        crate::hir::HirExprKind::Index { base, index } => {
                            self.emit_hir_index_slot(base, index, func)?
                        }
                        _ => {
                            return Err(anyhow!(
                                "array assignment target is not a local or an array element"
                            ))
                        }
                    };
                    self.emit_array_copy(dst, src, array_ty, func)?;
                    return Ok(());
                }
                if let (Some(capacity), crate::hir::HirExprKind::Local(local_id)) =
                    (self.text_capacity_of(target.ty.id), &target.kind)
                {
                    // Rewrite the owned storage in place (also for `inout`).
                    let slot = self.local_ptr(local_id.0)?;
                    let address = self
                        .builder
                        .build_load(self.i64_type, slot, "text_dst_addr")
                        .context("text assign address")?
                        .into_int_value();
                    let dst = self.text_ptr_from_int(address, capacity)?;
                    self.emit_text_into(dst, capacity, value, func)?;
                    return Ok(());
                }
                if let (
                    Some(capacity),
                    crate::hir::HirExprKind::Field {
                        base, field_index, ..
                    },
                ) = (self.text_capacity_of(target.ty.id), &target.kind)
                {
                    // Inline text field: rewrite the field bytes in place.
                    let dst = self.struct_field_ptr(base, *field_index, func)?;
                    self.emit_text_into(dst, capacity, value, func)?;
                    return Ok(());
                }
                let val = self.emit_hir_expr(value, func)?;
                match &target.kind {
                    crate::hir::HirExprKind::Local(local_id) => {
                        let val = match self.hir_local_types.get(&local_id.0).copied() {
                            Some(lty) => {
                                let wrapped = self.wrap_to_width(val, lty)?;
                                if self.hw_decl_addrs.contains_key(&local_id.0) {
                                    wrapped
                                } else {
                                    self.narrow_for_storage(wrapped, lty)?
                                }
                            }
                            None => val,
                        };
                        let ptr = self.local_ptr(local_id.0)?;
                        if self.hw_zone_depth > 0 {
                            self.emit_mmio_volatile_write(ptr, val.into())?;
                        } else {
                            self.builder
                                .build_store(ptr, val)
                                .context("failed to store assign value")?;
                        }
                    }
                    crate::hir::HirExprKind::Index { base, index } => {
                        self.emit_hir_index_store(base, index, val, func)?;
                    }
                    crate::hir::HirExprKind::Field {
                        base, field_index, ..
                    } => {
                        // p.field = val: int->ptr the struct i64, gep field, store.
                        let base_val = self.emit_hir_expr(base, func)?;
                        let layout = match self.types.as_ref() {
                            Some(t) => match t.resolve(base.ty.id) {
                                crate::types::TypeKind::Struct(lid) => {
                                    t.get_struct_layout(*lid).cloned()
                                }
                                _ => None,
                            },
                            None => None,
                        };
                        if let Some(layout) = layout {
                            let mut field_llvm: Vec<BasicTypeEnum<'ctx>> =
                                Vec::with_capacity(layout.fields.len());
                            for f in &layout.fields {
                                field_llvm.push(
                                    self.aggregate_field_llvm(crate::types::TypeRef { id: f.ty })?,
                                );
                            }
                            let struct_type = self.context.struct_type(&field_llvm, false);
                            let ptr = self
                                .builder
                                .build_int_to_ptr(
                                    base_val,
                                    struct_type.ptr_type(AddressSpace::default()),
                                    "assign_base_ptr",
                                )
                                .context("field assign int->ptr")?;
                            let field_ptr = unsafe {
                                self.builder
                                    .build_struct_gep(
                                        struct_type,
                                        ptr,
                                        *field_index as u32,
                                        "assign_field_ptr",
                                    )
                                    .context("field assign gep")?
                            };
                            let fty = crate::types::TypeRef {
                                id: layout.fields[*field_index].ty,
                            };
                            let val = self.wrap_to_width(val, fty)?;
                            let val = self.narrow_for_storage(val, fty)?;
                            self.builder
                                .build_store(field_ptr, val)
                                .context("field assign store")?;
                        }
                    }
                    _ => {}
                }
                Ok(())
            }
            HirStmt::If {
                condition,
                then_branch,
                else_branch,
                control_origin,
            } => self.emit_hir_if(
                condition,
                then_branch,
                else_branch.as_ref(),
                *control_origin,
                func,
            ),
            HirStmt::While { condition, body } => self.emit_hir_while(condition, body, func),
            HirStmt::Loop { body } => self.emit_hir_loop(body, func),
            HirStmt::Break { .. } => {
                let target = self
                    .loop_targets
                    .last()
                    .ok_or_else(|| anyhow!("break outside loop"))?
                    .break_block;
                self.builder
                    .build_unconditional_branch(target)
                    .context("failed to build break")?;
                Ok(())
            }
            HirStmt::Continue { .. } => {
                let target = self
                    .loop_targets
                    .last()
                    .ok_or_else(|| anyhow!("continue outside loop"))?
                    .continue_block;
                self.builder
                    .build_unconditional_branch(target)
                    .context("failed to build continue")?;
                Ok(())
            }
            HirStmt::UnsafeBlock(block) => self.emit_hir_block(block, func),
            HirStmt::HardwareZone(block) => self.emit_hardware_zone(block, func),
            HirStmt::HardwareDecl { local, ty, address } => {
                // MMIO register: address-backed (no alloca). local_ptr resolves
                // it to inttoptr(address); reads/writes are volatile in a zone.
                self.hw_decl_addrs.insert(local.0, *address);
                self.hir_local_types.insert(local.0, *ty);
                Ok(())
            }
            HirStmt::Expr(expr) => {
                let _ = self.emit_hir_expr(expr, func)?;
                Ok(())
            }
            HirStmt::Return(expr) => {
                if let (Some(val_expr), Some((dest, array_ty))) = (expr, self.current_array_ret) {
                    // LG-001: copy the returned array into the hidden destination.
                    let address = self.emit_hir_expr(val_expr, func)?;
                    let src = self.int_to_array_ptr(address, array_ty)?;
                    self.emit_array_copy(dest, src, array_ty, func)?;
                    self.builder
                        .build_return(None)
                        .context("failed to build array return")?;
                    return Ok(());
                }
                if let (Some(val_expr), Some((sret_ptr, _)), Some(capacity)) = (
                    expr,
                    self.current_sret,
                    self.current_return_ty
                        .and_then(|ty| self.text_capacity_of(ty.id)),
                ) {
                    self.emit_text_into(sret_ptr, capacity, val_expr, func)?;
                    let ret = self
                        .builder
                        .build_ptr_to_int(sret_ptr, self.i64_type, "sret_ret")
                        .context("text sret ptr->int")?;
                    self.builder
                        .build_return(Some(&ret))
                        .context("failed to build text return")?;
                    return Ok(());
                }
                if let Some(val_expr) = expr {
                    let val = self.emit_hir_expr(val_expr, func)?;
                    if let Some((sret_ptr, struct_ty)) = self.current_sret {
                        let src = self
                            .builder
                            .build_int_to_ptr(
                                val,
                                struct_ty.ptr_type(AddressSpace::default()),
                                "ret_src",
                            )
                            .context("sret src int->ptr")?;
                        let n = struct_ty.count_fields();
                        for i in 0..n {
                            let sf = unsafe {
                                self.builder
                                    .build_struct_gep(struct_ty, src, i, "ret_sf")
                                    .context("sret src gep")?
                            };
                            let df = unsafe {
                                self.builder
                                    .build_struct_gep(struct_ty, sret_ptr, i, "ret_df")
                                    .context("sret dst gep")?
                            };
                            let fty = struct_ty
                                .get_field_type_at_index(i)
                                .ok_or_else(|| anyhow!("sret field type"))?;
                            if let BasicTypeEnum::StructType(text_ty) = fty {
                                // Inline text field (the only struct-typed
                                // aggregate field): copy len and bytes.
                                self.emit_inline_text_copy(df, sf, text_ty, func)?;
                                continue;
                            }
                            let v = self
                                .builder
                                .build_load(fty, sf, "ret_fv")
                                .context("sret field load")?;
                            self.builder
                                .build_store(df, v)
                                .context("sret field store")?;
                        }
                        let ret = self
                            .builder
                            .build_ptr_to_int(sret_ptr, self.i64_type, "sret_ret")
                            .context("sret ptr->int")?;
                        self.builder
                            .build_return(Some(&ret))
                            .context("failed to build sret return")?;
                    } else {
                        let val = match self.current_return_ty {
                            Some(rty) => {
                                let wrapped = self.wrap_to_width(val, rty)?;
                                let narrowed = self.narrow_for_storage(wrapped, rty)?;
                                self.bits_to_abi_value(narrowed, rty)?
                            }
                            None => val.into(),
                        };
                        self.builder
                            .build_return(Some(&val))
                            .context("failed to build return")?;
                    }
                } else {
                    self.builder
                        .build_return(None)
                        .context("failed to build void return")?;
                }
                Ok(())
            }
        }
    }

    /// Real LLVM integer type of an integer primitive (`I8..U64`).
    fn int_llvm_type(&self, prim: PrimitiveType) -> Result<IntType<'ctx>> {
        let bits = prim
            .int_bits()
            .ok_or_else(|| anyhow!("int_llvm_type: {:?} is not an integer primitive", prim))?;
        wrap_width_int_type(self.context, bits)
    }

    /// Integer primitive of a HIR type, when it is narrower than the i64
    /// working width (`None` for i64/u64 and every non-integer type).
    fn narrow_int_primitive(&self, ty: crate::types::TypeRef) -> Option<PrimitiveType> {
        match self.types.as_ref()?.resolve(ty.id) {
            TypeKind::Primitive(p) if p.int_bits().is_some_and(|b| b < 64) => Some(*p),
            // `F32` is stored as its 32-bit pattern, zero-extended like a `U32`.
            TypeKind::Primitive(PrimitiveType::F32) => Some(PrimitiveType::U32),
            _ => None,
        }
    }

    /// `F32`/`F64` primitive of a HIR type.
    fn float_primitive(&self, ty: crate::types::TypeRef) -> Option<PrimitiveType> {
        match self.types.as_ref()?.resolve(ty.id) {
            TypeKind::Primitive(p @ (PrimitiveType::F32 | PrimitiveType::F64)) => Some(*p),
            _ => None,
        }
    }

    /// Same-width integer type for a float storage type, so a float slot loads
    /// as its bit pattern; other types are returned unchanged.
    fn bits_storage_type(&self, ty: BasicTypeEnum<'ctx>) -> BasicTypeEnum<'ctx> {
        match ty {
            BasicTypeEnum::FloatType(f) if f == self.context.f32_type() => {
                self.context.i32_type().into()
            }
            BasicTypeEnum::FloatType(_) => self.i64_type.into(),
            other => other,
        }
    }

    /// A narrowed working value in its ABI register type: floats are bitcast
    /// from their bit pattern, everything else is unchanged.
    fn bits_to_abi_value(
        &self,
        bits: IntValue<'ctx>,
        ty: crate::types::TypeRef,
    ) -> Result<BasicValueEnum<'ctx>> {
        match self.float_primitive(ty) {
            Some(PrimitiveType::F32) => Ok(self
                .builder
                .build_bit_cast(bits, self.context.f32_type(), "f32_abi")
                .context("f32 bitcast")?),
            Some(_) => Ok(self
                .builder
                .build_bit_cast(bits, self.context.f64_type(), "f64_abi")
                .context("f64 bitcast")?),
            None => Ok(bits.into()),
        }
    }

    /// An ABI float value as its bit pattern in the i64 working value.
    fn float_abi_to_working(
        &self,
        value: inkwell::values::FloatValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        if value.get_type() == self.context.f32_type() {
            let bits = self
                .builder
                .build_bit_cast(value, self.context.i32_type(), "f32_bits")
                .context("f32 bits")?
                .into_int_value();
            self.builder
                .build_int_z_extend(bits, self.i64_type, "f32_bits_zext")
                .context("f32 bits widen")
        } else {
            Ok(self
                .builder
                .build_bit_cast(value, self.i64_type, "f64_bits")
                .context("f64 bits")?
                .into_int_value())
        }
    }

    /// NU-6 float `+ - * /` and comparisons on working bit patterns; `None` for
    /// operators the gate rejects on floats (`%`, bitwise, shifts, logical).
    /// `!=` is the unordered `une` so that `NaN != NaN` holds; every other
    /// comparison is ordered.
    fn emit_float_binary(
        &self,
        op: &crate::hir::BinaryOpAst,
        l: IntValue<'ctx>,
        r: IntValue<'ctx>,
        prim: PrimitiveType,
    ) -> Option<Result<IntValue<'ctx>>> {
        use crate::hir::BinaryOpAst as Op;
        use inkwell::FloatPredicate as P;
        let predicate = match op {
            Op::Eq => P::OEQ,
            Op::NotEq => P::UNE,
            Op::Lt => P::OLT,
            Op::Lte => P::OLE,
            Op::Gt => P::OGT,
            Op::Gte => P::OGE,
            Op::Add | Op::Sub | Op::Mul | Op::Div => {
                return Some((|| {
                    let (lf, rf) = (
                        self.working_to_float(l, prim)?,
                        self.working_to_float(r, prim)?,
                    );
                    let b = &self.builder;
                    let result = match op {
                        Op::Add => b.build_float_add(lf, rf, "faddtmp")?,
                        Op::Sub => b.build_float_sub(lf, rf, "fsubtmp")?,
                        Op::Mul => b.build_float_mul(lf, rf, "fmultmp")?,
                        _ => b.build_float_div(lf, rf, "fdivtmp")?,
                    };
                    self.float_abi_to_working(result)
                })());
            }
            _ => return None,
        };
        Some((|| {
            let (lf, rf) = (
                self.working_to_float(l, prim)?,
                self.working_to_float(r, prim)?,
            );
            let cmp = self
                .builder
                .build_float_compare(predicate, lf, rf, "fcmptmp")?;
            Ok(self.bool_to_i64(cmp))
        })())
    }

    /// Working float bits of `ty` as a native LLVM float value.
    fn working_to_float(
        &self,
        bits: IntValue<'ctx>,
        prim: PrimitiveType,
    ) -> Result<inkwell::values::FloatValue<'ctx>> {
        let value = if prim == PrimitiveType::F32 {
            let narrow = self
                .builder
                .build_int_truncate(bits, self.context.i32_type(), "f32_bits_trunc")
                .context("f32 bits truncate")?;
            self.builder
                .build_bit_cast(narrow, self.context.f32_type(), "f32_val")
                .context("f32 from bits")?
        } else {
            self.builder
                .build_bit_cast(bits, self.context.f64_type(), "f64_val")
                .context("f64 from bits")?
        };
        Ok(value.into_float_value())
    }

    /// NU-3 casts involving a float on either side. Integer -> float rounds to
    /// nearest (`sitofp`/`uitofp`); float -> integer saturates and maps NaN to 0
    /// (`llvm.fpto[su]i.sat`, lowered inline without libm); `F32` <-> `F64`
    /// uses `fpext`/`fptrunc`.
    fn emit_float_cast(
        &self,
        value: IntValue<'ctx>,
        source: crate::types::TypeRef,
        target: crate::types::TypeRef,
    ) -> Result<IntValue<'ctx>> {
        let prim_of = |ty: crate::types::TypeRef| match self.types.as_ref()?.resolve(ty.id) {
            TypeKind::Primitive(p) => Some(*p),
            _ => None,
        };
        match (prim_of(source), prim_of(target)) {
            (Some(from), Some(to)) => self.lower_numeric_cast(value, from, to),
            _ => Ok(value),
        }
    }

    /// Primitive-level lowering of a cast where at least one side is a float.
    fn lower_numeric_cast(
        &self,
        value: IntValue<'ctx>,
        from: PrimitiveType,
        to: PrimitiveType,
    ) -> Result<IntValue<'ctx>> {
        let is_float = |p: PrimitiveType| matches!(p, PrimitiveType::F32 | PrimitiveType::F64);
        let float_type = |p: PrimitiveType| {
            if p == PrimitiveType::F32 {
                self.context.f32_type()
            } else {
                self.context.f64_type()
            }
        };
        match (is_float(from), is_float(to)) {
            (false, true) => {
                let converted = if from.is_unsigned_int() {
                    self.builder
                        .build_unsigned_int_to_float(value, float_type(to), "uint_to_float")
                } else {
                    self.builder
                        .build_signed_int_to_float(value, float_type(to), "int_to_float")
                }
                .context("integer to float cast")?;
                self.float_abi_to_working(converted)
            }
            (true, false) => {
                let bits = to
                    .int_bits()
                    .ok_or_else(|| anyhow!("float cast target {:?} is not an integer", to))?;
                let unsigned = to.is_unsigned_int();
                let float = self.working_to_float(value, from)?;
                let int_ty = wrap_width_int_type(self.context, bits)?;
                let intrinsic = if unsigned {
                    "llvm.fptoui.sat"
                } else {
                    "llvm.fptosi.sat"
                };
                let decl = inkwell::intrinsics::Intrinsic::find(intrinsic)
                    .ok_or_else(|| anyhow!("missing LLVM intrinsic {intrinsic}"))?
                    .get_declaration(&self.module, &[int_ty.into(), float.get_type().into()])
                    .ok_or_else(|| anyhow!("cannot declare LLVM intrinsic {intrinsic}"))?;
                let saturated = self
                    .builder
                    .build_call(decl, &[float.into()], "float_to_int_sat")
                    .context("float to integer cast")?
                    .try_as_basic_value()
                    .basic()
                    .ok_or_else(|| anyhow!("saturating cast returned no value"))?
                    .into_int_value();
                if bits >= 64 {
                    Ok(saturated)
                } else if unsigned {
                    self.builder
                        .build_int_z_extend(saturated, self.i64_type, "sat_zext")
                        .context("saturating cast widen")
                } else {
                    self.builder
                        .build_int_s_extend(saturated, self.i64_type, "sat_sext")
                        .context("saturating cast widen")
                }
            }
            (true, true) if from != to => {
                let float = self.working_to_float(value, from)?;
                let converted = if to == PrimitiveType::F64 {
                    self.builder
                        .build_float_ext(float, self.context.f64_type(), "f32_to_f64")
                } else {
                    self.builder
                        .build_float_trunc(float, self.context.f32_type(), "f64_to_f32")
                }
                .context("float width cast")?;
                self.float_abi_to_working(converted)
            }
            _ => Ok(value),
        }
    }

    /// Whether a HIR type is `Bool`, which is stored as `i1` at every ABI and
    /// storage boundary (F-BOOL-001).
    fn is_bool_type(&self, ty: crate::types::TypeRef) -> bool {
        matches!(
            self.types.as_ref().map(|t| t.resolve(ty.id)),
            Some(TypeKind::Primitive(PrimitiveType::Bool))
        )
    }

    /// Truncate an i64 working value to the real width of `ty` for a store,
    /// call argument or return. A no-op for 64-bit ints, non-integers and
    /// values that already have the target width. `Bool` narrows to `i1` by
    /// compare-not-equal-zero so any non-zero working value is `true`.
    fn narrow_for_storage(
        &self,
        value: IntValue<'ctx>,
        ty: crate::types::TypeRef,
    ) -> Result<IntValue<'ctx>> {
        if self.is_bool_type(ty) {
            if value.get_type().get_bit_width() <= 1 {
                return Ok(value);
            }
            return self
                .builder
                .build_int_compare(
                    IntPredicate::NE,
                    value,
                    value.get_type().const_zero(),
                    "bool_narrow",
                )
                .context("bool narrow");
        }
        let Some(prim) = self.narrow_int_primitive(ty) else {
            return Ok(value);
        };
        let narrow_ty = self.int_llvm_type(prim)?;
        if value.get_type().get_bit_width() <= narrow_ty.get_bit_width() {
            return Ok(value);
        }
        self.builder
            .build_int_truncate(value, narrow_ty, "narrow_trunc")
            .context("narrow truncate")
    }

    /// Extend a value loaded from narrow storage back to the i64 working width
    /// (sign-extend signed, zero-extend unsigned and `Bool`). A no-op for 64-bit
    /// values.
    fn widen_from_storage(
        &self,
        value: IntValue<'ctx>,
        ty: crate::types::TypeRef,
    ) -> Result<IntValue<'ctx>> {
        if self.is_bool_type(ty) {
            if value.get_type().get_bit_width() >= 64 {
                return Ok(value);
            }
            return self
                .builder
                .build_int_z_extend(value, self.i64_type, "bool_widen")
                .context("bool widen");
        }
        let Some(prim) = self.narrow_int_primitive(ty) else {
            return Ok(value);
        };
        if value.get_type().get_bit_width() >= 64 {
            return Ok(value);
        }
        if prim.is_unsigned_int() {
            self.builder
                .build_int_z_extend(value, self.i64_type, "widen_zext")
                .context("widen zext")
        } else {
            self.builder
                .build_int_s_extend(value, self.i64_type, "widen_sext")
                .context("widen sext")
        }
    }

    /// LLVM type a local is stored as. Hardware (MMIO) registers keep their
    /// i64 access width.
    fn local_storage_type(&self, local_id: u32) -> BasicTypeEnum<'ctx> {
        if !self.hw_decl_addrs.contains_key(&local_id) {
            if self
                .hir_local_types
                .get(&local_id)
                .is_some_and(|ty| self.is_bool_type(*ty))
            {
                return self.bool_type.into();
            }
            if let Some(prim) = self
                .hir_local_types
                .get(&local_id)
                .and_then(|ty| self.narrow_int_primitive(*ty))
            {
                if let Ok(int_ty) = self.int_llvm_type(prim) {
                    return int_ty.into();
                }
            }
        }
        self.i64_type.into()
    }

    /// Emulate fixed-width integer semantics on the uniform i64 working value:
    /// truncate to the type's bit width then re-extend (sign- or zero-extend)
    /// back to i64, so the value wraps exactly as a register of that width would.
    /// A no-op for 64-bit ints and non-integer types.
    fn wrap_to_width(
        &self,
        value: IntValue<'ctx>,
        ty: crate::types::TypeRef,
    ) -> Result<IntValue<'ctx>> {
        let prim = match self.types.as_ref() {
            Some(t) => match t.resolve(ty.id) {
                TypeKind::Primitive(p) => *p,
                _ => return Ok(value),
            },
            None => return Ok(value),
        };
        let bits = match prim.int_bits() {
            Some(b) if b < 64 => b,
            _ => return Ok(value),
        };
        let narrow_ty = wrap_width_int_type(self.context, bits)?;
        let truncated = self
            .builder
            .build_int_truncate(value, narrow_ty, "wrap_trunc")
            .context("wrap truncate")?;
        let extended = if prim.is_unsigned_int() {
            self.builder
                .build_int_z_extend(truncated, self.i64_type, "wrap_zext")
                .context("wrap zext")?
        } else {
            self.builder
                .build_int_s_extend(truncated, self.i64_type, "wrap_sext")
                .context("wrap sext")?
        };
        Ok(extended)
    }

    fn emit_hir_expr(
        &mut self,
        expr: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        use crate::hir::{BinaryOpAst, HirExprKind, LiteralAst, UnaryOpAst};
        match &expr.kind {
            HirExprKind::Literal(lit) => match lit {
                LiteralAst::Integer(v) => Ok(self.i64_type.const_int(*v as u64, true)),
                // The gate has range-checked `value` for `ty`; the uniform i64
                // working value is its two's-complement bit pattern.
                LiteralAst::TypedInteger { value, .. } => {
                    Ok(self.i64_type.const_int(*value as u64, true))
                }
                // Floats travel as their IEEE-754 bit pattern in the i64 working
                // value (`F32` zero-extended); no float arithmetic exists yet.
                LiteralAst::Float { bits, .. } => Ok(self.i64_type.const_int(*bits, false)),
                LiteralAst::Boolean(v) => {
                    Ok(self.bool_to_i64(self.bool_type.const_int(*v as u64, false)))
                }
                LiteralAst::String(s) => Ok(self.i64_type.const_int(s.len() as u64, false)),
                LiteralAst::Unit => Ok(self.i64_type.const_int(0, false)),
            },
            HirExprKind::Local(local_id) => {
                let ptr = self.local_ptr(local_id.0)?;
                if self.array_llvm_type(expr.ty)?.is_some() {
                    // LG-001: an array-valued expression is the address of its storage.
                    return self
                        .builder
                        .build_ptr_to_int(ptr, self.i64_type, "array_addr")
                        .context("array local address");
                }
                let name = format!("local_{}", local_id.0);
                let storage_ty = self.local_storage_type(local_id.0);
                let loaded = if self.hw_zone_depth > 0 {
                    self.emit_mmio_volatile_read(storage_ty, ptr, &name)?
                } else {
                    self.builder
                        .build_load(storage_ty, ptr, &name)
                        .context("failed to load local")?
                };
                let loaded = loaded.into_int_value();
                match self.hir_local_types.get(&local_id.0).copied() {
                    Some(lty) => self.widen_from_storage(loaded, lty),
                    None => Ok(loaded),
                }
            }
            HirExprKind::Global(_symbol_id) => Err(anyhow!(
                "global symbol expression reached LLVM lowering; the semantic gate rejects a declaration used as a value"
            )),
            HirExprKind::Binary { left, op, right } => {
                if matches!(op, BinaryOpAst::Eq | BinaryOpAst::NotEq)
                    && [left, right]
                        .iter()
                        .any(|e| self.text_capacity_of(e.ty.id).is_some())
                {
                    // TX-8: text `==`/`!=` lower to the `text_eq` code.
                    let eq = self.emit_text_equality("==", left, right, func)?;
                    return match op {
                        BinaryOpAst::NotEq => self
                            .builder
                            .build_xor(eq, self.i64_type.const_int(1, false), "text_ne")
                            .context("text ne"),
                        _ => Ok(eq),
                    };
                }
                let l = self.emit_hir_expr(left, func)?;
                let r = self.emit_hir_expr(right, func)?;
                if let Some(prim) = self.float_primitive(left.ty) {
                    if let Some(result) = self.emit_float_binary(op, l, r, prim) {
                        return result;
                    }
                }
                let result = (match op {
                    BinaryOpAst::Add => self.builder.build_int_add(l, r, "addtmp").context("add"),
                    BinaryOpAst::Sub => self.builder.build_int_sub(l, r, "subtmp").context("sub"),
                    BinaryOpAst::Mul => self.builder.build_int_mul(l, r, "multmp").context("mul"),
                    BinaryOpAst::Div => self
                        .builder
                        .build_int_signed_div(l, r, "divtmp")
                        .context("div"),
                    BinaryOpAst::Mod => self
                        .builder
                        .build_int_signed_rem(l, r, "modtmp")
                        .context("mod"),
                    BinaryOpAst::Eq => self.compare_to_i64(IntPredicate::EQ, l, r, "eqtmp"),
                    BinaryOpAst::NotEq => self.compare_to_i64(IntPredicate::NE, l, r, "netmp"),
                    BinaryOpAst::Lt => self.compare_to_i64(IntPredicate::SLT, l, r, "lttmp"),
                    BinaryOpAst::Lte => self.compare_to_i64(IntPredicate::SLE, l, r, "letmp"),
                    BinaryOpAst::Gt => self.compare_to_i64(IntPredicate::SGT, l, r, "gttmp"),
                    BinaryOpAst::Gte => self.compare_to_i64(IntPredicate::SGE, l, r, "getmp"),
                    BinaryOpAst::LogicalAnd => {
                        let lb = self.i64_to_bool(l, "andlhs")?;
                        let rb = self.i64_to_bool(r, "andrhs")?;
                        let v = self.builder.build_and(lb, rb, "andtmp").context("and")?;
                        Ok(self.bool_to_i64(v))
                    }
                    BinaryOpAst::LogicalOr => {
                        let lb = self.i64_to_bool(l, "orlhs")?;
                        let rb = self.i64_to_bool(r, "orrhs")?;
                        let v = self.builder.build_or(lb, rb, "ortmp").context("or")?;
                        Ok(self.bool_to_i64(v))
                    }
                    BinaryOpAst::BitAnd => {
                        self.builder.build_and(l, r, "bitandtmp").context("bitand")
                    }
                    BinaryOpAst::BitOr => self.builder.build_or(l, r, "bitortmp").context("bitor"),
                    BinaryOpAst::BitXor => self.builder.build_xor(l, r, "xortmp").context("xor"),
                    BinaryOpAst::ShiftLeft => {
                        self.builder.build_left_shift(l, r, "shltmp").context("shl")
                    }
                    BinaryOpAst::ShiftRight => self
                        .builder
                        .build_right_shift(l, r, true, "shrtmp")
                        .context("shr"),
                })?;
                self.wrap_to_width(result, expr.ty)
            }
            HirExprKind::Unary { op, expr } => {
                let val = self.emit_hir_expr(expr, func)?;
                if let (UnaryOpAst::Negate, Some(prim)) = (op, self.float_primitive(expr.ty)) {
                    // `fneg` flips only the sign bit; `0.0 - x` would turn +0.0 into +0.0.
                    let float = self.working_to_float(val, prim)?;
                    let negated = self.builder.build_float_neg(float, "fnegtmp")?;
                    return self.float_abi_to_working(negated);
                }
                let result = (match op {
                    UnaryOpAst::Negate => self.builder.build_int_neg(val, "negtmp").context("neg"),
                    UnaryOpAst::LogicalNot => {
                        let b = self.i64_to_bool(val, "notcond")?;
                        let not_b = self.builder.build_not(b, "nottmp").context("not")?;
                        Ok(self.bool_to_i64(not_b))
                    }
                    UnaryOpAst::AddressOf => Err(anyhow!(
                        "unsupported codegen path: address-of expressions are not implemented yet"
                    )),
                    UnaryOpAst::Deref => Err(anyhow!(
                        "unsupported codegen path: dereference expressions are not implemented yet"
                    )),
                })?;
                self.wrap_to_width(result, expr.ty)
            }
            HirExprKind::Call { callee, args } => self.emit_hir_call(*callee, args, func),
            HirExprKind::ResultOk { value } => {
                let payload = self.emit_hir_expr(value, func)?;
                let one = self.i64_type.const_int(1, false);
                let shifted = self
                    .builder
                    .build_left_shift(payload, one, "result_ok_payload")
                    .context("result ok payload shift")?;
                let encoded = self
                    .builder
                    .build_or(shifted, one, "result_ok_tagged")
                    .context("result ok tag")?;
                Ok(encoded)
            }
            HirExprKind::ResultErr { value } => {
                let payload = self.emit_hir_expr(value, func)?;
                let one = self.i64_type.const_int(1, false);
                let encoded = self
                    .builder
                    .build_left_shift(payload, one, "result_err_tagged")
                    .context("result err payload shift")?;
                Ok(encoded)
            }
            HirExprKind::OptionSome { value } => {
                let payload = self.emit_hir_expr(value, func)?;
                let one = self.i64_type.const_int(1, false);
                let shifted = self
                    .builder
                    .build_left_shift(payload, one, "option_some_payload")
                    .context("option some payload shift")?;
                let encoded = self
                    .builder
                    .build_or(shifted, one, "option_some_tagged")
                    .context("option some tag")?;
                Ok(encoded)
            }
            HirExprKind::OptionNone => Ok(self.i64_type.const_int(0, false)),
            HirExprKind::Field {
                base, field_index, ..
            } => {
                let base_val = self.emit_hir_expr(base, func)?;
                let layout = match self.types.as_ref() {
                    Some(t) => match t.resolve(base.ty.id) {
                        crate::types::TypeKind::Struct(lid) => t.get_struct_layout(*lid).cloned(),
                        _ => None,
                    },
                    None => None,
                };
                let layout = match layout {
                    Some(l) => l,
                    None => {
                        return Err(anyhow!(
                            "unsupported codegen path: field access requires a resolved struct layout"
                        ));
                    }
                };
                let mut field_llvm: Vec<BasicTypeEnum<'ctx>> =
                    Vec::with_capacity(layout.fields.len());
                for f in &layout.fields {
                    field_llvm.push(self.aggregate_field_llvm(crate::types::TypeRef { id: f.ty })?);
                }
                let struct_type = self.context.struct_type(&field_llvm, false);
                let field_ty = field_llvm
                    .get(*field_index)
                    .copied()
                    .unwrap_or_else(|| self.i64_type.into());
                let ptr = self
                    .builder
                    .build_int_to_ptr(
                        base_val,
                        struct_type.ptr_type(AddressSpace::default()),
                        "field_base_ptr",
                    )
                    .context("field base int->ptr")?;
                let field_ptr = unsafe {
                    self.builder
                        .build_struct_gep(struct_type, ptr, *field_index as u32, "field_ptr")
                        .context("field gep")?
                };
                let field_ref = crate::types::TypeRef {
                    id: layout.fields[*field_index].ty,
                };
                if self.text_capacity_of(field_ref.id).is_some() {
                    // Inline text: the value is the address of the field storage.
                    return self
                        .builder
                        .build_ptr_to_int(field_ptr, self.i64_type, "text_field_addr")
                        .context("text field address");
                }
                let loaded = self
                    .builder
                    .build_load(self.bits_storage_type(field_ty), field_ptr, "field_val")
                    .context("field load")?;
                self.field_value_as_working(loaded, field_ptr, field_ref)
            }
            HirExprKind::Cast { expr, target } => {
                // NU-3: integer -> integer wraps in two's complement. The working
                // value is i64, so a narrow target truncates then re-extends
                // (sign- or zero-extend by the target's signedness). 64-bit targets
                // and the transitional Option/Result ABI casts are bit-identical.
                let value = self.emit_hir_expr(expr, func)?;
                if self.float_primitive(expr.ty).is_some()
                    || self.float_primitive(*target).is_some()
                {
                    return self.emit_float_cast(value, expr.ty, *target);
                }
                self.wrap_to_width(value, *target)
            }
            // ─── Threading expressions — LLVM codegen ───
            HirExprKind::Spawn {
                actor_name,
                actor_callable,
                args,
            } => {
                // ABI-1: logicodex_spawn takes a *function pointer* (not a name),
                // so the runtime can pthread_create it directly with no name
                // lookup/table — minimal C, smallest attack surface (zero-trust).
                // Signature: logicodex_spawn(i8* entry) -> i64.
                //   return >= 0 : success (provenance: C-runtime / OS)
                //   return <  0 : failure, origin encoded for the future
                //                 error-code system (C-runtime vs OS vs semantic).
                let i8ptr = self.context.i8_type().ptr_type(AddressSpace::default());
                let spawn_fn = self.declare_runtime_func(
                    "logicodex_spawn",
                    self.i64_type.fn_type(&[i8ptr.into()], false),
                );
                // Route to the actor's lowered function by the exact CallableId
                // the spawn node carries and take its address. The body was
                // lowered to a real HIR function and predeclared under that id.
                let actor_sym = format!("__actor_{actor_name}");
                self.expect_frozen_function(
                    *actor_callable,
                    &actor_sym,
                    None,
                    self.unit_type_id(),
                )?;
                let actor_fn = self
                    .hir_callable_funcs
                    .get(&actor_callable.0)
                    .copied()
                    .ok_or_else(|| {
                        anyhow!(
                            "actor entry `{actor_sym}` (CallableId {}) has no LLVM declaration",
                            actor_callable.0
                        )
                    })?;
                // B.1b capture: an actor with arguments captures channel
                // handle(s). We build a ctx buffer holding the i64 handles, a
                // small ctx-unpacking wrapper `__actor_<name>__ctx(i8* ctx)`
                // that loads them and calls the real actor, and dispatch via
                // logicodex_spawn_ctx(wrapper, ctx). An actor with no arguments
                // keeps the old niladic logicodex_spawn(entry) path.
                let call_site = if args.is_empty() {
                    let entry_ptr = actor_fn.as_global_value().as_pointer_value();
                    let entry_i8 = self
                        .builder
                        .build_bit_cast(entry_ptr, i8ptr, "actor_entry_i8")
                        .context("bitcast actor entry to i8*")?;
                    self.builder
                        .build_call(spawn_fn, &[entry_i8.into()], "spawn_call")
                        .context("spawn call")?
                } else {
                    // Evaluate each captured handle argument (i64) in the
                    // CURRENT block (main's scope), before we move the builder.
                    let mut handle_vals: Vec<IntValue<'ctx>> = Vec::with_capacity(args.len());
                    for arg in args {
                        // emit_hir_expr returns the i64 channel handle directly.
                        let hv = self.emit_hir_expr(arg, func)?;
                        handle_vals.push(hv);
                    }
                    let n = handle_vals.len() as u32;
                    // ctx type: an array of i64 handles. Allocate it in main's
                    // frame and fill it with the evaluated handles.
                    let arr_ty = self.i64_type.array_type(n);
                    let ctx_alloca = self
                        .builder
                        .build_alloca(arr_ty, &format!("__ctx_{actor_name}"))
                        .context("alloc actor ctx")?;
                    let i64_zero = self.i64_type.const_int(0, false);
                    for (i, hv) in handle_vals.iter().enumerate() {
                        let idx = self.i64_type.const_int(i as u64, false);
                        let slot = unsafe {
                            self.builder
                                .build_in_bounds_gep(
                                    arr_ty,
                                    ctx_alloca,
                                    &[i64_zero, idx],
                                    "ctx_slot",
                                )
                                .context("ctx gep")?
                        };
                        self.builder
                            .build_store(slot, *hv)
                            .context("store captured handle into ctx")?;
                    }
                    // Build (once per actor) the ctx-unpacking wrapper.
                    let wrapper_sym = format!("__actor_{actor_name}__ctx");
                    let wrapper_fn = match self.module.get_function(&wrapper_sym) {
                        Some(f) => f,
                        None => {
                            let saved_block = self.builder.get_insert_block();
                            let wrapper_ty =
                                self.context.void_type().fn_type(&[i8ptr.into()], false);
                            let wf = self.module.add_function(&wrapper_sym, wrapper_ty, None);
                            let wentry = self.context.append_basic_block(wf, "entry");
                            self.builder.position_at_end(wentry);
                            // ctx i8* -> array pointer
                            let ctx_param = wf.get_nth_param(0).unwrap().into_pointer_value();
                            let arr_ptr = self
                                .builder
                                .build_bit_cast(
                                    ctx_param,
                                    arr_ty.ptr_type(AddressSpace::default()),
                                    "ctx_as_arr",
                                )
                                .context("bitcast ctx to array ptr")?
                                .into_pointer_value();
                            // Load each handle and pass to the real actor fn.
                            let mut call_args: Vec<inkwell::values::BasicMetadataValueEnum<'ctx>> =
                                Vec::with_capacity(n as usize);
                            let wzero = self.i64_type.const_int(0, false);
                            for i in 0..n {
                                let widx = self.i64_type.const_int(i as u64, false);
                                let slot = unsafe {
                                    self.builder
                                        .build_in_bounds_gep(
                                            arr_ty,
                                            arr_ptr,
                                            &[wzero, widx],
                                            "wctx_slot",
                                        )
                                        .context("wrapper ctx gep")?
                                };
                                let hv = self
                                    .builder
                                    .build_load(self.i64_type, slot, "wctx_handle")
                                    .context("load captured handle")?;
                                call_args.push(hv.into());
                            }
                            self.builder
                                .build_call(actor_fn, &call_args, "actor_call")
                                .context("call real actor from wrapper")?;
                            self.builder
                                .build_return(None)
                                .context("wrapper ret void")?;
                            // Restore builder to main's block.
                            if let Some(b) = saved_block {
                                self.builder.position_at_end(b);
                            }
                            wf
                        }
                    };
                    // spawn_ctx(wrapper, ctx)
                    let spawn_ctx_fn = self.declare_runtime_func(
                        "logicodex_spawn_ctx",
                        self.i64_type.fn_type(&[i8ptr.into(), i8ptr.into()], false),
                    );
                    let wrapper_i8 = self
                        .builder
                        .build_bit_cast(
                            wrapper_fn.as_global_value().as_pointer_value(),
                            i8ptr,
                            "wrapper_i8",
                        )
                        .context("bitcast wrapper to i8*")?;
                    let ctx_i8 = self
                        .builder
                        .build_bit_cast(ctx_alloca, i8ptr, "ctx_i8")
                        .context("bitcast ctx to i8*")?;
                    self.builder
                        .build_call(
                            spawn_ctx_fn,
                            &[wrapper_i8.into(), ctx_i8.into()],
                            "spawn_ctx_call",
                        )
                        .context("spawn_ctx call")?
                };
                let handle = match call_site.try_as_basic_value().basic() {
                    Some(BasicValueEnum::IntValue(iv)) => iv,
                    _ => self.i64_type.const_int(0, false),
                };
                // ABI-1 join-by-handle: store the spawn handle in a
                // compiler-managed per-actor slot so a later JOIN can load it.
                // The mapping actor-name -> handle lives here in codegen; the C
                // runtime never sees a name. Reuse one slot per actor name.
                let slot = match self.actor_handles.get(actor_name) {
                    Some(ptr) => *ptr,
                    None => {
                        let ptr = self
                            .builder
                            .build_alloca(self.i64_type, &format!("__handle_{actor_name}"))
                            .context("alloc actor handle slot")?;
                        self.actor_handles.insert(actor_name.clone(), ptr);
                        ptr
                    }
                };
                self.builder
                    .build_store(slot, handle)
                    .context("store actor handle")?;
                Ok(handle)
            }
            HirExprKind::Join { actor_name } => {
                // ABI-1: logicodex_join(i64 handle) -> i64 status. Load the
                // handle stored by the matching SPAWN from the compiler-managed
                // per-actor slot. The C runtime is given a plain handle, never a
                // name (zero-trust: no name lookup/table in C).
                let join_fn = self.declare_runtime_func(
                    "logicodex_join",
                    self.i64_type.fn_type(&[self.i64_type.into()], false),
                );
                // If no SPAWN preceded this JOIN, there is no slot. Pass handle 0
                // so the runtime returns INVALID_HANDLE — an honest failure with
                // provenance, never UB.
                let handle = match self.actor_handles.get(actor_name) {
                    Some(slot) => self
                        .builder
                        .build_load(self.i64_type, *slot, "actor_handle")
                        .context("load actor handle")?
                        .into_int_value(),
                    None => self.i64_type.const_int(0, false),
                };
                let call_site = self
                    .builder
                    .build_call(join_fn, &[handle.into()], "join_call")
                    .context("join call")?;
                match call_site.try_as_basic_value().basic() {
                    Some(BasicValueEnum::IntValue(iv)) => Ok(iv),
                    _ => Ok(self.i64_type.const_int(0, false)),
                }
            }
            HirExprKind::ChannelCreate { capacity } => {
                // ABI-1: logicodex_channel_create(i64 capacity) -> i64 handle.
                // The handle is an opaque value (a malloc'd channel struct
                // pointer, cast to i64 by the runtime). It flows into an ordinary
                // variable via BINA; send/recv later load it as a plain handle.
                let create_fn = self.declare_runtime_func(
                    "logicodex_channel_create",
                    self.i64_type.fn_type(&[self.i64_type.into()], false),
                );
                let cap = self.emit_hir_expr(capacity, func)?;
                let call_site = self
                    .builder
                    .build_call(create_fn, &[cap.into()], "channel_create_call")
                    .context("channel create call")?;
                match call_site.try_as_basic_value().basic() {
                    Some(BasicValueEnum::IntValue(iv)) => Ok(iv),
                    _ => Ok(self.i64_type.const_int(0, false)),
                }
            }
            HirExprKind::ChannelSend { channel, value } => {
                // ABI-1 by-handle: logicodex_channel_send(i64 handle, i64 value)
                // -> i64 status. Evaluate the channel expr to its handle; the
                // runtime never sees a name.
                let send_fn = self.declare_runtime_func(
                    "logicodex_channel_send",
                    self.i64_type
                        .fn_type(&[self.i64_type.into(), self.i64_type.into()], false),
                );
                let handle = self.emit_hir_expr(channel, func)?;
                let val = self.emit_hir_expr(value, func)?;
                let call_site = self
                    .builder
                    .build_call(send_fn, &[handle.into(), val.into()], "send_call")
                    .context("send call")?;
                match call_site.try_as_basic_value().basic() {
                    Some(BasicValueEnum::IntValue(iv)) => Ok(iv),
                    _ => Ok(self.i64_type.const_int(0, false)),
                }
            }
            HirExprKind::ChannelRecv { channel } => {
                // ABI-1 by-handle: logicodex_channel_recv(i64 handle, i64* out)
                // -> i64 status. The received value is written to a stack slot
                // and loaded back; we return the value (B.1 keeps it simple).
                let recv_fn = self.declare_runtime_func(
                    "logicodex_channel_recv",
                    self.i64_type.fn_type(
                        &[
                            self.i64_type.into(),
                            self.i64_type.ptr_type(AddressSpace::default()).into(),
                        ],
                        false,
                    ),
                );
                let handle = self.emit_hir_expr(channel, func)?;
                let out_slot = self
                    .builder
                    .build_alloca(self.i64_type, "recv_out")
                    .context("alloc recv out")?;
                self.builder
                    .build_call(recv_fn, &[handle.into(), out_slot.into()], "recv_call")
                    .context("recv call")?;
                let out = self
                    .builder
                    .build_load(self.i64_type, out_slot, "recv_value")
                    .context("load recv value")?
                    .into_int_value();
                Ok(out)
            }
            // ─── Backpressure + scheduler ───
            HirExprKind::ChannelTrySend {
                channel_name,
                value,
            } => {
                let send_fn = self.declare_runtime_func(
                    "logicodex_channel_try_send",
                    self.i64_type.fn_type(
                        &[
                            self.context
                                .i8_type()
                                .ptr_type(AddressSpace::default())
                                .into(),
                            self.i64_type.into(),
                        ],
                        false,
                    ),
                );
                let val = self.emit_hir_expr(value, func)?;
                let name_ptr = self
                    .builder
                    .build_global_string_ptr(channel_name, "trysend_channel_name")
                    .context("trysend channel name")?
                    .as_pointer_value();
                let call_site = self
                    .builder
                    .build_call(send_fn, &[name_ptr.into(), val.into()], "trysend_call")
                    .context("trysend call")?;
                match call_site.try_as_basic_value().basic() {
                    Some(val) => match val {
                        BasicValueEnum::IntValue(iv) => Ok(iv),
                        _ => Ok(self.i64_type.const_int(1, false)), // default: true (success)
                    },
                    None => Ok(self.i64_type.const_int(1, false)),
                }
            }
            HirExprKind::ChannelTryRecv { channel_name } => {
                let recv_fn = self.declare_runtime_func(
                    "logicodex_channel_try_recv",
                    self.i64_type.fn_type(
                        &[self
                            .context
                            .i8_type()
                            .ptr_type(AddressSpace::default())
                            .into()],
                        false,
                    ),
                );
                let name_ptr = self
                    .builder
                    .build_global_string_ptr(channel_name, "tryrecv_channel_name")
                    .context("tryrecv channel name")?
                    .as_pointer_value();
                let call_site = self
                    .builder
                    .build_call(recv_fn, &[name_ptr.into()], "tryrecv_call")
                    .context("tryrecv call")?;
                match call_site.try_as_basic_value().basic() {
                    Some(val) => match val {
                        BasicValueEnum::IntValue(iv) => Ok(iv),
                        _ => Ok(self.i64_type.const_int(0, false)), // default: 0 (None)
                    },
                    None => Ok(self.i64_type.const_int(0, false)),
                }
            }
            HirExprKind::Yield => {
                let yield_fn =
                    self.declare_runtime_func("logicodex_yield", self.i64_type.fn_type(&[], false));
                let call_site = self
                    .builder
                    .build_call(yield_fn, &[], "yield_call")
                    .context("yield call")?;
                match call_site.try_as_basic_value().basic() {
                    Some(val) => match val {
                        BasicValueEnum::IntValue(iv) => Ok(iv),
                        _ => Ok(self.i64_type.const_int(0, false)),
                    },
                    None => Ok(self.i64_type.const_int(0, false)),
                }
            }
            HirExprKind::Sleep { duration_ms } => {
                let sleep_fn = self.declare_runtime_func(
                    "logicodex_sleep",
                    self.i64_type.fn_type(&[self.i64_type.into()], false),
                );
                let dur = self.emit_hir_expr(duration_ms, func)?;
                let call_site = self
                    .builder
                    .build_call(sleep_fn, &[dur.into()], "sleep_call")
                    .context("sleep call")?;
                match call_site.try_as_basic_value().basic() {
                    Some(val) => match val {
                        BasicValueEnum::IntValue(iv) => Ok(iv),
                        _ => Ok(self.i64_type.const_int(0, false)),
                    },
                    None => Ok(self.i64_type.const_int(0, false)),
                }
            }
            HirExprKind::ChannelTimeoutRecv {
                channel_name,
                timeout_ms,
            } => {
                let recv_fn = self.declare_runtime_func(
                    "logicodex_timeout_recv",
                    self.i64_type.fn_type(
                        &[
                            self.context
                                .i8_type()
                                .ptr_type(AddressSpace::default())
                                .into(),
                            self.i64_type.into(),
                        ],
                        false,
                    ),
                );
                let to = self.emit_hir_expr(timeout_ms, func)?;
                let name_ptr = self
                    .builder
                    .build_global_string_ptr(channel_name, "torecv_channel_name")
                    .context("torecv channel name")?
                    .as_pointer_value();
                let call_site = self
                    .builder
                    .build_call(recv_fn, &[name_ptr.into(), to.into()], "torecv_call")
                    .context("timeout_recv call")?;
                match call_site.try_as_basic_value().basic() {
                    Some(val) => match val {
                        BasicValueEnum::IntValue(iv) => Ok(iv),
                        _ => Ok(self.i64_type.const_int(0, false)),
                    },
                    None => Ok(self.i64_type.const_int(0, false)),
                }
            }
            HirExprKind::Index { base, index } => self.emit_hir_index_load(base, index, func),
            HirExprKind::ArrayLiteral { .. } => Err(anyhow!(
                "array literal outside a typed local initializer reached LLVM lowering; the semantic gate rejects it"
            )),
        }
    }

    fn emit_hir_call(
        &mut self,
        callee: crate::types::CallableId,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        use crate::hir::HirCallableKind;

        // Resolve the callee by its exact frozen CallableId. The language
        // id-space is independent of the FFI registry, and the registry is
        // never consulted as a semantic fallback here.
        let signature = self
            .callable_signatures
            .get(&callee)
            .cloned()
            .ok_or_else(|| {
                anyhow!(
                    "HIR call: frozen callable metadata missing at LLVM entry for CallableId {}",
                    callee.0
                )
            })?;
        let ret_ty = crate::types::TypeRef {
            id: signature.return_type,
        };
        let builtin = signature.kind == HirCallableKind::Builtin;
        let name = Some(signature.name.clone());

        // Builtin: `print` lowers to a Call here — route to the runtime print fn.
        if builtin && name.as_deref() == Some("print") {
            let mut last = self.i64_type.const_int(0, false);
            for arg in args {
                if let Some(len) = self.emit_print_text(arg, func)? {
                    last = len;
                    continue;
                }
                let val = self.emit_hir_expr(arg, func)?;
                self.builder
                    .build_call(self.print_fn, &[val.into()], "printtmp")
                    .context("failed to build print call")?;
                last = val;
            }
            return Ok(last);
        }

        if builtin {
            if let Some(value) = self.emit_text_intrinsic(signature.name.as_str(), args, func)? {
                return Ok(value);
            }
        }
        if builtin {
            if let Some(value) = self.emit_io_intrinsic(signature.name.as_str(), args, func)? {
                return Ok(value);
            }
        }

        // Runtime ABI builtins (std/runtime profile), provided by the linked
        // runtime assembly: logicodex_sleep(ms:i64)->i64 (nanosleep) and
        // logicodex_yield()->i64 (sched_yield). Declared on demand, called direct.
        if builtin && name.as_deref() == Some("logicodex_sleep") {
            let sleep_fn = self.declare_runtime_func(
                "logicodex_sleep",
                self.i64_type.fn_type(&[self.i64_type.into()], false),
            );
            let arg_val = if let Some(a) = args.first() {
                self.emit_hir_expr(a, func)?
            } else {
                return Err(anyhow!(
                    "unsupported codegen path: logicodex_sleep requires one duration argument"
                ));
            };
            let call_site = self
                .builder
                .build_call(sleep_fn, &[arg_val.into()], "sleep_call")
                .context("failed to build logicodex_sleep call")?;
            return match call_site.try_as_basic_value().basic() {
                Some(BasicValueEnum::IntValue(iv)) => Ok(iv),
                _ => Ok(self.i64_type.const_int(0, false)),
            };
        }
        if builtin && name.as_deref() == Some("logicodex_yield") {
            let yield_fn =
                self.declare_runtime_func("logicodex_yield", self.i64_type.fn_type(&[], false));
            let call_site = self
                .builder
                .build_call(yield_fn, &[], "yield_call")
                .context("failed to build logicodex_yield call")?;
            return match call_site.try_as_basic_value().basic() {
                Some(BasicValueEnum::IntValue(iv)) => Ok(iv),
                _ => Ok(self.i64_type.const_int(0, false)),
            };
        }

        // Struct constructor routing is authorized by the frozen callable kind.
        if signature.kind == HirCallableKind::Constructor {
            return self.emit_hir_struct_constructor(&signature.name, args, func);
        }

        // Resolve the LLVM function declared for this exact frozen identity
        // (user functions and user externs are predeclared before any body).
        let llvm_func = *self.hir_callable_funcs.get(&callee.0).ok_or_else(|| {
            anyhow!(
                "HIR call: frozen callee '{}' (CallableId {}, kind {:?}) has no LLVM declaration",
                signature.name,
                callee.0,
                signature.kind
            )
        })?;

        // Struct-return ABI: if the callee returns a struct, allocate the result
        // buffer in the caller frame and pass it as the hidden sret argument.
        let sret_buf = match self.resolve_struct_llvm(ret_ty)? {
            Some(st) => Some(self.create_entry_alloca_typed(func, "sret_buf", st.into())),
            None => None,
        };

        // LG-001: an array-returning callee takes a hidden destination first.
        let array_ret = match self.array_llvm_type(ret_ty)? {
            Some(array_ty) => Some((
                self.create_entry_alloca_typed(func, "array_ret_buf", array_ty.into()),
                array_ty,
            )),
            None => None,
        };

        // Evaluate arguments and emit the call.
        let mut llvm_args: Vec<BasicValueEnum<'ctx>> = Vec::new();
        if let Some(buf) = sret_buf {
            llvm_args.push(buf.into());
        }
        if let Some((buf, _)) = array_ret {
            llvm_args.push(buf.into());
        }
        for (idx, arg) in args.iter().enumerate() {
            let mode = signature
                .param_modes
                .get(idx)
                .copied()
                .unwrap_or(crate::ast::ParamMode::Let);
            if mode == crate::ast::ParamMode::Inout {
                // Pass the caller's own alloca; semantic_gate guarantees a whole local.
                let crate::hir::HirExprKind::Local(local) = &arg.kind else {
                    return Err(anyhow!(
                        "[InoutArgumentNotLocal] inout argument to '{}' is not a whole local at LLVM entry",
                        signature.name
                    ));
                };
                llvm_args.push(self.local_ptr(local.0)?.into());
                continue;
            }
            if let Some(array_ty) = signature
                .params
                .get(idx)
                .map(|param| crate::types::TypeRef { id: *param })
                .map(|param| self.array_llvm_type(param))
                .transpose()?
                .flatten()
            {
                // LG-001: pass a pointer to the caller's own storage; the callee copies.
                let address = self.emit_hir_expr(arg, func)?;
                llvm_args.push(self.int_to_array_ptr(address, array_ty)?.into());
                continue;
            }
            // Owned text parameters are passed as a fresh by-value copy.
            let val = match signature
                .params
                .get(idx)
                .and_then(|param| self.text_capacity_of(*param))
            {
                Some(capacity) => self.emit_text_temp(capacity, arg, func)?,
                None => self.emit_hir_expr(arg, func)?,
            };
            // Narrow the i64 working value to the callee's real parameter width.
            let val = match (
                val,
                llvm_func
                    .get_type()
                    .get_param_types()
                    .get(llvm_args.len())
                    .copied(),
            ) {
                (value, Some(inkwell::types::BasicMetadataTypeEnum::IntType(param_ty)))
                    if value.get_type().get_bit_width() > param_ty.get_bit_width() =>
                {
                    if param_ty.get_bit_width() == 1 {
                        // `Bool` parameter (F-BOOL-001): compare-ne-zero, not truncate.
                        self.builder
                            .build_int_compare(
                                IntPredicate::NE,
                                value,
                                value.get_type().const_zero(),
                                "arg_bool",
                            )
                            .context("call argument bool narrow")?
                    } else {
                        self.builder
                            .build_int_truncate(value, param_ty, "arg_trunc")
                            .context("call argument truncate")?
                    }
                }
                (value, _) => value,
            };
            let val: BasicValueEnum<'ctx> = match llvm_func
                .get_type()
                .get_param_types()
                .get(llvm_args.len())
                .copied()
            {
                Some(inkwell::types::BasicMetadataTypeEnum::FloatType(float_ty)) => {
                    let prim = if float_ty == self.context.f32_type() {
                        PrimitiveType::F32
                    } else {
                        PrimitiveType::F64
                    };
                    self.working_to_float(val, prim)?.into()
                }
                _ => val.into(),
            };
            llvm_args.push(val);
        }
        let label = name.as_deref().unwrap_or("call");
        let call_site = self
            .builder
            .build_call(
                llvm_func,
                &llvm_args
                    .iter()
                    .map(|a| (*a).into())
                    .collect::<Vec<inkwell::values::BasicMetadataValueEnum>>(),
                &format!("call_{}", label),
            )
            .with_context(|| format!("failed to build call to '{}'", label))?;

        if let Some((buf, _)) = array_ret {
            return self
                .builder
                .build_ptr_to_int(buf, self.i64_type, "array_ret_addr")
                .context("array return address");
        }
        match call_site.try_as_basic_value().basic() {
            Some(BasicValueEnum::IntValue(iv)) => {
                let widened = self.widen_from_storage(iv, ret_ty)?;
                self.wrap_to_width(widened, ret_ty)
            }
            Some(BasicValueEnum::FloatValue(fv)) => self.float_abi_to_working(fv),
            _ => Ok(self.i64_type.const_int(0, false)),
        }
    }

    fn emit_hir_if(
        &mut self,
        condition: &crate::hir::HirExpr,
        then_branch: &crate::hir::HirBlock,
        else_branch: Option<&crate::hir::HirBlock>,
        control_origin: crate::hir::HirControlOrigin,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let cond_val = self.emit_hir_expr(condition, func)?;
        let cond_bool = self.i64_to_bool(cond_val, "ifcond")?;
        let then_bb = self.context.append_basic_block(func, "then");
        let else_bb = self.context.append_basic_block(func, "else");
        let merge_bb = self.context.append_basic_block(func, "ifcont");
        self.builder
            .build_conditional_branch(cond_bool, then_bb, else_bb)
            .context("if branch")?;

        let mut merge_reachable = false;

        self.builder.position_at_end(then_bb);
        self.emit_hir_block(then_branch, func)?;
        if !self.current_block_has_terminator() {
            self.builder
                .build_unconditional_branch(merge_bb)
                .context("then→merge")?;
            merge_reachable = true;
        }

        self.builder.position_at_end(else_bb);
        if let Some(else_b) = else_branch {
            self.emit_hir_block(else_b, func)?;
        } else if control_origin == crate::hir::HirControlOrigin::LoweredExhaustiveMatch {
            // Exhaustive lowered match: the missing else is statically unreachable.
            self.builder
                .build_unreachable()
                .context("exhaustive match else unreachable")?;
        }
        if !self.current_block_has_terminator() {
            self.builder
                .build_unconditional_branch(merge_bb)
                .context("else→merge")?;
            merge_reachable = true;
        }

        self.builder.position_at_end(merge_bb);
        if !merge_reachable {
            self.builder
                .build_unreachable()
                .context("unreachable if merge")?;
        }
        Ok(())
    }

    fn emit_hir_while(
        &mut self,
        condition: &crate::hir::HirExpr,
        body: &crate::hir::HirBlock,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let cond_bb = self.context.append_basic_block(func, "while.cond");
        let body_bb = self.context.append_basic_block(func, "while.body");
        let end_bb = self.context.append_basic_block(func, "while.end");
        self.builder
            .build_unconditional_branch(cond_bb)
            .context("while→cond")?;

        self.builder.position_at_end(cond_bb);
        let cond_val = self.emit_hir_expr(condition, func)?;
        let cond_bool = self.i64_to_bool(cond_val, "whilecond")?;
        self.builder
            .build_conditional_branch(cond_bool, body_bb, end_bb)
            .context("while branch")?;

        self.builder.position_at_end(body_bb);
        self.loop_targets.push(LoopTarget {
            continue_block: cond_bb,
            break_block: end_bb,
        });
        self.emit_hir_block(body, func)?;
        self.loop_targets.pop();
        if !self.current_block_has_terminator() {
            self.builder
                .build_unconditional_branch(cond_bb)
                .context("while body→cond")?;
        }

        self.builder.position_at_end(end_bb);
        Ok(())
    }

    fn emit_hir_loop(
        &mut self,
        body: &crate::hir::HirBlock,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let body_bb = self.context.append_basic_block(func, "loop.body");
        let end_bb = self.context.append_basic_block(func, "loop.end");
        self.builder
            .build_unconditional_branch(body_bb)
            .context("loop→body")?;

        self.builder.position_at_end(body_bb);
        self.loop_targets.push(LoopTarget {
            continue_block: body_bb,
            break_block: end_bb,
        });
        self.emit_hir_block(body, func)?;
        self.loop_targets.pop();
        if !self.current_block_has_terminator() {
            self.builder
                .build_unconditional_branch(body_bb)
                .context("loop body→body")?;
        }

        self.builder.position_at_end(end_bb);
        Ok(())
    }

    fn local_array_info(
        &self,
        base: &crate::hir::HirExpr,
    ) -> Result<(
        inkwell::types::ArrayType<'ctx>,
        BasicTypeEnum<'ctx>,
        crate::types::TypeRef,
        PointerValue<'ctx>,
    )> {
        match &base.kind {
            crate::hir::HirExprKind::Local(local_id) => {
                let ty = *self
                    .hir_local_types
                    .get(&local_id.0)
                    .ok_or_else(|| anyhow!("array index base local has no type"))?;
                let ptr = self.local_ptr(local_id.0)?;
                let types = self
                    .types
                    .as_ref()
                    .ok_or_else(|| anyhow!("array index: TypeRegistry not attached"))?;

                match types.resolve(ty.id) {
                    TypeKind::Array { element, len } => {
                        let element_ref = crate::types::TypeRef { id: *element };
                        let element_ty = self.hir_type_to_llvm(element_ref)?;
                        let array_ty = element_ty.array_type(*len as u32);
                        Ok((array_ty, element_ty, element_ref, ptr))
                    }
                    other => Err(anyhow!("index base is not a fixed array: {:?}", other)),
                }
            }
            _ => Err(anyhow!(
                "index base must be a local fixed array in Collections Foundation Stage 0"
            )),
        }
    }

    fn emit_hir_array_literal_init(
        &mut self,
        ty: crate::types::TypeRef,
        alloca: PointerValue<'ctx>,
        elements: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let types = self
            .types
            .as_ref()
            .ok_or_else(|| anyhow!("array literal init: TypeRegistry not attached"))?;

        let (element_ref, len) = match types.resolve(ty.id) {
            TypeKind::Array { element, len } => (crate::types::TypeRef { id: *element }, *len),
            other => {
                return Err(anyhow!(
                    "array literal initializer used for non-array type: {:?}",
                    other
                ))
            }
        };

        if elements.len() != len {
            return Err(anyhow!(
                "array literal length mismatch: declared {}, got {}",
                len,
                elements.len()
            ));
        }

        let element_ty = self.hir_type_to_llvm(element_ref)?;
        let array_ty = element_ty.array_type(len as u32);
        let zero = self.i64_type.const_int(0, false);

        for (i, element) in elements.iter().enumerate() {
            let idx = self.i64_type.const_int(i as u64, false);
            let slot = unsafe {
                self.builder
                    .build_in_bounds_gep(array_ty, alloca, &[zero, idx], "array_init_slot")
                    .context("array literal element gep")?
            };
            if let crate::hir::HirExprKind::ArrayLiteral { elements: inner } = &element.kind {
                // A nested literal initializes its slot in place.
                self.emit_hir_array_literal_init(element_ref, slot, inner, func)?;
                continue;
            }
            let value = self.emit_hir_expr(element, func)?;
            if let Some(inner) = self.array_llvm_type(element_ref)? {
                // LG-001: a nested array element is copied from its source array.
                let src = self.int_to_array_ptr(value, inner)?;
                self.emit_array_copy(slot, src, inner, func)?;
                continue;
            }
            let value = self.wrap_to_width(value, element_ref)?;
            let value = self.narrow_for_storage(value, element_ref)?;
            self.builder
                .build_store(slot, value)
                .context("array literal element store")?;
        }

        Ok(())
    }

    fn emit_hir_index_load(
        &mut self,
        base: &crate::hir::HirExpr,
        index: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let (array_ty, element_ty, element_ref, ptr) = self.local_array_info(base)?;
        let zero = self.i64_type.const_int(0, false);
        let idx = self.emit_hir_expr(index, func)?;
        self.emit_index_bounds_guard(idx, array_ty.len(), func)?;
        let slot = unsafe {
            self.builder
                .build_in_bounds_gep(array_ty, ptr, &[zero, idx], "array_index_slot")
                .context("array index gep")?
        };
        if element_ty.is_array_type() {
            // LG-001: a nested array element is the address of its slot.
            return self
                .builder
                .build_ptr_to_int(slot, self.i64_type, "array_element_addr")
                .context("array element address");
        }
        let loaded = self
            .builder
            .build_load(self.bits_storage_type(element_ty), slot, "array_index_load")
            .context("array index load")?;
        self.widen_from_storage(loaded.into_int_value(), element_ref)
    }

    /// Address of `base[index]` after the bounds guard (array-valued elements).
    fn emit_hir_index_slot(
        &mut self,
        base: &crate::hir::HirExpr,
        index: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        let (array_ty, _element_ty, _element_ref, ptr) = self.local_array_info(base)?;
        let zero = self.i64_type.const_int(0, false);
        let idx = self.emit_hir_expr(index, func)?;
        self.emit_index_bounds_guard(idx, array_ty.len(), func)?;
        unsafe {
            self.builder
                .build_in_bounds_gep(array_ty, ptr, &[zero, idx], "array_place_slot")
                .context("array place gep")
        }
    }

    /// LLVM `[N x T]` type of a HIR fixed-array type; `None` for every other type.
    fn array_llvm_type(
        &self,
        ty: crate::types::TypeRef,
    ) -> Result<Option<inkwell::types::ArrayType<'ctx>>> {
        match self.types.as_ref().map(|types| types.resolve(ty.id)) {
            Some(TypeKind::Array { .. }) => Ok(Some(self.hir_type_to_llvm(ty)?.into_array_type())),
            _ => Ok(None),
        }
    }

    fn int_to_array_ptr(
        &self,
        address: IntValue<'ctx>,
        array_ty: inkwell::types::ArrayType<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        self.builder
            .build_int_to_ptr(
                address,
                array_ty.ptr_type(AddressSpace::default()),
                "array_src",
            )
            .context("array address int->ptr")
    }

    /// Copy a fixed array with an explicit IR loop (element-wise, recursive for
    /// nested arrays). Never `llvm.memcpy`/`memmove`/`memset` and never a
    /// first-class `[N x T]` load or store, so no backend aggregate move can
    /// introduce a libc symbol (LG-001, A8-1/A12-2 precedent). Floats copy as
    /// their bit pattern. Leaves the builder after the loop.
    fn emit_array_copy(
        &mut self,
        dst: PointerValue<'ctx>,
        src: PointerValue<'ctx>,
        array_ty: inkwell::types::ArrayType<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let zero = self.i64_type.const_zero();
        let len = self.i64_type.const_int(array_ty.len() as u64, false);
        let preheader = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("array copy: no insertion block"))?;
        let cond_bb = self.context.append_basic_block(func, "acopy.cond");
        let body_bb = self.context.append_basic_block(func, "acopy.body");
        let exit_bb = self.context.append_basic_block(func, "acopy.exit");
        self.builder
            .build_unconditional_branch(cond_bb)
            .context("array copy entry branch")?;

        self.builder.position_at_end(cond_bb);
        let index = self
            .builder
            .build_phi(self.i64_type, "acopy_i")
            .context("array copy index phi")?;
        index.add_incoming(&[(&zero, preheader)]);
        let index_val = index.as_basic_value().into_int_value();
        let more = self
            .builder
            .build_int_compare(IntPredicate::ULT, index_val, len, "acopy_more")
            .context("array copy compare")?;
        self.builder
            .build_conditional_branch(more, body_bb, exit_bb)
            .context("array copy branch")?;

        self.builder.position_at_end(body_bb);
        let dst_slot = unsafe {
            self.builder
                .build_in_bounds_gep(array_ty, dst, &[zero, index_val], "acopy_dst")
                .context("array copy dst gep")?
        };
        let src_slot = unsafe {
            self.builder
                .build_in_bounds_gep(array_ty, src, &[zero, index_val], "acopy_src")
                .context("array copy src gep")?
        };
        match array_ty.get_element_type() {
            BasicTypeEnum::ArrayType(inner) => {
                self.emit_array_copy(dst_slot, src_slot, inner, func)?;
            }
            element => {
                let bits = self.bits_storage_type(element);
                let value = self
                    .builder
                    .build_load(bits, src_slot, "acopy_v")
                    .context("array copy load")?;
                self.builder
                    .build_store(dst_slot, value)
                    .context("array copy store")?;
            }
        }
        let next = self
            .builder
            .build_int_add(index_val, self.i64_type.const_int(1, false), "acopy_next")
            .context("array copy increment")?;
        let tail = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("array copy: no insertion block"))?;
        self.builder
            .build_unconditional_branch(cond_bb)
            .context("array copy back edge")?;
        index.add_incoming(&[(&next, tail)]);
        self.builder.position_at_end(exit_bb);
        Ok(())
    }

    fn emit_hir_index_store(
        &mut self,
        base: &crate::hir::HirExpr,
        index: &crate::hir::HirExpr,
        value: IntValue<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let (array_ty, _element_ty, element_ref, ptr) = self.local_array_info(base)?;
        let zero = self.i64_type.const_int(0, false);
        let idx = self.emit_hir_expr(index, func)?;
        self.emit_index_bounds_guard(idx, array_ty.len(), func)?;
        let slot = unsafe {
            self.builder
                .build_in_bounds_gep(array_ty, ptr, &[zero, idx], "array_assign_slot")
                .context("array assign gep")?
        };
        let value = self.wrap_to_width(value, element_ref)?;
        let value = self.narrow_for_storage(value, element_ref)?;
        self.builder
            .build_store(slot, value)
            .context("array assign store")?;
        Ok(())
    }

    /// Guard a dynamic fixed-array index: `idx <u len` or call the noreturn
    /// failure function. An index that is an LLVM constant below `len` (the
    /// gate rejects every other constant index) is provably in bounds and
    /// needs no guard, so constant-index programs stay target-independent. The unsigned compare rejects negative i64 indices.
    /// Leaves the builder positioned in the in-bounds continuation block, so
    /// the `inbounds` GEP emitted next is dominated by the guard.
    fn emit_index_bounds_guard(
        &mut self,
        idx: IntValue<'ctx>,
        len: u32,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let idx = match idx.get_type().get_bit_width() {
            64 => idx,
            w if w < 64 => self
                .builder
                .build_int_s_extend(idx, self.i64_type, "array_index_sext")
                .context("array index widen")?,
            w => {
                return Err(anyhow!(
                    "array index of {w} bits exceeds the i64 index model"
                ))
            }
        };
        if idx
            .get_zero_extended_constant()
            .is_some_and(|c| c < u64::from(len))
        {
            return Ok(());
        }
        let failure = self.index_oob_failure_fn()?;
        let len = self.i64_type.const_int(u64::from(len), false);
        let in_bounds = self
            .builder
            .build_int_compare(IntPredicate::ULT, idx, len, "array_in_bounds")
            .context("array bounds compare")?;
        let ok_bb = self.context.append_basic_block(func, "array_bounds_ok");
        let fail_bb = self.context.append_basic_block(func, "array_bounds_fail");
        self.builder
            .build_conditional_branch(in_bounds, ok_bb, fail_bb)
            .context("array bounds branch")?;
        self.builder.position_at_end(fail_bb);
        self.builder
            .build_call(failure, &[], "")
            .context("array bounds failure call")?;
        self.builder
            .build_unreachable()
            .context("array bounds failure unreachable")?;
        self.builder.position_at_end(ok_bb);
        Ok(())
    }

    /// Get or create the per-module noreturn index-failure function, applying
    /// the accepted D1 action for the active codegen target (see
    /// [`index_failure_action`]). `Native` is the compiler's hosted target and
    /// is described by the LLVM default triple the native object is emitted
    /// for, never by Rust compiler `cfg`.
    fn index_oob_failure_fn(&mut self) -> Result<FunctionValue<'ctx>> {
        let triple = inkwell::targets::TargetMachine::get_default_triple();
        let triple = triple.as_str().to_string_lossy().into_owned();
        self.index_oob_failure_fn_for(&triple)
    }

    fn index_oob_failure_fn_for(&mut self, native_triple: &str) -> Result<FunctionValue<'ctx>> {
        self.runtime_failure_fn_for(RuntimeFailure::IndexOutOfBounds, native_triple)
    }

    fn text_capacity_failure_fn(&mut self) -> Result<FunctionValue<'ctx>> {
        self.text_failure_fn(RuntimeFailure::TextCapacityExceeded)
    }

    fn text_failure_fn(&mut self, failure: RuntimeFailure) -> Result<FunctionValue<'ctx>> {
        let triple = inkwell::targets::TargetMachine::get_default_triple();
        let triple = triple.as_str().to_string_lossy().into_owned();
        self.runtime_failure_fn_for(failure, &triple)
    }

    fn runtime_failure_fn_for(
        &mut self,
        failure: RuntimeFailure,
        native_triple: &str,
    ) -> Result<FunctionValue<'ctx>> {
        if let Some(existing) = self.module.get_function(failure.function_name()) {
            return Ok(existing);
        }
        let action = runtime_failure_action(self.target, native_triple, failure)?;

        let resume = self.builder.get_insert_block();
        let void_ty = self.context.void_type();
        let func = self.module.add_function(
            failure.function_name(),
            void_ty.fn_type(&[], false),
            Some(inkwell::module::Linkage::Internal),
        );
        for name in ["noreturn", "cold", "nounwind"] {
            func.add_attribute(
                inkwell::attributes::AttributeLoc::Function,
                self.context.create_enum_attribute(
                    inkwell::attributes::Attribute::get_named_enum_kind_id(name),
                    0,
                ),
            );
        }
        let entry = self.context.append_basic_block(func, "entry");
        self.builder.position_at_end(entry);

        if action == IndexFailureAction::Trap {
            let trap = self.module.get_function("llvm.trap").unwrap_or_else(|| {
                self.module
                    .add_function("llvm.trap", void_ty.fn_type(&[], false), None)
            });
            self.builder
                .build_call(trap, &[], "")
                .context("index failure trap")?;
        } else {
            let record = runtime_emergency_record(failure.code());
            let msg = self
                .builder
                .build_global_string_ptr(&record, failure.record_global_name())
                .context("index failure record")?
                .as_pointer_value();
            let msg = self
                .builder
                .build_ptr_to_int(msg, self.i64_type, "record_addr")
                .context("record address")?;
            let i64_ty = self.i64_type;
            // rt_sigprocmask(SIG_BLOCK, &{SIGPIPE}, NULL, 8): a closed or broken
            // stderr must surface as a write error, never as a fatal signal.
            let mask = self
                .builder
                .build_alloca(i64_ty, "sigpipe_mask")
                .context("sigpipe mask slot")?;
            self.builder
                .build_store(mask, i64_ty.const_int(LINUX_X86_64_SIGPIPE_MASK, false))
                .context("sigpipe mask store")?;
            let mask = self
                .builder
                .build_ptr_to_int(mask, i64_ty, "sigpipe_mask_addr")
                .context("sigpipe mask address")?;
            let sigprocmask_ty = i64_ty.fn_type(&[i64_ty.into(); 5], false);
            let sigprocmask_asm = self.context.create_inline_asm(
                sigprocmask_ty,
                "syscall".to_string(),
                "={ax},{ax},{di},{si},{dx},{r10},~{rcx},~{r11},~{memory},~{dirflag},~{fpsr},~{flags}"
                    .to_string(),
                true,
                false,
                None,
                false,
            );
            self.builder
                .build_indirect_call(
                    sigprocmask_ty,
                    sigprocmask_asm,
                    &[
                        i64_ty
                            .const_int(LINUX_X86_64_SYS_RT_SIGPROCMASK, false)
                            .into(),
                        i64_ty.const_int(LINUX_SIG_BLOCK, false).into(),
                        mask.into(),
                        i64_ty.const_zero().into(),
                        i64_ty.const_int(LINUX_KERNEL_SIGSET_BYTES, false).into(),
                    ],
                    "",
                )
                .context("index failure sigprocmask")?;
            let write_ty = i64_ty.fn_type(&[i64_ty.into(); 4], false);
            let write_asm = self.context.create_inline_asm(
                write_ty,
                "syscall".to_string(),
                "={ax},{ax},{di},{si},{dx},~{rcx},~{r11},~{memory},~{dirflag},~{fpsr},~{flags}"
                    .to_string(),
                true,
                false,
                None,
                false,
            );
            // write(2, record, len); the result is deliberately ignored.
            self.builder
                .build_indirect_call(
                    write_ty,
                    write_asm,
                    &[
                        i64_ty.const_int(LINUX_X86_64_SYS_WRITE, false).into(),
                        i64_ty.const_int(2, false).into(),
                        msg.into(),
                        i64_ty.const_int(record.len() as u64, false).into(),
                    ],
                    "",
                )
                .context("index failure write")?;
            let exit_ty = i64_ty.fn_type(&[i64_ty.into(); 2], false);
            let exit_asm = self.context.create_inline_asm(
                exit_ty,
                "syscall".to_string(),
                "={ax},{ax},{di},~{rcx},~{r11},~{memory},~{dirflag},~{fpsr},~{flags}".to_string(),
                true,
                false,
                None,
                false,
            );
            // exit_group(70)
            self.builder
                .build_indirect_call(
                    exit_ty,
                    exit_asm,
                    &[
                        i64_ty.const_int(LINUX_X86_64_SYS_EXIT_GROUP, false).into(),
                        i64_ty
                            .const_int(HOSTED_RUNTIME_FAILURE_STATUS as u64, false)
                            .into(),
                    ],
                    "",
                )
                .context("index failure exit")?;
        }
        self.builder
            .build_unreachable()
            .context("index failure unreachable")?;
        if let Some(block) = resume {
            self.builder.position_at_end(block);
        }
        Ok(func)
    }

    // ─── HIR Type Helpers ───

    fn hir_type_to_llvm(&self, type_ref: crate::types::TypeRef) -> Result<BasicTypeEnum<'ctx>> {
        let types = self
            .types
            .as_ref()
            .ok_or_else(|| anyhow!("hir_type_to_llvm: TypeRegistry not attached"))?;
        // Storage and ABI positions (locals, params, returns, struct fields,
        // array elements) use the real LLVM integer width (NU-1). Expression
        // values stay a uniform i64 working value; `narrow_for_storage` and
        // `widen_from_storage` convert at those boundaries.
        match types.resolve(type_ref.id) {
            TypeKind::Primitive(PrimitiveType::Bool) => Ok(self.bool_type.into()),
            TypeKind::Primitive(prim) if prim.int_bits().is_some() => {
                Ok(self.int_llvm_type(*prim)?.into())
            }
            TypeKind::Primitive(PrimitiveType::F32) => Ok(self.context.f32_type().into()),
            TypeKind::Primitive(PrimitiveType::F64) => Ok(self.context.f64_type().into()),
            TypeKind::Array { element, len } => {
                if self.text_capacity_of(*element).is_some() {
                    return Err(anyhow!(
                        "array of owned text (STR[N]) reached LLVM lowering; the semantic gate rejects it"
                    ));
                }
                let element_ty = self.hir_type_to_llvm(crate::types::TypeRef { id: *element })?;
                Ok(element_ty.array_type(*len as u32).into())
            }
            TypeKind::Primitive(PrimitiveType::Unit) => Ok(self.context.i8_type().into()),
            TypeKind::Unknown => Err(anyhow!(
                "hir_type_to_llvm: TypeKind::Unknown reached LLVM lowering; the semantic gate rejects it"
            )),
            // Non-integer aggregates and handles keep the i64 working model.
            _ => Ok(self.i64_type.into()),
        }
    }

    /// LLVM type of one aggregate field. Owned text (`STR[N]`) is stored inline
    /// as `{ i32 len, [N x i8] }` (A12-2.2), matching `LayoutEngine`; every other
    /// field keeps its `hir_type_to_llvm` storage type. Plain locals, parameters
    /// and returns keep the "text value = storage address" model.
    fn aggregate_field_llvm(&self, type_ref: crate::types::TypeRef) -> Result<BasicTypeEnum<'ctx>> {
        match self.text_capacity_of(type_ref.id) {
            Some(capacity) => Ok(self.text_struct_type(capacity).into()),
            None => self.hir_type_to_llvm(type_ref),
        }
    }

    fn unit_type_id(&self) -> TypeId {
        // Unit is represented as i8 (void)
        self.types
            .as_ref()
            .map(|t| t.primitive(PrimitiveType::Unit))
            .unwrap_or_else(|| TypeId(6)) // fallback
    }

    // ─── CallableRegistry predeclaration ───

    /// Pre-declare all callable functions from the CallableRegistry.
    /// Must be called before codegen if CallableRegistry is attached.
    fn predeclare_callables(&mut self) -> Result<()> {
        // Previously this eagerly declared EVERY signature in the FFI
        // CallableRegistry (all ~55 Raylib functions) into the LLVM module,
        // whether or not the program used them -- producing ~55 dead `declare`
        // lines in the IR for a program that calls none of them, and (before the
        // extern-routing fix) leaking undefined references like SetTargetFPS into
        // the object file.
        //
        // It is no longer needed: emit_hir_call resolves a callee by name and
        // declares it on demand via declare_extern_func the first time it is
        // actually called. So a Raylib function is declared exactly when used,
        // and a program that uses none declares none. This is left as an explicit
        // no-op (rather than deleted) to keep the call site dan the recorded
        // design intent visible.
        self.callables_predeclared = true;
        Ok(())
    }

    // ─── Struct registration ───

    /// Register a HIR struct declaration, creating its LLVM struct type.
    fn register_hir_struct(&mut self, struct_decl: &crate::hir::HirStructDecl) -> Result<()> {
        let field_types: Result<Vec<_>> = struct_decl
            .fields
            .iter()
            .map(|f| self.aggregate_field_llvm(f.ty))
            .collect();
        let field_types = field_types?;
        let struct_type = self.context.struct_type(&field_types, false);
        // TODO(inkwell-0.4.0): StructType::set_name() is not available; name set via symbol table only
        self.hir_struct_types
            .insert(struct_decl.symbol.0, struct_type);
        // Also store by name if we can resolve it
        self.hir_struct_names.insert(
            format!("Struct_{}", struct_decl.symbol.0),
            struct_decl.symbol.0,
        );
        Ok(())
    }

    /// Emit a struct constructor call: `StructName(field1, ...)` → struct value.
    /// Supports: Color(r,g,b,a) → packed u32, Vector2(x,y) → 8-byte struct,
    ///           Rectangle(x,y,w,h) → 16-byte struct.
    fn emit_hir_struct_constructor(
        &mut self,
        struct_name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        match struct_name {
            // ─── Color(r,g,b,a) → packed u32 → i64 ───
            "Color" if args.len() == 4 => {
                let mut packed: u32 = 0;
                for (i, arg) in args.iter().enumerate() {
                    match &arg.kind {
                        crate::hir::HirExprKind::Literal(crate::hir::LiteralAst::Integer(v))
                            if *v >= 0 && *v <= 255 =>
                        {
                            packed |= (*v as u32) << (24 - i * 8);
                        }
                        _ => {
                            return Err(anyhow!(
                                "Color constructor with a non-literal argument reached LLVM lowering; the semantic gate rejects it"
                            ));
                        }
                    }
                }
                Ok(self.i64_type.const_int(packed as u64, false))
            }

            // ─── Vector2(x: f32, y: f32) → 8-byte struct → i64 ───
            "Vector2" if args.len() == 2 => {
                // Use a 2×f32 struct instead of vec_type (inkwell 0.4.0 compat)
                let vec2_type = self.context.struct_type(
                    &[
                        self.context.f32_type().into(),
                        self.context.f32_type().into(),
                    ],
                    false,
                );
                let alloca = self.create_entry_alloca_typed(
                    func,
                    &format!("vec2_{}_tmp", struct_name),
                    vec2_type.into(),
                );
                for (i, arg) in args.iter().enumerate() {
                    let val = self.emit_hir_expr(arg, func)?;
                    // Cast i64 arg to f32 via bitcast: truncate i64 → i32, then bitcast to f32
                    let i32_val = self
                        .builder
                        .build_int_truncate(
                            val,
                            self.context.i32_type(),
                            &format!("vec2_i32_{}", i),
                        )
                        .unwrap_or(val);
                    let f32_val = self
                        .builder
                        .build_bit_cast(
                            i32_val,
                            self.context.f32_type(),
                            &format!("vec2_f32_{}", i),
                        )
                        .context("Vector2 i32→f32 bitcast")?;
                    let field_ptr = unsafe {
                        self.builder
                            .build_struct_gep(
                                vec2_type,
                                alloca,
                                i as u32,
                                &format!("vec2_field_{}", i),
                            )
                            .context("Vector2 field gep")?
                    };
                    self.builder
                        .build_store(field_ptr, f32_val)
                        .context("Vector2 field store")?;
                }
                // For by-value return on x86_64: pack into i64
                let ptr_as_int = self
                    .builder
                    .build_ptr_to_int(alloca, self.i64_type, "vec2_ptr")
                    .context("Vector2 ptr to int")?;
                Ok(ptr_as_int)
            }

            // ─── Rectangle(x, y, width, height: f32) → 16-byte struct ───
            "Rectangle" if args.len() == 4 => {
                let rect_type = self.context.struct_type(
                    &[
                        self.context.f32_type().into(),
                        self.context.f32_type().into(),
                        self.context.f32_type().into(),
                        self.context.f32_type().into(),
                    ],
                    false,
                );
                let alloca = self.create_entry_alloca_typed(func, "rect_tmp", rect_type.into());
                for (i, arg) in args.iter().enumerate() {
                    let val = self.emit_hir_expr(arg, func)?;
                    // Cast i64 arg to f32: truncate i64 → i32, then bitcast to f32
                    let i32_val = self
                        .builder
                        .build_int_truncate(
                            val,
                            self.context.i32_type(),
                            &format!("rect_i32_{}", i),
                        )
                        .unwrap_or(val);
                    let f32_val = self
                        .builder
                        .build_bit_cast(
                            i32_val,
                            self.context.f32_type(),
                            &format!("rect_f32_{}", i),
                        )
                        .context("Rectangle i32→f32 bitcast")?;
                    let field_ptr = unsafe {
                        self.builder
                            .build_struct_gep(
                                rect_type,
                                alloca,
                                i as u32,
                                &format!("rect_field_{}", i),
                            )
                            .context("Rectangle field gep")?
                    };
                    self.builder
                        .build_store(field_ptr, f32_val)
                        .context("Rectangle field store")?;
                }
                // Return pointer as i64 (pass-by-reference pattern)
                let ptr_as_int = self
                    .builder
                    .build_ptr_to_int(alloca, self.i64_type, "rect_ptr")
                    .context("Rectangle ptr to int")?;
                Ok(ptr_as_int)
            }

            // ─── Generic user struct (registry layout) ───
            _ => {
                let layout = self
                    .types
                    .as_ref()
                    .and_then(|t| t.find_struct_by_name(struct_name).map(|(_, l)| l.clone()));
                let layout = match layout {
                    Some(l) => l,
                    None => {
                        return Err(anyhow!(
                            "unsupported codegen path: struct constructor requires a resolved struct layout"
                        ));
                    }
                };
                let mut field_llvm: Vec<BasicTypeEnum<'ctx>> =
                    Vec::with_capacity(layout.fields.len());
                for f in &layout.fields {
                    field_llvm.push(self.aggregate_field_llvm(crate::types::TypeRef { id: f.ty })?);
                }
                let struct_type = self.context.struct_type(&field_llvm, false);
                let alloca = self.create_entry_alloca_typed(
                    func,
                    &format!("struct_{}_tmp", struct_name),
                    struct_type.into(),
                );
                for (i, arg) in args.iter().enumerate() {
                    if let Some(capacity) = layout
                        .fields
                        .get(i)
                        .and_then(|field| self.text_capacity_of(field.ty))
                    {
                        // Inline text field: copy the contents into the aggregate.
                        let field_ptr = self
                            .builder
                            .build_struct_gep(
                                struct_type,
                                alloca,
                                i as u32,
                                &format!("field_{}", i),
                            )
                            .context("struct text field gep")?;
                        self.emit_text_into(field_ptr, capacity, arg, func)?;
                        continue;
                    }
                    let field_ref = layout.fields.get(i).map(|f| self.type_ref(f.ty));
                    let val = self.emit_hir_expr(arg, func)?;
                    let val = match field_ref {
                        Some(field_ref) => {
                            let wrapped = self.wrap_to_width(val, field_ref)?;
                            self.narrow_for_storage(wrapped, field_ref)?
                        }
                        None => val,
                    };
                    let field_ptr = unsafe {
                        self.builder
                            .build_struct_gep(
                                struct_type,
                                alloca,
                                i as u32,
                                &format!("field_{}", i),
                            )
                            .context("struct field gep")?
                    };

                    self.store_struct_field(field_ptr, val, field_ref, func)
                        .context("struct field store")?;
                }
                let ptr_as_int = self
                    .builder
                    .build_ptr_to_int(
                        alloca,
                        self.i64_type,
                        &format!("struct_{}_ptr", struct_name),
                    )
                    .context("struct ptr to int")?;
                Ok(ptr_as_int)
            }
        }
    }
}

// =========================================================================
// M13 D8 owned text `STR[N]`.
//
// A text local owns dedicated entry-block storage `{ i32 len, [N x i8] }`;
// its i64 local slot holds the storage address (the uniform i64 value model
// also used for aggregates). Construction, assignment, by-value argument and
// return copies write contents into storage. Bytes are copied with explicit
// IR loops, never `llvm.memcpy`, so no object gains an external `memcpy`
// symbol and no allocator or libc call is introduced.
// =========================================================================
impl<'ctx> LlvmCompiler<'ctx> {
    fn text_capacity_of(&self, id: TypeId) -> Option<u32> {
        match self.types.as_ref()?.get(id)? {
            TypeKind::OwnedText { capacity } => Some(*capacity),
            _ => None,
        }
    }

    fn text_struct_type(&self, capacity: u32) -> inkwell::types::StructType<'ctx> {
        let bytes = self.context.i8_type().array_type(capacity);
        self.context
            .struct_type(&[self.context.i32_type().into(), bytes.into()], false)
    }

    fn i8_ptr_type(&self) -> inkwell::types::PointerType<'ctx> {
        self.context
            .i8_type()
            .ptr_type(inkwell::AddressSpace::default())
    }

    /// Copy one inline text field `{ i32 len, [N x i8] }` with the explicit
    /// byte loop (never `llvm.memcpy`).
    fn emit_inline_text_copy(
        &self,
        dst: PointerValue<'ctx>,
        src: PointerValue<'ctx>,
        text_ty: inkwell::types::StructType<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let capacity = match text_ty.get_field_type_at_index(1) {
            Some(BasicTypeEnum::ArrayType(bytes)) => bytes.len(),
            _ => {
                return Err(anyhow!(
                    "aggregate struct field is not an inline text layout"
                ))
            }
        };
        let len = self.load_text_len(src, capacity)?;
        let src_bytes = self.text_bytes_ptr(src, capacity)?;
        let dst_bytes = self.text_bytes_ptr(dst, capacity)?;
        self.emit_byte_copy(dst_bytes, self.i64_type.const_zero(), src_bytes, len, func)?;
        self.store_text_len(dst, capacity, len)
    }

    /// Address of field `field_index` of the struct value `base` (an i64 address).
    fn struct_field_ptr(
        &mut self,
        base: &crate::hir::HirExpr,
        field_index: usize,
        func: FunctionValue<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        let base_val = self.emit_hir_expr(base, func)?;
        let layout = match self.types.as_ref() {
            Some(t) => match t.resolve(base.ty.id) {
                crate::types::TypeKind::Struct(lid) => t.get_struct_layout(*lid).cloned(),
                _ => None,
            },
            None => None,
        }
        .ok_or_else(|| {
            anyhow!("unsupported codegen path: field access requires a resolved struct layout")
        })?;
        let mut field_llvm: Vec<BasicTypeEnum<'ctx>> = Vec::with_capacity(layout.fields.len());
        for f in &layout.fields {
            field_llvm.push(self.aggregate_field_llvm(crate::types::TypeRef { id: f.ty })?);
        }
        let struct_type = self.context.struct_type(&field_llvm, false);
        let ptr = self
            .builder
            .build_int_to_ptr(
                base_val,
                struct_type.ptr_type(AddressSpace::default()),
                "field_base_ptr",
            )
            .context("field base int->ptr")?;
        self.builder
            .build_struct_gep(struct_type, ptr, field_index as u32, "field_ptr")
            .context("field gep")
    }

    fn text_ptr_from_int(
        &self,
        value: IntValue<'ctx>,
        capacity: u32,
    ) -> Result<PointerValue<'ctx>> {
        self.builder
            .build_int_to_ptr(
                value,
                self.text_struct_type(capacity)
                    .ptr_type(inkwell::AddressSpace::default()),
                "text_ptr",
            )
            .context("text storage int->ptr")
    }

    fn text_len_slot(&self, text: PointerValue<'ctx>, capacity: u32) -> Result<PointerValue<'ctx>> {
        self.builder
            .build_struct_gep(self.text_struct_type(capacity), text, 0, "text_len_slot")
            .context("text len gep")
    }

    fn text_bytes_ptr(
        &self,
        text: PointerValue<'ctx>,
        capacity: u32,
    ) -> Result<PointerValue<'ctx>> {
        self.builder
            .build_struct_gep(self.text_struct_type(capacity), text, 1, "text_bytes")
            .context("text bytes gep")
    }

    fn load_text_len(&self, text: PointerValue<'ctx>, capacity: u32) -> Result<IntValue<'ctx>> {
        let slot = self.text_len_slot(text, capacity)?;
        let len = self
            .builder
            .build_load(self.context.i32_type(), slot, "text_len")
            .context("text len load")?
            .into_int_value();
        self.builder
            .build_int_z_extend(len, self.i64_type, "text_len64")
            .context("text len widen")
    }

    fn store_text_len(
        &self,
        text: PointerValue<'ctx>,
        capacity: u32,
        len: IntValue<'ctx>,
    ) -> Result<()> {
        let slot = self.text_len_slot(text, capacity)?;
        let len = self
            .builder
            .build_int_truncate(len, self.context.i32_type(), "text_len32")
            .context("text len narrow")?;
        self.builder
            .build_store(slot, len)
            .context("text len store")?;
        Ok(())
    }

    fn byte_at(
        &self,
        base: PointerValue<'ctx>,
        index: IntValue<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        // SAFETY: indices are bounded by the capacity guards emitted by callers.
        unsafe {
            self.builder
                .build_in_bounds_gep(self.context.i8_type(), base, &[index], "text_byte")
                .context("text byte gep")
        }
    }

    /// Entry-block storage for one text value of `capacity`, with `len = 0`.
    fn new_text_storage(
        &self,
        func: FunctionValue<'ctx>,
        capacity: u32,
        name: &str,
    ) -> Result<PointerValue<'ctx>> {
        let storage =
            self.create_entry_alloca_typed(func, name, self.text_struct_type(capacity).into());
        self.store_text_len(storage, capacity, self.i64_type.const_zero())?;
        Ok(storage)
    }

    /// `dst[dst_offset + i] = src[i]` for `i in 0..count`, as an explicit loop.
    fn emit_byte_copy(
        &self,
        dst: PointerValue<'ctx>,
        dst_offset: IntValue<'ctx>,
        src: PointerValue<'ctx>,
        count: IntValue<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let pre = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("text copy outside a block"))?;
        let header = self.context.append_basic_block(func, "text_copy_head");
        let body = self.context.append_basic_block(func, "text_copy_body");
        let done = self.context.append_basic_block(func, "text_copy_done");
        self.builder
            .build_unconditional_branch(header)
            .context("text copy enter")?;
        self.builder.position_at_end(header);
        let index = self
            .builder
            .build_phi(self.i64_type, "text_copy_i")
            .context("text copy phi")?;
        let more = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                index.as_basic_value().into_int_value(),
                count,
                "text_copy_more",
            )
            .context("text copy compare")?;
        self.builder
            .build_conditional_branch(more, body, done)
            .context("text copy branch")?;
        self.builder.position_at_end(body);
        let i = index.as_basic_value().into_int_value();
        let from = self.byte_at(src, i)?;
        let at = self
            .builder
            .build_int_add(dst_offset, i, "text_copy_at")
            .context("text copy offset")?;
        let to = self.byte_at(dst, at)?;
        let byte = self
            .builder
            .build_load(self.context.i8_type(), from, "text_copy_byte")
            .context("text copy load")?;
        self.builder
            .build_store(to, byte)
            .context("text copy store")?;
        let next = self
            .builder
            .build_int_add(i, self.i64_type.const_int(1, false), "text_copy_next")
            .context("text copy increment")?;
        let body_end = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("text copy lost its block"))?;
        self.builder
            .build_unconditional_branch(header)
            .context("text copy back edge")?;
        index.add_incoming(&[(&self.i64_type.const_zero(), pre), (&next, body_end)]);
        self.builder.position_at_end(done);
        Ok(())
    }

    fn string_literal_bytes(expr: &crate::hir::HirExpr) -> Option<&[u8]> {
        match &expr.kind {
            crate::hir::HirExprKind::Literal(crate::hir::LiteralAst::String(text)) => {
                Some(text.as_bytes())
            }
            _ => None,
        }
    }

    /// Store `bytes` at `dst[offset..]` with constant-length stores.
    fn emit_literal_bytes(
        &self,
        dst: PointerValue<'ctx>,
        offset: IntValue<'ctx>,
        bytes: &[u8],
    ) -> Result<()> {
        for (i, byte) in bytes.iter().enumerate() {
            let at = self
                .builder
                .build_int_add(offset, self.i64_type.const_int(i as u64, false), "lit_at")
                .context("literal offset")?;
            let to = self.byte_at(dst, at)?;
            self.builder
                .build_store(
                    to,
                    self.context.i8_type().const_int(u64::from(*byte), false),
                )
                .context("literal byte store")?;
        }
        Ok(())
    }

    /// Write the contents of `expr` (a string literal or a text value) into
    /// the text storage `dst` of the same capacity.
    fn emit_text_into(
        &mut self,
        dst: PointerValue<'ctx>,
        capacity: u32,
        expr: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let dst_bytes = self.text_bytes_ptr(dst, capacity)?;
        if let Some(bytes) = Self::string_literal_bytes(expr) {
            self.emit_literal_bytes(dst_bytes, self.i64_type.const_zero(), bytes)?;
            self.store_text_len(
                dst,
                capacity,
                self.i64_type.const_int(bytes.len() as u64, false),
            )?;
            return Ok(());
        }
        let src_int = self.emit_hir_expr(expr, func)?;
        let src = self.text_ptr_from_int(src_int, capacity)?;
        let len = self.load_text_len(src, capacity)?;
        let src_bytes = self.text_bytes_ptr(src, capacity)?;
        self.emit_byte_copy(dst_bytes, self.i64_type.const_zero(), src_bytes, len, func)?;
        self.store_text_len(dst, capacity, len)
    }

    /// A fresh by-value copy of `expr` as an i64 storage address.
    fn emit_text_temp(
        &mut self,
        capacity: u32,
        expr: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let temp = self.new_text_storage(func, capacity, "text_arg")?;
        self.emit_text_into(temp, capacity, expr, func)?;
        self.builder
            .build_ptr_to_int(temp, self.i64_type, "text_arg_addr")
            .context("text temp address")
    }

    /// Hosted `print` of text: the bytes followed by one `\n`, in a single
    /// `write(1, ..)`. Returns the byte count (without the newline), or `None`
    /// when `arg` is not text or the target has no hosted write: a literal then
    /// keeps its previous lowering, owned text is rejected.
    fn emit_print_text(
        &mut self,
        arg: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<Option<IntValue<'ctx>>> {
        let literal = Self::string_literal_bytes(arg).map(<[u8]>::len);
        let capacity = self.text_capacity_of(arg.ty.id);
        if literal.is_none() && capacity.is_none() {
            return Ok(None);
        }
        let triple = inkwell::targets::TargetMachine::get_default_triple();
        let triple = triple.as_str().to_string_lossy().into_owned();
        let hosted = matches!(
            runtime_failure_action(self.target, &triple, RuntimeFailure::IndexOutOfBounds),
            Ok(IndexFailureAction::LinuxX86_64Syscall)
        );
        if !hosted {
            if capacity.is_some() {
                return Err(anyhow!(
                    "print of owned text on a non-hosted-Linux-x86_64 target reached LLVM lowering; the semantic gate rejects it"
                ));
            }
            return Ok(None);
        }
        let (buffer, len, total) = match (literal, capacity) {
            (Some(len), _) => {
                let crate::hir::HirExprKind::Literal(crate::hir::LiteralAst::String(text)) =
                    &arg.kind
                else {
                    unreachable!("literal length implies a string literal");
                };
                let line = self
                    .builder
                    .build_global_string_ptr(&format!("{text}\n"), "print_text")
                    .context("print literal")?
                    .as_pointer_value();
                let total = self.i64_type.const_int(len as u64 + 1, false);
                (line, self.i64_type.const_int(len as u64, false), total)
            }
            (None, Some(capacity)) => {
                let src_int = self.emit_hir_expr(arg, func)?;
                let src = self.text_ptr_from_int(src_int, capacity)?;
                let len = self.load_text_len(src, capacity)?;
                let src_bytes = self.text_bytes_ptr(src, capacity)?;
                let line = self.create_entry_alloca_typed(
                    func,
                    "print_line",
                    self.context.i8_type().array_type(capacity + 1).into(),
                );
                self.emit_byte_copy(line, self.i64_type.const_zero(), src_bytes, len, func)?;
                self.builder
                    .build_store(
                        self.byte_at(line, len)?,
                        self.context.i8_type().const_int(10, false),
                    )
                    .context("print newline")?;
                let total = self
                    .builder
                    .build_int_add(len, self.i64_type.const_int(1, false), "print_total")
                    .context("print length")?;
                (line, len, total)
            }
            (None, None) => unreachable!("checked above"),
        };
        let buffer = self
            .builder
            .build_ptr_to_int(buffer, self.i64_type, "print_addr")
            .context("print address")?;
        let i64_ty = self.i64_type;
        let write_ty = i64_ty.fn_type(&[i64_ty.into(); 4], false);
        let write_asm = self.context.create_inline_asm(
            write_ty,
            "syscall".to_string(),
            "={ax},{ax},{di},{si},{dx},~{rcx},~{r11},~{memory},~{dirflag},~{fpsr},~{flags}"
                .to_string(),
            true,
            false,
            None,
            false,
        );
        // write(1, line, len + 1); like integer `print`, the result is ignored.
        self.builder
            .build_indirect_call(
                write_ty,
                write_asm,
                &[
                    i64_ty.const_int(LINUX_X86_64_SYS_WRITE, false).into(),
                    i64_ty.const_int(1, false).into(),
                    buffer.into(),
                    total.into(),
                ],
                "",
            )
            .context("print write")?;
        Ok(Some(len))
    }

    /// Lower `array_len`, `text_len`, `text_append` and `text_eq`; `None` for other names.
    fn emit_text_intrinsic(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<Option<IntValue<'ctx>>> {
        match name {
            "array_len" => {
                // AR-3: the length is the compile-time constant `N` of the
                // argument's array type; the argument is not evaluated.
                let (array_ty, ..) = self.local_array_info(&args[0])?;
                Ok(Some(
                    self.i64_type.const_int(u64::from(array_ty.len()), false),
                ))
            }
            "text_len" => {
                let capacity = self.text_arg_capacity(name, args, 0)?;
                let text_int = self.emit_hir_expr(&args[0], func)?;
                let text = self.text_ptr_from_int(text_int, capacity)?;
                Ok(Some(self.load_text_len(text, capacity)?))
            }
            "text_append" | "text_copy" => {
                let capacity = self.text_arg_capacity(name, args, 0)?;
                // `semantic_gate` guarantees a whole local; its slot holds the
                // storage address (also for an `inout` parameter).
                let dst_int = self.emit_hir_expr(&args[0], func)?;
                let dst = self.text_ptr_from_int(dst_int, capacity)?;
                // `text_copy` replaces the contents: it appends to the empty text.
                let dst_len = if name == "text_copy" {
                    self.i64_type.const_zero()
                } else {
                    self.load_text_len(dst, capacity)?
                };
                let dst_bytes = self.text_bytes_ptr(dst, capacity)?;
                let src = &args[1];
                let literal = Self::string_literal_bytes(src);
                let (src_len, src_bytes) = match literal {
                    Some(bytes) => (self.i64_type.const_int(bytes.len() as u64, false), None),
                    None => {
                        let src_capacity = self.text_arg_capacity(name, args, 1)?;
                        let src_int = self.emit_hir_expr(src, func)?;
                        let ptr = self.text_ptr_from_int(src_int, src_capacity)?;
                        let len = self.load_text_len(ptr, src_capacity)?;
                        (len, Some(self.text_bytes_ptr(ptr, src_capacity)?))
                    }
                };
                let total = self
                    .builder
                    .build_int_add(dst_len, src_len, "text_total")
                    .context("text append total")?;
                let fits = self
                    .builder
                    .build_int_compare(
                        IntPredicate::ULE,
                        total,
                        self.i64_type.const_int(u64::from(capacity), false),
                        "text_fits",
                    )
                    .context("text capacity compare")?;
                let failure = self.text_capacity_failure_fn()?;
                let ok_bb = self.context.append_basic_block(func, "text_append_ok");
                let fail_bb = self.context.append_basic_block(func, "text_append_fail");
                self.builder
                    .build_conditional_branch(fits, ok_bb, fail_bb)
                    .context("text capacity branch")?;
                self.builder.position_at_end(fail_bb);
                self.builder
                    .build_call(failure, &[], "")
                    .context("text capacity failure call")?;
                self.builder
                    .build_unreachable()
                    .context("text capacity failure unreachable")?;
                self.builder.position_at_end(ok_bb);
                match (literal, src_bytes) {
                    (Some(bytes), _) => self.emit_literal_bytes(dst_bytes, dst_len, bytes)?,
                    (None, Some(src_bytes)) => {
                        self.emit_byte_copy(dst_bytes, dst_len, src_bytes, src_len, func)?
                    }
                    (None, None) => unreachable!("non-literal source has a byte pointer"),
                }
                self.store_text_len(dst, capacity, total)?;
                Ok(Some(self.i64_type.const_zero()))
            }
            "text_clear" => {
                let capacity = self.text_arg_capacity(name, args, 0)?;
                let dst_int = self.emit_hir_expr(&args[0], func)?;
                let dst = self.text_ptr_from_int(dst_int, capacity)?;
                self.store_text_len(dst, capacity, self.i64_type.const_zero())?;
                Ok(Some(self.i64_type.const_zero()))
            }
            "text_scalar_count" => self.emit_text_scalar_count(name, args, func).map(Some),
            "text_byte_at" => self.emit_text_byte_at(name, args, func).map(Some),
            "text_push_byte" => self.emit_text_push_byte(name, args, func).map(Some),
            "text_slice" => self.emit_text_slice(name, args, func).map(Some),
            "text_append_i64" => self.emit_text_append_i64(name, args, func).map(Some),
            "text_eq" => self
                .emit_text_equality(name, &args[0], &args[1], func)
                .map(Some),
            _ => Ok(None),
        }
    }

    /// Continue in a new block only when `ok` holds; otherwise call the
    /// noreturn D1 failure function for `failure`.
    fn emit_text_guard(
        &mut self,
        ok: IntValue<'ctx>,
        failure: RuntimeFailure,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let failure_fn = self.text_failure_fn(failure)?;
        let ok_bb = self.context.append_basic_block(func, "text_guard_ok");
        let fail_bb = self.context.append_basic_block(func, "text_guard_fail");
        self.builder
            .build_conditional_branch(ok, ok_bb, fail_bb)
            .context("text guard branch")?;
        self.builder.position_at_end(fail_bb);
        self.builder
            .build_call(failure_fn, &[], "")
            .context("text guard failure call")?;
        self.builder
            .build_unreachable()
            .context("text guard failure unreachable")?;
        self.builder.position_at_end(ok_bb);
        Ok(())
    }

    fn text_value(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        index: usize,
        func: FunctionValue<'ctx>,
    ) -> Result<(PointerValue<'ctx>, u32)> {
        let capacity = self.text_arg_capacity(name, args, index)?;
        let int = self.emit_hir_expr(&args[index], func)?;
        Ok((self.text_ptr_from_int(int, capacity)?, capacity))
    }

    fn emit_text_byte_at(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let (text, capacity) = self.text_value(name, args, 0, func)?;
        let index = self.emit_hir_expr(&args[1], func)?;
        let len = self.load_text_len(text, capacity)?;
        // Unsigned compare also rejects negative indices.
        let ok = self
            .builder
            .build_int_compare(IntPredicate::ULT, index, len, "text_index_ok")
            .context("text index compare")?;
        self.emit_text_guard(ok, RuntimeFailure::TextRangeOutOfBounds, func)?;
        let bytes = self.text_bytes_ptr(text, capacity)?;
        let byte = self
            .builder
            .build_load(
                self.context.i8_type(),
                self.byte_at(bytes, index)?,
                "text_byte_at",
            )
            .context("text byte load")?
            .into_int_value();
        self.builder
            .build_int_z_extend(byte, self.i64_type, "text_byte_at64")
            .context("text byte widen")
    }

    fn emit_text_push_byte(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let (dst, capacity) = self.text_value(name, args, 0, func)?;
        let value = self.emit_hir_expr(&args[1], func)?;
        // TX-7: ASCII only keeps every `STR[N]` valid UTF-8.
        let ascii = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                value,
                self.i64_type.const_int(128, false),
                "text_byte_ascii",
            )
            .context("text byte ascii compare")?;
        self.emit_text_guard(ascii, RuntimeFailure::TextInvalidByte, func)?;
        let len = self.load_text_len(dst, capacity)?;
        let room = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                len,
                self.i64_type.const_int(u64::from(capacity), false),
                "text_push_room",
            )
            .context("text push capacity compare")?;
        self.emit_text_guard(room, RuntimeFailure::TextCapacityExceeded, func)?;
        let byte = self
            .builder
            .build_int_truncate(value, self.context.i8_type(), "text_push_byte8")
            .context("text byte narrow")?;
        let bytes = self.text_bytes_ptr(dst, capacity)?;
        self.builder
            .build_store(self.byte_at(bytes, len)?, byte)
            .context("text push store")?;
        let next = self
            .builder
            .build_int_add(len, self.i64_type.const_int(1, false), "text_push_len")
            .context("text push length")?;
        self.store_text_len(dst, capacity, next)?;
        Ok(self.i64_type.const_zero())
    }

    /// Number of bytes that are not UTF-8 continuation bytes (`10xxxxxx`).
    fn emit_text_scalar_count(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let (text, capacity) = self.text_value(name, args, 0, func)?;
        let len = self.load_text_len(text, capacity)?;
        let bytes = self.text_bytes_ptr(text, capacity)?;
        let pre = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("text scalar count outside a block"))?;
        let head = self.context.append_basic_block(func, "text_scalars_head");
        let body = self.context.append_basic_block(func, "text_scalars_body");
        let done = self.context.append_basic_block(func, "text_scalars_done");
        self.builder
            .build_unconditional_branch(head)
            .context("text scalar enter")?;
        self.builder.position_at_end(head);
        let index = self
            .builder
            .build_phi(self.i64_type, "text_scalars_i")
            .context("text scalar index phi")?;
        let count = self
            .builder
            .build_phi(self.i64_type, "text_scalars_n")
            .context("text scalar count phi")?;
        let i = index.as_basic_value().into_int_value();
        let n = count.as_basic_value().into_int_value();
        let more = self
            .builder
            .build_int_compare(IntPredicate::ULT, i, len, "text_scalars_more")
            .context("text scalar bound")?;
        self.builder
            .build_conditional_branch(more, body, done)
            .context("text scalar branch")?;
        self.builder.position_at_end(body);
        let cont = self.emit_is_continuation_byte(bytes, i)?;
        let lead = self
            .builder
            .build_not(cont, "text_scalar_lead")
            .context("text scalar lead")?;
        let lead = self
            .builder
            .build_int_z_extend(lead, self.i64_type, "text_scalar_lead64")
            .context("text scalar widen")?;
        let n_next = self
            .builder
            .build_int_add(n, lead, "text_scalars_next_n")
            .context("text scalar add")?;
        let i_next = self
            .builder
            .build_int_add(i, self.i64_type.const_int(1, false), "text_scalars_next_i")
            .context("text scalar increment")?;
        let body_end = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("text scalar count lost its block"))?;
        self.builder
            .build_unconditional_branch(head)
            .context("text scalar back edge")?;
        let zero = self.i64_type.const_zero();
        index.add_incoming(&[(&zero, pre), (&i_next, body_end)]);
        count.add_incoming(&[(&zero, pre), (&n_next, body_end)]);
        self.builder.position_at_end(done);
        Ok(n)
    }

    /// `i1`: `bytes[index]` is a UTF-8 continuation byte.
    fn emit_is_continuation_byte(
        &self,
        bytes: PointerValue<'ctx>,
        index: IntValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let i8_type = self.context.i8_type();
        let byte = self
            .builder
            .build_load(i8_type, self.byte_at(bytes, index)?, "text_cont_byte")
            .context("text continuation load")?
            .into_int_value();
        let top = self
            .builder
            .build_and(byte, i8_type.const_int(0xC0, false), "text_cont_top")
            .context("text continuation mask")?;
        self.builder
            .build_int_compare(
                IntPredicate::EQ,
                top,
                i8_type.const_int(0x80, false),
                "text_cont",
            )
            .context("text continuation compare")
    }

    /// `text_slice(dst, src, start, end)`: `dst = src[start, end)` in bytes.
    fn emit_text_slice(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let (dst, dst_cap) = self.text_value(name, args, 0, func)?;
        let (src, src_cap) = self.text_value(name, args, 1, func)?;
        let start = self.emit_hir_expr(&args[2], func)?;
        let end = self.emit_hir_expr(&args[3], func)?;
        let src_len = self.load_text_len(src, src_cap)?;
        let src_bytes = self.text_bytes_ptr(src, src_cap)?;
        // Unsigned compares reject negative offsets: `start <= end <= len`.
        let end_ok = self
            .builder
            .build_int_compare(IntPredicate::ULE, end, src_len, "text_end_ok")
            .context("text slice end compare")?;
        let start_ok = self
            .builder
            .build_int_compare(IntPredicate::ULE, start, end, "text_start_ok")
            .context("text slice start compare")?;
        let range_ok = self
            .builder
            .build_and(start_ok, end_ok, "text_range_ok")
            .context("text slice range")?;
        self.emit_text_guard(range_ok, RuntimeFailure::TextRangeOutOfBounds, func)?;
        // Both ends must sit on a scalar boundary: offset == len, or the byte
        // there is not a continuation byte. The load index is clamped so it
        // stays inside the storage when `offset == len`.
        let mut boundary_ok = None;
        for offset in [start, end] {
            let inside = self
                .builder
                .build_int_compare(IntPredicate::ULT, offset, src_len, "text_offset_inside")
                .context("text offset compare")?;
            let index = self
                .builder
                .build_select(
                    inside,
                    offset,
                    self.i64_type.const_zero(),
                    "text_offset_index",
                )
                .context("text offset clamp")?
                .into_int_value();
            let cont = self.emit_is_continuation_byte(src_bytes, index)?;
            let inside_cont = self
                .builder
                .build_and(inside, cont, "text_offset_bad")
                .context("text offset check")?;
            let good = self
                .builder
                .build_not(inside_cont, "text_offset_good")
                .context("text offset negate")?;
            boundary_ok = Some(match boundary_ok {
                Some(prev) => self
                    .builder
                    .build_and(prev, good, "text_boundary_ok")
                    .context("text boundary combine")?,
                None => good,
            });
        }
        let boundary_ok = boundary_ok.expect("two offsets checked");
        self.emit_text_guard(boundary_ok, RuntimeFailure::TextScalarBoundary, func)?;
        let new_len = self
            .builder
            .build_int_sub(end, start, "text_slice_len")
            .context("text slice length")?;
        let fits = self
            .builder
            .build_int_compare(
                IntPredicate::ULE,
                new_len,
                self.i64_type.const_int(u64::from(dst_cap), false),
                "text_slice_fits",
            )
            .context("text slice capacity compare")?;
        self.emit_text_guard(fits, RuntimeFailure::TextCapacityExceeded, func)?;
        let dst_bytes = self.text_bytes_ptr(dst, dst_cap)?;
        let from = self.byte_at(src_bytes, start)?;
        self.emit_byte_copy(dst_bytes, self.i64_type.const_zero(), from, new_len, func)?;
        self.store_text_len(dst, dst_cap, new_len)?;
        Ok(self.i64_type.const_zero())
    }

    /// `text_append_i64(dst, n)`: decimal digits of `n`, `-` first when negative.
    fn emit_text_append_i64(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        const MAX_DIGITS: u32 = 20;
        let i64_type = self.i64_type;
        let i8_type = self.context.i8_type();
        let (dst, capacity) = self.text_value(name, args, 0, func)?;
        let value = self.emit_hir_expr(&args[1], func)?;
        let negative = self
            .builder
            .build_int_compare(IntPredicate::SLT, value, i64_type.const_zero(), "i64_neg")
            .context("i64 sign")?;
        // `0 - MIN` wraps to 2^63, which is the correct unsigned magnitude.
        let flipped = self
            .builder
            .build_int_sub(i64_type.const_zero(), value, "i64_flip")
            .context("i64 negate")?;
        let magnitude = self
            .builder
            .build_select(negative, flipped, value, "i64_magnitude")
            .context("i64 magnitude")?
            .into_int_value();
        let scratch = self.create_entry_alloca_typed(
            func,
            "i64_digits",
            i8_type.array_type(MAX_DIGITS).into(),
        );
        let pre = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("text append i64 outside a block"))?;
        let head = self.context.append_basic_block(func, "i64_digits_head");
        let done = self.context.append_basic_block(func, "i64_digits_done");
        self.builder
            .build_unconditional_branch(head)
            .context("i64 digits enter")?;
        self.builder.position_at_end(head);
        let rest = self
            .builder
            .build_phi(i64_type, "i64_rest")
            .context("i64 rest phi")?;
        let used = self
            .builder
            .build_phi(i64_type, "i64_used")
            .context("i64 used phi")?;
        let m = rest.as_basic_value().into_int_value();
        let n = used.as_basic_value().into_int_value();
        let ten = i64_type.const_int(10, false);
        let digit = self
            .builder
            .build_int_unsigned_rem(m, ten, "i64_digit")
            .context("i64 rem")?;
        let ch = self
            .builder
            .build_int_truncate(
                self.builder
                    .build_int_add(digit, i64_type.const_int(48, false), "i64_ascii")
                    .context("i64 ascii")?,
                i8_type,
                "i64_ch",
            )
            .context("i64 char")?;
        let slot = self
            .builder
            .build_int_sub(
                i64_type.const_int(u64::from(MAX_DIGITS - 1), false),
                n,
                "i64_slot",
            )
            .context("i64 slot")?;
        self.builder
            .build_store(self.byte_at(scratch, slot)?, ch)
            .context("i64 digit store")?;
        let m_next = self
            .builder
            .build_int_unsigned_div(m, ten, "i64_next")
            .context("i64 div")?;
        let n_next = self
            .builder
            .build_int_add(n, i64_type.const_int(1, false), "i64_used_next")
            .context("i64 used")?;
        let again = self
            .builder
            .build_int_compare(IntPredicate::NE, m_next, i64_type.const_zero(), "i64_again")
            .context("i64 loop test")?;
        let head_end = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("text append i64 lost its block"))?;
        self.builder
            .build_conditional_branch(again, head, done)
            .context("i64 loop branch")?;
        rest.add_incoming(&[(&magnitude, pre), (&m_next, head_end)]);
        used.add_incoming(&[(&i64_type.const_zero(), pre), (&n_next, head_end)]);
        self.builder.position_at_end(done);
        let digits = n_next;
        let sign = self
            .builder
            .build_int_z_extend(negative, i64_type, "i64_sign")
            .context("i64 sign widen")?;
        let dst_len = self.load_text_len(dst, capacity)?;
        let added = self
            .builder
            .build_int_add(digits, sign, "i64_added")
            .context("i64 added")?;
        let total = self
            .builder
            .build_int_add(dst_len, added, "i64_total")
            .context("i64 total")?;
        let fits = self
            .builder
            .build_int_compare(
                IntPredicate::ULE,
                total,
                i64_type.const_int(u64::from(capacity), false),
                "i64_fits",
            )
            .context("i64 capacity compare")?;
        self.emit_text_guard(fits, RuntimeFailure::TextCapacityExceeded, func)?;
        let dst_bytes = self.text_bytes_ptr(dst, capacity)?;
        let first = self
            .builder
            .build_int_sub(
                i64_type.const_int(u64::from(MAX_DIGITS), false),
                digits,
                "i64_first",
            )
            .context("i64 first digit")?;
        let from = self.byte_at(scratch, first)?;
        let at = self
            .builder
            .build_int_add(dst_len, sign, "i64_at")
            .context("i64 offset")?;
        self.emit_byte_copy(dst_bytes, at, from, digits, func)?;
        let minus_bb = self.context.append_basic_block(func, "i64_minus");
        let end_bb = self.context.append_basic_block(func, "i64_end");
        self.builder
            .build_conditional_branch(negative, minus_bb, end_bb)
            .context("i64 sign branch")?;
        self.builder.position_at_end(minus_bb);
        self.builder
            .build_store(
                self.byte_at(dst_bytes, dst_len)?,
                i8_type.const_int(u64::from(b'-'), false),
            )
            .context("i64 minus store")?;
        self.builder
            .build_unconditional_branch(end_bb)
            .context("i64 minus join")?;
        self.builder.position_at_end(end_bb);
        self.store_text_len(dst, capacity, total)?;
        Ok(i64_type.const_zero())
    }

    /// Byte equality of two text operands (`text_eq`, `==`, `!=`). A string
    /// literal operand is materialised in a temporary of its own length.
    fn emit_text_equality(
        &mut self,
        name: &str,
        left: &crate::hir::HirExpr,
        right: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let mut operand = |this: &mut Self,
                           expr: &crate::hir::HirExpr|
         -> Result<(IntValue<'ctx>, u32)> {
            match Self::string_literal_bytes(expr) {
                Some(bytes) => {
                    let capacity = (bytes.len() as u32).max(1);
                    Ok((this.emit_text_temp(capacity, expr, func)?, capacity))
                }
                None => {
                    let capacity = this.text_arg_capacity(name, std::slice::from_ref(expr), 0)?;
                    Ok((this.emit_hir_expr(expr, func)?, capacity))
                }
            }
        };
        {
            let (a_int, cap_a) = operand(self, left)?;
            let (b_int, cap_b) = operand(self, right)?;
            let a = self.text_ptr_from_int(a_int, cap_a)?;
            let b = self.text_ptr_from_int(b_int, cap_b)?;
            let len_a = self.load_text_len(a, cap_a)?;
            let len_b = self.load_text_len(b, cap_b)?;
            let bytes_a = self.text_bytes_ptr(a, cap_a)?;
            let bytes_b = self.text_bytes_ptr(b, cap_b)?;
            let result = self.create_entry_alloca(func, "text_eq_result");
            self.builder
                .build_store(result, self.i64_type.const_zero())
                .context("text eq init")?;
            let same_len = self
                .builder
                .build_int_compare(IntPredicate::EQ, len_a, len_b, "text_same_len")
                .context("text eq length")?;
            let head = self.context.append_basic_block(func, "text_eq_head");
            let body = self.context.append_basic_block(func, "text_eq_body");
            let equal = self.context.append_basic_block(func, "text_eq_equal");
            let done = self.context.append_basic_block(func, "text_eq_done");
            let pre = self
                .builder
                .get_insert_block()
                .ok_or_else(|| anyhow!("text eq outside a block"))?;
            self.builder
                .build_conditional_branch(same_len, head, done)
                .context("text eq length branch")?;
            self.builder.position_at_end(head);
            let index = self
                .builder
                .build_phi(self.i64_type, "text_eq_i")
                .context("text eq phi")?;
            let i = index.as_basic_value().into_int_value();
            let more = self
                .builder
                .build_int_compare(IntPredicate::ULT, i, len_a, "text_eq_more")
                .context("text eq bound")?;
            self.builder
                .build_conditional_branch(more, body, equal)
                .context("text eq loop branch")?;
            self.builder.position_at_end(body);
            let byte_a = self
                .builder
                .build_load(self.context.i8_type(), self.byte_at(bytes_a, i)?, "ea")
                .context("text eq load a")?
                .into_int_value();
            let byte_b = self
                .builder
                .build_load(self.context.i8_type(), self.byte_at(bytes_b, i)?, "eb")
                .context("text eq load b")?
                .into_int_value();
            let same = self
                .builder
                .build_int_compare(IntPredicate::EQ, byte_a, byte_b, "text_same_byte")
                .context("text eq byte")?;
            let next = self
                .builder
                .build_int_add(i, self.i64_type.const_int(1, false), "text_eq_next")
                .context("text eq increment")?;
            let body_end = self
                .builder
                .get_insert_block()
                .ok_or_else(|| anyhow!("text eq lost its block"))?;
            self.builder
                .build_conditional_branch(same, head, done)
                .context("text eq byte branch")?;
            index.add_incoming(&[(&self.i64_type.const_zero(), pre), (&next, body_end)]);
            self.builder.position_at_end(equal);
            self.builder
                .build_store(result, self.i64_type.const_int(1, false))
                .context("text eq true")?;
            self.builder
                .build_unconditional_branch(done)
                .context("text eq finish")?;
            self.builder.position_at_end(done);
            let value = self
                .builder
                .build_load(self.i64_type, result, "text_eq_value")
                .context("text eq result")?
                .into_int_value();
            Ok(value)
        }
    }

    fn text_arg_capacity(
        &self,
        name: &str,
        args: &[crate::hir::HirExpr],
        index: usize,
    ) -> Result<u32> {
        args.get(index)
            .and_then(|arg| self.text_capacity_of(arg.ty.id))
            .ok_or_else(|| {
                anyhow!("[TextIntrinsic] `{name}` argument {index} is not owned text at LLVM entry")
            })
    }
}

// =========================================================================
// Stage B PR-17 files and I/O lowering (RFC-B-IO IO-3..IO-7, D15).
//
// Raw Linux x86_64 syscalls only (`read`, `write`, `open`, `close`), no libc,
// no heap, no handle. Each intrinsic calls one module-internal helper, built
// on first use, that returns the byte count `n >= 0` or `-(tag + 1)` where
// `tag` is the `IoError` variant index (IO-2). Helpers carry internal
// linkage, so a program without I/O gains no symbol and a freestanding object
// gains no undefined symbol. Availability is decided by `semantic_gate` only;
// the target test below is a defensive internal error, not a second authority.
// =========================================================================
const LINUX_X86_64_SYS_READ: u64 = 0;
const LINUX_X86_64_SYS_OPEN: u64 = 2;
const LINUX_X86_64_SYS_PREAD64: u64 = 17;
const LINUX_X86_64_SYS_CLOSE: u64 = 3;
/// IO-6: consecutive `EINTR` results retried per syscall before `Interrupted`.
const IO_EINTR_RETRIES: u64 = 8;
/// IO-7: path scratch (including the NUL) built on the stack inside `open`.
const IO_PATH_SCRATCH: u64 = 4096;
/// IO-6: `O_WRONLY | O_CREAT | O_TRUNC` and mode 0644.
const IO_OPEN_WRITE_FLAGS: u64 = 0x241;
const IO_OPEN_WRITE_MODE: u64 = 0o644;
/// `IoError` variant indices (IO-2 order).
const IO_TAG_NOT_FOUND: i64 = 0;
const IO_TAG_PERMISSION_DENIED: i64 = 1;
const IO_TAG_TOO_LARGE: i64 = 2;
const IO_TAG_INVALID_UTF8: i64 = 3;
const IO_TAG_END_OF_INPUT: i64 = 4;
const IO_TAG_INTERRUPTED: i64 = 5;
const IO_TAG_OTHER: i64 = 6;
const IO_NAMES: [&str; 7] = [
    "file_read_text",
    "file_read_at",
    "file_write_text",
    "file_exists",
    "stdin_read_line",
    "stdout_write",
    "stderr_write",
];

/// The helper return that encodes `IoError` variant `tag`.
const fn io_code(tag: i64) -> i64 {
    -(tag + 1)
}

impl<'ctx> LlvmCompiler<'ctx> {
    fn io_const(&self, value: i64) -> IntValue<'ctx> {
        self.i64_type.const_int(value as u64, true)
    }

    fn io_cmp(
        &self,
        pred: IntPredicate,
        a: IntValue<'ctx>,
        b: IntValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        self.builder
            .build_int_compare(pred, a, b, "io_cmp")
            .context("io compare")
    }

    fn io_add(&self, a: IntValue<'ctx>, b: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        self.builder.build_int_add(a, b, "io_add").context("io add")
    }

    fn io_sub(&self, a: IntValue<'ctx>, b: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        self.builder.build_int_sub(a, b, "io_sub").context("io sub")
    }

    fn io_select(
        &self,
        cond: IntValue<'ctx>,
        yes: IntValue<'ctx>,
        no: IntValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        self.builder
            .build_select(cond, yes, no, "io_select")
            .context("io select")
            .map(|value| value.into_int_value())
    }

    fn io_and(&self, a: IntValue<'ctx>, b: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        self.builder.build_and(a, b, "io_and").context("io and")
    }

    fn io_or(&self, a: IntValue<'ctx>, b: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        self.builder.build_or(a, b, "io_or").context("io or")
    }

    fn io_call(
        &self,
        callee: FunctionValue<'ctx>,
        args: &[IntValue<'ctx>],
    ) -> Result<IntValue<'ctx>> {
        let args: Vec<inkwell::values::BasicMetadataValueEnum<'ctx>> =
            args.iter().map(|arg| (*arg).into()).collect();
        self.builder
            .build_call(callee, &args, "io_call")
            .context("io call")?
            .try_as_basic_value()
            .basic()
            .map(|value| value.into_int_value())
            .ok_or_else(|| anyhow!("io helper returned no value"))
    }

    fn io_byte_ptr(&self, addr: IntValue<'ctx>) -> Result<PointerValue<'ctx>> {
        self.builder
            .build_int_to_ptr(addr, self.i8_ptr_type(), "io_ptr")
            .context("io int to ptr")
    }

    fn io_load_byte(&self, addr: IntValue<'ctx>, index: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        let base = self.io_byte_ptr(addr)?;
        let byte = self
            .builder
            .build_load(
                self.context.i8_type(),
                self.byte_at(base, index)?,
                "io_byte",
            )
            .context("io byte load")?
            .into_int_value();
        self.builder
            .build_int_z_extend(byte, self.i64_type, "io_byte64")
            .context("io byte widen")
    }

    fn io_slot(&self, init: i64) -> Result<PointerValue<'ctx>> {
        let slot = self
            .builder
            .build_alloca(self.i64_type, "io_slot")
            .context("io slot")?;
        self.builder
            .build_store(slot, self.io_const(init))
            .context("io slot init")?;
        Ok(slot)
    }

    fn io_get(&self, slot: PointerValue<'ctx>) -> Result<IntValue<'ctx>> {
        Ok(self
            .builder
            .build_load(self.i64_type, slot, "io_get")
            .context("io slot load")?
            .into_int_value())
    }

    fn io_set(&self, slot: PointerValue<'ctx>, value: IntValue<'ctx>) -> Result<()> {
        self.builder
            .build_store(slot, value)
            .context("io slot store")?;
        Ok(())
    }

    fn io_ret(&self, value: IntValue<'ctx>) -> Result<()> {
        self.builder
            .build_return(Some(&value))
            .context("io return")?;
        Ok(())
    }

    fn io_branch(
        &self,
        cond: IntValue<'ctx>,
        yes: BasicBlock<'ctx>,
        no: BasicBlock<'ctx>,
    ) -> Result<()> {
        self.builder
            .build_conditional_branch(cond, yes, no)
            .context("io branch")?;
        Ok(())
    }

    fn io_jump(&self, target: BasicBlock<'ctx>) -> Result<()> {
        self.builder
            .build_unconditional_branch(target)
            .context("io jump")?;
        Ok(())
    }

    /// Build the internal helper `name` once. `body` runs with the builder at
    /// the entry block; the caller's insertion point is restored afterwards.
    fn io_helper(
        &mut self,
        name: &str,
        param_count: usize,
        body: impl FnOnce(&mut Self, FunctionValue<'ctx>) -> Result<()>,
    ) -> Result<FunctionValue<'ctx>> {
        if let Some(existing) = self.module.get_function(name) {
            return Ok(existing);
        }
        let saved = self.builder.get_insert_block();
        let params = vec![self.i64_type.into(); param_count];
        let function = self.module.add_function(
            name,
            self.i64_type.fn_type(&params, false),
            Some(inkwell::module::Linkage::Internal),
        );
        let entry = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(entry);
        let built = body(self, function);
        if let Some(block) = saved {
            self.builder.position_at_end(block);
        }
        built?;
        Ok(function)
    }

    fn io_param(function: FunctionValue<'ctx>, index: u32) -> Result<IntValue<'ctx>> {
        function
            .get_nth_param(index)
            .map(|param| param.into_int_value())
            .ok_or_else(|| anyhow!("io helper parameter {index} missing"))
    }

    /// `syscall(nr, a, b, c)`: one raw `syscall` instruction, negative errno on failure.
    fn io_syscall_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        self.io_syscall_helper_n("__ldx_io_syscall", 4)
    }

    /// `syscall(nr, a, b, c, d)`: as above with a fourth argument in `r10`
    /// (`pread64` needs it for the offset).
    fn io_syscall4_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        self.io_syscall_helper_n("__ldx_io_syscall4", 5)
    }

    fn io_syscall_helper_n(
        &mut self,
        name: &str,
        param_count: usize,
    ) -> Result<FunctionValue<'ctx>> {
        self.io_helper(name, param_count, |this, function| {
            let i64_ty = this.i64_type;
            let ty = i64_ty.fn_type(&vec![i64_ty.into(); param_count], false);
            let registers = if param_count == 5 {
                "{ax},{di},{si},{dx},{r10}"
            } else {
                "{ax},{di},{si},{dx}"
            };
            let asm = this.context.create_inline_asm(
                ty,
                "syscall".to_string(),
                format!(
                    "={{ax}},{registers},~{{rcx}},~{{r11}},~{{memory}},~{{dirflag}},~{{fpsr}},~{{flags}}"
                ),
                true,
                false,
                None,
                false,
            );
            let args: Vec<inkwell::values::BasicMetadataValueEnum<'ctx>> = (0..param_count as u32)
                .map(|i| Self::io_param(function, i).map(Into::into))
                .collect::<Result<_>>()?;
            let result = this
                .builder
                .build_indirect_call(ty, asm, &args, "io_sys")
                .context("io syscall")?
                .try_as_basic_value()
                .basic()
                .ok_or_else(|| anyhow!("syscall returned no value"))?
                .into_int_value();
            this.io_ret(result)
        })
    }

    /// IO-6 retry: call `sys`; a result of `-EINTR` is retried up to
    /// `IO_EINTR_RETRIES` more times, then returned (the caller maps it to
    /// `Interrupted`). Any other result, including a short count, returns at once.
    fn io_retry_helper(
        &mut self,
        name: &str,
        sys: FunctionValue<'ctx>,
    ) -> Result<FunctionValue<'ctx>> {
        let param_count = sys.count_params() as usize;
        self.io_helper(name, param_count, |this, function| {
            let attempts = this.io_slot(0)?;
            let again = this.context.append_basic_block(function, "attempt");
            let retry = this.context.append_basic_block(function, "retry");
            let done = this.context.append_basic_block(function, "done");
            this.io_jump(again)?;
            this.builder.position_at_end(again);
            let args = (0..param_count as u32)
                .map(|i| Self::io_param(function, i))
                .collect::<Result<Vec<_>>>()?;
            let result = this.io_call(sys, &args)?;
            let interrupted = this.io_cmp(IntPredicate::EQ, result, this.io_const(-4))?;
            let spent = this.io_get(attempts)?;
            let has_budget = this.io_cmp(
                IntPredicate::ULT,
                spent,
                this.i64_type.const_int(IO_EINTR_RETRIES, false),
            )?;
            let go_again = this.io_and(interrupted, has_budget)?;
            this.io_branch(go_again, retry, done)?;
            this.builder.position_at_end(retry);
            let next = this.io_add(spent, this.io_const(1))?;
            this.io_set(attempts, next)?;
            this.io_jump(again)?;
            this.builder.position_at_end(done);
            this.io_ret(result)
        })
    }

    fn io_retry(&mut self) -> Result<FunctionValue<'ctx>> {
        let sys = self.io_syscall_helper()?;
        self.io_retry_helper("__ldx_io_retry", sys)
    }

    fn io_retry4(&mut self) -> Result<FunctionValue<'ctx>> {
        let sys = self.io_syscall4_helper()?;
        self.io_retry_helper("__ldx_io_retry4", sys)
    }

    /// IO-6 errno mapping for a negative syscall result: `-(tag + 1)`.
    fn io_errno_code(&self, result: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        let is = |value: i64| self.io_cmp(IntPredicate::EQ, result, self.io_const(value));
        let permission = self.io_or(is(-13)?, is(-1)?)?;
        let mut code = self.io_const(io_code(IO_TAG_OTHER));
        code = self.io_select(is(-4)?, self.io_const(io_code(IO_TAG_INTERRUPTED)), code)?;
        code = self.io_select(
            permission,
            self.io_const(io_code(IO_TAG_PERMISSION_DENIED)),
            code,
        )?;
        self.io_select(is(-2)?, self.io_const(io_code(IO_TAG_NOT_FOUND)), code)
    }

    /// `write_all(fd, addr, len)`: continue short writes until every byte is
    /// written (progress is not counted against the `EINTR` bound).
    fn io_write_all_helper(
        &mut self,
        name: &str,
        retry: FunctionValue<'ctx>,
    ) -> Result<FunctionValue<'ctx>> {
        self.io_helper(name, 3, |this, function| {
            let fd = Self::io_param(function, 0)?;
            let addr = Self::io_param(function, 1)?;
            let len = Self::io_param(function, 2)?;
            let written = this.io_slot(0)?;
            let head = this.context.append_basic_block(function, "head");
            let step = this.context.append_basic_block(function, "step");
            let failed = this.context.append_basic_block(function, "failed");
            let advance = this.context.append_basic_block(function, "advance");
            let done = this.context.append_basic_block(function, "done");
            this.io_jump(head)?;
            this.builder.position_at_end(head);
            let off = this.io_get(written)?;
            let more = this.io_cmp(IntPredicate::ULT, off, len)?;
            this.io_branch(more, step, done)?;
            this.builder.position_at_end(step);
            let at = this.io_add(addr, off)?;
            let left = this.io_sub(len, off)?;
            let result = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_WRITE, false),
                    fd,
                    at,
                    left,
                ],
            )?;
            let bad = this.io_cmp(IntPredicate::SLE, result, this.io_const(0))?;
            this.io_branch(bad, failed, advance)?;
            this.builder.position_at_end(failed);
            // A zero-byte write of a non-empty range cannot make progress.
            let negative = this.io_cmp(IntPredicate::SLT, result, this.io_const(0))?;
            let code = this.io_select(
                negative,
                this.io_errno_code(result)?,
                this.io_const(io_code(IO_TAG_OTHER)),
            )?;
            this.io_ret(code)?;
            this.builder.position_at_end(advance);
            let next = this.io_add(off, result)?;
            this.io_set(written, next)?;
            this.io_jump(head)?;
            this.builder.position_at_end(done);
            this.io_ret(len)
        })
    }

    fn io_write_all(&mut self) -> Result<FunctionValue<'ctx>> {
        let retry = self.io_retry()?;
        self.io_write_all_helper("__ldx_io_write_all", retry)
    }

    /// IO-7: build the NUL-terminated path in stack scratch, reject a NUL byte
    /// or an over-long path with `Other` before any syscall, then `open`.
    fn io_open_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        let retry = self.io_retry()?;
        self.io_helper("__ldx_io_open", 4, |this, function| {
            let path = Self::io_param(function, 0)?;
            let len = Self::io_param(function, 1)?;
            let flags = Self::io_param(function, 2)?;
            let mode = Self::io_param(function, 3)?;
            let scratch = this
                .builder
                .build_alloca(
                    this.context.i8_type().array_type(IO_PATH_SCRATCH as u32),
                    "io_path",
                )
                .context("io path scratch")?;
            let scratch_addr = this
                .builder
                .build_ptr_to_int(scratch, this.i64_type, "io_path_addr")
                .context("io path address")?;
            let index = this.io_slot(0)?;
            let reject = this.context.append_basic_block(function, "reject");
            let scan = this.context.append_basic_block(function, "scan");
            let copy = this.context.append_basic_block(function, "copy");
            let advance = this.context.append_basic_block(function, "advance");
            let terminate = this.context.append_basic_block(function, "terminate");
            let too_long = this.io_cmp(
                IntPredicate::UGE,
                len,
                this.i64_type.const_int(IO_PATH_SCRATCH, false),
            )?;
            this.io_branch(too_long, reject, scan)?;
            this.builder.position_at_end(reject);
            this.io_ret(this.io_const(io_code(IO_TAG_OTHER)))?;
            this.builder.position_at_end(scan);
            let i = this.io_get(index)?;
            let more = this.io_cmp(IntPredicate::ULT, i, len)?;
            this.io_branch(more, copy, terminate)?;
            this.builder.position_at_end(copy);
            let byte = this.io_load_byte(path, i)?;
            let is_nul = this.io_cmp(IntPredicate::EQ, byte, this.io_const(0))?;
            let narrow = this
                .builder
                .build_int_truncate(byte, this.context.i8_type(), "io_path_byte")
                .context("io path byte narrow")?;
            this.builder
                .build_store(this.byte_at(scratch, i)?, narrow)
                .context("io path byte store")?;
            this.io_branch(is_nul, reject, advance)?;
            this.builder.position_at_end(advance);
            let next = this.io_add(i, this.io_const(1))?;
            this.io_set(index, next)?;
            this.io_jump(scan)?;
            this.builder.position_at_end(terminate);
            this.builder
                .build_store(
                    this.byte_at(scratch, len)?,
                    this.context.i8_type().const_zero(),
                )
                .context("io path terminator")?;
            let result = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_OPEN, false),
                    scratch_addr,
                    flags,
                    mode,
                ],
            )?;
            let failed = this.io_cmp(IntPredicate::SLT, result, this.io_const(0))?;
            let code = this.io_errno_code(result)?;
            let value = this.io_select(failed, code, result)?;
            this.io_ret(value)
        })
    }

    /// `close(fd)`: not retried, result ignored (IO-6).
    fn io_close(&mut self, fd: IntValue<'ctx>) -> Result<()> {
        let sys = self.io_syscall_helper()?;
        self.io_call(
            sys,
            &[
                self.i64_type.const_int(LINUX_X86_64_SYS_CLOSE, false),
                fd,
                self.io_const(0),
                self.io_const(0),
            ],
        )?;
        Ok(())
    }

    /// IO-5 validator: `1` when `[addr, addr + len)` is well-formed UTF-8
    /// (no overlong forms, no surrogates, nothing above U+10FFFF), else `0`.
    fn io_utf8_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        self.io_helper("__ldx_io_utf8_valid", 2, |this, function| {
            let addr = Self::io_param(function, 0)?;
            let len = Self::io_param(function, 1)?;
            let index = this.io_slot(0)?;
            let head = this.context.append_basic_block(function, "head");
            let lead = this.context.append_basic_block(function, "lead");
            let multi = this.context.append_basic_block(function, "multi");
            let ascii = this.context.append_basic_block(function, "ascii");
            let check = this.context.append_basic_block(function, "check");
            let invalid = this.context.append_basic_block(function, "invalid");
            let valid = this.context.append_basic_block(function, "valid");
            this.io_jump(head)?;
            this.builder.position_at_end(head);
            let i = this.io_get(index)?;
            let more = this.io_cmp(IntPredicate::ULT, i, len)?;
            this.io_branch(more, lead, valid)?;
            this.builder.position_at_end(lead);
            let b0 = this.io_load_byte(addr, i)?;
            let is_ascii = this.io_cmp(IntPredicate::ULT, b0, this.io_const(0x80))?;
            this.io_branch(is_ascii, ascii, multi)?;
            this.builder.position_at_end(ascii);
            let next = this.io_add(i, this.io_const(1))?;
            this.io_set(index, next)?;
            this.io_jump(head)?;

            this.builder.position_at_end(multi);
            let in_range = |lo: i64, hi: i64, value: IntValue<'ctx>| -> Result<IntValue<'ctx>> {
                this.io_and(
                    this.io_cmp(IntPredicate::UGE, value, this.io_const(lo))?,
                    this.io_cmp(IntPredicate::ULE, value, this.io_const(hi))?,
                )
            };
            let eq = |value: i64| this.io_cmp(IntPredicate::EQ, b0, this.io_const(value));
            let two = in_range(0xC2, 0xDF, b0)?;
            let e0 = eq(0xE0)?;
            let ed = eq(0xED)?;
            let three = in_range(0xE0, 0xEF, b0)?;
            let f0 = eq(0xF0)?;
            let f4 = eq(0xF4)?;
            let four = in_range(0xF0, 0xF4, b0)?;
            let mut need = this.io_const(0);
            need = this.io_select(two, this.io_const(1), need)?;
            need = this.io_select(three, this.io_const(2), need)?;
            need = this.io_select(four, this.io_const(3), need)?;
            let lo = this.io_select(
                e0,
                this.io_const(0xA0),
                this.io_select(f0, this.io_const(0x90), this.io_const(0x80))?,
            )?;
            let hi = this.io_select(
                ed,
                this.io_const(0x9F),
                this.io_select(f4, this.io_const(0x8F), this.io_const(0xBF))?,
            )?;
            let has_need = this.io_cmp(IntPredicate::UGT, need, this.io_const(0))?;
            let end = this.io_add(i, need)?;
            let fits = this.io_cmp(IntPredicate::ULT, end, len)?;
            let sized = this.io_and(has_need, fits)?;
            this.io_branch(sized, check, invalid)?;

            this.builder.position_at_end(check);
            let b1 = this.io_load_byte(addr, this.io_add(i, this.io_const(1))?)?;
            let ok1 = this.io_and(
                this.io_cmp(IntPredicate::UGE, b1, lo)?,
                this.io_cmp(IntPredicate::ULE, b1, hi)?,
            )?;
            // Continuation bytes 2 and 3 are read at `i + 1` when not needed,
            // which is inside the buffer, so no read ever leaves `len`.
            let mut all = ok1;
            for position in [2i64, 3] {
                let needed = this.io_cmp(IntPredicate::UGE, need, this.io_const(position))?;
                let at = this.io_select(
                    needed,
                    this.io_add(i, this.io_const(position))?,
                    this.io_add(i, this.io_const(1))?,
                )?;
                let byte = this.io_load_byte(addr, at)?;
                let continuation = in_range(0x80, 0xBF, byte)?;
                let not_needed = this.io_cmp(IntPredicate::ULT, need, this.io_const(position))?;
                all = this.io_and(all, this.io_or(not_needed, continuation)?)?;
            }
            let after = this.io_add(end, this.io_const(1))?;
            this.io_set(index, after)?;
            this.io_branch(all, head, invalid)?;

            this.builder.position_at_end(invalid);
            this.io_ret(this.io_const(0))?;
            this.builder.position_at_end(valid);
            this.io_ret(this.io_const(1))
        })
    }

    /// `file_read_text`: open, read up to `cap` bytes, use one scratch byte to
    /// detect byte `cap + 1` (`TooLarge` takes precedence), close on every
    /// path, then validate the bytes (IO-3, IO-5, D15).
    fn io_file_read_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        let open = self.io_open_helper()?;
        let retry = self.io_retry()?;
        let utf8 = self.io_utf8_helper()?;
        self.io_helper("__ldx_io_file_read", 4, |this, function| {
            let path = Self::io_param(function, 0)?;
            let path_len = Self::io_param(function, 1)?;
            let buf = Self::io_param(function, 2)?;
            let cap = Self::io_param(function, 3)?;
            let fd = this.io_call(open, &[path, path_len, this.io_const(0), this.io_const(0)])?;
            let opened = this.context.append_basic_block(function, "opened");
            let open_failed = this.context.append_basic_block(function, "open_failed");
            let opened_ok = this.io_cmp(IntPredicate::SGE, fd, this.io_const(0))?;
            this.io_branch(opened_ok, opened, open_failed)?;
            this.builder.position_at_end(open_failed);
            this.io_ret(fd)?;
            this.builder.position_at_end(opened);
            let total = this.io_slot(0)?;
            let failure = this.io_slot(0)?;
            let probe = this
                .builder
                .build_alloca(this.context.i8_type(), "io_probe")
                .context("io probe")?;
            let probe_addr = this
                .builder
                .build_ptr_to_int(probe, this.i64_type, "io_probe_addr")
                .context("io probe address")?;
            let head = this.context.append_basic_block(function, "head");
            let fill = this.context.append_basic_block(function, "fill");
            let fill_checked = this.context.append_basic_block(function, "fill_checked");
            let fill_more = this.context.append_basic_block(function, "fill_more");
            let full = this.context.append_basic_block(function, "full");
            let full_checked = this.context.append_basic_block(function, "full_checked");
            let too_large = this.context.append_basic_block(function, "too_large");
            let done = this.context.append_basic_block(function, "done");
            let fail = this.context.append_basic_block(function, "fail");
            let read_failed = this.context.append_basic_block(function, "read_failed");
            let probe_failed = this.context.append_basic_block(function, "probe_failed");
            this.io_jump(head)?;
            this.builder.position_at_end(head);
            let have = this.io_get(total)?;
            let room = this.io_cmp(IntPredicate::ULT, have, cap)?;
            this.io_branch(room, fill, full)?;

            this.builder.position_at_end(fill);
            let at = this.io_add(buf, have)?;
            let left = this.io_sub(cap, have)?;
            let read = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_READ, false),
                    fd,
                    at,
                    left,
                ],
            )?;
            let negative = this.io_cmp(IntPredicate::SLT, read, this.io_const(0))?;
            this.io_branch(negative, read_failed, fill_checked)?;
            this.builder.position_at_end(read_failed);
            this.io_set(failure, this.io_errno_code(read)?)?;
            this.io_jump(fail)?;
            this.builder.position_at_end(fill_checked);
            let end_of_file = this.io_cmp(IntPredicate::EQ, read, this.io_const(0))?;
            this.io_branch(end_of_file, done, fill_more)?;
            this.builder.position_at_end(fill_more);
            let grown = this.io_add(have, read)?;
            this.io_set(total, grown)?;
            this.io_jump(head)?;

            this.builder.position_at_end(full);
            let extra = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_READ, false),
                    fd,
                    probe_addr,
                    this.io_const(1),
                ],
            )?;
            let probe_negative = this.io_cmp(IntPredicate::SLT, extra, this.io_const(0))?;
            this.io_branch(probe_negative, probe_failed, full_checked)?;
            this.builder.position_at_end(probe_failed);
            this.io_set(failure, this.io_errno_code(extra)?)?;
            this.io_jump(fail)?;
            this.builder.position_at_end(full_checked);
            let more_data = this.io_cmp(IntPredicate::SGT, extra, this.io_const(0))?;
            this.io_branch(more_data, too_large, done)?;
            this.builder.position_at_end(too_large);
            this.io_set(failure, this.io_const(io_code(IO_TAG_TOO_LARGE)))?;
            this.io_jump(fail)?;

            this.builder.position_at_end(fail);
            this.io_close(fd)?;
            this.io_ret(this.io_get(failure)?)?;

            this.builder.position_at_end(done);
            this.io_close(fd)?;
            let count = this.io_get(total)?;
            let well_formed = this.io_call(utf8, &[buf, count])?;
            let good = this.io_cmp(IntPredicate::NE, well_formed, this.io_const(0))?;
            let value = this.io_select(good, count, this.io_const(io_code(IO_TAG_INVALID_UTF8)))?;
            this.io_ret(value)
        })
    }

    fn io_not(&self, value: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        self.builder.build_not(value, "io_not").context("io not")
    }

    /// IO-9 scanner over `[addr, addr + len)`: `-1` when an invalid UTF-8
    /// sequence lies inside the bytes, else `2 * prefix + cut`, where `prefix`
    /// is the length of the leading complete scalars and `cut` is `1` when a
    /// well-formed but unfinished scalar starts at `prefix` and the bytes end
    /// before it completes. Never reads outside `[addr, addr + len)`.
    fn io_utf8_prefix_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        self.io_helper("__ldx_io_utf8_prefix", 2, |this, function| {
            let addr = Self::io_param(function, 0)?;
            let len = Self::io_param(function, 1)?;
            let index = this.io_slot(0)?;
            let head = this.context.append_basic_block(function, "head");
            let lead = this.context.append_basic_block(function, "lead");
            let multi = this.context.append_basic_block(function, "multi");
            let ascii = this.context.append_basic_block(function, "ascii");
            let whole = this.context.append_basic_block(function, "whole");
            let invalid = this.context.append_basic_block(function, "invalid");
            let clean = this.context.append_basic_block(function, "clean");
            let cut = this.context.append_basic_block(function, "cut");
            this.io_jump(head)?;
            this.builder.position_at_end(head);
            let i = this.io_get(index)?;
            let more = this.io_cmp(IntPredicate::ULT, i, len)?;
            this.io_branch(more, lead, clean)?;
            this.builder.position_at_end(lead);
            let b0 = this.io_load_byte(addr, i)?;
            let is_ascii = this.io_cmp(IntPredicate::ULT, b0, this.io_const(0x80))?;
            this.io_branch(is_ascii, ascii, multi)?;
            this.builder.position_at_end(ascii);
            let next = this.io_add(i, this.io_const(1))?;
            this.io_set(index, next)?;
            this.io_jump(head)?;

            this.builder.position_at_end(multi);
            let eq = |value: i64| this.io_cmp(IntPredicate::EQ, b0, this.io_const(value));
            let two = this.io_range(b0, 0xC2, 0xDF)?;
            let e0 = eq(0xE0)?;
            let ed = eq(0xED)?;
            let three = this.io_range(b0, 0xE0, 0xEF)?;
            let f0 = eq(0xF0)?;
            let f4 = eq(0xF4)?;
            let four = this.io_range(b0, 0xF0, 0xF4)?;
            let mut need = this.io_const(0);
            need = this.io_select(two, this.io_const(1), need)?;
            need = this.io_select(three, this.io_const(2), need)?;
            need = this.io_select(four, this.io_const(3), need)?;
            let lo = this.io_select(
                e0,
                this.io_const(0xA0),
                this.io_select(f0, this.io_const(0x90), this.io_const(0x80))?,
            )?;
            let hi = this.io_select(
                ed,
                this.io_const(0x9F),
                this.io_select(f4, this.io_const(0x8F), this.io_const(0xBF))?,
            )?;
            // An invalid lead byte, or any required continuation byte that is
            // present and out of range, is invalid. A required byte past the
            // end is the cut case; its index is never read (it falls back to `i`).
            let no_need = this.io_cmp(IntPredicate::EQ, need, this.io_const(0))?;
            let mut bad = no_need;
            for position in [1i64, 2, 3] {
                let step = this.io_const(position);
                let needed = this.io_cmp(IntPredicate::UGE, need, step)?;
                let at = this.io_add(i, step)?;
                let present = this.io_and(needed, this.io_cmp(IntPredicate::ULT, at, len)?)?;
                let byte = this.io_load_byte(addr, this.io_select(present, at, i)?)?;
                let (floor, ceiling) = if position == 1 {
                    (lo, hi)
                } else {
                    (this.io_const(0x80), this.io_const(0xBF))
                };
                let in_range = this.io_and(
                    this.io_cmp(IntPredicate::UGE, byte, floor)?,
                    this.io_cmp(IntPredicate::ULE, byte, ceiling)?,
                )?;
                let wrong = this.io_and(present, this.io_not(in_range)?)?;
                bad = this.io_or(bad, wrong)?;
            }
            this.io_branch(bad, invalid, whole)?;

            this.builder.position_at_end(whole);
            let end = this.io_add(i, need)?;
            let complete = this.io_cmp(IntPredicate::ULT, end, len)?;
            let after = this.io_add(end, this.io_const(1))?;
            this.io_set(index, after)?;
            this.io_branch(complete, head, cut)?;

            this.builder.position_at_end(invalid);
            this.io_ret(this.io_const(-1))?;
            this.builder.position_at_end(clean);
            let done = this.io_get(index)?;
            this.io_ret(this.io_add(done, done)?)?;
            this.builder.position_at_end(cut);
            this.io_ret(this.io_add(this.io_add(i, i)?, this.io_const(1))?)
        })
    }

    fn io_range(&self, value: IntValue<'ctx>, lo: i64, hi: i64) -> Result<IntValue<'ctx>> {
        self.io_and(
            self.io_cmp(IntPredicate::UGE, value, self.io_const(lo))?,
            self.io_cmp(IntPredicate::ULE, value, self.io_const(hi))?,
        )
    }

    /// `file_read_at(path, offset, buf)`: a negative offset is `Other` before
    /// any syscall; then `open`, `pread64` until `cap` bytes or EOF, `close`.
    /// The result is the longest prefix of whole scalars (A28-2 section 2).
    fn io_file_read_at_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        let open = self.io_open_helper()?;
        let retry = self.io_retry4()?;
        let scan = self.io_utf8_prefix_helper()?;
        self.io_helper("__ldx_io_file_read_at", 5, |this, function| {
            let path = Self::io_param(function, 0)?;
            let path_len = Self::io_param(function, 1)?;
            let offset = Self::io_param(function, 2)?;
            let buf = Self::io_param(function, 3)?;
            let cap = Self::io_param(function, 4)?;
            let negative_offset = this.context.append_basic_block(function, "negative_offset");
            let start = this.context.append_basic_block(function, "start");
            let negative = this.io_cmp(IntPredicate::SLT, offset, this.io_const(0))?;
            this.io_branch(negative, negative_offset, start)?;
            this.builder.position_at_end(negative_offset);
            this.io_ret(this.io_const(io_code(IO_TAG_OTHER)))?;
            this.builder.position_at_end(start);
            let fd = this.io_call(open, &[path, path_len, this.io_const(0), this.io_const(0)])?;
            let opened = this.context.append_basic_block(function, "opened");
            let open_failed = this.context.append_basic_block(function, "open_failed");
            let opened_ok = this.io_cmp(IntPredicate::SGE, fd, this.io_const(0))?;
            this.io_branch(opened_ok, opened, open_failed)?;
            this.builder.position_at_end(open_failed);
            this.io_ret(fd)?;
            this.builder.position_at_end(opened);
            let total = this.io_slot(0)?;
            let probe = this
                .builder
                .build_alloca(this.context.i8_type(), "io_probe")
                .context("io probe")?;
            let probe_addr = this
                .builder
                .build_ptr_to_int(probe, this.i64_type, "io_probe_addr")
                .context("io probe address")?;
            let head = this.context.append_basic_block(function, "head");
            let fill = this.context.append_basic_block(function, "fill");
            let fill_checked = this.context.append_basic_block(function, "fill_checked");
            let fill_more = this.context.append_basic_block(function, "fill_more");
            let read_failed = this.context.append_basic_block(function, "read_failed");
            let scanned = this.context.append_basic_block(function, "scanned");
            let invalid = this.context.append_basic_block(function, "invalid");
            let sound = this.context.append_basic_block(function, "sound");
            let unfinished = this.context.append_basic_block(function, "unfinished");
            let probe_more = this.context.append_basic_block(function, "probe_more");
            let probe_failed = this.context.append_basic_block(function, "probe_failed");
            let probe_checked = this.context.append_basic_block(function, "probe_checked");
            let at_eof = this.context.append_basic_block(function, "at_eof");
            let more_file = this.context.append_basic_block(function, "more_file");
            let whole = this.context.append_basic_block(function, "whole");
            this.io_jump(head)?;
            this.builder.position_at_end(head);
            let have = this.io_get(total)?;
            let room = this.io_cmp(IntPredicate::ULT, have, cap)?;
            this.io_branch(room, fill, scanned)?;

            this.builder.position_at_end(fill);
            let at = this.io_add(buf, have)?;
            let left = this.io_sub(cap, have)?;
            let from = this.io_add(offset, have)?;
            let read = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_PREAD64, false),
                    fd,
                    at,
                    left,
                    from,
                ],
            )?;
            let read_negative = this.io_cmp(IntPredicate::SLT, read, this.io_const(0))?;
            this.io_branch(read_negative, read_failed, fill_checked)?;
            this.builder.position_at_end(read_failed);
            this.io_close(fd)?;
            this.io_ret(this.io_errno_code(read)?)?;
            this.builder.position_at_end(fill_checked);
            let read_eof = this.io_cmp(IntPredicate::EQ, read, this.io_const(0))?;
            this.io_branch(read_eof, scanned, fill_more)?;
            this.builder.position_at_end(fill_more);
            let grown = this.io_add(have, read)?;
            this.io_set(total, grown)?;
            this.io_jump(head)?;

            // `total < cap` here means the file ended inside the window.
            this.builder.position_at_end(scanned);
            let count = this.io_get(total)?;
            let verdict = this.io_call(scan, &[buf, count])?;
            // An empty window with room is plain EOF: `Ok(0)`. With no room
            // (`cap == 0`) data may remain, so it takes the unfinished path.
            let empty_eof = this.io_and(
                this.io_cmp(IntPredicate::EQ, count, this.io_const(0))?,
                this.io_cmp(IntPredicate::UGT, cap, this.io_const(0))?,
            )?;
            let no_room = this.io_cmp(IntPredicate::EQ, cap, this.io_const(0))?;
            let verdict = this.io_select(no_room, this.io_const(1), verdict)?;
            let bad = this.io_cmp(IntPredicate::SLT, verdict, this.io_const(0))?;
            let prefix = this
                .builder
                .build_right_shift(verdict, this.io_const(1), true, "io_prefix")
                .context("io prefix")?;
            let cut = this.io_and(
                this.io_cmp(
                    IntPredicate::EQ,
                    this.io_and(verdict, this.io_const(1))?,
                    this.io_const(1),
                )?,
                this.io_not(bad)?,
            )?;
            let routed = this.context.append_basic_block(function, "routed");
            this.io_branch(empty_eof, whole, routed)?;
            this.builder.position_at_end(routed);
            this.io_branch(bad, invalid, sound)?;
            this.builder.position_at_end(sound);
            this.io_branch(cut, unfinished, whole)?;

            this.builder.position_at_end(invalid);
            this.io_close(fd)?;
            this.io_ret(this.io_const(io_code(IO_TAG_INVALID_UTF8)))?;
            this.builder.position_at_end(whole);
            this.io_close(fd)?;
            let whole_len = this.io_select(empty_eof, this.io_const(0), prefix)?;
            this.io_ret(whole_len)?;

            // A scalar is unfinished at the end of the window: EOF makes it
            // invalid, the buffer end does not. One byte probe tells them apart.
            this.builder.position_at_end(unfinished);
            let full = this.io_cmp(IntPredicate::UGE, count, cap)?;
            this.io_branch(full, probe_more, at_eof)?;
            this.builder.position_at_end(probe_more);
            let beyond = this.io_add(offset, cap)?;
            let extra = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_PREAD64, false),
                    fd,
                    probe_addr,
                    this.io_const(1),
                    beyond,
                ],
            )?;
            let probe_negative = this.io_cmp(IntPredicate::SLT, extra, this.io_const(0))?;
            this.io_branch(probe_negative, probe_failed, probe_checked)?;
            this.builder.position_at_end(probe_failed);
            this.io_close(fd)?;
            this.io_ret(this.io_errno_code(extra)?)?;
            this.builder.position_at_end(probe_checked);
            let more_data = this.io_cmp(IntPredicate::SGT, extra, this.io_const(0))?;
            this.io_branch(more_data, more_file, at_eof)?;

            this.builder.position_at_end(at_eof);
            this.io_close(fd)?;
            // `count == 0` here only for `cap == 0` and no data at all: `Ok(0)`.
            let nothing = this.io_cmp(IntPredicate::EQ, count, this.io_const(0))?;
            this.io_ret(this.io_select(
                nothing,
                this.io_const(0),
                this.io_const(io_code(IO_TAG_INVALID_UTF8)),
            )?)?;
            this.builder.position_at_end(more_file);
            this.io_close(fd)?;
            let none_fit = this.io_cmp(IntPredicate::EQ, prefix, this.io_const(0))?;
            this.io_ret(this.io_select(
                none_fit,
                this.io_const(io_code(IO_TAG_TOO_LARGE)),
                prefix,
            )?)
        })
    }

    /// `file_write_text`: create or truncate (0644), write every byte, close.
    fn io_file_write_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        let open = self.io_open_helper()?;
        let write_all = self.io_write_all()?;
        self.io_helper("__ldx_io_file_write", 4, |this, function| {
            let path = Self::io_param(function, 0)?;
            let path_len = Self::io_param(function, 1)?;
            let addr = Self::io_param(function, 2)?;
            let len = Self::io_param(function, 3)?;
            let fd = this.io_call(
                open,
                &[
                    path,
                    path_len,
                    this.i64_type.const_int(IO_OPEN_WRITE_FLAGS, false),
                    this.i64_type.const_int(IO_OPEN_WRITE_MODE, false),
                ],
            )?;
            let opened = this.context.append_basic_block(function, "opened");
            let open_failed = this.context.append_basic_block(function, "open_failed");
            let opened_ok = this.io_cmp(IntPredicate::SGE, fd, this.io_const(0))?;
            this.io_branch(opened_ok, opened, open_failed)?;
            this.builder.position_at_end(open_failed);
            this.io_ret(fd)?;
            this.builder.position_at_end(opened);
            let result = this.io_call(write_all, &[fd, addr, len])?;
            this.io_close(fd)?;
            this.io_ret(result)
        })
    }

    /// `file_exists`: `1` iff `open` for read succeeds (then closes), else `0`.
    fn io_file_exists_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        let open = self.io_open_helper()?;
        self.io_helper("__ldx_io_file_exists", 2, |this, function| {
            let path = Self::io_param(function, 0)?;
            let path_len = Self::io_param(function, 1)?;
            let fd = this.io_call(open, &[path, path_len, this.io_const(0), this.io_const(0)])?;
            let opened = this.context.append_basic_block(function, "opened");
            let missing = this.context.append_basic_block(function, "missing");
            let opened_ok = this.io_cmp(IntPredicate::SGE, fd, this.io_const(0))?;
            this.io_branch(opened_ok, opened, missing)?;
            this.builder.position_at_end(missing);
            this.io_ret(this.io_const(0))?;
            this.builder.position_at_end(opened);
            this.io_close(fd)?;
            this.io_ret(this.io_const(1))
        })
    }

    /// `stdin_read_line`: one-byte reads, so nothing past the line and its
    /// newline is consumed. EOF with no byte read is `EndOfInput`; a final
    /// line without a newline is a line; byte `cap + 1` is `TooLarge`.
    fn io_stdin_line_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        let retry = self.io_retry()?;
        let utf8 = self.io_utf8_helper()?;
        self.io_helper("__ldx_io_stdin_line", 2, |this, function| {
            let buf = Self::io_param(function, 0)?;
            let cap = Self::io_param(function, 1)?;
            let total = this.io_slot(0)?;
            let seen = this.io_slot(0)?;
            let probe = this
                .builder
                .build_alloca(this.context.i8_type(), "io_probe")
                .context("io probe")?;
            let probe_addr = this
                .builder
                .build_ptr_to_int(probe, this.i64_type, "io_probe_addr")
                .context("io probe address")?;
            let head = this.context.append_basic_block(function, "head");
            let failed = this.context.append_basic_block(function, "failed");
            let got = this.context.append_basic_block(function, "got");
            let eof = this.context.append_basic_block(function, "eof");
            let eof_empty = this.context.append_basic_block(function, "eof_empty");
            let data = this.context.append_basic_block(function, "data");
            let store = this.context.append_basic_block(function, "store");
            let too_large = this.context.append_basic_block(function, "too_large");
            let done = this.context.append_basic_block(function, "done");
            this.io_jump(head)?;
            this.builder.position_at_end(head);
            let read = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_READ, false),
                    this.io_const(0),
                    probe_addr,
                    this.io_const(1),
                ],
            )?;
            let negative = this.io_cmp(IntPredicate::SLT, read, this.io_const(0))?;
            this.io_branch(negative, failed, got)?;
            this.builder.position_at_end(failed);
            this.io_ret(this.io_errno_code(read)?)?;
            this.builder.position_at_end(got);
            let at_eof = this.io_cmp(IntPredicate::EQ, read, this.io_const(0))?;
            this.io_branch(at_eof, eof, data)?;
            this.builder.position_at_end(eof);
            let nothing = this.io_cmp(IntPredicate::EQ, this.io_get(seen)?, this.io_const(0))?;
            this.io_branch(nothing, eof_empty, done)?;
            this.builder.position_at_end(eof_empty);
            this.io_ret(this.io_const(io_code(IO_TAG_END_OF_INPUT)))?;
            this.builder.position_at_end(data);
            this.io_set(seen, this.io_const(1))?;
            let byte = this.io_load_byte(probe_addr, this.io_const(0))?;
            let newline = this.io_cmp(IntPredicate::EQ, byte, this.io_const(10))?;
            let take = this.context.append_basic_block(function, "take");
            this.io_branch(newline, done, take)?;
            this.builder.position_at_end(take);
            let have = this.io_get(total)?;
            let room = this.io_cmp(IntPredicate::ULT, have, cap)?;
            this.io_branch(room, store, too_large)?;
            // IO-8 (A28-2): discard the rest of the line, newline included (or
            // up to EOF), so the next call starts at the following line.
            this.builder.position_at_end(too_large);
            let drain = this.context.append_basic_block(function, "drain");
            let drain_checked = this.context.append_basic_block(function, "drain_checked");
            let drain_data = this.context.append_basic_block(function, "drain_data");
            let drain_failed = this.context.append_basic_block(function, "drain_failed");
            let drained = this.context.append_basic_block(function, "drained");
            this.io_jump(drain)?;
            this.builder.position_at_end(drain);
            let skipped = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_READ, false),
                    this.io_const(0),
                    probe_addr,
                    this.io_const(1),
                ],
            )?;
            let drain_negative = this.io_cmp(IntPredicate::SLT, skipped, this.io_const(0))?;
            this.io_branch(drain_negative, drain_failed, drain_checked)?;
            this.builder.position_at_end(drain_failed);
            this.io_ret(this.io_errno_code(skipped)?)?;
            this.builder.position_at_end(drain_checked);
            let drain_eof = this.io_cmp(IntPredicate::EQ, skipped, this.io_const(0))?;
            this.io_branch(drain_eof, drained, drain_data)?;
            this.builder.position_at_end(drain_data);
            let dropped = this.io_load_byte(probe_addr, this.io_const(0))?;
            let drain_newline = this.io_cmp(IntPredicate::EQ, dropped, this.io_const(10))?;
            this.io_branch(drain_newline, drained, drain)?;
            this.builder.position_at_end(drained);
            this.io_ret(this.io_const(io_code(IO_TAG_TOO_LARGE)))?;
            this.builder.position_at_end(store);
            let narrow = this
                .builder
                .build_int_truncate(byte, this.context.i8_type(), "io_line_byte")
                .context("io line byte narrow")?;
            let base = this.io_byte_ptr(buf)?;
            this.builder
                .build_store(this.byte_at(base, have)?, narrow)
                .context("io line byte store")?;
            let grown = this.io_add(have, this.io_const(1))?;
            this.io_set(total, grown)?;
            this.io_jump(head)?;
            this.builder.position_at_end(done);
            let count = this.io_get(total)?;
            let well_formed = this.io_call(utf8, &[buf, count])?;
            let good = this.io_cmp(IntPredicate::NE, well_formed, this.io_const(0))?;
            let value = this.io_select(good, count, this.io_const(io_code(IO_TAG_INVALID_UTF8)))?;
            this.io_ret(value)
        })
    }

    /// Address and byte length of a read-only text argument: a string literal
    /// (copied to stack bytes) or an owned text value.
    fn emit_io_text_source(
        &mut self,
        arg: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<(IntValue<'ctx>, IntValue<'ctx>)> {
        if let Some(bytes) = Self::string_literal_bytes(arg) {
            let slot = self.create_entry_alloca_typed(
                func,
                "io_literal",
                self.context
                    .i8_type()
                    .array_type(bytes.len().max(1) as u32)
                    .into(),
            );
            self.emit_literal_bytes(slot, self.i64_type.const_zero(), bytes)?;
            let addr = self
                .builder
                .build_ptr_to_int(slot, self.i64_type, "io_literal_addr")
                .context("io literal address")?;
            return Ok((addr, self.i64_type.const_int(bytes.len() as u64, false)));
        }
        let capacity = self.text_capacity_of(arg.ty.id).ok_or_else(|| {
            anyhow!("[IoIntrinsic] text argument is not owned text at LLVM entry")
        })?;
        let int = self.emit_hir_expr(arg, func)?;
        let text = self.text_ptr_from_int(int, capacity)?;
        let len = self.load_text_len(text, capacity)?;
        let bytes = self.text_bytes_ptr(text, capacity)?;
        let addr = self
            .builder
            .build_ptr_to_int(bytes, self.i64_type, "io_text_addr")
            .context("io text address")?;
        Ok((addr, len))
    }

    /// Build the `Result<I64, IoError>` value for a helper return `r`
    /// (`n >= 0` is `Ok(n)`, `-(tag + 1)` is `Err(tag)`), as the monomorphizer's
    /// instance struct `{ tag, Ok payload, Err payload }`.
    fn emit_io_result(
        &mut self,
        result: IntValue<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let layout = self
            .types
            .as_ref()
            .and_then(|t| {
                t.find_struct_by_name(crate::hir::IO_RESULT_INSTANCE)
                    .map(|(_, l)| l.clone())
            })
            .ok_or_else(|| {
                anyhow!("[IoIntrinsic] Result<I64, IoError> instance missing at LLVM entry")
            })?;
        if layout.fields.len() != 3 {
            return Err(anyhow!(
                "[IoIntrinsic] Result<I64, IoError> layout is not tag + two payloads"
            ));
        }
        let mut field_llvm: Vec<BasicTypeEnum<'ctx>> = Vec::with_capacity(3);
        for field in &layout.fields {
            field_llvm.push(self.aggregate_field_llvm(crate::types::TypeRef { id: field.ty })?);
        }
        let struct_type = self.context.struct_type(&field_llvm, false);
        let slot = self.create_entry_alloca_typed(func, "io_result", struct_type.into());
        let failed = self.io_cmp(IntPredicate::SLT, result, self.io_const(0))?;
        let zero = self.io_const(0);
        let tag = self.io_select(failed, self.io_const(1), zero)?;
        let ok = self.io_select(failed, zero, result)?;
        let variant = self.io_sub(self.io_const(-1), result)?;
        let err = self.io_select(failed, variant, zero)?;
        for (index, value) in [tag, ok, err].into_iter().enumerate() {
            let field_ref = crate::types::TypeRef {
                id: layout.fields[index].ty,
            };
            let wrapped = self.wrap_to_width(value, field_ref)?;
            let narrowed = self.narrow_for_storage(wrapped, field_ref)?;
            let field = self
                .builder
                .build_struct_gep(struct_type, slot, index as u32, "io_result_field")
                .context("io result field")?;
            self.builder
                .build_store(field, narrowed)
                .context("io result store")?;
        }
        self.builder
            .build_ptr_to_int(slot, self.i64_type, "io_result_addr")
            .context("io result address")
    }

    /// Lower an I/O intrinsic call; `None` for any other name.
    fn emit_io_intrinsic(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<Option<IntValue<'ctx>>> {
        if !IO_NAMES.contains(&name) {
            return Ok(None);
        }
        // Defensive only: `semantic_gate` rejects I/O on every other target
        // before codegen, so this adds no meaning (A17-1 2.4).
        if !matches!(self.target, CompilationTarget::Native) {
            return Err(anyhow!(
                "[IoUnchecked] I/O intrinsic `{name}` reached LLVM on a non-hosted target"
            ));
        }
        let result = match name {
            "file_exists" => {
                let (path, path_len) = self.emit_io_text_source(&args[0], func)?;
                let helper = self.io_file_exists_helper()?;
                return Ok(Some(self.io_call(helper, &[path, path_len])?));
            }
            "stdout_write" | "stderr_write" => {
                let (addr, len) = self.emit_io_text_source(&args[0], func)?;
                let fd = if name == "stdout_write" { 1 } else { 2 };
                let helper = self.io_write_all()?;
                self.io_call(helper, &[self.io_const(fd), addr, len])?
            }
            "file_write_text" => {
                let (path, path_len) = self.emit_io_text_source(&args[0], func)?;
                let (addr, len) = self.emit_io_text_source(&args[1], func)?;
                let helper = self.io_file_write_helper()?;
                self.io_call(helper, &[path, path_len, addr, len])?
            }
            "file_read_text" => {
                let (path, path_len) = self.emit_io_text_source(&args[0], func)?;
                let (text, capacity) = self.text_value(name, args, 1, func)?;
                let bytes = self.text_bytes_ptr(text, capacity)?;
                let buf = self
                    .builder
                    .build_ptr_to_int(bytes, self.i64_type, "io_buf_addr")
                    .context("io buffer address")?;
                let helper = self.io_file_read_helper()?;
                let cap = self.i64_type.const_int(u64::from(capacity), false);
                let result = self.io_call(helper, &[path, path_len, buf, cap])?;
                self.emit_io_buffer_length(text, capacity, result)?;
                result
            }
            "file_read_at" => {
                let (path, path_len) = self.emit_io_text_source(&args[0], func)?;
                let offset = self.emit_hir_expr(&args[1], func)?;
                let (text, capacity) = self.text_value(name, args, 2, func)?;
                let bytes = self.text_bytes_ptr(text, capacity)?;
                let buf = self
                    .builder
                    .build_ptr_to_int(bytes, self.i64_type, "io_buf_addr")
                    .context("io buffer address")?;
                let helper = self.io_file_read_at_helper()?;
                let cap = self.i64_type.const_int(u64::from(capacity), false);
                let result = self.io_call(helper, &[path, path_len, offset, buf, cap])?;
                self.emit_io_buffer_length(text, capacity, result)?;
                result
            }
            "stdin_read_line" => {
                let (text, capacity) = self.text_value(name, args, 0, func)?;
                let bytes = self.text_bytes_ptr(text, capacity)?;
                let buf = self
                    .builder
                    .build_ptr_to_int(bytes, self.i64_type, "io_buf_addr")
                    .context("io buffer address")?;
                let helper = self.io_stdin_line_helper()?;
                let cap = self.i64_type.const_int(u64::from(capacity), false);
                let result = self.io_call(helper, &[buf, cap])?;
                self.emit_io_buffer_length(text, capacity, result)?;
                result
            }
            _ => unreachable!("IO_NAMES is exhaustive"),
        };
        Ok(Some(self.emit_io_result(result, func)?))
    }

    /// D15: the buffer length is the count read on `Ok` and 0 on every `Err`.
    fn emit_io_buffer_length(
        &self,
        text: PointerValue<'ctx>,
        capacity: u32,
        result: IntValue<'ctx>,
    ) -> Result<()> {
        let failed = self.io_cmp(IntPredicate::SLT, result, self.io_const(0))?;
        let len = self.io_select(failed, self.io_const(0), result)?;
        self.store_text_len(text, capacity, len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failure_ir(target: CompilationTarget, triple: &str) -> Result<String> {
        let context = Context::create();
        let mut compiler = LlvmCompiler::new(&context, "d1_failure").with_target(target);
        compiler.index_oob_failure_fn_for(triple)?;
        compiler
            .module
            .verify()
            .map_err(|e| anyhow!(e.to_string()))?;
        Ok(compiler.module.print_to_string().to_string())
    }

    #[test]
    fn hosted_failure_blocks_sigpipe_before_write_then_exits_70() {
        let ir = failure_ir(CompilationTarget::Native, "x86_64-unknown-linux-gnu").unwrap();
        let sig = ir
            .find("i64 14, i64 0,")
            .expect("rt_sigprocmask syscall 14 with SIG_BLOCK");
        let write = ir.find("i64 1, i64 2,").expect("write to fd 2");
        let exit = ir.find("i64 231, i64 70").expect("exit_group(70)");
        assert!(sig < write && write < exit, "{ir}");
        assert!(ir.contains("store i64 4096"), "SIGPIPE mask: {ir}");
        assert!(ir.contains("i64 8)"), "sigset size 8: {ir}");
        assert!(!ir.contains("llvm.trap"), "{ir}");
        assert!(!ir.contains("@malloc"), "{ir}");
    }

    #[test]
    fn hosted_routing_uses_triple_not_compiler_cfg() {
        for ok in ["x86_64-unknown-linux-gnu", "x86_64-pc-linux-musl"] {
            assert_eq!(
                index_failure_action(CompilationTarget::Native, ok).unwrap(),
                IndexFailureAction::LinuxX86_64Syscall
            );
        }
        for bad in [
            "aarch64-unknown-linux-gnu",
            "x86_64-apple-darwin",
            "x86_64-pc-windows-msvc",
        ] {
            let err = index_failure_action(CompilationTarget::Native, bad).unwrap_err();
            assert!(
                err.to_string().contains("only Linux x86_64 is defined"),
                "{bad}"
            );
            assert!(failure_ir(CompilationTarget::Native, bad).is_err());
        }
    }

    #[test]
    fn freestanding_failure_traps_without_syscall_for_every_arch() {
        use crate::os::target::TargetArch;
        for arch in [TargetArch::X86_64, TargetArch::Aarch64, TargetArch::Riscv64] {
            // The hosted triple must be irrelevant for freestanding.
            let ir = failure_ir(
                CompilationTarget::Freestanding { arch },
                "aarch64-apple-darwin",
            )
            .unwrap();
            assert!(ir.contains("llvm.trap"), "{ir}");
            assert!(!ir.contains("syscall"), "{ir}");
            assert!(!ir.contains("sigpipe_mask"), "{ir}");
        }
    }

    #[test]
    fn wasm_failure_is_rejected() {
        let err = failure_ir(CompilationTarget::Wasm, "x86_64-unknown-linux-gnu").unwrap_err();
        assert!(err.to_string().contains("wasm"), "{err}");
    }

    #[test]
    fn failure_function_is_cached() {
        let context = Context::create();
        let mut compiler =
            LlvmCompiler::new(&context, "d1_cache").with_target(CompilationTarget::Native);
        let a = compiler
            .index_oob_failure_fn_for("x86_64-unknown-linux-gnu")
            .unwrap();
        let b = compiler
            .index_oob_failure_fn_for("x86_64-unknown-linux-gnu")
            .unwrap();
        assert_eq!(a, b);
        let count = compiler
            .module
            .get_functions()
            .filter(|f| f.get_name().to_str() == Ok(INDEX_OOB_FAILURE_FN))
            .count();
        assert_eq!(count, 1);
    }

    // Inkwell 0.11 added `BasicTypeEnum::ScalableVectorType`. Logicodex has no
    // scalable-vector semantics, so the compatibility arm must fail closed with
    // a deterministic diagnostic and must not declare any function.
    #[test]
    fn scalable_vector_fn_type_fails_closed() {
        let context = Context::create();
        let compiler = LlvmCompiler::new(&context, "scalable_vector_fail_closed");
        let functions_before = compiler.module.get_functions().count();
        let scalable: BasicTypeEnum = context.i64_type().scalable_vec_type(2).into();
        let params = [compiler.i64_type.as_basic_type_enum()];

        let first = compiler
            .basic_type_fn_type(scalable, &params, false)
            .expect_err("scalable vector return type must be rejected");
        let second = compiler
            .basic_type_fn_type(scalable, &params, false)
            .expect_err("scalable vector return type must be rejected");

        let expected = "unsupported codegen path: scalable vector types are not supported";
        assert_eq!(first.to_string(), expected);
        assert_eq!(second.to_string(), expected);
        assert_eq!(compiler.module.get_functions().count(), functions_before);
    }

    /// Lower `cast(bits)` for a float constant and fold it with LLVM; returns the
    /// folded return value. Non-finite inputs cannot be written in source (the
    /// gate rejects such literals), so NaN and infinity are exercised here.
    fn folded_float_cast(from: PrimitiveType, to: PrimitiveType, bits: u64) -> String {
        use inkwell::passes::PassBuilderOptions;
        use inkwell::targets::{CodeModel, InitializationConfig, RelocMode, Target, TargetMachine};
        let context = Context::create();
        let compiler = LlvmCompiler::new(&context, "float_cast_fold");
        let func =
            compiler
                .module
                .add_function("probe", compiler.i64_type.fn_type(&[], false), None);
        let entry = context.append_basic_block(func, "entry");
        compiler.builder.position_at_end(entry);
        let input = compiler.i64_type.const_int(bits, false);
        let result = compiler
            .lower_numeric_cast(input, from, to)
            .expect("float cast lowers");
        compiler.builder.build_return(Some(&result)).unwrap();
        compiler.module.verify().expect("verified module");
        Target::initialize_native(&InitializationConfig::default()).unwrap();
        let triple = TargetMachine::get_default_triple();
        let machine = Target::from_triple(&triple)
            .unwrap()
            .create_target_machine(
                &triple,
                "generic",
                "",
                inkwell::OptimizationLevel::None,
                RelocMode::Default,
                CodeModel::Default,
            )
            .unwrap();
        compiler
            .module
            .run_passes("instcombine", &machine, PassBuilderOptions::create())
            .unwrap();
        compiler.module.print_to_string().to_string()
    }

    #[test]
    fn float_to_integer_cast_maps_nan_to_zero_and_saturates() {
        let nan = f64::NAN.to_bits();
        let ir = folded_float_cast(PrimitiveType::F64, PrimitiveType::I32, nan);
        assert!(ir.contains("ret i64 0"), "NaN -> I32 must fold to 0:\n{ir}");
        let ir = folded_float_cast(PrimitiveType::F64, PrimitiveType::U64, nan);
        assert!(ir.contains("ret i64 0"), "NaN -> U64 must fold to 0:\n{ir}");
        let ir = folded_float_cast(
            PrimitiveType::F32,
            PrimitiveType::I8,
            u64::from(f32::NAN.to_bits()),
        );
        assert!(
            ir.contains("ret i64 0"),
            "F32 NaN -> I8 must fold to 0:\n{ir}"
        );

        let inf = f64::INFINITY.to_bits();
        let ir = folded_float_cast(PrimitiveType::F64, PrimitiveType::I32, inf);
        assert!(ir.contains("ret i64 2147483647"), "+inf -> I32 max:\n{ir}");
        let ir = folded_float_cast(
            PrimitiveType::F64,
            PrimitiveType::I32,
            f64::NEG_INFINITY.to_bits(),
        );
        assert!(ir.contains("ret i64 -2147483648"), "-inf -> I32 min:\n{ir}");
        let ir = folded_float_cast(
            PrimitiveType::F64,
            PrimitiveType::U8,
            f64::NEG_INFINITY.to_bits(),
        );
        assert!(ir.contains("ret i64 0"), "-inf -> U8 clamps to 0:\n{ir}");
        let ir = folded_float_cast(PrimitiveType::F64, PrimitiveType::U64, inf);
        assert!(
            ir.contains("ret i64 -1"),
            "+inf -> U64 max (all ones):\n{ir}"
        );
        let ir = folded_float_cast(PrimitiveType::F64, PrimitiveType::I64, inf);
        assert!(
            ir.contains("ret i64 9223372036854775807"),
            "+inf -> I64 max:\n{ir}"
        );
    }

    #[test]
    fn supported_fn_return_types_still_lower() {
        let context = Context::create();
        let compiler = LlvmCompiler::new(&context, "supported_fn_return_types");
        let params = [compiler.i64_type.as_basic_type_enum()];
        let supported: [BasicTypeEnum; 3] = [
            compiler.i64_type.into(),
            context.f64_type().into(),
            context.i64_type().vec_type(2).into(),
        ];
        for ret in supported {
            let fn_type = compiler
                .basic_type_fn_type(ret, &params, false)
                .expect("supported return type must lower");
            assert_eq!(fn_type.get_return_type(), Some(ret));
        }
    }

    fn spanned<T>(node: T) -> crate::span::Spanned<T> {
        crate::span::Spanned {
            node,
            span: crate::span::Span::unknown(),
        }
    }

    fn expr_i64(types: &TypeRegistry, value: i64) -> crate::hir::HirExpr {
        crate::hir::HirExpr {
            kind: crate::hir::HirExprKind::Literal(crate::hir::LiteralAst::Integer(value)),
            ty: crate::types::TypeRef {
                id: types.primitive_ids().i64_,
            },
            span: crate::span::Span::unknown(),
        }
    }

    /// Emit a parameterless function named `f` through `emit_v130_function`
    /// on the native target; returns the emit result plus module verification
    /// and IR text.
    fn emit_fixture<F>(
        returns_unit: bool,
        body: F,
    ) -> (Result<()>, std::result::Result<(), String>, String)
    where
        F: FnOnce(&TypeRegistry) -> Vec<crate::span::Spanned<crate::hir::HirStmt>>,
    {
        use crate::hir::{HirBlock, HirCallableKind, HirCallableSignature, HirCallableValueUse};
        let context = Context::create();
        let types = TypeRegistry::new();
        let return_type = if returns_unit {
            types.primitive_ids().unit
        } else {
            types.primitive_ids().i64_
        };
        let callable = crate::types::CallableId(0);
        let function = crate::hir::HirFunction {
            callable,
            name: "f".to_string(),
            symbol: crate::hir::SymbolId(0),
            params: Vec::new(),
            return_type: crate::types::TypeRef { id: return_type },
            body: HirBlock {
                statements: body(&types),
            },
            safety: crate::ffi::SafetyContext::Safe,
            declaration_param_enums: Vec::new(),
            declaration_return_enum: None,
        };
        let signature = HirCallableSignature {
            callable,
            name: "f".to_string(),
            kind: HirCallableKind::Function,
            params: Vec::new(),
            param_enums: Vec::new(),
            param_modes: Vec::new(),
            return_type,
            return_enum: None,
            is_variadic: false,
            value_use: HirCallableValueUse::Value,
        };
        let mut compiler = LlvmCompiler::new(&context, "fallback_fixture")
            .with_callables(CallableRegistry::default(), types)
            .with_callable_signatures(HashMap::from([(callable, signature)]));
        let result = compiler.emit_v130_function(&function, CompilationTarget::Native);
        let verify = compiler.module.verify().map_err(|e| e.to_string());
        let ir = compiler.module.print_to_string().to_string();
        (result, verify, ir)
    }

    #[test]
    fn reachable_scalar_fallthrough_errors() {
        let (result, _, ir) = emit_fixture(false, |_| Vec::new());
        let err = result.expect_err("reachable non-Unit fallthrough must error");
        assert_eq!(
            err.to_string(),
            "[ImplicitReturnFallthrough] `f`: non-Unit function body reaches its end without an explicit return"
        );
        assert!(!ir.contains("ret i64 0"), "no synthesized zero: {ir}");
    }

    #[test]
    fn dead_if_merge_block_gets_unreachable() {
        use crate::hir::{HirBlock, HirControlOrigin, HirStmt};
        let (result, verify, ir) = emit_fixture(false, |types| {
            let ret = |v| HirBlock {
                statements: vec![spanned(HirStmt::Return(Some(expr_i64(types, v))))],
            };
            vec![spanned(HirStmt::If {
                condition: expr_i64(types, 1),
                then_branch: ret(1),
                else_branch: Some(ret(2)),
                control_origin: HirControlOrigin::Plain,
            })]
        });
        result.expect("dead merge block must emit");
        verify.expect("module must verify");
        assert!(ir.contains("unreachable"), "{ir}");
        assert!(!ir.contains("ret i64 0"), "{ir}");
    }

    #[test]
    fn unit_fallthrough_still_returns_void() {
        let (result, verify, ir) = emit_fixture(true, |_| Vec::new());
        result.expect("Unit fallthrough must emit");
        verify.expect("module must verify");
        assert!(ir.contains("ret void"), "{ir}");
    }

    #[test]
    fn explicit_i64_return_unchanged() {
        use crate::hir::HirStmt;
        let (result, verify, ir) = emit_fixture(false, |types| {
            vec![spanned(HirStmt::Return(Some(expr_i64(types, 42))))]
        });
        result.expect("explicit return must emit");
        verify.expect("module must verify");
        assert!(ir.contains("ret i64 42"), "{ir}");
    }

    fn ret_block(types: &TypeRegistry, value: i64) -> crate::hir::HirBlock {
        crate::hir::HirBlock {
            statements: vec![spanned(crate::hir::HirStmt::Return(Some(expr_i64(
                types, value,
            ))))],
        }
    }

    fn nested_if(
        types: &TypeRegistry,
        then_branch: crate::hir::HirBlock,
        else_branch: Option<crate::hir::HirBlock>,
        origin: crate::hir::HirControlOrigin,
    ) -> crate::hir::HirStmt {
        crate::hir::HirStmt::If {
            condition: expr_i64(types, 1),
            then_branch,
            else_branch,
            control_origin: origin,
        }
    }

    #[test]
    fn nested_exhaustive_missing_else_verifies() {
        use crate::hir::{HirBlock, HirControlOrigin};
        let (result, verify, ir) = emit_fixture(false, |types| {
            let inner = nested_if(
                types,
                ret_block(types, 1),
                None,
                HirControlOrigin::LoweredExhaustiveMatch,
            );
            let outer_then = HirBlock {
                statements: vec![spanned(inner)],
            };
            vec![spanned(nested_if(
                types,
                outer_then,
                Some(ret_block(types, 2)),
                HirControlOrigin::LoweredExhaustiveMatch,
            ))]
        });
        result.expect("nested exhaustive match must emit");
        verify.expect("module must verify");
        assert!(ir.contains("unreachable"), "{ir}");
        assert!(!ir.contains("ret i64 0"), "{ir}");
    }

    #[test]
    fn nested_plain_missing_else_errors() {
        use crate::hir::{HirBlock, HirControlOrigin};
        let (result, _, ir) = emit_fixture(false, |types| {
            let inner = nested_if(types, ret_block(types, 1), None, HirControlOrigin::Plain);
            let outer_then = HirBlock {
                statements: vec![spanned(inner)],
            };
            vec![spanned(nested_if(
                types,
                outer_then,
                Some(ret_block(types, 2)),
                HirControlOrigin::Plain,
            ))]
        });
        let err = result.expect_err("plain missing else must fail closed");
        assert!(
            err.to_string()
                .starts_with("[ImplicitReturnFallthrough] `f`"),
            "{err}"
        );
        assert!(!ir.contains("ret i64 0"), "{ir}");
    }

    #[test]
    fn nested_plain_full_else_verifies() {
        use crate::hir::{HirBlock, HirControlOrigin};
        let (result, verify, ir) = emit_fixture(false, |types| {
            let inner = nested_if(
                types,
                ret_block(types, 1),
                Some(ret_block(types, 2)),
                HirControlOrigin::Plain,
            );
            let outer_then = HirBlock {
                statements: vec![spanned(inner)],
            };
            vec![spanned(nested_if(
                types,
                outer_then,
                Some(ret_block(types, 3)),
                HirControlOrigin::Plain,
            ))]
        });
        result.expect("fully returning nested if must emit");
        verify.expect("module must verify");
        assert!(ir.contains("unreachable"), "{ir}");
        assert!(!ir.contains("ret i64 0"), "{ir}");
    }

    // ---- Stage B PR-17 I/O helper behaviour with an injected syscall (AUD-1) ----
    //
    // The retry and write loops are built exactly as production builds them, but
    // over a stub `sys` function instead of the `syscall` instruction, and run
    // in the JIT. The stub scripts `EINTR` results and short writes.

    /// Stub modes: 0 = `-EINTR` `k` times, then 77; 1 = alternate `-EINTR` and a
    /// short write of at most 3 bytes; 2 = always 0; 3 = always `-EINTR`.
    struct Stub {
        result: i64,
        calls: i64,
    }

    fn run_stub(mode: u64, k: u64, drive: &str, len: u64) -> Stub {
        use inkwell::targets::{InitializationConfig, Target};
        use inkwell::OptimizationLevel;
        Target::initialize_native(&InitializationConfig::default()).expect("native target");
        let context = Context::create();
        let mut c = LlvmCompiler::new(&context, "io_stub");
        let i64_ty = c.i64_type;
        let counter = c.module.add_global(i64_ty, None, "stub_calls");
        counter.set_initializer(&i64_ty.const_zero());
        // stub_sys(nr, a, b, c): scripted by `mode`.
        let sys =
            c.module
                .add_function("stub_sys", i64_ty.fn_type(&[i64_ty.into(); 4], false), None);
        let entry = context.append_basic_block(sys, "entry");
        c.builder.position_at_end(entry);
        let n = c
            .builder
            .build_load(i64_ty, counter.as_pointer_value(), "n")
            .unwrap()
            .into_int_value();
        let next = c.io_add(n, c.io_const(1)).unwrap();
        c.builder
            .build_store(counter.as_pointer_value(), next)
            .unwrap();
        let third = sys.get_nth_param(3).unwrap().into_int_value();
        let eintr = c.io_const(-4);
        let value = match mode {
            0 => {
                let scripted = c
                    .io_cmp(IntPredicate::ULT, n, i64_ty.const_int(k, false))
                    .unwrap();
                c.io_select(scripted, eintr, c.io_const(77)).unwrap()
            }
            1 => {
                let odd = c.io_and(n, c.io_const(1)).unwrap();
                let even = c.io_cmp(IntPredicate::EQ, odd, c.io_const(0)).unwrap();
                let short = c.io_cmp(IntPredicate::ULT, third, c.io_const(3)).unwrap();
                let chunk = c.io_select(short, third, c.io_const(3)).unwrap();
                c.io_select(even, eintr, chunk).unwrap()
            }
            2 => c.io_const(0),
            _ => eintr,
        };
        c.io_ret(value).unwrap();
        let retry = c.io_retry_helper("stub_retry", sys).unwrap();
        let write_all = c.io_write_all_helper("stub_write_all", retry).unwrap();
        let drive_fn = c
            .module
            .add_function("drive", i64_ty.fn_type(&[], false), None);
        let entry = context.append_basic_block(drive_fn, "entry");
        c.builder.position_at_end(entry);
        let result = match drive {
            "retry" => c
                .io_call(
                    retry,
                    &[c.io_const(1), c.io_const(2), c.io_const(3), c.io_const(4)],
                )
                .unwrap(),
            _ => c
                .io_call(
                    write_all,
                    &[
                        c.io_const(1),
                        c.io_const(4096),
                        i64_ty.const_int(len, false),
                    ],
                )
                .unwrap(),
        };
        c.io_ret(result).unwrap();
        let calls = c
            .module
            .add_function("calls", i64_ty.fn_type(&[], false), None);
        let entry = context.append_basic_block(calls, "entry");
        c.builder.position_at_end(entry);
        let total = c
            .builder
            .build_load(i64_ty, counter.as_pointer_value(), "total")
            .unwrap()
            .into_int_value();
        c.io_ret(total).unwrap();
        c.module
            .verify()
            .map_err(|e| e.to_string())
            .expect("verify");
        let engine = c
            .module
            .create_jit_execution_engine(OptimizationLevel::None)
            .expect("jit");
        // SAFETY: both functions take no arguments and return an `i64`.
        unsafe {
            let drive_fn = engine
                .get_function::<unsafe extern "C" fn() -> i64>("drive")
                .expect("drive");
            let result = drive_fn.call();
            let calls = engine
                .get_function::<unsafe extern "C" fn() -> i64>("calls")
                .expect("calls");
            Stub {
                result,
                calls: calls.call(),
            }
        }
    }

    #[test]
    fn injected_eintr_is_retried_at_most_eight_times_then_returned() {
        // No EINTR: one call. Eight EINTRs: the ninth attempt succeeds.
        let stub = run_stub(0, 0, "retry", 0);
        assert_eq!((stub.result, stub.calls), (77, 1));
        let stub = run_stub(0, 8, "retry", 0);
        assert_eq!((stub.result, stub.calls), (77, 9), "8 retries then success");
        // Nine consecutive EINTRs: exactly nine attempts, then -EINTR is returned
        // (mapped to `Interrupted` by the caller).
        let stub = run_stub(0, 9, "retry", 0);
        assert_eq!((stub.result, stub.calls), (-4, 9));
        let stub = run_stub(3, 0, "retry", 0);
        assert_eq!(
            (stub.result, stub.calls),
            (-4, 9),
            "never more than 9 attempts"
        );
    }

    #[test]
    fn write_loop_continues_short_writes_and_does_not_count_progress_as_eintr() {
        // Each write call is preceded by one EINTR and then writes 3 bytes: the
        // loop makes progress 3 + 3 + 3 + 1 and finishes with the full length.
        let stub = run_stub(1, 0, "write", 10);
        assert_eq!(stub.result, 10);
        assert_eq!(stub.calls, 8, "4 short writes, each after one EINTR");
        // Many short writes: progress never exhausts the EINTR bound.
        let stub = run_stub(1, 0, "write", 300);
        assert_eq!(stub.result, 300);
        assert_eq!(stub.calls, 200, "100 short writes of 3 bytes");
        // A zero-length write makes no syscall.
        let stub = run_stub(1, 0, "write", 0);
        assert_eq!((stub.result, stub.calls), (0, 0));
    }

    #[test]
    fn write_loop_stops_on_zero_progress_and_on_persistent_eintr() {
        // A write that returns 0 for a non-empty range cannot progress: `Other`.
        let stub = run_stub(2, 0, "write", 5);
        assert_eq!((stub.result, stub.calls), (io_code(IO_TAG_OTHER), 1));
        // Persistent EINTR: nine attempts, then `Interrupted`.
        let stub = run_stub(3, 0, "write", 5);
        assert_eq!((stub.result, stub.calls), (io_code(IO_TAG_INTERRUPTED), 9));
    }

    #[test]
    fn errno_mapping_follows_io_6() {
        use inkwell::targets::{InitializationConfig, Target};
        use inkwell::OptimizationLevel;
        Target::initialize_native(&InitializationConfig::default()).expect("native target");
        let context = Context::create();
        let mut c = LlvmCompiler::new(&context, "io_errno");
        let map = c
            .io_helper("map", 1, |this, function| {
                let r = LlvmCompiler::io_param(function, 0)?;
                let code = this.io_errno_code(r)?;
                this.io_ret(code)
            })
            .unwrap();
        c.module
            .verify()
            .map_err(|e| e.to_string())
            .expect("verify");
        let engine = c
            .module
            .create_jit_execution_engine(OptimizationLevel::None)
            .expect("jit");
        // SAFETY: `map` takes and returns an `i64`.
        let f = unsafe {
            engine
                .get_function::<unsafe extern "C" fn(i64) -> i64>(map.get_name().to_str().unwrap())
                .expect("map")
        };
        for (errno, tag) in [
            (2, IO_TAG_NOT_FOUND),
            (13, IO_TAG_PERMISSION_DENIED),
            (1, IO_TAG_PERMISSION_DENIED),
            (4, IO_TAG_INTERRUPTED),
            (5, IO_TAG_OTHER),
            (21, IO_TAG_OTHER),
            (28, IO_TAG_OTHER),
            (32, IO_TAG_OTHER),
            (36, IO_TAG_OTHER),
        ] {
            // SAFETY: pure function.
            assert_eq!(unsafe { f.call(-errno) }, io_code(tag), "errno {errno}");
        }
    }

    #[test]
    fn syscall_numbers_match_the_linux_x86_64_table_and_the_os_module() {
        assert_eq!(LINUX_X86_64_SYS_READ, 0);
        assert_eq!(LINUX_X86_64_SYS_WRITE, 1);
        assert_eq!(LINUX_X86_64_SYS_OPEN, 2);
        assert_eq!(LINUX_X86_64_SYS_CLOSE, 3);
        #[cfg(target_os = "linux")]
        {
            use crate::os::syscall::linux;
            assert_eq!(linux::SYS_READ, LINUX_X86_64_SYS_READ);
            assert_eq!(linux::SYS_WRITE, LINUX_X86_64_SYS_WRITE);
            assert_eq!(linux::SYS_OPEN, LINUX_X86_64_SYS_OPEN);
            assert_eq!(linux::SYS_CLOSE, LINUX_X86_64_SYS_CLOSE);
        }
        // IO-6: O_WRONLY|O_CREAT|O_TRUNC and mode 0644.
        assert_eq!(IO_OPEN_WRITE_FLAGS, 0o1 | 0o100 | 0o1000);
        assert_eq!(IO_OPEN_WRITE_MODE, 420);
        assert_eq!(IO_EINTR_RETRIES, 8);
    }
}

trait FieldValueAsWorking<'ctx> {
    fn field_value_as_working(
        &mut self,
        loaded: BasicValueEnum<'ctx>,
        field_ptr: PointerValue<'ctx>,
        field_ref: crate::types::TypeRef,
    ) -> Result<IntValue<'ctx>>;

    fn type_ref(&self, id: TypeId) -> crate::types::TypeRef;

    fn store_struct_field(
        &mut self,
        field_ptr: PointerValue<'ctx>,
        val: IntValue<'ctx>,
        field_ref: Option<crate::types::TypeRef>,
        func: FunctionValue<'ctx>,
    ) -> Result<()>;
}

impl<'ctx> FieldValueAsWorking<'ctx> for LlvmCompiler<'ctx> {
    fn field_value_as_working(
        &mut self,
        loaded: BasicValueEnum<'ctx>,
        field_ptr: PointerValue<'ctx>,
        field_ref: crate::types::TypeRef,
    ) -> Result<IntValue<'ctx>> {
        if self.array_llvm_type(field_ref)?.is_some() {
            // LG-001: array-valued field expressions use the address of their
            // inline storage, matching array locals and by-value parameters.
            return self
                .builder
                .build_ptr_to_int(field_ptr, self.i64_type, "array_field_addr")
                .map_err(anyhow::Error::new);
        }
        self.widen_from_storage(loaded.into_int_value(), field_ref)
    }

    fn type_ref(&self, id: TypeId) -> crate::types::TypeRef {
        crate::types::TypeRef { id }
    }

    fn store_struct_field(
        &mut self,
        field_ptr: PointerValue<'ctx>,
        val: IntValue<'ctx>,
        field_ref: Option<crate::types::TypeRef>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        if let Some(field_ref) = field_ref {
            if let Some(array_ty) = self.array_llvm_type(field_ref)? {
                let src = self.int_to_array_ptr(val, array_ty)?;
                return self.emit_array_copy(field_ptr, src, array_ty, func);
            }
        }
        self.builder
            .build_store(field_ptr, val)
            .map_err(anyhow::Error::new)?;
        Ok(())
    }
}
