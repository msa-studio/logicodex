//! Semantic gate unit tests, compiled under cfg(test) only. Reach internals through use super::*; add new cases instead of rewriting existing assertions.
use super::*;
use super::{DiagnosticCode, Span, Spanned};
use crate::ffi::{CallableSafety, CallingConvention};
use crate::hir::{
    BinaryOpAst, HirBlock, HirCallableKind, HirCallableSignature, HirCallableValueUse, HirItem,
    HirStmt,
};
use crate::hir::{HirExprKind, HirFunction, LiteralAst, SymbolId};
use crate::types::CallableId;
use crate::types::TypeRef;

fn spanned<T>(node: T) -> Spanned<T> {
    Spanned {
        node,
        span: Span::unknown(),
    }
}

fn expr_i64(types: &TypeRegistry, value: i64) -> HirExpr {
    HirExpr {
        kind: HirExprKind::Literal(LiteralAst::Integer(value)),
        ty: TypeRef {
            id: types.primitive_ids().i64_,
        },
        span: Span::unknown(),
    }
}

fn gate(target: TargetClass, read: bool, write: bool, console: bool) -> IoGate {
    IoGate {
        target,
        grants: IoGrants {
            storage_read: read,
            storage_write: write,
            console,
        },
    }
}

const IO_NAMES: [&str; 7] = [
    "file_read_text",
    "file_read_at",
    "file_write_text",
    "file_exists",
    "stdin_read_line",
    "stdout_write",
    "stderr_write",
];

#[test]
fn io_gate_checks_target_before_grant() {
    for target in [
        TargetClass::Freestanding,
        TargetClass::Wasm,
        TargetClass::HostedOther,
        TargetClass::Unspecified,
    ] {
        // Fully granted, still rejected: the target comes first.
        let all = gate(target, true, true, true);
        let none = gate(target, false, false, false);
        for name in IO_NAMES {
            assert_eq!(
                all.check(name),
                Some(IoGateViolation::UnavailableOnTarget(target))
            );
            assert_eq!(
                none.check(name),
                Some(IoGateViolation::UnavailableOnTarget(target))
            );
        }
    }
}

#[test]
fn io_gate_hosted_linux_grant_matrix() {
    let linux = TargetClass::HostedLinuxX86_64;
    let default = gate(linux, false, false, true);
    for name in ["stdin_read_line", "stdout_write", "stderr_write"] {
        assert_eq!(default.check(name), None);
    }
    for name in ["file_read_text", "file_read_at", "file_exists"] {
        assert_eq!(
            default.check(name),
            Some(IoGateViolation::CapabilityDenied(IoCapability::StorageRead))
        );
        assert_eq!(gate(linux, true, false, true).check(name), None);
    }
    assert_eq!(
        default.check("file_write_text"),
        Some(IoGateViolation::CapabilityDenied(
            IoCapability::StorageWrite
        ))
    );
    assert_eq!(
        gate(linux, false, true, true).check("file_write_text"),
        None
    );
    assert_eq!(default.check("array_len"), None);
}

#[test]
fn io_gate_deny_all_rejects_every_intrinsic() {
    for name in IO_NAMES {
        assert!(IoGate::deny_all().check(name).is_some(), "{name}");
    }
}

fn base_context() -> SemanticContext {
    SemanticContext {
        types: TypeRegistry::new(),
        symbols: SymbolTable::default(),
        callables: CallableRegistry::default(),
        diagnostics: Vec::new(),
        loop_depth: 0,
        safety_context: SafetyContext::Safe,
        current_return_type: None,
        policy: crate::ffi::CapabilityPolicy::with_runtime_builtins(),
        extern_symbols: std::collections::HashSet::new(),
        affine_states: HashMap::new(),
        io_gate: IoGate::deny_all(),
    }
}

fn expr_bool(types: &TypeRegistry, value: bool) -> HirExpr {
    HirExpr {
        kind: HirExprKind::Literal(LiteralAst::Boolean(value)),
        ty: TypeRef {
            id: types.primitive_ids().bool_,
        },
        span: Span::unknown(),
    }
}

fn array_base(types: &mut TypeRegistry, len: usize) -> HirExpr {
    let ids = types.primitive_ids();
    let array = types.intern(crate::types::TypeKind::Array {
        element: ids.i64_,
        len,
    });
    HirExpr {
        kind: HirExprKind::Local(crate::hir::LocalId(0)),
        ty: TypeRef { id: array },
        span: Span::unknown(),
    }
}

fn negate(inner: HirExpr) -> HirExpr {
    HirExpr {
        ty: inner.ty,
        kind: HirExprKind::Unary {
            op: crate::hir::UnaryOpAst::Negate,
            expr: Box::new(inner),
        },
        span: Span::unknown(),
    }
}

fn binary(left: HirExpr, op: BinaryOpAst, right: HirExpr) -> HirExpr {
    HirExpr {
        ty: left.ty,
        kind: HirExprKind::Binary {
            left: Box::new(left),
            op,
            right: Box::new(right),
        },
        span: Span::unknown(),
    }
}

