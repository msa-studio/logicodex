//! Root constants: report what `hir::const_eval` rejects, else substitute each use with a typed literal so the ordinary checks see literals only.
use super::context::SemanticContext;
use crate::hir::const_eval::{evaluate_constants, ConstError, ConstErrorKind};
use crate::hir::{
    HirBlock, HirConst, HirExpr, HirExprKind, HirItem, HirModule, HirStmt, LiteralAst, SymbolId,
};
use crate::span::{Diagnostic, DiagnosticCode, Span};
use std::collections::HashMap;

type Literals = HashMap<SymbolId, LiteralAst>;

impl SemanticContext {
    /// `Ok(None)` when the module declares no constant and needs no rewrite.
    pub(super) fn fold_constants(
        &mut self,
        module: &HirModule,
    ) -> Result<Option<HirModule>, Vec<Diagnostic>> {
        let ordered: Vec<(&HirConst, Span)> = module
            .items
            .iter()
            .filter_map(|item| match &item.node {
                HirItem::Const(decl) => Some((decl, item.span)),
                _ => None,
            })
            .collect();
        if ordered.is_empty() {
            return Ok(None);
        }
        // Diagnostics already present (a `match` judged before) are not constant failures.
        let earlier = self.diagnostics.len();
        let (literals, errors) = evaluate_constants(&self.types, &ordered, &HashMap::new());
        for error in errors {
            self.report_const_error(error);
        }
        if self.diagnostics.len() > earlier {
            // Dependencies are evaluated first; report in source order.
            self.diagnostics.sort_by_key(|diagnostic| {
                let span = diagnostic.primary_span;
                (span.file_id.0, span.start_line, span.start_col)
            });
            self.diagnostics.dedup();
            return Err(self.diagnostics.clone());
        }
        let mut folded = module.clone();
        for item in &mut folded.items {
            match &mut item.node {
                HirItem::Function(function) => replace_block(&mut function.body, &literals),
                HirItem::Const(decl) => replace_expr(&mut decl.value, &literals),
                HirItem::Struct(_) | HirItem::Enum(_) | HirItem::ExternFunction(_) => {}
            }
        }
        Ok(Some(folded))
    }

    fn report_const_error(&mut self, ConstError { kind, span }: ConstError) {
        match kind {
            ConstErrorKind::Cycle => self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.constant_cycle",
                &[],
            ),
            ConstErrorKind::DivisionByZero => self.push_error(
                DiagnosticCode::DivisionByZero,
                span,
                "semantic_gate.division_by_zero",
                &[],
            ),
            ConstErrorKind::Overflow => self.push_error(
                DiagnosticCode::LiteralOutOfRange,
                span,
                "semantic_gate.constant_overflow",
                &[],
            ),
            ConstErrorKind::LiteralOutOfRange { value, ty } => {
                self.check_integer_literal_fits(value, ty, span)
            }
            ConstErrorKind::ArrayLengthOutOfRange { value } => self.push_error(
                DiagnosticCode::LiteralOutOfRange,
                span,
                "hir.array_length_invalid",
                &[("length", value.to_string())],
            ),
            ConstErrorKind::ArrayLengthNotInteger => self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "hir.array_length_invalid",
                &[("length", "<non-integer>".to_string())],
            ),
            ConstErrorKind::Invalid => self.push_error(
                DiagnosticCode::UnsupportedConstruct,
                span,
                "semantic_gate.constant_expression_invalid",
                &[],
            ),
        }
    }
}

fn replace_block(block: &mut HirBlock, literals: &Literals) {
    for stmt in &mut block.statements {
        replace_stmt(&mut stmt.node, literals);
    }
}

