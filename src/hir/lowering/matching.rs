//! Match lowering: rewrites match onto if chains over tag and payload fields. Syntactic rewrite only; exhaustiveness and meaning checks belong to semantic_gate. Add new patterns here.
use super::expressions::lower_expr_ast;
use super::statements::{lower_spanned_stmt, lower_stmt_ast, unlowered_form};
use crate::ast;
use crate::hir::builtins::MATCH_TEMP_PREFIX;
use crate::hir::model::*;
use crate::span::{Span, Spanned};

/// Lower a `MATCH value { pat => body, ... }` into a nested if/else chain.
///
/// Integer/enum patterns become equality tests. Result patterns are lowered
/// through the transitional scalar ABI:
///
/// - `Ok(v)`  = `(payload << 1) | 1`
/// - `Err(e)` = `(payload << 1)`
///
/// Match destructuring uses `(value & 1)` as the branch tag and `(value >> 1)`
/// as the payload binding. This is not the final ADT layout; it is a compiler
/// foundation step that preserves Ok/Err meaning instead of silently dropping
/// arms.
///
/// The value is evaluated once, before any arm is tested, and every arm is a
/// scope.
pub(in crate::hir) fn lower_match_to_if(value: ast::Expr, arms: Vec<ast::MatchArm>) -> StmtAst {
    fn int_lit(value: i64) -> ExprAst {
        ExprAst::Literal(LiteralAst::Integer(value))
    }

    fn bin(left: ExprAst, op: BinaryOpAst, right: ExprAst) -> ExprAst {
        ExprAst::Binary {
            left: Box::new(left),
            op,
            right: Box::new(right),
        }
    }

    fn eq(left: ExprAst, right: ExprAst) -> ExprAst {
        bin(left, BinaryOpAst::Eq, right)
    }

    fn result_abi_value(value: ExprAst) -> ExprAst {
        ExprAst::Cast {
            expr: Box::new(value),
            target: TypeAst::Named("i64".to_string()),
        }
    }

    fn result_tag(value: ExprAst) -> ExprAst {
        bin(result_abi_value(value), BinaryOpAst::BitAnd, int_lit(1))
    }

    fn result_payload(value: ExprAst) -> ExprAst {
        bin(result_abi_value(value), BinaryOpAst::ShiftRight, int_lit(1))
    }

    /// Splits off the part of the value that must run first. Variables, literals
    /// and their fields are re-read without effect, and binding a field would
    /// move an owned value out of its struct.
    fn split_root(value: ExprAst, temp: &str) -> (Option<ExprAst>, ExprAst) {
        match value {
            ExprAst::Variable(_) | ExprAst::Literal(_) => (None, value),
            ExprAst::Field { base, field } => {
                let (root, base) = split_root(*base, temp);
                let base = Box::new(base);
                (root, ExprAst::Field { base, field })
            }
            other => (Some(other), ExprAst::Variable(temp.to_string())),
        }
    }

    fn mk_body_block(body: Vec<ast::Stmt>) -> BlockAst {
        BlockAst {
            statements: body.into_iter().map(lower_spanned_stmt).collect(),
        }
    }

    fn option_abi_value(value: ExprAst) -> ExprAst {
        ExprAst::Cast {
            expr: Box::new(value),
            target: TypeAst::Named("i64".to_string()),
        }
    }

    fn option_tag(value: ExprAst) -> ExprAst {
        bin(option_abi_value(value), BinaryOpAst::BitAnd, int_lit(1))
    }

    fn option_payload(value: ExprAst) -> ExprAst {
        bin(option_abi_value(value), BinaryOpAst::ShiftRight, int_lit(1))
    }

    fn mk_bound_block(binding: String, payload: ExprAst, body: Vec<ast::Stmt>) -> BlockAst {
        let mut statements = Vec::with_capacity(body.len() + 1);
        statements.push(Spanned {
            node: StmtAst::Let {
                name: binding,
                ty: Some(TypeAst::Named("i64".to_string())),
                value: Some(payload),
                initializer_span: Span::unknown(),
            },
            span: Span::unknown(),
        });
        statements.extend(body.into_iter().map(|s| Spanned {
            node: lower_stmt_ast(s),
            span: Span::unknown(),
        }));
        BlockAst { statements }
    }

    let temp = format!("{MATCH_TEMP_PREFIX}value");
    let (root, value_ast) = split_root(lower_expr_ast(value), &temp);
    let mut else_branch: Option<BlockAst> = None;
    let mut conditional: Vec<(ExprAst, BlockAst)> = Vec::new();
    let mut has_wildcard = false;
    let mut has_ok = false;
    let mut has_err = false;
    let mut has_some = false;
    let mut has_none = false;

    for arm in arms {
        match arm.pattern {
            ast::MatchPattern::Wildcard => {
                has_wildcard = true;
                else_branch = Some(mk_body_block(arm.body));
            }
            ast::MatchPattern::Ok { binding } => {
                has_ok = true;
                let condition = eq(result_tag(value_ast.clone()), int_lit(1));
                let body = mk_bound_block(binding, result_payload(value_ast.clone()), arm.body);
                conditional.push((condition, body));
            }
            ast::MatchPattern::Err { binding } => {
                has_err = true;
                let condition = eq(result_tag(value_ast.clone()), int_lit(0));
                let body = mk_bound_block(binding, result_payload(value_ast.clone()), arm.body);
                conditional.push((condition, body));
            }
            ast::MatchPattern::Some { binding } => {
                has_some = true;
                let condition = eq(option_tag(value_ast.clone()), int_lit(1));
                let body = mk_bound_block(binding, option_payload(value_ast.clone()), arm.body);
                conditional.push((condition, body));
            }
            ast::MatchPattern::None => {
                has_none = true;
                let condition = eq(option_tag(value_ast.clone()), int_lit(0));
                conditional.push((condition, mk_body_block(arm.body)));
            }
            ast::MatchPattern::Identifier(name) => {
                let pat = ExprAst::EnumVariant {
                    enum_name: String::new(),
                    variant: name,
                };
                conditional.push((eq(value_ast.clone(), pat), mk_body_block(arm.body)));
            }
            ast::MatchPattern::Literal(expr) => {
                conditional.push((
                    eq(value_ast.clone(), lower_expr_ast(expr)),
                    mk_body_block(arm.body),
                ));
            }
            // A12-2.5: a payload-less `Enum::Variant` arm of a plain enum
            // (user enums and the built-in `IoError`) is an i64 tag test.
            ast::MatchPattern::Variant {
                enum_name,
                variant,
                binding: None,
            } => {
                let pat = ExprAst::EnumVariant { enum_name, variant };
                conditional.push((eq(value_ast.clone(), pat), mk_body_block(arm.body)));
            }
            ast::MatchPattern::Tuple(_) => unlowered_form("tuple match pattern"),
            ast::MatchPattern::Variant { .. } => {}
        }
    }

    let match_origin = if has_wildcard || (has_ok && has_err) || (has_some && has_none) {
        HirControlOrigin::LoweredExhaustiveMatch
    } else {
        HirControlOrigin::Plain
    };

    let tested = !conditional.is_empty();
    let mut acc: Option<BlockAst> = else_branch;
    for (condition, body) in conditional.into_iter().rev() {
        let if_stmt = StmtAst::If {
            condition,
            condition_span: Span::unknown(),
            then_branch: body,
            else_branch: acc.take(),
            control_origin: match_origin,
        };
        acc = Some(BlockAst {
            statements: vec![Spanned {
                node: if_stmt,
                span: Span::unknown(),
            }],
        });
    }

    let mut statements = Vec::new();
    if let Some(root) = root {
        // With no arm to test, run it unbound: a Unit call has no value to bind.
        // An array literal is only accepted as an initializer.
        let node = if tested || matches!(root, ExprAst::ArrayLiteral { .. }) {
            StmtAst::Let {
                name: temp,
                ty: None,
                value: Some(root),
                initializer_span: Span::unknown(),
            }
        } else {
            StmtAst::Expr(root)
        };
        statements.push(Spanned {
            node,
            span: Span::unknown(),
        });
    }
    statements.extend(acc.into_iter().flat_map(|block| block.statements));

    // A lone statement that declares no name needs no scope of its own.
    match statements.as_slice() {
        [] => StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit)),
        [only]
            if !matches!(
                only.node,
                StmtAst::Let { .. } | StmtAst::HardwareDecl { .. }
            ) =>
        {
            statements.remove(0).node
        }
        // HIR has no plain block: `semantic_gate` and codegen read a literal-true
        // exhaustive `if` without `else` as one.
        _ => StmtAst::If {
            condition: ExprAst::Literal(LiteralAst::Boolean(true)),
            condition_span: Span::unknown(),
            then_branch: BlockAst { statements },
            else_branch: None,
            control_origin: HirControlOrigin::LoweredExhaustiveMatch,
        },
    }
}