#[test]
fn constant_index_bounds_are_enforced() {
    let mut types = TypeRegistry::new();
    let base = array_base(&mut types, 3);
    let mut ctx = base_context();
    ctx.types = types;
    let ok = |ctx: &mut SemanticContext, index: HirExpr| {
        ctx.diagnostics.clear();
        ctx.check_index_expression(&base, &index, Span::unknown());
        ctx.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>()
    };
    let lit = |ctx: &SemanticContext, v| expr_i64(&ctx.types, v);

    // in range: first and last element
    for v in [0, 2] {
        let index = lit(&ctx, v);
        assert!(ok(&mut ctx, index).is_empty(), "index {v}");
    }
    // equal to length and beyond
    for v in [3, 4, i64::MAX] {
        let index = lit(&ctx, v);
        assert_eq!(
            ok(&mut ctx, index),
            [DiagnosticCode::IndexOutOfBounds],
            "index {v}"
        );
    }
    // negative literal and unary negation
    let index = negate(lit(&ctx, 1));
    assert_eq!(ok(&mut ctx, index), [DiagnosticCode::IndexOutOfBounds]);
    let index = negate(lit(&ctx, 0));
    assert!(ok(&mut ctx, index).is_empty(), "-0 is index 0");
    // folded forms: 1 + 1 in range, 1 + 2 == len, 0 - 1 negative, 2 * 2
    let index = binary(lit(&ctx, 1), BinaryOpAst::Add, lit(&ctx, 1));
    assert!(ok(&mut ctx, index).is_empty());
    let index = binary(lit(&ctx, 1), BinaryOpAst::Add, lit(&ctx, 2));
    assert_eq!(ok(&mut ctx, index), [DiagnosticCode::IndexOutOfBounds]);
    let index = binary(lit(&ctx, 0), BinaryOpAst::Sub, lit(&ctx, 1));
    assert_eq!(ok(&mut ctx, index), [DiagnosticCode::IndexOutOfBounds]);
    let index = binary(lit(&ctx, 2), BinaryOpAst::Mul, lit(&ctx, 2));
    assert_eq!(ok(&mut ctx, index), [DiagnosticCode::IndexOutOfBounds]);
    // i64 overflow is not folded: the runtime guard owns it
    let index = binary(lit(&ctx, i64::MAX), BinaryOpAst::Add, lit(&ctx, 1));
    assert!(ok(&mut ctx, index).is_empty());
}

#[test]
fn unknown_index_base_or_index_type_never_passes_the_gate() {
    let mut types = TypeRegistry::new();
    let base = array_base(&mut types, 3);
    let unknown = types.unknown();
    let mut ctx = base_context();
    ctx.types = types;

    let unknown_base = HirExpr {
        ty: TypeRef { id: unknown },
        ..base.clone()
    };
    let index = expr_i64(&ctx.types, 0);
    ctx.check_index_expression(&unknown_base, &index, Span::unknown());
    assert_eq!(
        ctx.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>(),
        [DiagnosticCode::UnknownType]
    );

    ctx.diagnostics.clear();
    let unknown_index = HirExpr {
        ty: TypeRef { id: unknown },
        ..expr_i64(&ctx.types, 0)
    };
    ctx.check_index_expression(&base, &unknown_index, Span::unknown());
    assert_eq!(
        ctx.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>(),
        [DiagnosticCode::UnknownType]
    );
}

#[test]
fn rejects_i64_if_condition_in_hir() {
    let mut ctx = base_context();
    let module = HirModule {
        items: vec![spanned(HirItem::Function(HirFunction {
            callable: CallableId(8),
            name: "bad_if".to_string(),
            symbol: SymbolId(0),
            params: vec![],
            return_type: TypeRef {
                id: ctx.types.primitive_ids().unit,
            },
            body: HirBlock {
                statements: vec![spanned(HirStmt::If {
                    control_origin: crate::hir::HirControlOrigin::Plain,
                    condition: expr_i64(&ctx.types, 1),
                    then_branch: HirBlock { statements: vec![] },
                    else_branch: None,
                })],
            },
            safety: SafetyContext::Safe,
            declaration_param_enums: Vec::new(),
            declaration_return_enum: None,
        }))],
    };

    let diagnostics = ctx
        .check_module(&module)
        .expect_err("i64 if condition should fail");

    let rendered = diagnostics
        .iter()
        .map(|d| format!("{} / {}", d.message_ms(), d.message_en()))
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        rendered.contains("if condition type mismatch") || rendered.contains("Jenis syarat if"),
        "expected if condition type diagnostic, got:\n{}",
        rendered
    );
}

#[test]
fn rejects_i64_while_condition_in_hir() {
    let mut ctx = base_context();
    let module = HirModule {
        items: vec![spanned(HirItem::Function(HirFunction {
            callable: CallableId(8),
            name: "bad_while".to_string(),
            symbol: SymbolId(0),
            params: vec![],
            return_type: TypeRef {
                id: ctx.types.primitive_ids().unit,
            },
            body: HirBlock {
                statements: vec![spanned(HirStmt::While {
                    condition: expr_i64(&ctx.types, 1),
                    body: HirBlock { statements: vec![] },
                })],
            },
            safety: SafetyContext::Safe,
            declaration_param_enums: Vec::new(),
            declaration_return_enum: None,
        }))],
    };

    let diagnostics = ctx
        .check_module(&module)
        .expect_err("i64 while condition should fail");

    let rendered = diagnostics
        .iter()
        .map(|d| format!("{} / {}", d.message_ms(), d.message_en()))
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        rendered.contains("while condition type mismatch")
            || rendered.contains("Jenis syarat while"),
        "expected while condition type diagnostic, got:\n{}",
        rendered
    );
}

