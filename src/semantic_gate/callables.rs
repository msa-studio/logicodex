//! Callable checks: references, spawn targets, thread boundaries, channel sends and call result use. Sealed child of semantic_gate. Add callable rules here.
use super::context::SemanticContext;
use super::metadata::CallableSignatures;
use crate::hir::exchange_callable;
use crate::hir::{HirBlock, HirCallableKind, HirCallableValueUse, HirExpr, HirExprKind, HirStmt};
use crate::span::{DiagnosticCode, Span, Spanned};
use crate::types::CallableId;

impl SemanticContext {
    /// LEX-BC P0-5 V2: a fixed-capacity text or a view passed to a user function whose
    /// parameter is unsized `STR` gets the migration diagnostic for `STR[]`.
    /// Other argument mismatches retain the shared LDX-0069 identity.
    pub(super) fn text_argument_needs_view(
        &self,
        expected: crate::types::TypeId,
        actual: crate::types::TypeId,
    ) -> bool {
        matches!(
            (self.types.resolve(expected), self.types.resolve(actual)),
            (
                crate::types::TypeKind::Primitive(crate::types::PrimitiveType::String),
                crate::types::TypeKind::OwnedText { .. } | crate::types::TypeKind::TextView
            )
        )
    }

    pub(super) fn check_callable_references_in_block(
        &mut self,
        block: &HirBlock,
        signatures: &CallableSignatures,
    ) {
        self.check_callable_references_in_stmts(&block.statements, signatures);
    }

    fn check_callable_references_in_stmts(
        &mut self,
        statements: &[Spanned<HirStmt>],
        signatures: &CallableSignatures,
    ) {
        for stmt in statements {
            match &stmt.node {
                HirStmt::Let { value, .. } => {
                    if let Some(value) = value {
                        self.check_callable_references_in_expr(value, signatures);
                    }
                }
                HirStmt::Assign { target, value } => {
                    self.check_callable_references_in_expr(target, signatures);
                    self.check_callable_references_in_expr(value, signatures);
                }
                HirStmt::If {
                    condition,
                    then_branch,
                    else_branch,
                    ..
                } => {
                    self.check_callable_references_in_expr(condition, signatures);
                    self.check_callable_references_in_block(then_branch, signatures);
                    if let Some(else_branch) = else_branch {
                        self.check_callable_references_in_block(else_branch, signatures);
                    }
                }
                HirStmt::While { condition, body } => {
                    self.check_callable_references_in_expr(condition, signatures);
                    self.check_callable_references_in_block(body, signatures);
                }
                HirStmt::Loop { body }
                | HirStmt::UnsafeBlock(body)
                | HirStmt::HardwareZone(body) => {
                    self.check_callable_references_in_block(body, signatures);
                }
                HirStmt::Expr(expr) | HirStmt::Return(Some(expr)) => {
                    self.check_callable_references_in_expr(expr, signatures);
                }
                HirStmt::Match {
                    holds, value, arms, ..
                } => {
                    self.check_callable_references_in_stmts(holds, signatures);
                    self.check_callable_references_in_expr(value, signatures);
                    for arm in arms {
                        if let Some(test) = &arm.test {
                            self.check_callable_references_in_expr(test, signatures);
                        }
                        self.check_callable_references_in_block(&arm.body, signatures);
                    }
                }
                HirStmt::Break { .. }
                | HirStmt::Continue { .. }
                | HirStmt::HardwareDecl { .. }
                | HirStmt::Return(None) => {}
            }
        }
    }

