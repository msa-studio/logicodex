//! Statement lowering: AST statements become HIR statements, including channel annotation diagnostics. No semantic validation; semantic_gate decides meaning. New statement forms are added here.
use super::expressions::{lower_expr_ast, retype_to_expected, unknown_ref};
use super::generics::catalog_diagnostic;
use super::matching::lower_match_to_if;
use super::module::lower_type_ast;
use crate::ast;
use crate::hir::model::*;
use crate::hir::LoweringContext;
use crate::span::{Diagnostic, DiagnosticCode, Span, Spanned};

impl<'a> LoweringContext<'a> {
    fn lower_statement(&mut self, stmt: Spanned<StmtAst>) -> Option<Spanned<HirStmt>> {
        let span = stmt.span;
        let node = match stmt.node {
            StmtAst::Let {
                name,
                ty,
                value,
                initializer_span,
            } => {
                let expected_enum = ty.as_ref().and_then(|ty| self.enum_annotation_name(ty));
                if let (Some(expected), Some(expr)) = (expected_enum.as_deref(), value.as_ref()) {
                    self.check_expr_matches_expected_enum(expected, expr, span, "binding");
                }

                let mut value = value.map(|expr| self.lower_expr(expr, initializer_span));
                let declared = ty.map(|ty| self.lower_type(ty));
                if let (Some(declared), Some(value)) = (declared, value.as_mut()) {
                    retype_to_expected(self.types, value, declared.id);
                }
                let ty = declared
                    .or_else(|| value.as_ref().map(|expr| expr.ty))
                    .unwrap_or_else(|| unknown_ref(self.types));
                let local = self.symbols.define_local(name, ty);
                HirStmt::Let { local, ty, value }
            }
            StmtAst::Assign {
                target,
                value,
                target_span,
                value_span,
            } => {
                let target = self.lower_expr(target, target_span);
                let mut value = self.lower_expr(value, value_span);
                retype_to_expected(self.types, &mut value, target.ty.id);
                HirStmt::Assign { target, value }
            }
            StmtAst::If {
                condition,
                condition_span,
                then_branch,
                else_branch,
                control_origin,
            } => HirStmt::If {
                control_origin,
                condition: self.lower_expr(condition, condition_span),
                then_branch: self.lower_block(then_branch),
                else_branch: else_branch.map(|b| self.lower_block(b)),
            },
            StmtAst::While { condition, body } => HirStmt::While {
                condition: self.lower_expr(condition, span),
                body: self.lower_block(body),
            },
            StmtAst::Loop { body } => HirStmt::Loop {
                body: self.lower_block(body),
            },
            StmtAst::Break => HirStmt::Break { target_depth: 0 },
            StmtAst::Continue => HirStmt::Continue { target_depth: 0 },
            StmtAst::UnsafeBlock(block) => HirStmt::UnsafeBlock(self.lower_block(block)),
            StmtAst::HardwareZone(block) => HirStmt::HardwareZone(self.lower_block(block)),
            StmtAst::HardwareDecl { name, ty, address } => {
                let ty = ty
                    .map(|ty| self.lower_type(ty))
                    .unwrap_or_else(|| unknown_ref(self.types));
                let local = self.symbols.define_local(name, ty);
                HirStmt::HardwareDecl { local, ty, address }
            }
            StmtAst::Expr(expr) => HirStmt::Expr(self.lower_expr(expr, span)),
            StmtAst::Return(expr) => {
                if let (Some(expected), Some(expr)) =
                    (self.current_return_enum.clone(), expr.as_ref())
                {
                    self.check_expr_matches_expected_enum(&expected, expr, span, "return");
                }

                HirStmt::Return(expr.map(|expr| self.lower_expr(expr, span)))
            }
        };
        Some(Spanned { node, span })
    }

    pub(in crate::hir) fn lower_block(&mut self, block: BlockAst) -> HirBlock {
        self.symbols.enter_scope();
        let statements = block
            .statements
            .into_iter()
            .filter_map(|stmt| self.lower_statement(stmt))
            .collect();
        self.symbols.exit_scope();
        HirBlock { statements }
    }
}

/// A26b4-1: Stage B channels carry `I64` messages only (the runtime ABI is
/// `int64`). `lower_type_ast` erases `Msg`, so annotations are checked here,
/// on the AST, before erasure: `let` annotations and function/actor parameters.
pub(in crate::hir) fn channel_message_type_diagnostics(stmts: &[ast::Stmt]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    collect_channel_message_diagnostics(stmts, Span::unknown(), &mut out);
    out
}

fn check_channel_annotation(ty: &ast::Type, span: Span, out: &mut Vec<Diagnostic>) {
    if let ast::Type::Channel { message_type, .. } = ty {
        if !message_type.eq_ignore_ascii_case("i64") {
            out.push(catalog_diagnostic(
                DiagnosticCode::UnsupportedConstruct,
                span,
                "hir.channel_message_type_unsupported",
                &[("type", message_type.clone())],
            ));
        }
    }
}