#[test]
fn accepts_bool_if_and_while_conditions_in_hir() {
    let mut ctx = base_context();
    let module = HirModule {
        items: vec![spanned(HirItem::Function(HirFunction {
            callable: CallableId(8),
            name: "good_conditions".to_string(),
            symbol: SymbolId(0),
            params: vec![],
            return_type: TypeRef {
                id: ctx.types.primitive_ids().unit,
            },
            body: HirBlock {
                statements: vec![
                    spanned(HirStmt::If {
                        control_origin: crate::hir::HirControlOrigin::Plain,
                        condition: expr_bool(&ctx.types, true),
                        then_branch: HirBlock { statements: vec![] },
                        else_branch: None,
                    }),
                    spanned(HirStmt::While {
                        condition: expr_bool(&ctx.types, false),
                        body: HirBlock { statements: vec![] },
                    }),
                ],
            },
            safety: SafetyContext::Safe,
            declaration_param_enums: Vec::new(),
            declaration_return_enum: None,
        }))],
    };

    ctx.check_module(&module)
        .expect("bool if/while conditions should pass");
}

#[test]
fn rejects_bare_return_in_non_unit_hir_function() {
    let mut ctx = base_context();
    let module = HirModule {
        items: vec![spanned(HirItem::Function(HirFunction {
            callable: CallableId(8),
            name: "bad".to_string(),
            symbol: SymbolId(0),
            params: vec![],
            return_type: TypeRef {
                id: ctx.types.primitive_ids().i64_,
            },
            body: HirBlock {
                statements: vec![spanned(HirStmt::Return(None))],
            },
            safety: SafetyContext::Safe,
            declaration_param_enums: Vec::new(),
            declaration_return_enum: None,
        }))],
    };

    let diagnostics = ctx
        .check_module(&module)
        .expect_err("bare return in non-Unit function should fail");

    let rendered = diagnostics
        .iter()
        .map(|d| format!("{} / {}", d.message_ms(), d.message_en()))
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        rendered.contains("Return requires a value")
            || rendered.contains("Pulangan memerlukan nilai"),
        "expected missing return value diagnostic, got:\n{rendered}"
    );
}

#[test]
fn rejects_break_outside_loop() {
    let mut ctx = base_context();
    let module = HirModule {
        items: vec![spanned(HirItem::Function(HirFunction {
            callable: CallableId(8),
            name: "test".to_string(),
            symbol: SymbolId(0),
            params: Vec::new(),
            return_type: TypeRef {
                id: ctx.types.primitive_ids().unit,
            },
            body: HirBlock {
                statements: vec![spanned(HirStmt::Break { target_depth: 0 })],
            },
            safety: SafetyContext::Safe,
            declaration_param_enums: Vec::new(),
            declaration_return_enum: None,
        }))],
    };

    let diagnostics = ctx
        .check_module(&module)
        .expect_err("break outside loop must fail");
    assert_eq!(diagnostics[0].code, DiagnosticCode::UnsafeBoundaryViolation);
}

#[test]
fn allows_break_inside_loop() {
    let mut ctx = base_context();
    let module = HirModule {
        items: vec![spanned(HirItem::Function(HirFunction {
            callable: CallableId(8),
            name: "test".to_string(),
            symbol: SymbolId(0),
            params: Vec::new(),
            return_type: TypeRef {
                id: ctx.types.primitive_ids().unit,
            },
            body: HirBlock {
                statements: vec![spanned(HirStmt::Loop {
                    body: HirBlock {
                        statements: vec![spanned(HirStmt::Break { target_depth: 0 })],
                    },
                })],
            },
            safety: SafetyContext::Safe,
            declaration_param_enums: Vec::new(),
            declaration_return_enum: None,
        }))],
    };

    assert!(ctx.check_module(&module).is_ok());
}

#[test]
fn ffi_call_requires_unsafe_block() {
    let mut ctx = base_context();
    let ids = ctx.types.primitive_ids();
    let _callable = ctx.callables.register(crate::ffi::CallableSignature {
        name: "puts".to_string(),
        params: vec![ids.i64_],
        return_type: ids.i32_,
        abi: CallingConvention::C,
        safety: CallableSafety::UnsafeRequired,
        is_extern: true,
        is_variadic: false,
    });
    // The language CallableId is independent of the FFI registry identity;
    // the gate routes the frozen callee name to the registry binding.
    let callee = CallableId(7);
    let call = HirExpr {
        kind: HirExprKind::Call {
            callee,
            args: vec![expr_i64(&ctx.types, 1)],
        },
        ty: TypeRef { id: ids.i32_ },
        span: Span::unknown(),
    };
    let module = HirModule {
        items: vec![spanned(HirItem::Function(HirFunction {
            callable: CallableId(8),
            name: "test".to_string(),
            symbol: SymbolId(0),
            params: Vec::new(),
            return_type: TypeRef { id: ids.unit },
            body: HirBlock {
                statements: vec![spanned(HirStmt::Expr(call))],
            },
            safety: SafetyContext::Safe,
            declaration_param_enums: Vec::new(),
            declaration_return_enum: None,
        }))],
    };

    let artifact = ffi_test_artifact(module, callee, ids);
    let diagnostics = ctx
        .check_lowered_module(&artifact)
        .expect_err("unsafe ffi call must fail");
    assert_eq!(diagnostics[0].code, DiagnosticCode::FfiBoundaryViolation);
}

