//! Control-flow checks: blocks, statements, conditions, returns, loops and affine flow joins. Sealed child of semantic_gate. Add statement or expression rules here.
use super::context::SemanticContext;
use super::io::io_intrinsic_capability;
use super::metadata::CallableSignatures;
use super::ownership::{AffineState, AffineStates};
use super::text::text_intrinsic_spec;
use crate::ffi::SafetyContext;
use crate::hir::exchange_callable;
use crate::hir::{
    HirBlock, HirCallableKind, HirExpr, HirExprKind, HirMatchArm, HirMatchPattern, HirStmt,
    LiteralAst,
};
use crate::messages::label;
use crate::span::{Diagnostic, DiagnosticCode, Span, Spanned};
use std::collections::HashSet;

/// Internal reachability result of the affine-state analysis only. It does not
/// influence semantic/type checking. `breaks`/`continues` carry the affine
/// states captured at loop-control statements for the innermost enclosing loop.
#[derive(Debug, Default)]
pub(super) struct AffineFlow {
    terminated: bool,
    breaks: Vec<AffineStates>,
    continues: Vec<AffineStates>,
}

impl AffineFlow {
    fn terminated() -> Self {
        AffineFlow {
            terminated: true,
            ..Default::default()
        }
    }

    fn absorb_exits(&mut self, other: &mut AffineFlow) {
        self.breaks.append(&mut other.breaks);
        self.continues.append(&mut other.continues);
    }
}