fn collect_channel_message_diagnostics(
    stmts: &[ast::Stmt],
    enclosing: Span,
    out: &mut Vec<Diagnostic>,
) {
    use ast::Stmt;
    for stmt in stmts {
        match stmt {
            Stmt::Let {
                declared_type: Some(ty),
                span,
                ..
            } => check_channel_annotation(ty, *span, out),
            Stmt::Function {
                params, body, span, ..
            }
            | Stmt::GenericFunction {
                params, body, span, ..
            } => {
                for param in params {
                    check_channel_annotation(&param.ty, *span, out);
                }
                collect_channel_message_diagnostics(body, *span, out);
            }
            // A26b4-3: the whole actor declaration span (`Param` carries none).
            Stmt::Actor {
                params, body, span, ..
            } => {
                for param in params {
                    check_channel_annotation(&param.ty, *span, out);
                }
                collect_channel_message_diagnostics(body, enclosing, out);
            }
            Stmt::TestFunction { body, span, .. } => {
                collect_channel_message_diagnostics(body, *span, out)
            }
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect_channel_message_diagnostics(then_branch, enclosing, out);
                collect_channel_message_diagnostics(else_branch, enclosing, out);
            }
            Stmt::While { body, .. }
            | Stmt::Loop { body }
            | Stmt::For { body, .. }
            | Stmt::UnsafeBlock { body }
            | Stmt::HardwareZone { body } => {
                collect_channel_message_diagnostics(body, enclosing, out)
            }
            Stmt::Block(body) => collect_channel_message_diagnostics(body, enclosing, out),
            Stmt::Match { arms, .. } => {
                for arm in arms {
                    collect_channel_message_diagnostics(&arm.body, enclosing, out);
                }
            }
            _ => {}
        }
    }
}

pub(in crate::hir) fn ast_stmt_span(stmt: &ast::Stmt) -> Span {
    match stmt {
        ast::Stmt::Function { span, .. }
        | ast::Stmt::TestFunction { span, .. }
        | ast::Stmt::Let { span, .. }
        | ast::Stmt::Assign { span, .. }
        | ast::Stmt::Return { span, .. }
        | ast::Stmt::Print { span, .. }
        | ast::Stmt::Break { span }
        | ast::Stmt::Continue { span } => *span,
        _ => Span::unknown(),
    }
}

pub(in crate::hir) fn lower_spanned_stmt(stmt: ast::Stmt) -> Spanned<StmtAst> {
    let span = ast_stmt_span(&stmt);
    Spanned {
        node: lower_stmt_ast(stmt),
        span,
    }
}
pub(in crate::hir) fn lower_stmt_ast(stmt: ast::Stmt) -> StmtAst {
    use ast::Stmt;
    match stmt {
        Stmt::Let {
            name,
            declared_type,
            value,
            initializer_span,
            ..
        } => StmtAst::Let {
            name,
            ty: declared_type.map(lower_type_ast),
            value: Some(lower_expr_ast(value)),
            initializer_span,
        },
        Stmt::Print { value, span } => StmtAst::Expr(ExprAst::Call {
            callee: Box::new(ExprAst::Variable("print".to_string())),
            args: vec![lower_expr_ast(value)],
            span,
            arg_spans: vec![span],
        }),
        Stmt::Return { value, .. } => StmtAst::Return(Some(lower_expr_ast(value))),
        Stmt::ExprStmt { value } => StmtAst::Expr(lower_expr_ast(value)),
        Stmt::Assign {
            target,
            value,
            target_span,
            value_span,
            ..
        } => StmtAst::Assign {
            target: lower_expr_ast(target),
            value: lower_expr_ast(value),
            target_span,
            value_span,
        },
        Stmt::If {
            condition,
            condition_span,
            then_branch,
            else_branch,
        } => StmtAst::If {
            condition: lower_expr_ast(condition),
            condition_span,
            control_origin: HirControlOrigin::Plain,
            then_branch: BlockAst {
                statements: then_branch.into_iter().map(lower_spanned_stmt).collect(),
            },
            else_branch: Some(BlockAst {
                statements: else_branch.into_iter().map(lower_spanned_stmt).collect(),
            }),
        },
        Stmt::While { condition, body } => StmtAst::While {
            condition: lower_expr_ast(condition),
            body: BlockAst {
                statements: body.into_iter().map(lower_spanned_stmt).collect(),
            },
        },
        Stmt::Loop { body } => StmtAst::Loop {
            body: BlockAst {
                statements: body.into_iter().map(lower_spanned_stmt).collect(),
            },
        },
        Stmt::Break { .. } => StmtAst::Break,
        Stmt::Continue { .. } => StmtAst::Continue,
        Stmt::UnsafeBlock { body } => StmtAst::UnsafeBlock(BlockAst {
            statements: body.into_iter().map(lower_spanned_stmt).collect(),
        }),
        // hardware zone preserved; codegen emits its memory ops as
        // volatile MMIO (see emit_hardware_zone). Body is lowered like a block.
        Stmt::HardwareZone { body } => StmtAst::HardwareZone(BlockAst {
            statements: body.into_iter().map(lower_spanned_stmt).collect(),
        }),
        // hardware register decl binds `name` to a fixed
        // MMIO address; codegen resolves it via inttoptr (not an alloca).
        Stmt::HardwareDecl { name, ty, address } => StmtAst::HardwareDecl {
            name,
            ty: Some(lower_type_ast(ty)),
            address: match address {
                ast::Expr::AddressOfLiteral(v) => v,
                _ => 0,
            },
        },
        Stmt::Use { .. } => {
            // Use imports are not yet HIR-lowered.
            StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit))
        }
        Stmt::Function { .. }
        | Stmt::TestFunction { .. }
        | Stmt::StructDecl { .. }
        | Stmt::EnumDecl { .. }
        | Stmt::GenericFunction { .. }
        | Stmt::GenericEnumDecl { .. }
        | Stmt::ExternBlock { .. } => {
            // These should have been extracted at the item level, not statements
            StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit))
        }
        Stmt::Match { value, arms } => lower_match_to_if(value, arms),
        _ => StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit)),
    }
}
