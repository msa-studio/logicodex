// =========================================================================
// Logicodex Semantic Gate — ACTIVE / CANONICAL MEANING AUTHORITY
//
// Canonical HIR semantic validation used by `check`, `compile`, and the
// defensive codegen boundary. The retired AST Analyzer in `semantic.rs` is
// not authoritative for current compiler behaviour.
//
// Checks: break/continue in loops, unsafe block correctness,
// FFI call safety, return path validity.
// =========================================================================

use crate::ffi::{CallableRegistry, FfiGatekeeper, SafetyContext};
use crate::hir::{
    BinaryOpAst, HirBlock, HirCallableKind, HirCallableSignature, HirCallableValueUse, HirExpr,
    HirExprKind, HirItem, HirModule, HirStmt, LiteralAst, LoweredModule, SymbolTable,
};
use crate::messages::label;
use crate::span::{Diagnostic, DiagnosticCode, Severity, Span, Spanned};
use crate::types::{CallableId, TypeId, TypeRegistry};
use std::collections::HashMap;

mod validated;
pub use validated::ValidatedHir;

/// Affine ownership state of an aggregate (`Struct` / `Array`) local.
/// M13 Stage 1 candidate: tracked per `LocalId`, reset per function and per run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AffineState {
    Owned,
    Moved,
    /// Moved on some control-flow paths only; reads are rejected conservatively.
    MaybeMoved,
    /// Affine `let` parameter (D7): readable, never assigned or moved out.
    Borrowed,
    /// Affine `inout` parameter (D7): writable in place, never moved out.
    BorrowedMut,
}

impl AffineState {
    fn join(self, other: AffineState) -> AffineState {
        if self == other {
            self
        } else {
            AffineState::MaybeMoved
        }
    }
}

type AffineStates = HashMap<crate::hir::LocalId, AffineState>;

/// Private ownership classification of a type; see `ownership_class`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OwnershipClass {
    Copy,
    Affine,
}

/// Test-only override that makes every aggregate (`Struct` / `Array`) affine,
/// so the affine engine stays covered before D8 introduces a real affine type.
/// Thread-local and reset on drop; compiled out of production builds.
#[cfg(test)]
mod test_affine_override {
    use std::cell::Cell;

    thread_local! {
        static ACTIVE: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn is_active() -> bool {
        ACTIVE.with(Cell::get)
    }

    pub(super) struct Guard(bool);

    impl Guard {
        pub(super) fn enable() -> Guard {
            Guard(ACTIVE.with(|active| active.replace(true)))
        }
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            ACTIVE.with(|active| active.set(self.0));
        }
    }
}

/// Internal reachability result of the affine-state analysis only. It does not
/// influence semantic/type checking. `breaks`/`continues` carry the affine
/// states captured at loop-control statements for the innermost enclosing loop.
#[derive(Debug, Default)]
struct AffineFlow {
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
    /// Affine type, or an `Option`/`Result` instance that wraps one.
    fn contains_affine(&self, id: crate::types::TypeId) -> bool {
        match self.types.resolve(id) {
            crate::types::TypeKind::Option { some } => self.contains_affine(*some),
            crate::types::TypeKind::Result { ok, err } => {
                self.contains_affine(*ok) || self.contains_affine(*err)
            }
            _ => self.is_affine_type(id),
        }
    }

    /// LG-001 (A26b2-1 Q26B2-1): a fixed array whose elements own text cannot
    /// be passed or returned by value; `UBAH`/`INOUT` stays available.
    fn check_affine_array_by_value(&mut self, ty: crate::types::TypeId, span: Span) {
        if !matches!(self.types.resolve(ty), crate::types::TypeKind::Array { .. })
            || self.contains_text_array(ty)
            || !self.contains_owned_text(ty)
        {
            return;
        }
        self.push_error(
            DiagnosticCode::UnsupportedConstruct,
            span,
            "semantic_gate.affine_array_by_value_unsupported",
            &[("type", self.type_label(ty))],
        );
    }