impl SemanticContext {
    pub(super) fn check_missing_return(
        &mut self,
        return_type: crate::types::TypeId,
        body: &HirBlock,
        span: Span,
    ) {
        if self.is_unit_type(return_type) || self.is_unknown_type(return_type) {
            return;
        }

        if self.block_definitely_returns(body) {
            return;
        }

        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.missing_return_path",
            &[("type", self.type_label(return_type))],
        );
    }

    fn block_definitely_returns(&mut self, block: &HirBlock) -> bool {
        // P0 fail-fast policy: only explicit return/control-flow returns satisfy
        // a non-Unit function return obligation. Tail expressions are still HIR
        // `Expr` statements and codegen discards their value; treating them as
        // returns would silently reach codegen's implicit return-zero fallback.
        self.block_definitely_returns_with_tail_values(block, false)
    }

    fn block_definitely_returns_with_tail_values(
        &mut self,
        block: &HirBlock,
        tail_values_allowed: bool,
    ) -> bool {
        let last_index = block.statements.len().saturating_sub(1);
        block.statements.iter().enumerate().any(|(idx, stmt)| {
            self.statement_definitely_returns(&stmt.node, tail_values_allowed && idx == last_index)
        })
    }

    fn statement_definitely_returns(&mut self, stmt: &HirStmt, tail_value_position: bool) -> bool {
        match stmt {
            HirStmt::Return(_) => true,
            HirStmt::Expr(expr) if tail_value_position => {
                self.tail_expr_returns_current_function(expr)
            }
            HirStmt::If {
                then_branch,
                else_branch: None,
                control_origin: crate::hir::HirControlOrigin::LoweredExhaustiveMatch,
                ..
            } => self.block_definitely_returns_with_tail_values(then_branch, tail_value_position),
            HirStmt::If {
                then_branch,
                else_branch: Some(else_branch),
                ..
            } => {
                self.block_definitely_returns_with_tail_values(then_branch, tail_value_position)
                    && self
                        .block_definitely_returns_with_tail_values(else_branch, tail_value_position)
            }
            HirStmt::UnsafeBlock(block) | HirStmt::HardwareZone(block) => {
                self.block_definitely_returns_with_tail_values(block, tail_value_position)
            }
            HirStmt::Match {
                value,
                value_span,
                scrutinee,
                arms,
                ..
            } => {
                // Some arm is always taken: `_`, or every variant of an enum.
                if !self.match_always_takes_an_arm(value, scrutinee, arms) || arms.is_empty() {
                    return false;
                }
                // The gate's own judgement says which arms never run; what it
                // reports is already reported, so it is dropped here.
                let rejected = self
                    .judge_match(value, *value_span, scrutinee, arms)
                    .rejected;
                let returns = Self::runnable_arms(arms, &rejected).all(|arm| {
                    self.block_definitely_returns_with_tail_values(&arm.body, tail_value_position)
                });
                returns
            }
            // Conservative P0: loops are not treated as guaranteed-return yet.
            // Full control-flow graph / divergence analysis is a later pass.
            _ => false,
        }
    }

    fn tail_expr_returns_current_function(&self, expr: &HirExpr) -> bool {
        let Some(expected) = self.current_return_type else {
            return false;
        };

        if self.is_unit_type(expected) || self.is_unknown_type(expected) {
            return false;
        }

        self.types_compatible(expected, self.expression_effective_type(expr))
    }

    pub(super) fn check_block(
        &mut self,
        block: &HirBlock,
        signatures: &CallableSignatures,
    ) -> AffineFlow {
        let mut flow = AffineFlow::default();
        for stmt in &block.statements {
            if flow.terminated {
                // Unreachable after break/continue/return: still type-checked,
                // but with affine state masked so it has no affine effect.
                let saved = std::mem::take(&mut self.affine_states);
                self.check_statement(stmt, signatures);
                self.affine_states = saved;
                continue;
            }
            let mut stmt_flow = self.check_statement(stmt, signatures);
            flow.absorb_exits(&mut stmt_flow);
            flow.terminated = stmt_flow.terminated;
        }
        flow
    }

    /// The condition of an `if`, or the test of a `match` arm.
    fn check_branch_condition(
        &mut self,
        condition: &HirExpr,
        span: Span,
        signatures: &CallableSignatures,
    ) {
        // A written `if` statement has no position of its own; a `match` arm does.
        let arms = (span != Span::unknown())
            .then(|| self.text_arms_without_bytes(condition))
            .unwrap_or_default();
        if arms.is_empty() {
            self.check_expression(condition, signatures);
        }
        for text in arms {
            self.push_error(
                DiagnosticCode::UnsupportedConstruct,
                condition.span,
                "semantic_gate.match_text_unavailable",
                &[("literal", text)],
            );
        }
        self.check_condition_type(condition, condition.span, "if");
    }

    /// A `match` is checked where it stands, arm by arm: the matched value,
    /// each test, and each body from the state before the match, so that
    /// ownership is judged per arm. No branch is built here.
    fn check_match_statement(
        &mut self,
        stmt: &Spanned<HirStmt>,
        signatures: &CallableSignatures,
    ) -> AffineFlow {
        let HirStmt::Match {
            holds,
            value,
            value_span,
            scrutinee,
            arms,
            ..
        } = &stmt.node
        else {
            unreachable!("only a match is checked here");
        };
        // The arms and the coverage were reported before; here they only say
        // which tests are not judged again.
        let judged = self.judge_match(value, *value_span, scrutinee, arms);
        let rejected = &judged.rejected;
        let mut flow = AffineFlow::default();
        for hold in holds {
            let mut held = self.check_statement(hold, signatures);
            flow.absorb_exits(&mut held);
        }
        let mut otherwise: Option<&HirMatchArm> = None;
        let mut tested: Vec<&HirMatchArm> = Vec::new();
        // Arms that can never run: after `_`, or `_`-less with no test (an arm
        // that was rejected). Their bodies are checked; no flow goes through them.
        let mut dead: Vec<&HirMatchArm> = Vec::new();
        for arm in arms {
            match (&arm.pattern, &arm.test) {
                _ if otherwise.is_some() => dead.push(arm),
                (HirMatchPattern::Wildcard, _) => otherwise = Some(arm),
                _ if !Self::arm_can_run(arm, rejected) => dead.push(arm),
                (_, _) => tested.push(arm),
            }
        }
        // Every variant is covered, so the last arm needs no test. When that
        // was the only test, the value is still evaluated and checked.
        if otherwise.is_none() && judged.judged_enum {
            otherwise = tested.pop();
        }
        // No test that can run reads the value (a rejected arm runs no test).
        let value_unread = tested.is_empty();
        if value_unread {
            self.check_expression(value, signatures);
        }
        let before = self.affine_states.clone();
        let mut live: Vec<AffineStates> = Vec::new();
        let mut run = |this: &mut Self, arm: &HirMatchArm, flow: &mut AffineFlow| {
            let mut arm_flow = this.check_arm_body(arm, rejected, signatures);
            let after = std::mem::replace(&mut this.affine_states, before.clone());
            if !arm_flow.terminated {
                live.push(after);
            }
            flow.absorb_exits(&mut arm_flow);
        };
        for arm in tested {
            if let Some(test) = &arm.test {
                self.check_branch_condition(test, arm.span, signatures);
            }
            run(self, arm, &mut flow);
        }
        match otherwise {
            Some(arm) => run(self, arm, &mut flow),
            // No arm may be taken: the state before the match goes on.
            None => live.push(before.clone()),
        }
        for arm in dead {
            // Its loop exits are never taken: they carry no state outward.
            self.check_arm_body(arm, &judged.rejected, signatures);
            self.affine_states = before.clone();
        }
        let live_refs: Vec<&AffineStates> = live.iter().collect();
        self.affine_states = Self::join_reachable(&before, &live_refs);
        flow.terminated = live.is_empty();
        flow
    }

    /// The body of an arm. A name a rejected arm's pattern bound has no known
    /// type, which is not an error of the body: the arm was reported once.
    fn check_arm_body(
        &mut self,
        arm: &HirMatchArm,
        rejected: &HashSet<Span>,
        signatures: &CallableSignatures,
    ) -> AffineFlow {
        let start = self.diagnostics.len();
        let flow = self.check_block(&arm.body, signatures);
        if rejected.contains(&arm.span) {
            let mut at = 0;
            self.diagnostics.retain(|diagnostic| {
                at += 1;
                at <= start || diagnostic.code != DiagnosticCode::UnknownType
            });
        }
        flow
    }

    /// An arm can run when it is `_`, or has a test and the gate did not reject
    /// it: a rejected arm may still carry a generated test, but never runs.
    fn arm_can_run(arm: &HirMatchArm, rejected: &HashSet<Span>) -> bool {
        matches!(arm.pattern, HirMatchPattern::Wildcard)
            || (arm.test.is_some() && !rejected.contains(&arm.span))
    }

    /// The arms that can run: those up to the first `_`, without rejected ones.
    fn runnable_arms<'a>(
        arms: &'a [HirMatchArm],
        rejected: &'a HashSet<Span>,
    ) -> impl Iterator<Item = &'a HirMatchArm> {
        let end = arms
            .iter()
            .position(|arm| matches!(arm.pattern, HirMatchPattern::Wildcard))
            .map_or(arms.len(), |at| at + 1);
        arms[..end]
            .iter()
            .filter(|arm| Self::arm_can_run(arm, rejected))
    }

    fn check_statement(
        &mut self,
        stmt: &Spanned<HirStmt>,
        signatures: &CallableSignatures,
    ) -> AffineFlow {
        let mut flow = AffineFlow::default();
        match &stmt.node {
            HirStmt::Match { .. } => flow = self.check_match_statement(stmt, signatures),
            HirStmt::Let { local, ty, value } => {
                if self.is_affine_type(ty.id) {
                    self.affine_states.insert(*local, AffineState::Owned);
                }
                self.check_text_array_site(ty.id, stmt.span);
                self.check_stored_view(ty.id, stmt.span);
                if let Some(value) = value {
                    if matches!(
                        value.kind,
                        HirExprKind::ArrayLiteral { .. } | HirExprKind::ArrayFill { .. }
                    ) {
                        // The typed local initializer is the one position codegen lowers.
                        self.check_array_literal(value, signatures);
                    } else {
                        self.check_expression(value, signatures);
                    }
                    if self.is_affine_type(ty.id) {
                        self.consume_local_source(value, Some(*local));
                    }
                    if !self.is_unit_type(ty.id) {
                        self.check_call_result_used_as_value(
                            value, stmt.span, "binding", signatures,
                        );
                    }
                    let actual = self.value_type_against(ty.id, value);
                    if !self.types_compatible(ty.id, actual)
                        && !self.report_function_ref_mismatch(value.span, ty.id, actual)
                    {
                        self.push_error(
                            DiagnosticCode::TypeMismatch,
                            stmt.span,
                            "semantic_gate.binding_type_mismatch",
                            &[
                                ("expected", self.type_label(ty.id)),
                                ("actual", self.type_label(actual)),
                            ],
                        );
                    }
                }
            }
            HirStmt::Assign { target, value } => {
                let before = self.affine_states.clone();
                // A whole-local target is a (re)initialization, not a read.
                if !matches!(target.kind, HirExprKind::Local(_)) {
                    self.check_expression(target, signatures);
                }
                self.check_expression(value, signatures);
                if self.report_text_view_replaced(target, target.span) {
                    return flow;
                }
                self.check_place_root_moved(target, &before);
                self.check_assignment_target(target, target.span);
                self.check_param_write(target, stmt.span);
                if let HirExprKind::Local(dest) = target.kind {
                    if self.is_affine_type(target.ty.id) {
                        match self.affine_states.get(&dest) {
                            Some(AffineState::Borrowed) => self.push_move_out_of_borrowed(
                                stmt.span,
                                "semantic_gate.borrowed_param_reassigned",
                            ),
                            // An `inout` parameter is rewritten in place and
                            // stays borrowed.
                            Some(AffineState::BorrowedMut) => {}
                            _ => {
                                self.affine_states.insert(dest, AffineState::Owned);
                            }
                        }
                        self.consume_local_source(value, Some(dest));
                    }
                } else if self.is_affine_type(value.ty.id) {
                    // Storing an affine local into a field or element moves it.
                    self.consume_local_source(value, None);
                }
                let value_ty = self.value_type_against(target.ty.id, value);
                if !self.types_compatible(target.ty.id, value_ty)
                    && !self.report_function_ref_mismatch(value.span, target.ty.id, value_ty)
                {
                    self.push_error(
                        DiagnosticCode::TypeMismatch,
                        stmt.span,
                        "semantic_gate.assignment_type_mismatch",
                        &[
                            ("expected", self.type_label(target.ty.id)),
                            ("actual", self.type_label(value_ty)),
                        ],
                    );
                }
            }
            HirStmt::If {
                condition,
                then_branch,
                else_branch,
                control_origin,
            } => {
                self.check_branch_condition(condition, stmt.span, signatures);
                let for_body = *control_origin == crate::hir::HirControlOrigin::LoweredForBody;
                if let (true, Some(HirStmt::Let { local, .. })) =
                    (for_body, then_branch.statements.first().map(|s| &s.node))
                {
                    self.symbols.read_only_locals.insert(*local);
                }
                let before = self.affine_states.clone();
                let mut then_flow = self.check_block(then_branch, signatures);
                let after_then = std::mem::replace(&mut self.affine_states, before.clone());
                // Missing else: the else path is the pre-branch state.
                let mut else_flow = AffineFlow::default();
                // A lowered `match` scope (`if true`) has no else path at all.
                if for_body
                    || *control_origin == crate::hir::HirControlOrigin::LoweredExhaustiveMatch
                        && matches!(
                            condition.kind,
                            HirExprKind::Literal(LiteralAst::Boolean(true))
                        )
                {
                    else_flow = AffineFlow::terminated();
                }
                if let Some(else_branch) = else_branch {
                    else_flow = self.check_block(else_branch, signatures);
                }
                let after_else = std::mem::take(&mut self.affine_states);
                // Terminated branches do not contribute their post-state.
                let live: Vec<&AffineStates> = [
                    (!then_flow.terminated).then_some(&after_then),
                    (!else_flow.terminated).then_some(&after_else),
                ]
                .into_iter()
                .flatten()
                .collect();
                self.affine_states = Self::join_reachable(&before, &live);
                flow.terminated = live.is_empty();
                flow.absorb_exits(&mut then_flow);
                flow.absorb_exits(&mut else_flow);
            }
            HirStmt::While { condition, body } => {
                self.check_expression(condition, signatures);
                self.check_condition_type(condition, condition.span, "while");
                flow.terminated = self.check_loop_body(body, signatures, true);
            }
            HirStmt::Loop { body } => {
                flow.terminated = self.check_loop_body(body, signatures, false);
            }
            HirStmt::Break { .. } | HirStmt::Continue { .. } if self.loop_depth == 0 => {
                self.push_error(
                    DiagnosticCode::UnsafeBoundaryViolation,
                    stmt.span,
                    "semantic_gate.loop_control_outside_loop",
                    &[],
                );
                flow.terminated = true;
            }
            HirStmt::Break { .. } => {
                flow.breaks.push(self.affine_states.clone());
                flow.terminated = true;
            }
            HirStmt::Continue { .. } => {
                flow.continues.push(self.affine_states.clone());
                flow.terminated = true;
            }
            HirStmt::UnsafeBlock(block) => {
                let previous = self.safety_context;
                self.safety_context = SafetyContext::Unsafe;
                flow = self.check_block(block, signatures);
                self.safety_context = previous;
            }
            HirStmt::HardwareZone(block) => {
                // MMIO zone: inherently unsafe context (volatile hardware access).
                let previous = self.safety_context;
                self.safety_context = SafetyContext::Unsafe;
                flow = self.check_block(block, signatures);
                self.safety_context = previous;
            }
            HirStmt::HardwareDecl { .. } => {
                // Hardware register declaration: no sub-expressions to check.
            }
            HirStmt::Expr(expr) => self.check_expression(expr, signatures),
            HirStmt::Return(expr) => {
                flow.terminated = true;
                match expr {
                    Some(expr) => {
                        self.check_expression(expr, signatures);
                        if let HirExprKind::Local(local) = expr.kind {
                            if self.is_borrowed_param(local) {
                                self.push_move_out_of_borrowed(
                                    expr.span,
                                    "semantic_gate.borrowed_param_returned",
                                );
                            }
                        } else {
                            self.consume_local_source(expr, None);
                        }
                        if let Some(expected) = self.current_return_type {
                            if !self.is_unit_type(expected) {
                                self.check_call_result_used_as_value(
                                    expr, stmt.span, "return", signatures,
                                );
                            }
                            let actual = self.value_type_against(expected, expr);
                            // A Unit function returning a value owns one
                            // Unit-specific diagnostic; the generic mismatch below
                            // would only duplicate it.
                            let unit_return_value =
                                self.is_unit_type(expected) && !self.is_unit_type(actual);

                            if unit_return_value {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    stmt.span,
                                    "semantic_gate.unit_function_returns_value",
                                    &[("type", self.type_label(actual))],
                                );
                            }

                            if self.is_unknown_type(expected) || self.is_unknown_type(actual) {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    stmt.span,
                                    "semantic_gate.return_type_unknown",
                                    &[],
                                );
                            }

                            if !unit_return_value
                                && !self.types_compatible(expected, actual)
                                && !self.report_function_ref_mismatch(expr.span, expected, actual)
                            {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    stmt.span,
                                    "semantic_gate.return_type_mismatch",
                                    &[
                                        ("expected", self.type_label(expected)),
                                        ("actual", self.type_label(actual)),
                                    ],
                                );
                            }
                        }
                    }
                    None => {
                        if let Some(expected) = self.current_return_type {
                            if !self.is_unit_type(expected) && !self.is_unknown_type(expected) {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    stmt.span,
                                    "semantic_gate.return_requires_value",
                                    &[("expected", self.type_label(expected))],
                                );
                            }
                        }
                    }
                }
            }
        }
        flow
    }

    /// Analyze a loop body from a snapshot and conservatively join its effects
    /// with the pre-loop state. The body is re-analyzed once from the state
    /// joined over the back edges (fallthrough and `continue`) so a move in one
    /// iteration is seen by the next; diagnostics identical to earlier ones are
    /// not duplicated. Returns whether code after the loop is unreachable
    /// (only for `loop` without any reachable `break`).
    fn check_loop_body(
        &mut self,
        body: &HirBlock,
        signatures: &CallableSignatures,
        conditional: bool,
    ) -> bool {
        let before = self.affine_states.clone();
        self.loop_depth += 1;
        let first = self.check_block(body, signatures);
        let after_first = std::mem::replace(&mut self.affine_states, before.clone());
        let mut entry: Vec<&AffineStates> = vec![&before];
        if !first.terminated {
            entry.push(&after_first);
        }
        entry.extend(first.continues.iter());
        let joined = Self::join_reachable(&before, &entry);
        self.affine_states = joined.clone();
        let known = self.diagnostics.len();
        let second = self.check_block(body, signatures);
        let mut seen: Vec<Diagnostic> = self.diagnostics[..known].to_vec();
        let later: Vec<Diagnostic> = self.diagnostics.split_off(known);
        for diagnostic in later {
            if !seen.contains(&diagnostic) {
                seen.push(diagnostic.clone());
                self.diagnostics.push(diagnostic);
            }
        }
        self.loop_depth -= 1;
        let after_second = std::mem::take(&mut self.affine_states);
        // Loop exits: `break` states, plus the normal exit of a conditional
        // loop (pre-loop, fallthrough and `continue` states).
        let mut exits: Vec<&AffineStates> = second.breaks.iter().collect();
        if conditional {
            exits.push(&joined);
            if !second.terminated {
                exits.push(&after_second);
            }
            exits.extend(second.continues.iter());
        }
        self.affine_states = Self::join_reachable(&before, &exits);
        exits.is_empty()
    }

    pub(super) fn check_expression(&mut self, expr: &HirExpr, signatures: &CallableSignatures) {
        match &expr.kind {
            HirExprKind::Literal(LiteralAst::TypedInteger { value, .. }) => {
                self.check_integer_literal_fits(*value, expr.ty.id, expr.span);
            }
            HirExprKind::Literal(LiteralAst::Float { bits, ty }) => {
                self.check_float_literal_finite(*bits, *ty, expr.span);
            }
            HirExprKind::Literal(_) => {}
            HirExprKind::Global(symbol) => {
                // `u32::MAX` is the lowering's unresolved name (`hir.name_not_found`).
                if symbol.0 != u32::MAX {
                    self.push_error(
                        DiagnosticCode::UnsupportedConstruct,
                        expr.span,
                        "semantic_gate.declaration_used_as_value",
                        &[("name", format!("#{}", symbol.0))],
                    );
                }
            }
            HirExprKind::Local(local) => self.check_affine_read(*local, expr.span),
            HirExprKind::Binary { left, op, right } => {
                let before = self.diagnostics.len();
                self.check_expression(left, signatures);
                self.check_expression(right, signatures);
                if !self.report_function_ref_comparison(op, left, right, expr.span) {
                    self.check_binary_operator(op, left, right, expr.span);
                }
                if self.diagnostics.len() == before {
                    self.check_equality_operand_types(op, left, right, expr.span);
                }
            }
            HirExprKind::Unary { op, expr: operand } => {
                self.check_expression(operand, signatures);
                self.check_unary_operator(op, operand, expr.span);
            }
            HirExprKind::Field {
                base, field_name, ..
            } => {
                self.check_expression(base, signatures);
                self.check_field_access(base, field_name, expr.span);
            }
            HirExprKind::Cast {
                expr: operand,
                target,
            } => {
                self.check_expression(operand, signatures);
                self.check_cast_expression(operand, *target, expr.span);
            }
            HirExprKind::Index { base, index } => {
                self.check_expression(base, signatures);
                self.check_expression(index, signatures);
                self.check_index_expression(base, index, expr.span);
            }
            // Reached only where no view is read: `check_part` is the other way.
            HirExprKind::Part {
                base, start, end, ..
            } => {
                self.push_error(
                    DiagnosticCode::ViewPositionForbidden,
                    expr.span,
                    "semantic_gate.view_part_position",
                    &[],
                );
                for operand in [base, start, end] {
                    self.check_expression(operand, signatures);
                }
            }
            HirExprKind::ArrayLiteral { .. } | HirExprKind::ArrayFill { .. } => {
                // Reached only outside a typed local initializer (LG-001).
                self.push_error(
                    DiagnosticCode::UnsupportedConstruct,
                    expr.span,
                    "semantic_gate.array_literal_position_unsupported",
                    &[],
                );
                self.check_array_literal(expr, signatures);
            }
            HirExprKind::Call { callee, args } => {
                // `replace` / `swap` check their own arguments, once.
                let exchange = signatures
                    .get(callee)
                    .filter(|callable| callable.kind == HirCallableKind::Builtin)
                    .and_then(|callable| exchange_callable(&callable.name));
                if let Some((name, swap)) = exchange {
                    self.check_exchange(name, swap, args, expr.span, signatures);
                    return;
                }
                let called = signatures.get(callee);
                // A built-in that writes its argument rejects a part first.
                let written = args.iter().enumerate().find_map(|(idx, arg)| {
                    match (self.part_argument(called, idx, arg), &arg.kind) {
                        (Some(false), HirExprKind::Part { root, .. }) => Some((arg.span, root)),
                        _ => None,
                    }
                });
                if let Some((span, root)) = written {
                    self.push_error(
                        DiagnosticCode::MoveOutOfBorrowedParam,
                        span,
                        "semantic_gate.view_readonly",
                        &[("name", root.clone())],
                    );
                    return;
                }
                let before = self.diagnostics.len();
                let params = called.map_or(&[][..], |c| &c.params);
                let mut view_roots = Vec::new();
                for (idx, arg) in args.iter().enumerate() {
                    let view = params.get(idx).is_some_and(|id| self.is_view(*id));
                    // A literal for a view is reported once, as a temporary.
                    if Self::is_array_literal(arg)
                        && params.get(idx).is_some_and(|id| self.is_array_view(*id))
                    {
                        continue;
                    }
                    let part = self.part_argument(called, idx, arg).is_some();
                    if part {
                        self.check_part(arg, signatures);
                    } else {
                        self.check_expression(arg, signatures);
                    }
                    if view || part {
                        view_roots.extend(self.view_root(arg));
                    }
                }

                // Callable semantics come only from frozen metadata. A plain
                // HirModule has none, so its calls fail closed here.
                let Some(callable) = signatures.get(callee).cloned() else {
                    self.push_missing_callable_metadata(*callee, expr.span);
                    return;
                };
                // Arity follows the frozen signature: a variadic callable
                // requires at least its fixed prefix and permits trailing
                // arguments; any other callable requires exact arity. Every
                // fixed-prefix argument is type-checked.
                let mut expected_params = callable.params.clone();
                let name = callable.name.clone();
                let variant = self.constructed_variant(&callable, args);
                if let Some((fields, _, _)) = &variant {
                    expected_params = fields.iter().map(|i| callable.params[*i]).collect();
                }
                let wrong_arity = if callable.is_variadic {
                    args.len() < expected_params.len()
                } else {
                    args.len() != expected_params.len()
                };
                if wrong_arity {
                    let id = if callable.is_variadic {
                        "semantic_gate.function_argument_count_mismatch_variadic"
                    } else {
                        "semantic_gate.function_argument_count_mismatch"
                    };
                    self.push_error(
                        DiagnosticCode::TypeMismatch,
                        expr.span,
                        id,
                        &[
                            ("name", name.to_string()),
                            ("expected", expected_params.len().to_string()),
                            ("got", args.len().to_string()),
                        ],
                    );
                } else {
                    for (idx, (expected, actual)) in
                        expected_params.iter().copied().zip(args.iter()).enumerate()
                    {
                        if !self.is_unit_type(expected) {
                            self.check_call_result_used_as_value(
                                actual,
                                actual.span,
                                "argument",
                                signatures,
                            );
                        }
                        let writable =
                            callable.param_modes.get(idx) == Some(&crate::ast::ParamMode::Inout);
                        if self.is_view(expected)
                            && self.check_view_argument(&name, idx, expected, actual, writable)
                        {
                            continue;
                        }
                        let actual_ty = self.value_type_against(expected, actual);
                        if !self.types_compatible(expected, actual_ty)
                            && !self.report_function_ref_mismatch(actual.span, expected, actual_ty)
                        {
                            if let Some((_, enum_name, variant_name)) = &variant {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    actual.span,
                                    "hir.variant_payload_type_mismatch",
                                    &[
                                        ("enum_name", enum_name.clone()),
                                        ("variant", variant_name.clone()),
                                        ("index", idx.to_string()),
                                        ("expected", self.type_label(expected)),
                                        ("actual", self.type_label(actual_ty)),
                                    ],
                                );
                                continue;
                            }
                            if callable.kind == HirCallableKind::Function
                                && self.text_argument_needs_view(expected, actual_ty)
                            {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    actual.span,
                                    "semantic_gate.text_argument_needs_view",
                                    &[
                                        ("name", name.to_string()),
                                        ("position", (idx + 1).to_string()),
                                        ("actual", self.type_label(actual_ty)),
                                    ],
                                );
                            } else {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    actual.span,
                                    "semantic_gate.function_argument_type_mismatch",
                                    &[
                                        ("name", name.to_string()),
                                        ("position", (idx + 1).to_string()),
                                        ("expected", self.type_label(expected)),
                                        ("actual", self.type_label(actual_ty)),
                                    ],
                                );
                            }
                        }
                    }
                }

                // A constructor stores its affine local arguments in the new
                // aggregate: that moves them (and cannot move a borrowed parameter).
                if callable.kind == HirCallableKind::Constructor {
                    let mut moved = Vec::new();
                    for arg in args {
                        if self.is_affine_type(arg.ty.id) {
                            self.consume_sequential(arg, &mut moved);
                        }
                    }
                }

                if callable.kind == HirCallableKind::Constructor
                    && name == "Color"
                    && args.len() == 4
                    && !args.iter().all(|arg| {
                        matches!(
                            arg.kind,
                            HirExprKind::Literal(LiteralAst::Integer(value)) if (0..=255).contains(&value)
                        )
                    })
                {
                    // LG-004: the Raylib `Color` constructor packs literal bytes only.
                    self.push_error(
                        DiagnosticCode::UnsupportedConstruct,
                        expr.span,
                        "semantic_gate.color_constructor_literal_only",
                        &[],
                    );
                }

                if callable.kind == HirCallableKind::Builtin {
                    match name.as_str() {
                        "print" => {
                            self.check_print_owned_text_target(args, expr.span);
                            if self.diagnostics.len() == before {
                                self.check_print_argument_types(args);
                            }
                        }
                        name if text_intrinsic_spec(name).is_some() => {
                            self.check_text_intrinsic(name, args, expr.span)
                        }
                        "array_len" => self.check_array_len(args, expr.span),
                        name if io_intrinsic_capability(name).is_some() => {
                            self.check_io_gate(name, expr.span);
                            self.check_io_arguments(name, args, expr.span);
                        }
                        _ => {}
                    }
                }

                if !wrong_arity {
                    self.check_call_pass_modes(&callable.params, &callable.param_modes, args);
                }
                // Views are formed after every argument ran.
                self.check_view_roots(&view_roots);
                self.check_view_overlap(&callable.params, &callable.param_modes, args);

                // Only a frozen UserExtern has foreign-call provenance. Function,
                // Constructor, and Builtin callables are language callables and
                // never become FFI calls, even when their name collides with a
                // CallableRegistry entry.
                if callable.kind == HirCallableKind::UserExtern {
                    self.check_frozen_extern_call(&callable, args, expr.span);
                }
            }
            HirExprKind::Try {
                value,
                operand,
                returned,
                ..
            } => self.check_try(
                expr,
                value,
                operand.as_deref(),
                returned.as_deref(),
                signatures,
            ),
            HirExprKind::FunctionRef { callable } => {
                self.check_function_value(*callable, expr.span, signatures)
            }
            HirExprKind::CallRef { name, callee, args } => {
                self.check_expression(callee, signatures);
                for arg in args {
                    self.check_expression(arg, signatures);
                }
                self.check_reference_call(name.as_deref(), callee, args, expr.span);
            }
            HirExprKind::Spawn {
                actor_name,
                actor_callable,
                args,
            } => {
                for arg in args {
                    self.check_expression(arg, signatures);
                    self.check_thread_boundary(arg, label::ACTOR_CAPTURE);
                }
                self.check_spawn_target(actor_name, *actor_callable, args, expr.span, signatures);
            }
            HirExprKind::ChannelTrySend {
                channel_name: _,
                value,
            } => {
                self.check_expression(value, signatures);
                self.push_channel_operation_unavailable("try_send", expr.span);
            }
            HirExprKind::ResultOk { value }
            | HirExprKind::ResultErr { value }
            | HirExprKind::OptionSome { value } => self.check_expression(value, signatures),
            HirExprKind::ChannelCreate { capacity } => self.check_expression(capacity, signatures),
            HirExprKind::ChannelRecv { channel } => {
                self.check_expression(channel, signatures);
                self.check_channel_operand(channel);
            }
            HirExprKind::ChannelSend { channel, value } => {
                self.check_expression(channel, signatures);
                self.check_channel_operand(channel);
                self.check_expression(value, signatures);
                let before = self.diagnostics.len();
                self.check_thread_boundary(value, label::CHANNEL_SEND);
                if self.diagnostics.len() == before {
                    self.check_channel_send_value(value);
                }
            }
            HirExprKind::Sleep { duration_ms } => self.check_expression(duration_ms, signatures),
            HirExprKind::ChannelTimeoutRecv {
                channel_name: _,
                timeout_ms,
            } => self.check_expression(timeout_ms, signatures),
            HirExprKind::ChannelTryRecv { channel_name: _ } => {
                self.push_channel_operation_unavailable("try_recv", expr.span);
            }
            // No expression-bearing fields (bound explicitly, see above).
            HirExprKind::OptionNone | HirExprKind::Join { actor_name: _ } | HirExprKind::Yield => {}
        }
    }

    fn check_condition_type(&mut self, condition: &HirExpr, span: Span, context: &str) {
        if self.is_condition_type(condition.ty.id) {
            return;
        }

        let label = self.type_label(condition.ty.id);
        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.condition_type_mismatch",
            &[
                ("context", context.to_string()),
                ("label", label.to_string()),
            ],
        );
    }
}
