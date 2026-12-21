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

mod abi;
mod context;
mod control_flow;
mod functions;
mod statements;
mod types;

use abi::FieldValueAsWorking;
pub use context::LlvmCompiler;
pub use types::basic_type_fn_type;
pub use types::wrap_width_int_type;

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
/// Backend trait for HIR-based codegen (the single compilation engine).
pub trait CodegenBackend {
    fn compile_hir_module(
        &mut self,
        module: &crate::hir::HirModule,
        options: &CodegenOptions,
    ) -> Result<CodegenArtifact>;
}

/// Canonical entry point for HIR-to-object compilation (.ldx -> object file).
/// The frozen callable metadata, FFI registry, and capability policy are
/// defensively validated before LLVM construction; LLVM consumes the resulting
/// `ValidatedHir` artifact.
pub fn compile_lowered(
    lowered: &crate::hir::LoweredModule,
    object_path: &Path,
    options: &CodegenOptions,
    callables: CallableRegistry,
    types: TypeRegistry,
    policy: crate::ffi::CapabilityPolicy,
) -> Result<CodegenArtifact> {
    compile_lowered_with_gate(
        lowered,
        object_path,
        options,
        callables,
        types,
        policy,
        crate::semantic_gate::IoGate::deny_all(),
    )
}

/// `compile_lowered` with the I/O gate the production check used (A17-1).
/// The gate is only forwarded to defensive validation; codegen decides nothing
/// about I/O availability.
pub fn compile_lowered_with_gate(
    lowered: &crate::hir::LoweredModule,
    object_path: &Path,
    options: &CodegenOptions,
    callables: CallableRegistry,
    types: TypeRegistry,
    policy: crate::ffi::CapabilityPolicy,
    io_gate: crate::semantic_gate::IoGate,
) -> Result<CodegenArtifact> {
    let validated = crate::semantic_gate::validate_lowered_module_for_codegen(
        lowered.clone(),
        types,
        callables,
        policy,
        io_gate,
    )
    .map_err(|diagnostics| {
        anyhow!(
            "semantic gate rejected lowered codegen input:\n{}",
            diagnostics
                .iter()
                .map(|d| format!("[{:?}] {}", d.code, d.message_en()))
                .collect::<Vec<_>>()
                .join("\n")
        )
    })?;
    compile_validated(validated, object_path, options)
}

/// Compile an artifact that has already passed the semantic gate.
///
/// This entry point cannot be called with plain HIR: only `semantic_gate` can
/// construct the `ValidatedHir` value it consumes.
///
/// ```compile_fail
/// use logicodex::codegen;
/// use logicodex::hir::LoweredModule;
/// # let lowered: LoweredModule = todo!();
/// # let path = std::path::Path::new("out.o");
/// # let options = todo!();
/// codegen::compile_validated(lowered, path, &options);
/// ```
///
/// ```compile_fail
/// use logicodex::semantic_gate::ValidatedHir;
/// let _ = ValidatedHir::new(todo!(), todo!(), todo!(), todo!());
/// ```
pub fn compile_validated(
    validated: crate::semantic_gate::ValidatedHir,
    object_path: &Path,
    options: &CodegenOptions,
) -> Result<CodegenArtifact> {
    let (lowered, types, callables, _policy) = validated.into_codegen_parts();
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
                compiler.declare_hir_function(function)?;
            }
            crate::hir::HirItem::ExternFunction(extern_fn) => {
                compiler.emit_hir_extern_function(extern_fn)?;
            }
            crate::hir::HirItem::Struct(_) | crate::hir::HirItem::Enum(_) => {}
        }
    }

    // Phase 3: emit function bodies.
    for item in &hir_module.items {
        match &item.node {
            crate::hir::HirItem::Function(function) => {
                compiler.emit_hir_function(function, options.target)?;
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

    /// Emit a parameterless function named `f` through `emit_hir_function`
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
        let result = compiler.emit_hir_function(&function, CompilationTarget::Native);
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