    fn check_missing_return(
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

    fn block_definitely_returns(&self, block: &HirBlock) -> bool {
        // P0 fail-fast policy: only explicit return/control-flow returns satisfy
        // a non-Unit function return obligation. Tail expressions are still HIR
        // `Expr` statements and codegen discards their value; treating them as
        // returns would silently reach codegen's implicit return-zero fallback.
        self.block_definitely_returns_with_tail_values(block, false)
    }

    fn block_definitely_returns_with_tail_values(
        &self,
        block: &HirBlock,
        tail_values_allowed: bool,
    ) -> bool {
        let last_index = block.statements.len().saturating_sub(1);
        block.statements.iter().enumerate().any(|(idx, stmt)| {
            self.statement_definitely_returns(&stmt.node, tail_values_allowed && idx == last_index)
        })
    }

    fn statement_definitely_returns(&self, stmt: &HirStmt, tail_value_position: bool) -> bool {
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

    fn check_block(&mut self, block: &HirBlock, signatures: &CallableSignatures) -> AffineFlow {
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

    fn check_statement(
        &mut self,
        stmt: &Spanned<HirStmt>,
        signatures: &CallableSignatures,
    ) -> AffineFlow {
        let mut flow = AffineFlow::default();
        match &stmt.node {
            HirStmt::Let { local, ty, value } => {
                if self.is_affine_type(ty.id) {
                    self.affine_states.insert(*local, AffineState::Owned);
                }
                self.check_text_array_site(ty.id, stmt.span);
                if let Some(value) = value {
                    if matches!(value.kind, HirExprKind::ArrayLiteral { .. }) {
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
                    if !self.types_compatible(ty.id, actual) {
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
                // A whole-local target is a (re)initialization, not a read.
                if !matches!(target.kind, HirExprKind::Local(_)) {
                    self.check_expression(target, signatures);
                }
                self.check_expression(value, signatures);
                self.check_assignment_target(target, target.span);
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
                if !self.types_compatible(target.ty.id, value_ty) {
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
                ..
            } => {
                self.check_expression(condition, signatures);
                self.check_condition_type(condition, condition.span, "if");
                let before = self.affine_states.clone();
                let mut then_flow = self.check_block(then_branch, signatures);
                let after_then = std::mem::replace(&mut self.affine_states, before.clone());
                // Missing else: the else path is the pre-branch state.
                let mut else_flow = AffineFlow::default();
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
                self.check_condition_type(condition, stmt.span, "while");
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

                            if !unit_return_value && !self.types_compatible(expected, actual) {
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

    fn is_affine_type(&self, id: crate::types::TypeId) -> bool {
        self.ownership_class(id) == OwnershipClass::Affine
    }

    /// Ownership classification (M13 D5). Every currently representable type
    /// is `Copy`: affine ownership starts with D8 `STR[N]`. Aggregates inherit
    /// affinity from their fields/elements, so that once a type can be affine,
    /// containing structs and arrays become affine without further changes here.
    fn ownership_class(&self, id: crate::types::TypeId) -> OwnershipClass {
        match self.types.resolve(id) {
            crate::types::TypeKind::Struct(layout) => {
                #[cfg(test)]
                if test_affine_override::is_active() {
                    return OwnershipClass::Affine;
                }
                let affine_field = self.types.get_struct_layout(*layout).is_some_and(|layout| {
                    layout
                        .fields
                        .iter()
                        .any(|field| self.ownership_class(field.ty) == OwnershipClass::Affine)
                });
                if affine_field {
                    OwnershipClass::Affine
                } else {
                    OwnershipClass::Copy
                }
            }
            crate::types::TypeKind::Array { element, .. } => {
                #[cfg(test)]
                if test_affine_override::is_active() {
                    return OwnershipClass::Affine;
                }
                self.ownership_class(*element)
            }
            // D8: owned text is the first affine leaf type.
            crate::types::TypeKind::OwnedText { .. } => OwnershipClass::Affine,
            _ => OwnershipClass::Copy,
        }
    }

    /// Join two branch-end states over the locals known before the branch.
    fn join_affine(before: &AffineStates, a: &AffineStates, b: &AffineStates) -> AffineStates {
        before
            .iter()
            .map(|(local, pre)| {
                let left = a.get(local).copied().unwrap_or(*pre);
                let right = b.get(local).copied().unwrap_or(*pre);
                (*local, left.join(right))
            })
            .collect()
    }

    /// Join the states of reachable paths only; no reachable path leaves the
    /// pre-branch state (the continuation is unreachable and masked anyway).
    fn join_reachable(before: &AffineStates, live: &[&AffineStates]) -> AffineStates {
        let Some((first, rest)) = live.split_first() else {
            return before.clone();
        };
        rest.iter()
            .fold(Self::join_affine(before, first, first), |acc, next| {
                Self::join_affine(before, &acc, next)
            })
    }

    /// A direct aggregate local-to-local bind/assign consumes the source.
    fn consume_local_source(&mut self, value: &HirExpr, dest: Option<crate::hir::LocalId>) {
        // A12-1.2: a generated payload extraction from a `match` temporary
        // consumes the whole temporary. Only compiler output can name the
        // payload field, so this is never a source-level partial move.
        if let HirExprKind::Field {
            base, field_name, ..
        } = &value.kind
        {
            if field_name.starts_with(crate::hir::MATCH_PAYLOAD_PREFIX)
                && self.is_affine_type(value.ty.id)
            {
                if let HirExprKind::Local(temp) = base.kind {
                    if self.affine_states.contains_key(&temp) {
                        self.affine_states.insert(temp, AffineState::Moved);
                    }
                    return;
                }
            }
        }
        // D16: moving an affine field or element out of an aggregate is rejected.
        if matches!(
            value.kind,
            HirExprKind::Field { .. } | HirExprKind::Index { .. }
        ) && self.is_affine_type(value.ty.id)
        {
            self.push_error(
                DiagnosticCode::PartialMoveNotSupported,
                value.span,
                "semantic_gate.partial_move_not_supported",
                &[],
            );
            return;
        }
        if let HirExprKind::Local(src) = value.kind {
            if Some(src) != dest && self.affine_states.contains_key(&src) {
                if self.is_borrowed_param(src) {
                    self.push_move_out_of_borrowed(
                        value.span,
                        "semantic_gate.borrowed_param_moved_out",
                    );
                } else {
                    self.affine_states.insert(src, AffineState::Moved);
                }
            }
        }
    }

    /// Move one of several values stored or passed by a single construct. A
    /// local that an earlier value of the same construct already moved is a
    /// second move of the same text and is rejected as a use after move.
    fn consume_sequential(&mut self, value: &HirExpr, moved: &mut Vec<crate::hir::LocalId>) {
        if let HirExprKind::Local(src) = value.kind {
            if self.affine_states.contains_key(&src) {
                if moved.contains(&src) {
                    self.push_error(
                        DiagnosticCode::UseAfterMove,
                        value.span,
                        "semantic_gate.aggregate_use_after_move",
                        &[],
                    );
                    return;
                }
                moved.push(src);
            }
        }
        self.consume_local_source(value, None);
    }

    fn is_borrowed_param(&self, local: crate::hir::LocalId) -> bool {
        matches!(
            self.affine_states.get(&local),
            Some(AffineState::Borrowed | AffineState::BorrowedMut)
        )
    }

    fn push_move_out_of_borrowed(&mut self, span: Span, id: &'static str) {
        self.push_error(DiagnosticCode::MoveOutOfBorrowedParam, span, id, &[]);
    }

    /// D7 call-site rules over the callee's declared passing modes: `inout`
    /// arguments must be whole locals (1), a local may not alias an `inout`
    /// argument (2), borrowed parameters cannot feed `inout`/`sink` (3), and a
    /// `sink` argument of affine type becomes `Moved` (4). Argument reads were
    /// already checked, so a moved or maybe-moved `inout` source is rejected there.
    fn check_call_pass_modes(&mut self, modes: &[crate::ast::ParamMode], args: &[HirExpr]) {
        use crate::ast::ParamMode;
        if modes.iter().all(|mode| *mode == ParamMode::Let) {
            return;
        }
        for (arg, mode) in args.iter().zip(modes) {
            if *mode != ParamMode::Inout {
                continue;
            }
            match arg.kind {
                HirExprKind::Local(local) => {
                    if self.affine_states.get(&local) == Some(&AffineState::Borrowed) {
                        self.push_move_out_of_borrowed(
                            arg.span,
                            "semantic_gate.borrowed_param_mutated",
                        );
                    }
                }
                _ => self.push_error(
                    DiagnosticCode::InoutArgumentNotLocal,
                    arg.span,
                    "semantic_gate.inout_argument_not_local",
                    &[],
                ),
            }
        }
        let mut reported = Vec::new();
        for (idx, arg) in args.iter().enumerate().take(modes.len()) {
            let HirExprKind::Local(local) = arg.kind else {
                continue;
            };
            let conflicts = args
                .iter()
                .zip(modes)
                .take(idx)
                .any(|(earlier, earlier_mode)| {
                    matches!(earlier.kind, HirExprKind::Local(other) if other == local)
                        && (*earlier_mode == ParamMode::Inout || modes[idx] == ParamMode::Inout)
                });
            if conflicts && !reported.contains(&local) {
                reported.push(local);
                self.push_error(
                    DiagnosticCode::InoutAliasConflict,
                    arg.span,
                    "semantic_gate.inout_alias_conflict",
                    &[],
                );
            }
        }
        let mut sunk = Vec::new();
        for (arg, mode) in args.iter().zip(modes) {
            if *mode != ParamMode::Sink || !self.is_affine_type(arg.ty.id) {
                continue;
            }
            self.consume_sequential(arg, &mut sunk);
        }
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

    /// Reading a moved aggregate local is rejected; field/index reads reach
    /// here through their base and are non-consuming.
    fn check_affine_read(&mut self, local: crate::hir::LocalId, span: Span) {
        match self.affine_states.get(&local).copied() {
            Some(AffineState::Moved) => {
                self.push_error(
                    DiagnosticCode::UseAfterMove,
                    span,
                    "semantic_gate.aggregate_use_after_move",
                    &[],
                );
            }
            Some(AffineState::MaybeMoved) => {
                self.push_error(
                    DiagnosticCode::MoveFromMaybeMovedValue,
                    span,
                    "semantic_gate.aggregate_maybe_moved",
                    &[],
                );
            }
            _ => {}
        }
    }

    fn check_expression(&mut self, expr: &HirExpr, signatures: &CallableSignatures) {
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
                self.check_expression(left, signatures);
                self.check_expression(right, signatures);
                self.check_binary_operator(op, left, right, expr.span);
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
            HirExprKind::ArrayLiteral { .. } => {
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
                for arg in args {
                    self.check_expression(arg, signatures);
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
                let expected_params = callable.params.clone();
                let name = callable.name.clone();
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
                        let actual_ty = self.value_type_against(expected, actual);
                        if !self.types_compatible(expected, actual_ty) {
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
                        "print" => self.check_print_owned_text_target(args, expr.span),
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
                    self.check_call_pass_modes(&callable.param_modes, args);
                }

                // Only a frozen UserExtern has foreign-call provenance. Function,
                // Constructor, and Builtin callables are language callables and
                // never become FFI calls, even when their name collides with a
                // CallableRegistry entry.
                if callable.kind == HirCallableKind::UserExtern {
                    self.check_frozen_extern_call(&callable, args, expr.span);
                }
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
            HirExprKind::ChannelRecv { channel } => self.check_expression(channel, signatures),
            HirExprKind::ChannelSend { channel, value } => {
                self.check_expression(channel, signatures);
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

#[cfg(test)]
mod tests;

// =========================================================================
// Public API for semantic gatekeeper validation
// =========================================================================

/// Run the semantic gatekeeper as a final validation pass before codegen.
/// Returns Ok(()) if no issues found, or a list of diagnostics otherwise.
pub fn validate_module(module: &HirModule, types: TypeRegistry) -> Result<(), Vec<Diagnostic>> {
    let callables = CallableRegistry::default();
    let mut ctx = SemanticContext {
        types,
        symbols: SymbolTable::default(),
        callables,
        diagnostics: Vec::new(),
        loop_depth: 0,
        safety_context: SafetyContext::Safe,
        current_return_type: None,
        policy: crate::ffi::CapabilityPolicy::with_runtime_builtins(),
        extern_symbols: std::collections::HashSet::new(),
        affine_states: HashMap::new(),
        io_gate: IoGate::deny_all(),
    };
    ctx.check_module(module)
}

thread_local! {
    static LPE_TRACE: std::cell::RefCell<Option<Vec<LpeTypeObservation>>> =
        const { std::cell::RefCell::new(None) };
}

fn lpe_trace_active() -> bool {
    LPE_TRACE.with(|trace| trace.borrow().is_some())
}

/// Records one observation per (node, gate type): the gate may re-type a node
/// while checking, and an identical recomputation adds nothing, but a node typed
/// two different ways yields two observations so the test can reject it.
fn record_lpe_type(gate_ty: crate::types::TypeId, expr: &HirExpr) {
    let node = expr as *const HirExpr as usize;
    LPE_TRACE.with(|trace| {
        if let Some(trace) = trace.borrow_mut().as_mut() {
            if trace.iter().any(|o| o.node == node && o.gate_ty == gate_ty) {
                return;
            }
            trace.push(LpeTypeObservation {
                span: expr.span,
                node,
                gate_ty,
                hir_ty: expr.ty.id,
            });
        }
    });
}

/// Test helper (A26b3-2 §4): validate like `validate_lowered_module_with_gate`
/// and also return the gate-computed vs HIR-stamped type of every LPE node the
/// gate typed. Diagnostics are unchanged.
pub fn validate_lowered_module_tracing_lpe_types(
    lowered: &LoweredModule,
    types: TypeRegistry,
    callables: CallableRegistry,
    policy: crate::ffi::CapabilityPolicy,
    io_gate: IoGate,
) -> (Result<(), Vec<Diagnostic>>, Vec<LpeTypeObservation>) {
    LPE_TRACE.with(|trace| *trace.borrow_mut() = Some(Vec::new()));
    let mut context =
        SemanticContext::new(types, SymbolTable::default(), callables, policy, io_gate);
    let result = context.check_lowered_module(lowered);
    let observed = LPE_TRACE.with(|trace| trace.borrow_mut().take().unwrap_or_default());
    (result, observed)
}

/// Defensive validation that returns the owned artifact consumed by codegen.
pub fn validate_lowered_module_for_codegen(
    lowered: LoweredModule,
    types: TypeRegistry,
    callables: CallableRegistry,
    policy: crate::ffi::CapabilityPolicy,
    io_gate: IoGate,
) -> Result<ValidatedHir, Vec<Diagnostic>> {
    SemanticContext::new(types, SymbolTable::default(), callables, policy, io_gate)
        .check_lowered_module_for_codegen(lowered)
}

/// Defensive revalidation of the canonical lowering artifact with the same
/// FFI registry and capability policy used by the production semantic check.
/// Codegen calls this immediately before LLVM construction; it does not create
/// a second Meaning Authority.
pub fn validate_lowered_module(
    lowered: &LoweredModule,
    types: TypeRegistry,
    callables: CallableRegistry,
    policy: crate::ffi::CapabilityPolicy,
) -> Result<(), Vec<Diagnostic>> {
    validate_lowered_module_with_gate(lowered, types, callables, policy, IoGate::deny_all())
}

/// Same as `validate_lowered_module` with the caller's I/O gate (A17-1), so
/// the defensive revalidation judges I/O exactly as the production check did.
pub fn validate_lowered_module_with_gate(
    lowered: &LoweredModule,
    types: TypeRegistry,
    callables: CallableRegistry,
    policy: crate::ffi::CapabilityPolicy,
    io_gate: IoGate,
) -> Result<(), Vec<Diagnostic>> {
    validate_lowered_module_for_codegen(lowered.clone(), types, callables, policy, io_gate)
        .map(|_| ())
}

/// Run the semantic gatekeeper and print any diagnostics.
/// Returns true if validation passed.
pub fn validate_module_with_reporting(module: &HirModule, types: TypeRegistry) -> bool {
    match validate_module(module, types) {
        Ok(()) => {
            println!("logicodex: Semantic gatekeeper validation passed");
            true
        }
        Err(diagnostics) => {
            eprintln!(
                "logicodex: Semantic gatekeeper found {} issue(s):",
                diagnostics.len()
            );
            for d in &diagnostics {
                eprintln!("  [{:?}] {}", d.severity, d.message_en());
            }
            false
        }
    }
}