#[test]
fn ffi_call_inside_unsafe_block_succeeds() {
    let mut ctx = base_context();
    let ids = ctx.types.primitive_ids();
    let _ffi_callable = ctx.callables.register(crate::ffi::CallableSignature {
        name: "puts".to_string(),
        params: vec![ids.i64_],
        return_type: ids.i32_,
        abi: CallingConvention::C,
        safety: CallableSafety::UnsafeRequired,
        is_extern: true,
        is_variadic: false,
    });
    let call = HirExpr {
        kind: HirExprKind::Call {
            callee: CallableId(7),
            args: vec![expr_i64(&ctx.types, 1)],
        },
        ty: TypeRef { id: ids.i32_ },
        span: Span::unknown(),
    };
    let module = HirModule {
        items: vec![spanned(HirItem::Function(HirFunction {
            callable: CallableId(8),
            name: "test".to_string(),
            symbol: SymbolId(0),
            params: Vec::new(),
            return_type: TypeRef { id: ids.unit },
            body: HirBlock {
                statements: vec![spanned(HirStmt::UnsafeBlock(HirBlock {
                    statements: vec![spanned(HirStmt::Expr(call))],
                }))],
            },
            safety: SafetyContext::Safe,
            declaration_param_enums: Vec::new(),
            declaration_return_enum: None,
        }))],
    };

    // A declared user extern must also pass the capability policy.
    ctx.policy.allow_symbol("puts");
    let artifact = ffi_test_artifact(module, CallableId(7), ids);
    let result = ctx.check_lowered_module(&artifact);
    assert!(result.is_ok(), "unexpected diagnostics: {result:?}");
}

/// Wrap a single unit `test` function calling extern `puts` in a canonical
/// lowering artifact with exact frozen metadata for both callables.
fn ffi_test_artifact(
    mut module: HirModule,
    puts: CallableId,
    ids: crate::types::PrimitiveTypeIds,
) -> LoweredModule {
    module.items.insert(
        0,
        spanned(HirItem::ExternFunction(crate::hir::HirExternFunction {
            callable: puts,
            name: "puts".to_string(),
            params: vec![ids.i64_],
            return_type: ids.i32_,
            is_variadic: false,
        })),
    );
    let test = CallableId(8);
    let signature =
        |callable, name: &str, kind, params: Vec<_>, return_type, value_use| HirCallableSignature {
            callable,
            name: name.to_string(),
            kind,
            param_enums: vec![None; params.len()],
            param_modes: vec![crate::ast::ParamMode::Let; params.len()],
            params,
            return_type,
            return_enum: None,
            is_variadic: false,
            value_use,
        };
    LoweredModule {
        module,
        callable_signatures: HashMap::from([
            (
                puts,
                signature(
                    puts,
                    "puts",
                    HirCallableKind::UserExtern,
                    vec![ids.i64_],
                    ids.i32_,
                    HirCallableValueUse::Value,
                ),
            ),
            (
                test,
                signature(
                    test,
                    "test",
                    HirCallableKind::Function,
                    Vec::new(),
                    ids.unit,
                    HirCallableValueUse::StatementOnly,
                ),
            ),
        ]),
        builtin_provenance: HashMap::new(),
        tests: Vec::new(),
    }
}

fn hir_function_returning_i64(
    ctx: &super::SemanticContext,
    expr: crate::hir::HirExpr,
) -> crate::hir::HirModule {
    crate::hir::HirModule {
        items: vec![spanned(crate::hir::HirItem::Function(
            crate::hir::HirFunction {
                callable: CallableId(8),
                name: "cast_test".to_string(),
                symbol: crate::hir::SymbolId(0),
                params: vec![],
                return_type: crate::types::TypeRef {
                    id: ctx.types.primitive_ids().i64_,
                },
                body: crate::hir::HirBlock {
                    statements: vec![spanned(crate::hir::HirStmt::Return(Some(expr)))],
                },
                safety: SafetyContext::Safe,
                declaration_param_enums: Vec::new(),
                declaration_return_enum: None,
            },
        ))],
    }
}

#[test]
fn accepts_same_type_hir_cast() {
    let mut ctx = base_context();
    let ids = ctx.types.primitive_ids();
    let i64_ref = crate::types::TypeRef { id: ids.i64_ };

    let cast = crate::hir::HirExpr {
        kind: crate::hir::HirExprKind::Cast {
            expr: Box::new(expr_i64(&ctx.types, 7)),
            target: i64_ref,
        },
        ty: i64_ref,
        span: Span::unknown(),
    };

    let module = hir_function_returning_i64(&ctx, cast);
    ctx.check_module(&module)
        .expect("same-type HIR cast should pass");
}