// No wildcard arms below: a new statement or expression form must be handled here.
fn replace_stmt(stmt: &mut HirStmt, literals: &Literals) {
    match stmt {
        HirStmt::Let { value, .. } | HirStmt::Return(value) => {
            if let Some(value) = value {
                replace_expr(value, literals);
            }
        }
        HirStmt::Assign { target, value } => {
            // Assigning to a constant stays a use of its name, not of its value.
            if !matches!(target.kind, HirExprKind::Global(_)) {
                replace_expr(target, literals);
            }
            replace_expr(value, literals);
        }
        HirStmt::If {
            condition,
            then_branch,
            else_branch,
            control_origin: _,
        } => {
            replace_expr(condition, literals);
            replace_block(then_branch, literals);
            if let Some(else_branch) = else_branch {
                replace_block(else_branch, literals);
            }
        }
        HirStmt::While { condition, body } => {
            replace_expr(condition, literals);
            replace_block(body, literals);
        }
        HirStmt::Loop { body } | HirStmt::UnsafeBlock(body) | HirStmt::HardwareZone(body) => {
            replace_block(body, literals)
        }
        HirStmt::Expr(expr) => replace_expr(expr, literals),
        HirStmt::Match {
            holds, value, arms, ..
        } => {
            for hold in holds {
                replace_stmt(&mut hold.node, literals);
            }
            replace_expr(value, literals);
            for arm in arms {
                if let Some(test) = &mut arm.test {
                    replace_expr(test, literals);
                }
                replace_block(&mut arm.body, literals);
            }
        }
        HirStmt::Break { .. } | HirStmt::Continue { .. } | HirStmt::HardwareDecl { .. } => {}
    }
}

fn replace_expr(expr: &mut HirExpr, literals: &Literals) {
    match &mut expr.kind {
        HirExprKind::Global(symbol) => {
            if let Some(literal) = literals.get(symbol) {
                expr.kind = HirExprKind::Literal(literal.clone());
            }
        }
        HirExprKind::Binary { left, right, .. } => {
            replace_expr(left, literals);
            replace_expr(right, literals);
        }
        HirExprKind::Part {
            base, start, end, ..
        } => {
            replace_expr(base, literals);
            replace_expr(start, literals);
            replace_expr(end, literals);
        }
        HirExprKind::Index { base, index } => {
            replace_expr(base, literals);
            replace_expr(index, literals);
        }
        HirExprKind::ChannelSend { channel, value } => {
            replace_expr(channel, literals);
            replace_expr(value, literals);
        }
        HirExprKind::CallRef { callee, args, .. } => {
            replace_expr(callee, literals);
            for arg in args {
                replace_expr(arg, literals);
            }
        }
        HirExprKind::Call { args, .. } | HirExprKind::Spawn { args, .. } => {
            for arg in args {
                replace_expr(arg, literals);
            }
        }
        HirExprKind::ArrayLiteral { elements } => {
            for element in elements {
                replace_expr(element, literals);
            }
        }
        HirExprKind::ArrayFill { value: inner }
        | HirExprKind::Try { value: inner, .. }
        | HirExprKind::Unary { expr: inner, .. }
        | HirExprKind::Cast { expr: inner, .. }
        | HirExprKind::Field { base: inner, .. }
        | HirExprKind::ResultOk { value: inner }
        | HirExprKind::ResultErr { value: inner }
        | HirExprKind::OptionSome { value: inner }
        | HirExprKind::ChannelCreate { capacity: inner }
        | HirExprKind::ChannelRecv { channel: inner }
        | HirExprKind::ChannelTrySend { value: inner, .. }
        | HirExprKind::Sleep { duration_ms: inner }
        | HirExprKind::ChannelTimeoutRecv {
            timeout_ms: inner, ..
        } => replace_expr(inner, literals),
        HirExprKind::Literal(_)
        | HirExprKind::Local(_)
        | HirExprKind::FunctionRef { .. }
        | HirExprKind::OptionNone
        | HirExprKind::Join { .. }
        | HirExprKind::ChannelTryRecv { .. }
        | HirExprKind::Yield => {}
    }
}
