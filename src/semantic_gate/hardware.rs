//! Hardware variables: their types, the zone that every access needs, and the accesses that exist. Add hardware rules here.
use super::context::SemanticContext;
use super::metadata::CallableSignatures;
use crate::hir::{
    exchange_callable, HirBlock, HirCallableKind, HirExpr, HirExprKind, HirItem, HirModule,
    HirStmt, LocalId,
};
use crate::span::{DiagnosticCode, Span, Spanned};
use crate::types::{TypeId, TypeKind};
use std::collections::HashSet;

/// The hardware variables seen so far, and whether the code stands in a zone.
struct Hardware<'a> {
    signatures: &'a CallableSignatures,
    names: HashSet<LocalId>,
    in_zone: bool,
}

impl SemanticContext {
    /// A device must see each access that the source makes, one at a time and
    /// in the width of the type. Code generation can promise that only for a
    /// read or a write of one integer, so every other use is rejected here.
    pub(super) fn check_hardware(&mut self, module: &HirModule, signatures: &CallableSignatures) {
        for item in &module.items {
            if let HirItem::Function(function) = &item.node {
                let mut hw = Hardware {
                    signatures,
                    names: HashSet::new(),
                    in_zone: false,
                };
                self.hardware_block(&function.body, &mut hw);
            }
        }
    }

    fn hardware_block(&mut self, block: &HirBlock, hw: &mut Hardware<'_>) {
        self.hardware_statements(&block.statements, hw);
    }

    fn hardware_statements(&mut self, statements: &[Spanned<HirStmt>], hw: &mut Hardware<'_>) {
        for stmt in statements {
            self.hardware_statement(stmt, hw);
        }
    }