    fn check_callable_references_in_expr(
        &mut self,
        expr: &HirExpr,
        signatures: &CallableSignatures,
    ) {
        match &expr.kind {
            HirExprKind::Call { callee, args } => {
                match signatures.get(callee) {
                    None => self.push_missing_callable_metadata(*callee, expr.span),
                    Some(signature) if expr.ty.id != signature.return_type => {
                        let name = signature.name.clone();
                        self.push_callable_metadata_error(expr.span, "semantic_gate.callable_result_stamp_mismatch", &[("name", name.to_string())]);
                    }
                    Some(_) => {}
                }
                for arg in args {
                    self.check_callable_references_in_expr(arg, signatures);
                }
            }
            HirExprKind::CallRef {
 callee, args, .. } => {
                self.check_callable_references_in_expr(callee, signatures);
                for arg in args {
                    self.check_callable_references_in_expr(arg, signatures);
                }
            }
            HirExprKind::FunctionRef { callable } => {
                if !signatures.contains_key(callable) {
                    self.push_missing_callable_metadata(*callable, expr.span);
                }
            }
            HirExprKind::Spawn {
                actor_name,
                actor_callable,
                args,
            } => {
                self.check_spawn_target(actor_name, *actor_callable, args, expr.span, signatures);
                for arg in args {
                    self.check_callable_references_in_expr(arg, signatures);
                }
            }
            HirExprKind::Binary { left, right, .. } => {
                self.check_callable_references_in_expr(left, signatures);
                self.check_callable_references_in_expr(right, signatures);
            }
            HirExprKind::Try { value: inner, .. }
            | HirExprKind::Unary { expr: inner, .. }
            | HirExprKind::Cast { expr: inner, .. }
            | HirExprKind::Field { base: inner, .. }
            | HirExprKind::ResultOk { value: inner }
            | HirExprKind::ResultErr { value: inner }
            | HirExprKind::OptionSome { value: inner }
            | HirExprKind::ChannelCreate { capacity: inner }
            | HirExprKind::ChannelRecv { channel: inner }
            | HirExprKind::ChannelTrySend {
                channel_name: _,
                value: inner,
            }
            | HirExprKind::Sleep { duration_ms: inner }
            | HirExprKind::ChannelTimeoutRecv {
                channel_name: _,
                timeout_ms: inner,
            } => self.check_callable_references_in_expr(inner, signatures),
            HirExprKind::Part {
                base, start, end, ..
            } => {
                self.check_callable_references_in_expr(base, signatures);
                self.check_callable_references_in_expr(start, signatures);
                self.check_callable_references_in_expr(end, signatures);
            }
            HirExprKind::Index { base, index } => {
                self.check_callable_references_in_expr(base, signatures);
                self.check_callable_references_in_expr(index, signatures);
            }
            HirExprKind::ArrayLiteral { elements } => {
                for element in elements {
                    self.check_callable_references_in_expr(element, signatures);
                }
            }
            HirExprKind::ArrayFill { value } => {
                self.check_callable_references_in_expr(value, signatures);
            }
            HirExprKind::ChannelSend { channel, value } => {
                self.check_callable_references_in_expr(channel, signatures);
                self.check_callable_references_in_expr(value, signatures);
            }
            HirExprKind::Literal(_)
            | HirExprKind::Local(_)
            | HirExprKind::Global(_)
            // No expression-bearing fields: every field is bound explicitly
            // so a future expression operand fails to compile until covered.
            | HirExprKind::OptionNone
            | HirExprKind::Join { actor_name: _ }
            | HirExprKind::ChannelTryRecv { channel_name: _ }
            | HirExprKind::Yield => {}
        }
    }

    /// A spawn resolves only through the exact actor CallableId it carries,
    /// which must index the frozen Function `__actor_<name>` whose shape
    /// accepts the spawn arguments and returns Unit.
    pub(super) fn check_spawn_target(
        &mut self,
        actor_name: &str,
        actor_callable: CallableId,
        args: &[HirExpr],
        span: Span,
        signatures: &CallableSignatures,
    ) {
        let actor_symbol = format!("__actor_{actor_name}");
        let Some(signature) = signatures.get(&actor_callable) else {
            self.push_callable_metadata_error(
                span,
                "semantic_gate.actor_callable_missing",
                &[
                    ("actor_callable", format!("{actor_callable:?}")),
                    ("actor_name", actor_name.to_string()),
                ],
            );
            return;
        };
        let unit = self.types.primitive_ids().unit;
        let shape_matches = signature.callable == actor_callable
            && signature.kind == HirCallableKind::Function
            && signature.name == actor_symbol
            && signature.params.len() == args.len()
            && signature
                .params
                .iter()
                .zip(args)
                .all(|(expected, actual)| *expected == actual.ty.id)
            && signature.return_type == unit
            && !signature.is_variadic
            && signature.value_use == HirCallableValueUse::StatementOnly;
        if !shape_matches {
            // A wrong argument is the program's error: show the source types.
            if signature.kind == HirCallableKind::Function && signature.name == actor_symbol {
                if signature.params.len() != args.len() {
                    self.push_error(
                        DiagnosticCode::TypeMismatch,
                        span,
                        "semantic_gate.function_argument_count_mismatch",
                        &[
                            ("name", actor_name.to_string()),
                            ("expected", signature.params.len().to_string()),
                            ("got", args.len().to_string()),
                        ],
                    );
                    return;
                }
                let mut wrong = false;
                for (index, (expected, actual)) in signature.params.iter().zip(args).enumerate() {
                    if *expected != actual.ty.id {
                        wrong = true;
                        self.push_error(
                            DiagnosticCode::TypeMismatch,
                            actual.span,
                            "semantic_gate.function_argument_type_mismatch",
                            &[
                                ("name", actor_name.to_string()),
                                ("position", (index + 1).to_string()),
                                ("expected", self.type_label(*expected)),
                                ("actual", self.type_label(actual.ty.id)),
                            ],
                        );
                    }
                }
                if wrong {
                    return;
                }
            }
            self.push_callable_metadata_error(
                span,
                "semantic_gate.actor_callable_shape_mismatch",
                &[
                    ("actor_name", actor_name.to_string()),
                    ("actor_callable", format!("{actor_callable:?}")),
                ],
            );
        }
    }