#[test]
fn rejects_invalid_unit_to_i64_hir_cast() {
    let mut ctx = base_context();
    let ids = ctx.types.primitive_ids();
    let unit_ref = crate::types::TypeRef { id: ids.unit };
    let i64_ref = crate::types::TypeRef { id: ids.i64_ };

    let unit_expr = crate::hir::HirExpr {
        kind: crate::hir::HirExprKind::Literal(crate::hir::LiteralAst::Unit),
        ty: unit_ref,
        span: Span::unknown(),
    };

    let cast = crate::hir::HirExpr {
        kind: crate::hir::HirExprKind::Cast {
            expr: Box::new(unit_expr),
            target: i64_ref,
        },
        ty: i64_ref,
        span: Span::unknown(),
    };

    let module = hir_function_returning_i64(&ctx, cast);
    let diagnostics = ctx
        .check_module(&module)
        .expect_err("Unit -> I64 HIR cast should fail");

    let rendered = diagnostics
        .iter()
        .map(|d| format!("{} / {}", d.message_ms(), d.message_en()))
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        rendered.contains("Invalid cast") || rendered.contains("Cast tidak sah"),
        "expected invalid cast diagnostic, got:\n{rendered}"
    );
}

// --- M13 affine engine coverage under the test-only affine override ---

const POINT: &str = "struct Point begin\n    x: I64;\n    y: I64;\nend\n";
const MAIN_A: &str =
    "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 0;\n";

fn main_with(body: &str) -> String {
    format!("{MAIN_A}{body}end\n")
}

/// Lex, parse, lower, and semantic-check `source`; returns diagnostic codes.
fn check_source(source: &str) -> Vec<DiagnosticCode> {
    check_diagnostics(source).iter().map(|d| d.code).collect()
}

fn check_diagnostics(source: &str) -> Vec<Diagnostic> {
    use crate::lexer::{Lexer, Lexicon};
    use crate::parser::{CompilerPipeline, Parser};

    let lexicon =
        Lexicon::from_path(std::path::Path::new("dict/core_map.json")).expect("load dictionary");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let mut types = TypeRegistry::new();
    let mut symbols = SymbolTable::default();
    let lowered = crate::hir::LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    }
    .lower_program_with_metadata(program)
    .expect("lower");
    let mut ctx = base_context();
    ctx.types = types;
    ctx.symbols = symbols;
    ctx.check_lowered_module(&lowered).err().unwrap_or_default()
}

fn affine_ok(source: &str) {
    let _guard = test_affine_override::Guard::enable();
    assert_eq!(check_source(source), [], "{source}");
}

fn affine_codes(source: &str, code: DiagnosticCode, count: usize) {
    let _guard = test_affine_override::Guard::enable();
    assert_eq!(check_source(source), vec![code; count], "{source}");
}

#[test]
fn production_classification_makes_aggregates_copy() {
    // Without the override, aggregate "moves" are plain copies (D5).
    let source = format!(
        "{POINT}function main() -> I64 begin\n    let a: Point = Point(1, 2);\n    let b: Point = a;\n    let d: Point = a;\n    let r: [I64; 2] = [1, 2];\n    let s: [I64; 2] = r;\n    return b.x + r[0];\nend\n"
    );
    assert_eq!(check_source(&source), []);
}

#[test]
fn affine_override_is_scoped_and_reset() {
    assert!(!test_affine_override::is_active());
    {
        let _outer = test_affine_override::Guard::enable();
        {
            let _inner = test_affine_override::Guard::enable();
            assert!(test_affine_override::is_active());
        }
        assert!(test_affine_override::is_active());
    }
    assert!(!test_affine_override::is_active());
}

#[test]
fn affine_aggregate_move_then_use_is_rejected() {
    affine_codes(
        &format!(
            "{POINT}function main() -> I64 begin\n    let a: Point = Point(1, 2);\n    let b: Point = a;\n    let d: Point = a;\n    return b.x;\nend\n"
        ),
        DiagnosticCode::UseAfterMove,
        1,
    );
    affine_codes(
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = a;\n    return a[0];\nend\n",
        DiagnosticCode::UseAfterMove,
        1,
    );
}

#[test]
fn affine_invalid_state_persists_after_diagnostic() {
    affine_codes(
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = a;\n    let x: I64 = a[0];\n    return a[1];\nend\n",
        DiagnosticCode::UseAfterMove,
        2,
    );
    affine_codes(
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    if true begin\n        let b: [I64; 2] = a;\n    end\n    let x: I64 = a[0];\n    return a[1];\nend\n",
        DiagnosticCode::MoveFromMaybeMovedValue,
        2,
    );
}

#[test]
fn affine_assignment_move_then_use_is_rejected_and_reassign_restores() {
    affine_codes(
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = [3, 4];\n    b = a;\n    return a[0];\nend\n",
        DiagnosticCode::UseAfterMove,
        1,
    );
    affine_ok(
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = a;\n    let n: [I64; 2] = [5, 6];\n    a = n;\n    return a[0] + b[0];\nend\n",
    );
}

#[test]
fn affine_primitive_copy_and_field_index_reads_do_not_consume() {
    affine_ok(
        "function main() -> I64 begin\n    let a: I64 = 1;\n    let b: I64 = a;\n    let d: I64 = a;\n    return b + d;\nend\n",
    );
    affine_ok(&format!(
        "{POINT}function main() -> I64 begin\n    let a: Point = Point(1, 2);\n    let x: I64 = a.x;\n    let y: I64 = a.y;\n    return x + y + a.x;\nend\n"
    ));
    affine_ok(
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let x: I64 = a[0];\n    return x + a[1];\nend\n",
    );
}

