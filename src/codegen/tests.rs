//! Unit tests for codegen: failure routing by target triple, fail-closed types, casts and fallthrough IR checks. Test-only module.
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
fn integer_failures_trap_off_hosted_linux_x86_64() {
    for failure in [
        RuntimeFailure::IntegerDivideByZero,
        RuntimeFailure::ShiftCountNegative,
        RuntimeFailure::ActorRuntime,
    ] {
        for (target, triple) in [
            (CompilationTarget::Native, "aarch64-unknown-linux-gnu"),
            (CompilationTarget::Native, "x86_64-apple-darwin"),
            (CompilationTarget::Native, "x86_64-pc-windows-msvc"),
            (CompilationTarget::Wasm, "x86_64-unknown-linux-gnu"),
        ] {
            assert_eq!(
                runtime_failure_action(target, triple, failure).unwrap(),
                IndexFailureAction::Trap,
                "{failure:?} {triple}"
            );
            let context = Context::create();
            let mut compiler = LlvmCompiler::new(&context, "hf2").with_target(target);
            compiler.runtime_failure_fn_for(failure, triple).unwrap();
            let ir = compiler.module.print_to_string().to_string();
            assert!(ir.contains("llvm.trap"), "{ir}");
            assert!(!ir.contains("syscall"), "{ir}");
        }
        assert_eq!(
            runtime_failure_action(
                CompilationTarget::Native,
                "x86_64-unknown-linux-gnu",
                failure
            )
            .unwrap(),
            IndexFailureAction::LinuxX86_64Syscall
        );
    }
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
    let func = compiler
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
    let sys = c
        .module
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
