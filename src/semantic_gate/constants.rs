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
type Values = HashMap<SymbolId, Option<Option<LiteralAst>>>;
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
            let value = values.get(&decl.symbol).cloned().flatten().flatten();
            if let Some(value) = value {
                literals.insert(decl.symbol, value);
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
    ) -> Option<LiteralAst> {
        let reported = self.diagnostics.len();
        let value = self.const_expression(&decl.value, declarations, values, decl.ty.id);
        let value = value.map(|literal| match literal {
            LiteralAst::Integer(value) => match self.types.resolve(decl.ty.id) {
                TypeKind::Primitive(ty) => LiteralAst::TypedInteger {
                    value: i128::from(value),
                    ty: *ty,
                },
                _ => LiteralAst::Integer(value),
            },
            other => other,
        });
        if let Some(literal) = &value {
            let integer = match literal {
                LiteralAst::Integer(value) => Some(i128::from(*value)),
                LiteralAst::TypedInteger { value, .. } => Some(*value),
                _ => None,
            };
            if let Some(integer) = integer {
                self.check_integer_literal_fits(integer, decl.ty.id, span);
                if !self.integer_literal_fits(integer, decl.ty.id) {
                    return None;
                }
            }
        }
        // One cause, one diagnostic: not when this value or a dependency already failed.
        if value.is_none() && self.diagnostics.len() == reported {
            let mut needed = Vec::new();
            push_dependencies(&decl.value, declarations, &mut needed);
            let failed = |symbol| matches!(values.get(symbol), Some(None | Some(None)));
            if !needed.iter().any(|(symbol, _)| failed(symbol)) {
                self.push_invalid_constant(span);
            }
        }
        value
    }

    fn const_expression(
        &mut self,
        expr: &HirExpr,
        declarations: &Declarations,
        values: &Values,
        target: crate::types::TypeId,
    ) -> Option<LiteralAst> {
        let value = match &expr.kind {
            HirExprKind::Literal(literal) if self.literal_matches_type(literal, target) => {
                Some(literal.clone())
            }
            HirExprKind::Global(symbol) if declarations.contains_key(symbol) => {
                let (decl, _) = declarations.get(symbol)?;
                if decl.ty.id == target {
                    values.get(symbol).cloned().flatten().flatten()
                } else {
                    self.push_invalid_constant(expr.span);
                    None
                }
            }
            HirExprKind::Unary {
                op: UnaryOpAst::Negate,
                expr,
            } => {
                let inner = self.const_expression(expr, declarations, values, target)?;
                match inner {
                    LiteralAst::Integer(value) => value.checked_neg().map(LiteralAst::Integer),
                    LiteralAst::TypedInteger { value, ty } => value
                        .checked_neg()
                        .map(|value| LiteralAst::TypedInteger { value, ty }),
                    _ => None,
                }
            }
            HirExprKind::Binary { left, op, right } => {
                let apply: fn(i128, i128) -> Option<i128> = match op {
                    BinaryOpAst::Add => i128::checked_add,
                    BinaryOpAst::Sub => i128::checked_sub,
                    BinaryOpAst::Mul => i128::checked_mul,
                    BinaryOpAst::Div => i128::checked_div,
                    BinaryOpAst::Mod => i128::checked_rem,
                    _ => return None,
                };
                let left = self.const_expression(left, declarations, values, target)?;
                let right = self.const_expression(right, declarations, values, target)?;
                let (left, right, ty) = match (left, right) {
                    (LiteralAst::Integer(left), LiteralAst::Integer(right)) => {
                        (i128::from(left), i128::from(right), None)
                    }
                    (
                        LiteralAst::TypedInteger { value: left, ty },
                        LiteralAst::TypedInteger { value: right, .. },
                    ) => (left, right, Some(ty)),
                    (LiteralAst::Integer(left), LiteralAst::TypedInteger { value: right, ty }) => {
                        (i128::from(left), right, Some(ty))
                    }
                    (LiteralAst::TypedInteger { value: left, ty }, LiteralAst::Integer(right)) => {
                        (left, i128::from(right), Some(ty))
                    }
                    _ => return None,
                };
                if right == 0 && matches!(op, BinaryOpAst::Div | BinaryOpAst::Mod) {
                    self.push_error(
                        DiagnosticCode::DivisionByZero,
                        expr.span,
                        "semantic_gate.division_by_zero",
                        &[],
                    );
                    return None;
                }
                let result = apply(left, right)?;
                if !self.integer_literal_fits(result, target) {
                    self.push_error(
                        DiagnosticCode::LiteralOutOfRange,
                        expr.span,
                        "semantic_gate.constant_overflow",
                        &[],
                    );
                    return None;
                }
                if let Some(ty) = ty {
                    Some(LiteralAst::TypedInteger { value: result, ty })
                } else {
                    Some(LiteralAst::Integer(i64::try_from(result).ok()?))
                }
            }
            _ => None,
        }?;
        Some(value)
    }

    fn literal_matches_type(&self, literal: &LiteralAst, target: crate::types::TypeId) -> bool {
        match (self.types.resolve(target), literal) {
            (TypeKind::Primitive(ty), LiteralAst::Integer(_)) => ty.int_bits().is_some(),
            (TypeKind::Primitive(ty), LiteralAst::TypedInteger { ty: lit_ty, .. }) => ty == lit_ty,
            (TypeKind::Primitive(crate::types::PrimitiveType::Bool), LiteralAst::Boolean(_)) => {
                true
            }
            (
                TypeKind::Primitive(crate::types::PrimitiveType::F64),
                LiteralAst::Float { ty, .. },
            ) => *ty == crate::types::PrimitiveType::F64,
            (TypeKind::Primitive(crate::types::PrimitiveType::String), LiteralAst::String(_)) => {
                true
            }
            (TypeKind::OwnedText { .. }, LiteralAst::String(_)) => true,
            _ => false,
        }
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
