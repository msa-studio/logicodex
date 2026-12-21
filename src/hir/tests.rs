//! HIR unit tests, compiled under cfg(test) only. Reach internals through use super::*; add new cases instead of rewriting existing assertions.
use super::*;

fn spanned<T>(node: T) -> Spanned<T> {
    Spanned {
        node,
        span: Span::unknown(),
    }
}

#[test]
fn unary_negate_lowers_to_negate_not_unit() {
    // Regression: `-5` used to fall through to the `_` arm in lower_expr_ast
    // and become Unit (compiling to 0). It must lower to Unary(Negate, 5).
    let expr = ast::Expr::Unary {
        op: "-".to_string(),
        operand: Box::new(ast::Expr::Integer(5)),
    };
    match lower_expr_ast(expr) {
        ExprAst::Unary { op, expr } => {
            assert_eq!(op, UnaryOpAst::Negate);
            assert_eq!(*expr, ExprAst::Literal(LiteralAst::Integer(5)));
        }
        other => panic!("expected Unary(Negate), got {other:?}"),
    }
}

#[test]
fn unary_logical_not_lowers_to_logical_not() {
    let expr = ast::Expr::Unary {
        op: "!".to_string(),
        operand: Box::new(ast::Expr::Boolean(true)),
    };
    match lower_expr_ast(expr) {
        ExprAst::Unary { op, .. } => assert_eq!(op, UnaryOpAst::LogicalNot),
        other => panic!("expected Unary(LogicalNot), got {other:?}"),
    }
}

#[test]
fn lowers_function_params_let_and_return() {
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut ctx = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let module = ModuleAst {
        items: vec![spanned(ItemAst::Function(FunctionAst {
            name: "main".to_string(),
            params: vec![ParamAst {
                name: "x".to_string(),
                ty: TypeAst::Named("i64".to_string()),
                mode: ast::ParamMode::Let,
            }],
            return_type: Some(TypeAst::Named("i64".to_string())),
            body: BlockAst {
                statements: vec![
                    spanned(StmtAst::Let {
                        name: "y".to_string(),
                        ty: None,
                        value: Some(ExprAst::Variable("x".to_string())),
                        initializer_span: Span::unknown(),
                    }),
                    spanned(StmtAst::Return(Some(ExprAst::Variable("y".to_string())))),
                ],
            },
            is_unsafe: false,
            is_public: false,
        }))],
    };

    let hir = ctx.lower_module(module).expect("lowering must succeed");
    let ids = types.primitive_ids();
    match &hir.items[0].node {
        HirItem::Function(function) => {
            assert_eq!(function.params[0].ty.id, ids.i64_);
            assert_eq!(function.body.statements.len(), 2);
            assert_eq!(function.safety, SafetyContext::Safe);
        }
        other => panic!("unexpected item: {other:?}"),
    }
}

#[test]
fn reports_unknown_variable_with_bilingual_diagnostic() {
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut ctx = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let module = ModuleAst {
        items: vec![spanned(ItemAst::Function(FunctionAst {
            name: "main".to_string(),
            params: Vec::new(),
            return_type: Some(TypeAst::Unit),
            body: BlockAst {
                statements: vec![spanned(StmtAst::Expr(ExprAst::Variable(
                    "missing".to_string(),
                )))],
            },
            is_unsafe: false,
            is_public: false,
        }))],
    };

    let diagnostics = ctx
        .lower_module(module)
        .expect_err("unknown variable should fail");
    assert_eq!(diagnostics[0].code, DiagnosticCode::UnknownName);
    assert!(diagnostics[0].message_ms().contains("Ralat:"));
    assert!(diagnostics[0].message_en().contains("Error:"));
}

#[test]
fn lowers_extern_function_to_callable() {
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut ctx = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let module = ModuleAst {
        items: vec![spanned(ItemAst::ExternBlock(ExternBlockAst {
            abi: crate::abi::CallingConvention::C,
            functions: vec![ExternFnAst {
                name: "puts".to_string(),
                params: vec![ParamAst {
                    name: "s".to_string(),
                    ty: TypeAst::Named("string".to_string()),
                    mode: ast::ParamMode::Let,
                }],
                return_type: TypeAst::Named("i32".to_string()),
                is_variadic: false,
            }],
        }))],
    };
    let hir = ctx
        .lower_module(module)
        .expect("extern lowering should succeed");
    assert!(matches!(hir.items[0].node, HirItem::ExternFunction(_)));
}

fn callable_table() -> (SymbolTable, CallableId, TypeId) {
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let callable = symbols.define_callable("probe");
    let i64_type = types.primitive(PrimitiveType::I64);
    symbols.set_callable_params(callable, Vec::new());
    symbols.set_callable_param_enums(callable, Vec::new());
    symbols.set_callable_return(callable, i64_type);
    symbols.set_callable_return_enum(callable, None);
    symbols.set_callable_policy(
        callable,
        HirCallableKind::Function,
        false,
        HirCallableValueUse::Value,
    );
    (symbols, callable, i64_type)
}

#[test]
fn callable_metadata_missing_parameter_types_fails_closed() {
    let symbols = SymbolTable {
        callables: HashMap::from([("probe".to_string(), CallableId(0))]),
        ..SymbolTable::default()
    };
    let error = symbols
        .callable_signatures_snapshot()
        .expect_err("missing parameter types must fail");
    assert!(error.contains("parameter types"));
}

#[test]
fn callable_metadata_missing_parameter_enum_annotations_fails_closed() {
    let (mut symbols, callable, _) = callable_table();
    symbols.callable_param_enums.remove(&callable);
    let error = symbols
        .callable_signatures_snapshot()
        .expect_err("missing parameter enum annotations must fail");
    assert!(error.contains("parameter enum annotations"));
}

#[test]
fn callable_metadata_missing_return_type_fails_closed() {
    let (mut symbols, callable, _) = callable_table();
    symbols.callable_returns.remove(&callable);
    let error = symbols
        .callable_signatures_snapshot()
        .expect_err("missing return type must fail");
    assert!(error.contains("return type"));
}

#[test]
fn callable_metadata_missing_return_enum_annotation_fails_closed() {
    let (mut symbols, callable, _) = callable_table();
    symbols.callable_return_enums.remove(&callable);
    let error = symbols
        .callable_signatures_snapshot()
        .expect_err("missing return enum annotation must fail");
    assert!(error.contains("return enum annotation"));
}

#[test]
fn callable_metadata_missing_policy_fails_closed() {
    let (mut symbols, callable, _) = callable_table();
    symbols.callable_policies.remove(&callable);
    let error = symbols
        .callable_signatures_snapshot()
        .expect_err("missing callable policy must fail");
    assert!(error.contains("callable policy"));
}

#[test]
fn callable_metadata_parameter_annotation_mismatch_fails_closed() {
    let (mut symbols, callable, i64_type) = callable_table();
    symbols.set_callable_params(callable, vec![i64_type]);
    symbols.set_callable_param_enums(callable, Vec::new());
    let error = symbols
        .callable_signatures_snapshot()
        .expect_err("parameter metadata mismatch must fail");
    assert!(error.contains("1 parameter types but 0 enum annotations"));
}
