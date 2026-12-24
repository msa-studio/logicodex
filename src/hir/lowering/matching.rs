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

    fn bind(name: &str, value: ExprAst, binds: &mut Vec<(String, ExprAst)>) -> ExprAst {
        let name = format!("{MATCH_TEMP_PREFIX}{name}");
        binds.push((name.clone(), value));
        ExprAst::Variable(name)
    }

    /// The same set as `fold_constant_index` in `semantic_gate/arrays.rs`, so a
    /// constant out-of-range index stays a compile error. Keep the two equal.
    fn is_constant_index(index: &ExprAst) -> bool {
        match index {
            // Any literal: a suffixed one is not folded but needs no runtime guard.
            ExprAst::Literal(_) => true,
            ExprAst::Unary {
                op: UnaryOpAst::Negate,
                expr,
            } => is_constant_index(expr),
            ExprAst::Binary {
                left,
                op: BinaryOpAst::Add | BinaryOpAst::Sub | BinaryOpAst::Mul,
                right,
            } => is_constant_index(left) && is_constant_index(right),
            _ => false,
        }
    }

    /// Keeps field and index accesses a place, so nothing is moved out of its
    /// owner, and binds what must run first, in source order. Every non-constant
    /// index is bound: a later index may change a variable through `INOUT`.
    fn split_place(value: ExprAst, binds: &mut Vec<(String, ExprAst)>) -> ExprAst {
        match value {
            ExprAst::Variable(_) | ExprAst::Literal(_) => value,
            ExprAst::Field { base, field } => {
                let base = Box::new(split_place(*base, binds));
                ExprAst::Field { base, field }
            }
            ExprAst::Index { base, index } => {
                let base = Box::new(split_place(*base, binds));
                let index = Box::new(match *index {
                    constant if is_constant_index(&constant) => constant,
                    other => bind(&format!("index{}", binds.len()), other, binds),
                });
                ExprAst::Index { base, index }
            }
            root => bind("value", root, binds),
        }
    }

    fn root_of(place: &mut ExprAst) -> &mut ExprAst {
        match place {
            ExprAst::Field { base, .. } | ExprAst::Index { base, .. } => root_of(base),
            root => root,
        }
    }

    /// Whether evaluating the place can do anything: run code or trap.
    fn has_effect(place: &ExprAst) -> bool {
        match place {
            ExprAst::Variable(_) | ExprAst::Literal(_) => false,
            ExprAst::Field { base, .. } => has_effect(base),
            _ => true,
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

    // With no arm to test, the place runs once, unbound: a Unit call has no
    // value to bind. An array literal is only accepted as an initializer.
    let tested = arms
        .iter()
        .any(|arm| !matches!(arm.pattern, ast::MatchPattern::Wildcard));
    let mut binds = Vec::new();
    let mut value_ast = lower_expr_ast(value);
    if tested {
        value_ast = split_place(value_ast, &mut binds);
    } else {
        let root = root_of(&mut value_ast);
        if matches!(root, ExprAst::ArrayLiteral { .. }) {
            let literal = std::mem::replace(root, ExprAst::Literal(LiteralAst::Unit));
            *root = bind("value", literal, &mut binds);
        }
    }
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
                bindings,
            } if bindings.is_empty() => {
                let pat = ExprAst::EnumVariant { enum_name, variant };
                conditional.push((eq(value_ast.clone(), pat), mk_body_block(arm.body)));
            }
            ast::MatchPattern::Tuple(_) => unlowered_form("tuple match pattern"),
            ast::MatchPattern::QualifiedVariant { .. } => {
                unlowered_form("unresolved qualified pattern")
            }
            ast::MatchPattern::Variant { .. } => {}
        }
    }

    let match_origin = if has_wildcard || (has_ok && has_err) || (has_some && has_none) {
        HirControlOrigin::LoweredExhaustiveMatch
    } else {
        HirControlOrigin::Plain
    };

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

    let spanned = |node| Spanned {
        node,
        span: Span::unknown(),
    };
    let mut statements: Vec<_> = binds
        .into_iter()
        .map(|(name, value)| {
            spanned(StmtAst::Let {
                name,
                ty: None,
                value: Some(value),
                initializer_span: Span::unknown(),
            })
        })
        .collect();
    if !tested && has_effect(&value_ast) {
        statements.push(spanned(StmtAst::Expr(value_ast)));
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