    /// BND-1 (A26b1-1): only a scalar passed by value may cross a thread
    /// boundary. Channels carry an i64 payload and a spawn packs its arguments
    /// into an i64 context buffer, so any aggregate or owned text would cross
    /// as an address into the sender's stack. Affine first: one diagnostic per
    /// offending value.
    pub(super) fn check_thread_boundary(&mut self, value: &HirExpr, boundary: &'static str) {
        let id = value.ty.id;
        if self.contains_affine(id) {
            self.push_error(
                DiagnosticCode::AffineAcrossActorBoundary,
                value.span,
                "semantic_gate.affine_across_actor_boundary",
                &[
                    ("type", self.type_label(id)),
                    ("boundary", boundary.to_string()),
                ],
            );
        } else if !self.is_boundary_scalar(id) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                value.span,
                "semantic_gate.non_scalar_across_actor_boundary",
                &[
                    ("type", self.type_label(id)),
                    ("boundary", boundary.to_string()),
                ],
            );
        }
    }

    /// The runtime follows a channel handle as an address, so `send` and `recv`
    /// need a value of the channel type; an `I64` is never one.
    pub(super) fn check_channel_operand(&mut self, channel: &HirExpr) {
        let actual = channel.ty.id;
        if !matches!(self.types.resolve(actual), crate::types::TypeKind::Channel)
            && !self.is_unknown_type(actual)
        {
            let expected = self.types.intern(crate::types::TypeKind::Channel);
            self.push_error(
                DiagnosticCode::TypeMismatch,
                channel.span,
                "semantic_gate.binding_type_mismatch",
                &[
                    ("expected", self.type_label(expected)),
                    ("actual", self.type_label(actual)),
                ],
            );
        }
    }

    /// A26b4-1: Stage B channels carry `I64` only (runtime ABI is `int64`), so a
    /// sent value must have exactly type `I64`; Rule A lets a literal take it.
    pub(super) fn check_channel_send_value(&mut self, value: &HirExpr) {
        let expected = self.types.primitive(crate::types::PrimitiveType::I64);
        let actual = self.value_type_against(expected, value);
        // Exactly `I64`.
        if !(self.types.is_equivalent(expected, actual) || self.is_unknown_type(actual)) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                value.span,
                "semantic_gate.binding_type_mismatch",
                &[
                    ("expected", self.type_label(expected)),
                    ("actual", self.type_label(actual)),
                ],
            );
        }
    }

    /// A26b4-1/A26b4-3: `try_send` and `try_recv` have no runtime backend in
    /// Stage B (FUT, Stage C actor runtime). `timeout_recv` is rejected earlier,
    /// in HIR, as `hir.function_not_found` (F-CHAN-TIMEOUT-001).
    pub(super) fn push_channel_operation_unavailable(&mut self, op: &str, span: Span) {
        self.push_error(
            DiagnosticCode::UnsupportedConstruct,
            span,
            "semantic_gate.channel_operation_unavailable",
            &[("op", op.to_string())],
        );
    }

    /// BND-1 scalar set: integers, `Bool`, `F32`, `F64`, plain enums, channels.
    fn is_boundary_scalar(&self, id: crate::types::TypeId) -> bool {
        use crate::types::PrimitiveType as P;
        match self.types.resolve(id) {
            crate::types::TypeKind::Primitive(primitive) => {
                !matches!(primitive, P::String | P::Unit)
            }
            // A plain enum crosses as its `I64` tag, as before it had its own type.
            crate::types::TypeKind::Enum(_) | crate::types::TypeKind::Channel => true,
            _ => false,
        }
    }

    pub(super) fn check_call_result_used_as_value(
        &mut self,
        expr: &HirExpr,
        span: Span,
        context: &str,
        signatures: &CallableSignatures,
    ) {
        let HirExprKind::Call { callee, .. } = &expr.kind else {
            return;
        };
        let frozen = signatures.get(callee);
        let name = frozen
            .map(|signature| {
                exchange_callable(&signature.name)
                    .map_or(signature.name.as_str(), |(written, _)| written)
                    .to_string()
            })
            .unwrap_or_else(|| "<unknown>".to_string());
        let return_type = frozen
            .map(|signature| signature.return_type)
            .unwrap_or(expr.ty.id);

        if self.is_unit_type(return_type) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.unit_call_used_as_value",
                &[("name", name.to_string()), ("context", context.to_string())],
            );
        } else if self.is_unknown_type(return_type) {
            let id = if frozen.is_none() {
                "semantic_gate.call_result_type_unresolved"
            } else {
                "semantic_gate.call_result_type_unknown"
            };
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                id,
                &[("name", name.to_string()), ("context", context.to_string())],
            );
        }
    }
}