#[test]
fn affine_branch_disagreement_becomes_maybe_moved() {
    affine_codes(
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    if true begin\n        let b: [I64; 2] = a;\n    end else begin\n        let d: I64 = 0;\n    end\n    return a[0];\nend\n",
        DiagnosticCode::MoveFromMaybeMovedValue,
        1,
    );
    affine_codes(
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    if true begin\n        let b: [I64; 2] = a;\n    end\n    return a[0];\nend\n",
        DiagnosticCode::MoveFromMaybeMovedValue,
        1,
    );
    affine_codes(
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    if true begin\n        let b: [I64; 2] = a;\n    end else begin\n        let d: [I64; 2] = a;\n    end\n    return a[0];\nend\n",
        DiagnosticCode::UseAfterMove,
        1,
    );
}

#[test]
fn affine_loop_conservatively_joins() {
    affine_codes(
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 0;\n    while i < 1 begin\n        let b: [I64; 2] = a;\n        i = i + 1;\n    end\n    return a[0];\nend\n",
        DiagnosticCode::MoveFromMaybeMovedValue,
        2,
    );
    affine_codes(
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 0;\n    while i < 2 begin\n        let b: [I64; 2] = a;\n        i = i + 1;\n    end\n    return 0;\nend\n",
        DiagnosticCode::MoveFromMaybeMovedValue,
        1,
    );
    affine_ok(
        "function main() -> I64 begin\n    let i: I64 = 0;\n    while i < 2 begin\n        let a: [I64; 2] = [1, 2];\n        let b: [I64; 2] = a;\n        i = i + 1;\n    end\n    return i;\nend\n",
    );
}

#[test]
fn affine_return_terminated_branch_does_not_join() {
    affine_ok(&main_with(
        "    if i < 2 begin\n        let b: [I64; 2] = a;\n        return 0;\n    end\n    return a[0];\n",
    ));
    affine_codes(
        &main_with("    if i < 2 begin\n        let b: [I64; 2] = a;\n        return 0;\n    end else begin\n        let d: [I64; 2] = a;\n    end\n    return a[0];\n"),
        DiagnosticCode::UseAfterMove,
        1,
    );
    affine_codes(
        &main_with("    if i < 2 begin\n        let b: [I64; 2] = a;\n    end\n    return a[0];\n"),
        DiagnosticCode::MoveFromMaybeMovedValue,
        1,
    );
}

#[test]
fn affine_statements_after_terminator_have_no_effect() {
    affine_ok(&main_with(
        "    if i < 2 begin\n        return 0;\n        let b: [I64; 2] = a;\n    end\n    return a[0];\n",
    ));
    affine_ok(&main_with(
        "    let b: [I64; 2] = a;\n    return 0;\n    return a[0];\n",
    ));
}

#[test]
fn affine_break_and_continue_stop_state_propagation() {
    for term in ["break;", "continue;"] {
        affine_ok(&main_with(&format!(
            "    while i < 2 begin\n        i = i + 1;\n        {term}\n        let b: [I64; 2] = a;\n    end\n    return a[0];\n"
        )));
    }
    affine_codes(
        &main_with("    loop begin\n        let b: [I64; 2] = a;\n        break;\n    end\n    return a[0];\n"),
        DiagnosticCode::UseAfterMove,
        1,
    );
    affine_codes(
        &main_with("    while i < 2 begin\n        if i == 1 begin\n            let b: [I64; 2] = a;\n            break;\n        end\n        i = i + 1;\n    end\n    return a[0];\n"),
        DiagnosticCode::MoveFromMaybeMovedValue,
        1,
    );
    affine_ok(&main_with(
        "    while i < 2 begin\n        if i == 1 begin\n            let b: [I64; 2] = a;\n            return 0;\n        end\n        let x: I64 = a[0];\n        i = i + 1;\n    end\n    return a[0];\n",
    ));
    affine_codes(
        &main_with("    while i < 2 begin\n        i = i + 1;\n        let x: I64 = a[0];\n        let b: [I64; 2] = a;\n        continue;\n    end\n    return 0;\n"),
        DiagnosticCode::MoveFromMaybeMovedValue,
        2,
    );
}

// --- M13 D7 passing modes under the test-only affine override ---

const ARR: &str = "[I64; 2]";

/// `prelude` declares callees; `body` is the body of `main`.
fn modes(prelude: &str, body: &str) -> String {
    format!(
        "{prelude}function main() -> I64 begin\n    let a: {ARR} = [1, 2];\n    let d: {ARR} = [3, 4];\n{body}    return 0;\nend\n"
    )
}

#[test]
fn affine_sink_argument_marks_caller_local_moved() {
    let eat = format!("function eat(SINK x: {ARR}) -> I64 begin\n    return x[0];\nend\n");
    affine_ok(&modes(&eat, "    let r: I64 = eat(a);\n"));
    affine_codes(
        &modes(&eat, "    let r: I64 = eat(a);\n    let s: I64 = a[0];\n"),
        DiagnosticCode::UseAfterMove,
        1,
    );
    // Malay spelling is the same mode.
    let ambil = eat.replace("SINK", "AMBIL");
    affine_codes(
        &modes(&ambil, "    let r: I64 = eat(a);\n    let s: I64 = a[0];\n"),
        DiagnosticCode::UseAfterMove,
        1,
    );
}

#[test]
fn affine_inout_argument_stays_owned_and_must_be_owned() {
    let bump = format!("function bump(INOUT x: {ARR}) begin\n    x[0] = 9;\nend\n");
    affine_ok(&modes(
        &bump,
        "    bump(a);\n    bump(a);\n    let r: I64 = a[0];\n",
    ));
    affine_codes(
        &modes(&bump, &format!("    let b: {ARR} = a;\n    bump(a);\n")),
        DiagnosticCode::UseAfterMove,
        1,
    );
}

