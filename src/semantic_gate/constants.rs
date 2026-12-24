//! Root constants: fold every `const` in source order, then substitute each use with a typed literal so the ordinary checks see literals only.
use super::context::SemanticContext;
use crate::hir::{
    BinaryOpAst, HirBlock, HirConst, HirExpr, HirExprKind, HirItem, HirModule, HirStmt, LiteralAst,
    SymbolId, UnaryOpAst,
};
use crate::span::{Diagnostic, DiagnosticCode, Span};
use crate::types::TypeKind;
use std::collections::HashMap;

type Declarations<'a> = HashMap<SymbolId, (&'a HirConst, Span)>;
/// `None` while a constant waits on its dependencies; `Some(None)` once it has failed.
type Values = HashMap<SymbolId, Option<Option<i128>>>;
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
        let declarations: Declarations = ordered
            .iter()
            .map(|&(decl, span)| (decl.symbol, (decl, span)))
            .collect();
        let mut values = Values::new();
        let mut literals = Literals::new();
        for (decl, _) in &ordered {
            self.evaluate_constant(decl.symbol, &declarations, &mut values);
            let value = values.get(&decl.symbol).copied().flatten().flatten();
            if let (Some(value), TypeKind::Primitive(ty)) = (value, self.types.resolve(decl.ty.id))
            {
                literals.insert(decl.symbol, LiteralAst::TypedInteger { value, ty: *ty });
            }
        }
        if !self.diagnostics.is_empty() {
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

    /// Depth-first over an explicit stack, so chain length is not bounded by the call stack.
    fn evaluate_constant(
        &mut self,
        root: SymbolId,
        declarations: &Declarations,
        values: &mut Values,
    ) {
        let mut pending = vec![(root, false)];
        while let Some((symbol, ready)) = pending.pop() {
            let Some(&(decl, span)) = declarations.get(&symbol) else {
                continue;
            };
            if ready {
                let value = self.const_value(decl, span, declarations, values);
                values.insert(symbol, Some(value));
                continue;
            }
            match values.get(&symbol) {
                Some(Some(_)) => {}
                // Still waiting, so it is an ancestor of itself.
                Some(None) => self.push_error(
                    DiagnosticCode::TypeMismatch,
                    span,
                    "semantic_gate.constant_cycle",
                    &[],
                ),
                None => {
                    values.insert(symbol, None);
                    pending.push((symbol, true));
                    if self.is_integer_type(decl.ty.id) {
                        push_dependencies(&decl.value, declarations, &mut pending);
                    }
                }
            }
        }
    }

    fn const_value(
        &mut self,
        decl: &HirConst,
        span: Span,
        declarations: &Declarations,
        values: &Values,
    ) -> Option<i128> {
        let value = if self.is_integer_type(decl.ty.id) {
            self.const_expression(&decl.value, declarations, values)
        } else {
            self.push_invalid_constant(span);
            None
        };
        value.filter(|&value| {
            self.check_integer_literal_fits(value, decl.ty.id, span);
            self.integer_literal_fits(value, decl.ty.id)
        })
    }

    fn const_expression(
        &mut self,
        expr: &HirExpr,
        declarations: &Declarations,
        values: &Values,
    ) -> Option<i128> {
        let value = match &expr.kind {
            HirExprKind::Literal(LiteralAst::Integer(value)) => return Some(i128::from(*value)),
            HirExprKind::Literal(LiteralAst::TypedInteger { value, .. }) => return Some(*value),
            HirExprKind::Global(symbol) if declarations.contains_key(symbol) => {
                // Already evaluated; a cycle member has no value.
                return values.get(symbol).copied().flatten().flatten();
            }
            HirExprKind::Unary {
                op: UnaryOpAst::Negate,
                expr,
            } => self
                .const_expression(expr, declarations, values)?
                .checked_neg(),
            HirExprKind::Binary { left, op, right } => {
                let apply: fn(i128, i128) -> Option<i128> = match op {
                    BinaryOpAst::Add => i128::checked_add,
                    BinaryOpAst::Sub => i128::checked_sub,
                    BinaryOpAst::Mul => i128::checked_mul,
                    BinaryOpAst::Div => i128::checked_div,
                    BinaryOpAst::Mod => i128::checked_rem,
                    _ => {
                        self.push_invalid_constant(expr.span);
                        return None;
                    }
                };
                let left = self.const_expression(left, declarations, values);
                let right = self.const_expression(right, declarations, values);
                let (left, right) = (left?, right?);
                if right == 0 && matches!(op, BinaryOpAst::Div | BinaryOpAst::Mod) {
                    self.push_error(
                        DiagnosticCode::DivisionByZero,
                        expr.span,
                        "semantic_gate.division_by_zero",
                        &[],
                    );
                    return None;
                }
                apply(left, right)
            }
            _ => {
                self.push_invalid_constant(expr.span);
                return None;
            }
        };
        if value.is_none() {
            self.push_error(
                DiagnosticCode::LiteralOutOfRange,
                expr.span,
                "semantic_gate.constant_overflow",
                &[],
            );
        }
        value
    }

    fn push_invalid_constant(&mut self, span: Span) {
        self.push_error(
            DiagnosticCode::UnsupportedConstruct,
            span,
            "semantic_gate.constant_expression_invalid",
            &[],
        );
    }
}

/// Pushes the constants `expr` needs, last first, so they are evaluated left to right.
fn push_dependencies(
    expr: &HirExpr,
    declarations: &Declarations,
    pending: &mut Vec<(SymbolId, bool)>,
) {
    let mut exprs = vec![expr];
    while let Some(expr) = exprs.pop() {
        match &expr.kind {
            HirExprKind::Global(symbol) if declarations.contains_key(symbol) => {
                pending.push((*symbol, false))
            }
            HirExprKind::Unary {
                op: UnaryOpAst::Negate,
                expr,
            } => exprs.push(expr),
            HirExprKind::Binary {
                left,
                op:
                    BinaryOpAst::Add
                    | BinaryOpAst::Sub
                    | BinaryOpAst::Mul
                    | BinaryOpAst::Div
                    | BinaryOpAst::Mod,
                right,
            } => exprs.extend([&**left, &**right]),
            _ => {}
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
        HirExprKind::Index { base, index } => {
            replace_expr(base, literals);
            replace_expr(index, literals);
        }
        HirExprKind::ChannelSend { channel, value } => {
            replace_expr(channel, literals);
            replace_expr(value, literals);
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
        HirExprKind::Unary { expr: inner, .. }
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
        | HirExprKind::OptionNone
        | HirExprKind::Join { .. }
        | HirExprKind::ChannelTryRecv { .. }
        | HirExprKind::Yield => {}
    }
}