    fn hardware_statement(&mut self, stmt: &Spanned<HirStmt>, hw: &mut Hardware<'_>) {
        match &stmt.node {
            HirStmt::HardwareDecl { local, ty, .. } => {
                hw.names.insert(*local);
                if !self.is_hardware_type(ty.id) {
                    let ty = self.type_label(ty.id);
                    self.hardware_error(stmt.span, "semantic_gate.hardware_type", &[("type", ty)]);
                }
            }
            HirStmt::HardwareZone(body) => {
                let outer = std::mem::replace(&mut hw.in_zone, true);
                self.hardware_block(body, hw);
                hw.in_zone = outer;
            }
            HirStmt::UnsafeBlock(body) | HirStmt::Loop { body } => self.hardware_block(body, hw),
            HirStmt::Let { value, .. } => {
                if let Some(value) = value {
                    self.hardware_value(value, hw);
                }
            }
            HirStmt::Assign { target, value } => {
                self.hardware_value(target, hw);
                self.hardware_value(value, hw);
            }
            HirStmt::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                self.hardware_value(condition, hw);
                self.hardware_block(then_branch, hw);
                if let Some(else_branch) = else_branch {
                    self.hardware_block(else_branch, hw);
                }
            }
            HirStmt::While { condition, body } => {
                self.hardware_value(condition, hw);
                self.hardware_block(body, hw);
            }
            HirStmt::Expr(value) | HirStmt::Return(Some(value)) => self.hardware_value(value, hw),
            HirStmt::Match {
                holds, value, arms, ..
            } => {
                self.hardware_statements(holds, hw);
                self.hardware_value(value, hw);
                for arm in arms {
                    if let Some(test) = &arm.test {
                        self.hardware_value(test, hw);
                    }
                    self.hardware_block(&arm.body, hw);
                }
            }
            HirStmt::Return(None) | HirStmt::Break { .. } | HirStmt::Continue { .. } => {}
        }
    }

    /// `expr` where its value is used, or where it is assigned as a whole.
    fn hardware_value(&mut self, expr: &HirExpr, hw: &Hardware<'_>) {
        match &expr.kind {
            HirExprKind::Local(local) if hw.names.contains(local) => {
                let whole = !self.is_integer_type(expr.ty.id);
                self.hardware_access(expr.span, whole, hw);
            }
            // One element of an array of registers.
            HirExprKind::Index { base, index } => {
                match &base.kind {
                    HirExprKind::Local(local) if hw.names.contains(local) => {
                        self.hardware_access(expr.span, false, hw);
                    }
                    _ => self.hardware_value(base, hw),
                }
                self.hardware_value(index, hw);
            }
            HirExprKind::Call { callee, args } => {
                let called = hw.signatures.get(callee);
                let swap = called
                    .filter(|callable| callable.kind == HirCallableKind::Builtin)
                    .and_then(|callable| exchange_callable(&callable.name))
                    .map(|(_, swap)| swap);
                self.hardware_arguments(args, hw, |at| match (swap, called) {
                    (Some(swap), _) => swap || at == 0,
                    (None, Some(callable)) => {
                        callable.param_modes.get(at) == Some(&crate::ast::ParamMode::Inout)
                    }
                    (None, None) => false,
                });
            }
            HirExprKind::CallRef { callee, args, .. } => {
                let modes: Vec<_> = match self.types.resolve(callee.ty.id) {
                    TypeKind::FunctionRef { params, .. } => {
                        params.iter().map(|(mode, _)| *mode).collect()
                    }
                    _ => Vec::new(),
                };
                self.hardware_value(callee, hw);
                self.hardware_arguments(args, hw, |at| {
                    modes.get(at) == Some(&crate::types::PassMode::Inout)
                });
            }
            HirExprKind::Spawn { args, .. } | HirExprKind::ArrayLiteral { elements: args } => {
                self.hardware_arguments(args, hw, |_| false);
            }
            HirExprKind::Binary { left, right, .. } => {
                self.hardware_value(left, hw);
                self.hardware_value(right, hw);
            }
            HirExprKind::Part {
                base, start, end, ..
            } => {
                for part in [base, start, end] {
                    self.hardware_value(part, hw);
                }
            }
            HirExprKind::ChannelSend { channel, value } => {
                self.hardware_value(channel, hw);
                self.hardware_value(value, hw);
            }
            HirExprKind::Unary { expr: inner, .. }
            | HirExprKind::Cast { expr: inner, .. }
            | HirExprKind::Field { base: inner, .. }
            | HirExprKind::ArrayFill { value: inner }
            | HirExprKind::ResultOk { value: inner }
            | HirExprKind::ResultErr { value: inner }
            | HirExprKind::OptionSome { value: inner }
            | HirExprKind::ChannelCreate { capacity: inner }
            | HirExprKind::ChannelRecv { channel: inner }
            | HirExprKind::ChannelTrySend { value: inner, .. }
            | HirExprKind::ChannelTimeoutRecv {
                timeout_ms: inner, ..
            }
            | HirExprKind::Try { value: inner, .. }
            | HirExprKind::Sleep { duration_ms: inner } => self.hardware_value(inner, hw),
            HirExprKind::Literal(_)
            | HirExprKind::Local(_)
            | HirExprKind::Global(_)
            | HirExprKind::FunctionRef { .. }
            | HirExprKind::OptionNone
            | HirExprKind::Join { .. }
            | HirExprKind::ChannelTryRecv { .. }
            | HirExprKind::Yield => {}
        }
    }

    /// An argument that the callee changes in place is no single access.
    fn hardware_arguments(
        &mut self,
        args: &[HirExpr],
        hw: &Hardware<'_>,
        in_place: impl Fn(usize) -> bool,
    ) {
        for (at, arg) in args.iter().enumerate() {
            let place = match &arg.kind {
                HirExprKind::Index { base, .. } => base,
                _ => arg,
            };
            let hardware =
                matches!(&place.kind, HirExprKind::Local(local) if hw.names.contains(local));
            if hardware && in_place(at) {
                self.hardware_access(arg.span, true, hw);
            } else {
                self.hardware_value(arg, hw);
            }
        }
    }

    fn hardware_access(&mut self, span: Span, whole: bool, hw: &Hardware<'_>) {
        if !hw.in_zone {
            self.hardware_error(span, "semantic_gate.hardware_outside_zone", &[]);
        } else if whole {
            self.hardware_error(span, "semantic_gate.hardware_place", &[]);
        }
    }

    fn is_hardware_type(&self, id: TypeId) -> bool {
        match self.types.resolve(id) {
            TypeKind::Array { element, .. } => self.is_integer_type(*element),
            _ => self.is_integer_type(id),
        }
    }

    fn hardware_error(&mut self, span: Span, key: &'static str, fields: &[(&'static str, String)]) {
        self.push_error(DiagnosticCode::UnsupportedConstruct, span, key, fields);
    }
}