#[test]
fn affine_inout_argument_must_be_a_whole_local() {
    let bump = format!("function bump(INOUT x: {ARR}) begin\n    x[0] = 9;\nend\n");
    let prelude = format!(
        "{bump}function pick() -> {ARR} begin\n    let r: {ARR} = [5, 6];\n    return r;\nend\n"
    );
    affine_codes(
        &modes(&prelude, "    bump(pick());\n"),
        DiagnosticCode::InoutArgumentNotLocal,
        1,
    );
    // A bare array literal argument is also an LG-001 position rejection.
    let _guard = test_affine_override::Guard::enable();
    assert_eq!(
        check_source(&modes(&prelude, "    bump([7, 8]);\n")),
        [
            DiagnosticCode::UnsupportedConstruct,
            DiagnosticCode::InoutArgumentNotLocal
        ]
    );
    affine_codes(
        &format!(
            "{bump}function main() -> I64 begin\n    let r: [I64; 2] = [1, 2];\n    let g: [[I64; 2]; 1] = [r];\n    bump(g[0]);\n    return 0;\nend\n"
        ),
        DiagnosticCode::InoutArgumentNotLocal,
        1,
    );
}

#[test]
fn affine_inout_alias_conflict_is_rejected() {
    let two = format!("function two(INOUT x: {ARR}, y: {ARR}) begin\n    x[0] = y[0];\nend\n");
    affine_codes(
        &modes(&two, "    two(a, a);\n"),
        DiagnosticCode::InoutAliasConflict,
        1,
    );
    affine_ok(&modes(&two, "    two(a, d);\n"));
    let reads =
        format!("function two(x: {ARR}, y: {ARR}) -> I64 begin\n    return x[0] + y[0];\nend\n");
    affine_ok(&modes(&reads, "    let r: I64 = two(a, a);\n"));
}

#[test]
fn affine_let_parameter_cannot_move_out_or_be_reassigned() {
    let eat = format!("function eat(SINK x: {ARR}) -> I64 begin\n    return x[0];\nend\n");
    let bump = format!("function bump(INOUT x: {ARR}) begin\n    x[0] = 1;\nend\n");
    let cases = [
        format!("function f(p: {ARR}) -> I64 begin\n    let b: {ARR} = p;\n    return b[0];\nend\n"),
        format!("function f(p: {ARR}) -> {ARR} begin\n    return p;\nend\n"),
        format!("function f(p: {ARR}) -> I64 begin\n    let q: {ARR} = [1, 2];\n    p = q;\n    return 0;\nend\n"),
        format!("{eat}function f(p: {ARR}) -> I64 begin\n    return eat(p);\nend\n"),
        format!("{bump}function f(p: {ARR}) -> I64 begin\n    bump(p);\n    return 0;\nend\n"),
    ];
    for source in cases {
        let source = format!("{source}function main() -> I64 begin\n    return 0;\nend\n");
        affine_codes(&source, DiagnosticCode::MoveOutOfBorrowedParam, 1);
    }
    // Reading a `let` parameter stays fine.
    affine_ok(&format!(
        "function f(p: {ARR}) -> I64 begin\n    return p[0] + p[1];\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"
    ));
}

#[test]
fn affine_inout_parameter_cannot_move_out_but_can_be_rewritten() {
    let eat = format!("function eat(SINK x: {ARR}) -> I64 begin\n    return x[0];\nend\n");
    let bump = format!("function bump(INOUT x: {ARR}) begin\n    x[0] = 1;\nend\n");
    let cases = [
        format!("function f(INOUT p: {ARR}) -> I64 begin\n    let b: {ARR} = p;\n    return b[0];\nend\n"),
        format!("function f(INOUT p: {ARR}) -> {ARR} begin\n    return p;\nend\n"),
        format!("{eat}function f(INOUT p: {ARR}) -> I64 begin\n    return eat(p);\nend\n"),
    ];
    for source in cases {
        let source = format!("{source}function main() -> I64 begin\n    return 0;\nend\n");
        affine_codes(&source, DiagnosticCode::MoveOutOfBorrowedParam, 1);
    }
    // Rewriting in place and re-lending to another `inout` are allowed, and
    // rewriting does not make the parameter movable afterwards.
    affine_ok(&format!(
        "{bump}function f(INOUT p: {ARR}) -> I64 begin\n    let q: {ARR} = [1, 2];\n    p = q;\n    bump(p);\n    return p[0];\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"
    ));
    affine_codes(
        &format!(
            "function f(INOUT p: {ARR}) -> I64 begin\n    let q: {ARR} = [1, 2];\n    p = q;\n    let b: {ARR} = p;\n    return 0;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"
        ),
        DiagnosticCode::MoveOutOfBorrowedParam,
        1,
    );
}

#[test]
fn affine_sink_parameter_is_owned_and_movable() {
    affine_ok(&format!(
        "function f(SINK p: {ARR}) -> {ARR} begin\n    let b: {ARR} = p;\n    return b;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"
    ));
}

/// `code line:col-line:col | English | Malay`, one row per diagnostic.
fn constant_rows(source: &str) -> Vec<String> {
    check_diagnostics(source)
        .iter()
        .map(|d| {
            let s = d.primary_span;
            format!(
                "{:?} {}:{}-{}:{} | {} | {}",
                d.code,
                s.start_line,
                s.start_col,
                s.end_line,
                s.end_col,
                d.message_en(),
                d.message_ms()
            )
        })
        .collect()
}

#[test]
fn constant_diagnostics_are_pinned() {
    let cases: &[&str] = &[
        "const A: I64 = A;\n",
        "const A: I64 = A + A;\n",
        "const A: I64 = B + 1;\nconst B: I64 = A + 1;\n",
        "const A: I64 = 1 / 0;\n",
        "const A: I64 = 1 % 0;\n",
        "const A: I64 = 9223372036854775807 + 1 - 1;\n",
        "const M: U64 = 9223372036854775807 * 2 + 1;\nconst A: U64 = M * M;\n",
        "const A: I8 = 128;\n",
        "const A: I8 = -128;\nconst B: I8 = -A;\n",
        "const W: I64 = 1;\nconst N: I8 = W;\n",
        "const A: I64 = 1 / 0;\nconst B: I64 = A + 1;\nconst X: I64 = B;\n",
        "const A: I64 = 1 / 0 + (1 << 1);\n",
        "const X: I64 = B;\nconst A: I8 = 200;\nconst B: I64 = 1 << 1;\n",
    ];
    let actual: Vec<String> = cases
        .iter()
        .flat_map(|source| std::iter::once(format!("# {source:?}")).chain(constant_rows(source)))
        .collect();
    let expected: &[&str] = &[
        "# \"const A: I64 = A;\\n\"",
        "TypeMismatch 1:1-1:18 | Error: Constant definitions form a cycle | Ralat: Pengisytiharan pemalar membentuk kitaran",
        "# \"const A: I64 = A + A;\\n\"",
        "TypeMismatch 1:1-1:22 | Error: Constant definitions form a cycle | Ralat: Pengisytiharan pemalar membentuk kitaran",
        "# \"const A: I64 = B + 1;\\nconst B: I64 = A + 1;\\n\"",
        "TypeMismatch 1:1-1:22 | Error: Constant definitions form a cycle | Ralat: Pengisytiharan pemalar membentuk kitaran",
        "# \"const A: I64 = 1 / 0;\\n\"",
        "DivisionByZero 1:1-1:22 | Error: Division by zero | Ralat: Pembahagian dengan sifar",
        "# \"const A: I64 = 1 % 0;\\n\"",
        "DivisionByZero 1:1-1:22 | Error: Division by zero | Ralat: Pembahagian dengan sifar",
        "# \"const A: I64 = 9223372036854775807 + 1 - 1;\\n\"",
        "LiteralOutOfRange 1:1-1:44 | Error: Constant expression overflows its integer range | Ralat: Ungkapan pemalar melebihi julat integer",
        "# \"const M: U64 = 9223372036854775807 * 2 + 1;\\nconst A: U64 = M * M;\\n\"",
        "UnsupportedConstruct 1:1-1:44 | Error: Constant initializer must be a literal or a reference to a constant of the same type; integer constants may use arithmetic | Ralat: Pemula pemalar mestilah literal atau rujukan kepada pemalar dengan jenis yang sama; pemalar integer boleh menggunakan aritmetik",
        "# \"const A: I8 = 128;\\n\"",
        "LiteralOutOfRange 1:1-1:19 | Error: Integer literal 128 is out of range for type Primitive(I8) | Ralat: Literal integer 128 di luar julat jenis Primitive(I8)",
        "# \"const A: I8 = -128;\\nconst B: I8 = -A;\\n\"",
        "LiteralOutOfRange 2:1-2:18 | Error: Integer literal 128 is out of range for type Primitive(I8) | Ralat: Literal integer 128 di luar julat jenis Primitive(I8)",
        "# \"const W: I64 = 1;\\nconst N: I8 = W;\\n\"",
        "UnsupportedConstruct 2:1-2:17 | Error: Constant initializer must be a literal or a reference to a constant of the same type; integer constants may use arithmetic | Ralat: Pemula pemalar mestilah literal atau rujukan kepada pemalar dengan jenis yang sama; pemalar integer boleh menggunakan aritmetik",
        "# \"const A: I64 = 1 / 0;\\nconst B: I64 = A + 1;\\nconst X: I64 = B;\\n\"",
        "DivisionByZero 1:1-1:22 | Error: Division by zero | Ralat: Pembahagian dengan sifar",
        "# \"const A: I64 = 1 / 0 + (1 << 1);\\n\"",
        "DivisionByZero 1:1-1:33 | Error: Division by zero | Ralat: Pembahagian dengan sifar",
        "# \"const X: I64 = B;\\nconst A: I8 = 200;\\nconst B: I64 = 1 << 1;\\n\"",
        "LiteralOutOfRange 2:1-2:19 | Error: Integer literal 200 is out of range for type Primitive(I8) | Ralat: Literal integer 200 di luar julat jenis Primitive(I8)",
        "UnsupportedConstruct 3:1-3:23 | Error: Constant initializer must be a literal or a reference to a constant of the same type; integer constants may use arithmetic | Ralat: Pemula pemalar mestilah literal atau rujukan kepada pemalar dengan jenis yang sama; pemalar integer boleh menggunakan aritmetik",
    ];
    assert_eq!(actual, expected, "{}", actual.join("\n"));
}
