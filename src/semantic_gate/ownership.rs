//! Ownership checks: affine state, moves, borrowed params and call pass modes. Sealed child of semantic_gate. Add ownership rules here.
use super::context::SemanticContext;
use super::metadata::CallableSignatures;
#[cfg(test)]
use super::test_affine_override;
use crate::hir::{HirExpr, HirExprKind};
use crate::span::{DiagnosticCode, Span};
use std::collections::{HashMap, HashSet};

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

pub(super) type ViewRoot = (crate::hir::LocalId, AffineState, Span);

pub(super) type AffineStates = HashMap<crate::hir::LocalId, AffineState>;

/// Private ownership classification of a type; see `ownership_class`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OwnershipClass {
    Copy,
    Affine,
}

/// The expression that a chain of fields and indexes starts from.
fn place_base(place: &HirExpr) -> &HirExpr {
    let mut base = place;
    while let HirExprKind::Field { base: next, .. }
    | HirExprKind::Index { base: next, .. }
    | HirExprKind::Part { base: next, .. } = &base.kind
    {
        base = next;
    }
    base
}

impl SemanticContext {
    /// Affine type, or an `Option`/`Result` instance that wraps one.
    pub(super) fn contains_affine(&self, id: crate::types::TypeId) -> bool {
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
    pub(super) fn check_affine_array_by_value(&mut self, ty: crate::types::TypeId, span: Span) {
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

    pub(super) fn is_affine_type(&self, id: crate::types::TypeId) -> bool {
        self.ownership_class(id) == OwnershipClass::Affine
    }

    /// Ownership classification (M13 D5). Every currently representable type
    /// is `Copy`: affine ownership starts with D8 `STR[N]`. Aggregates inherit
    /// affinity from their fields/elements, so that once a type can be affine,
    /// containing structs and arrays become affine without further changes here.
    fn ownership_class(&self, id: crate::types::TypeId) -> OwnershipClass {
        self.ownership_class_at(id, &mut HashSet::new())
    }

    /// `copy` holds the types already found to be `Copy`: structs that share a
    /// field type form a graph with exponentially many paths.
    fn ownership_class_at(
        &self,
        id: crate::types::TypeId,
        copy: &mut HashSet<crate::types::TypeId>,
    ) -> OwnershipClass {
        if copy.contains(&id) {
            return OwnershipClass::Copy;
        }
        let class = match self.types.resolve(id) {
            crate::types::TypeKind::Struct(layout) => {
                #[cfg(test)]
                if test_affine_override::is_active() {
                    return OwnershipClass::Affine;
                }
                let affine_field = self.types.get_struct_layout(*layout).is_some_and(|layout| {
                    layout.fields.iter().any(|field| {
                        self.ownership_class_at(field.ty, copy) == OwnershipClass::Affine
                    })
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
                self.ownership_class_at(*element, copy)
            }
            // D8: owned text is the first affine leaf type.
            crate::types::TypeKind::OwnedText { .. } => OwnershipClass::Affine,
            _ => OwnershipClass::Copy,
        };
        if class == OwnershipClass::Copy {
            copy.insert(id);
        }
        class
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
    pub(super) fn join_reachable(before: &AffineStates, live: &[&AffineStates]) -> AffineStates {
        let Some((first, rest)) = live.split_first() else {
            return before.clone();
        };
        rest.iter()
            .fold(Self::join_affine(before, first, first), |acc, next| {
                Self::join_affine(before, &acc, next)
            })
    }

    /// A direct aggregate local-to-local bind/assign consumes the source.
    pub(super) fn consume_local_source(
        &mut self,
        value: &HirExpr,
        dest: Option<crate::hir::LocalId>,
    ) {
        // A12-1.2: a generated payload extraction from a `match` temporary,
        // which already holds the moved value. Only compiler output can name
        // the payload field, so this is never a source-level partial move; the
        // temporary stays readable for the variant's other values.
        if let HirExprKind::Field {
            base, field_name, ..
        } = &value.kind
        {
            if field_name.starts_with(crate::hir::MATCH_PAYLOAD_PREFIX)
                && self.is_affine_type(value.ty.id)
            {
                if matches!(base.kind, HirExprKind::Local(_)) {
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
    pub(super) fn consume_sequential(
        &mut self,
        value: &HirExpr,
        moved: &mut Vec<crate::hir::LocalId>,
    ) {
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

    pub(super) fn is_borrowed_param(&self, local: crate::hir::LocalId) -> bool {
        matches!(
            self.affine_states.get(&local),
            Some(AffineState::Borrowed | AffineState::BorrowedMut)
        )
    }

    pub(super) fn push_move_out_of_borrowed(&mut self, span: Span, id: &'static str) {
        self.push_error(DiagnosticCode::MoveOutOfBorrowedParam, span, id, &[]);
    }

    /// D7: a mode-less parameter is read-only, also through its fields and
    /// elements. A whole affine one is already reported as LDX-0032/0033.
    pub(super) fn check_param_write(&mut self, place: &HirExpr, span: Span) {
        if matches!(place.kind, HirExprKind::Local(_)) && self.is_affine_type(place.ty.id) {
            return;
        }
        self.report_readonly_param(place, span);
    }

    fn report_readonly_param(&mut self, place: &HirExpr, span: Span) {
        let Some(root) = self.place_root(place) else {
            return;
        };
        if !self.symbols.read_only_params.contains(&root) {
            return;
        }
        let name = self.symbols.param_names.get(&root).cloned();
        let reported = self.diagnostics.len();
        // A view cannot be copied into a `let`, so it has its own advice.
        let key = if self.is_view(place_base(place).ty.id) {
            "semantic_gate.view_readonly"
        } else {
            "semantic_gate.parameter_readonly"
        };
        self.push_error(
            DiagnosticCode::MoveOutOfBorrowedParam,
            span,
            key,
            &[("name", name.unwrap_or_else(|| format!("#{}", root.0)))],
        );
        // Every instance of a generic function repeats the same write.
        if self.diagnostics[..reported].contains(&self.diagnostics[reported]) {
            self.diagnostics.pop();
        }
    }

    /// A write to a part of a value needs the value: the assigned expression
    /// or an index may not move the root. A whole local is initialized again.
    pub(super) fn check_place_root_moved(&mut self, place: &HirExpr, before: &AffineStates) {
        if !matches!(place.kind, HirExprKind::Local(_)) {
            self.check_root_moved(place, before);
        }
    }

    fn check_root_moved(&mut self, place: &HirExpr, before: &AffineStates) {
        if let HirExprKind::Local(local) = place_base(place).kind {
            if before.get(&local) != self.affine_states.get(&local) {
                self.check_affine_read(local, place.span);
            }
        }
    }

    /// `replace(place, value)` and `swap(a, b)`: every slot holds one valid
    /// value before and after, so only the value of `replace` moves.
    pub(super) fn check_exchange(
        &mut self,
        name: &str,
        swap: bool,
        args: &[HirExpr],
        span: Span,
        signatures: &CallableSignatures,
    ) {
        let [place, value] = args else {
            for arg in args {
                self.check_expression(arg, signatures);
            }
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.function_argument_count_mismatch",
                &[
                    ("name", name.to_string()),
                    ("expected", "2".to_string()),
                    ("got", args.len().to_string()),
                ],
            );
            return;
        };
        let before = self.affine_states.clone();
        self.check_expression(place, signatures);
        self.check_expression(value, signatures);
        let replaced = if swap { &args[..] } else { &args[..1] };
        if replaced
            .iter()
            .any(|p| self.report_text_view_replaced(p, p.span))
        {
            return;
        }
        if !swap {
            self.check_call_result_used_as_value(value, value.span, "argument", signatures);
            if self.is_affine_type(value.ty.id) {
                self.consume_local_source(value, None);
            }
        }
        let places = if swap { args } else { &args[..1] };
        let reported = self.diagnostics.len();
        for place in places {
            // Both places of a `swap` through one view are one mistake.
            if self.diagnostics[reported..].iter().any(|d| {
                d.template() == "semantic_gate.view_readonly"
                    || d.template() == "semantic_gate.view_replaced"
            }) {
                break;
            }
            let root = place_base(place);
            if !matches!(root.kind, HirExprKind::Local(_)) {
                self.check_assignment_target(root, root.span);
                continue;
            }
            self.check_assignment_target(place, place.span);
            self.report_readonly_param(place, place.span);
            self.check_root_moved(place, &before);
        }
        let value_ty = self.value_type_against(place.ty.id, value);
        if !self.types_compatible(place.ty.id, value_ty)
            && !self.report_function_ref_mismatch(value.span, place.ty.id, value_ty)
        {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.assignment_type_mismatch",
                &[
                    ("expected", self.type_label(place.ty.id)),
                    ("actual", self.type_label(value_ty)),
                ],
            );
        }
    }

    /// The local that holds `place`. A pointer base is another object, so it
    /// ends the walk.
    fn place_root(&self, place: &HirExpr) -> Option<crate::hir::LocalId> {
        use crate::types::TypeKind;
        match &place.kind {
            HirExprKind::Local(local) => Some(*local),
            HirExprKind::Field { base, .. }
                if matches!(self.types.resolve(base.ty.id), TypeKind::Struct(_)) =>
            {
                self.place_root(base)
            }
            HirExprKind::Index { base, .. } | HirExprKind::Part { base, .. }
                if matches!(
                    self.types.resolve(base.ty.id),
                    TypeKind::Array { .. } | TypeKind::Slice { .. }
                ) =>
            {
                self.place_root(base)
            }
            _ => None,
        }
    }

    /// D7 call-site rules over the callee's declared passing modes: `inout`
    /// arguments must be whole locals (1), a local may not alias an `inout`
    /// argument (2), borrowed parameters cannot feed `inout`/`sink` (3), and a
    /// `sink` argument of affine type becomes `Moved` (4). Argument reads were
    /// already checked, so a moved or maybe-moved `inout` source is rejected there.
    pub(super) fn check_call_pass_modes(
        &mut self,
        params: &[crate::types::TypeId],
        modes: &[crate::ast::ParamMode],
        args: &[HirExpr],
    ) {
        use crate::ast::ParamMode;
        if modes.iter().all(|mode| *mode == ParamMode::Let) {
            return;
        }
        for (idx, (arg, mode)) in args.iter().zip(modes).enumerate() {
            if *mode != ParamMode::Inout {
                continue;
            }
            // A `UBAH` view takes any place of a local: whole, field, element
            // or (arrays only) part. A call result is judged as a temporary.
            if let Some(&param) = params.get(idx).filter(|id| self.is_view(**id)) {
                self.check_writable_view_argument(param, arg);
                continue;
            }
            match arg.kind {
                HirExprKind::Local(local) if self.symbols.read_only_locals.contains(&local) => {
                    self.push_not_writable("loop variable", arg.span);
                }
                HirExprKind::Local(local) => {
                    if self.affine_states.get(&local) == Some(&AffineState::Borrowed) {
                        self.push_move_out_of_borrowed(
                            arg.span,
                            "semantic_gate.borrowed_param_mutated",
                        );
                    } else {
                        self.check_param_write(arg, arg.span);
                    }
                    // A later argument may have moved it: `f(a, eat(a))`.
                    if !self.diagnostics.iter().any(|d| d.primary_span == arg.span) {
                        self.check_affine_read(local, arg.span);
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

    /// The root of a `UBAH` view argument must be a writable local.
    fn check_writable_view_argument(&mut self, param: crate::types::TypeId, arg: &HirExpr) {
        // A wrong type for `UBAH STR[]` is already reported.
        if !self.is_array_view(param) && !self.is_text(arg.ty.id) {
            return;
        }
        // The length of a text is in its storage, so a part cannot be written.
        if matches!(arg.kind, HirExprKind::Part { .. })
            && !self.is_array_view(param)
            && matches!(
                self.types.resolve(arg.ty.id),
                crate::types::TypeKind::TextView
            )
        {
            self.push_error(
                DiagnosticCode::ViewPositionForbidden,
                arg.span,
                "semantic_gate.view_text_part_write",
                &[],
            );
            return;
        }
        let HirExprKind::Local(root) = place_base(arg).kind else {
            return;
        };
        if self.symbols.read_only_locals.contains(&root) {
            self.push_not_writable("loop variable", arg.span);
            return;
        }
        if self.affine_states.get(&root) == Some(&AffineState::Borrowed) {
            self.push_move_out_of_borrowed(arg.span, "semantic_gate.borrowed_param_mutated");
            return;
        }
        if matches!(arg.kind, HirExprKind::Local(_)) {
            self.check_param_write(arg, arg.span);
        } else {
            self.report_readonly_param(arg, arg.span);
        }
    }

    pub(super) fn is_array_literal(expr: &HirExpr) -> bool {
        matches!(
            expr.kind,
            HirExprKind::ArrayLiteral { .. } | HirExprKind::ArrayFill { .. }
        )
    }

    /// An argument for the view parameter `expected`. `true` when it is judged
    /// here: it fits, or it is a temporary. Other types keep the ordinary error.
    pub(super) fn check_view_argument(
        &mut self,
        name: &str,
        index: usize,
        expected: crate::types::TypeId,
        arg: &HirExpr,
        writable: bool,
    ) -> bool {
        use crate::types::TypeKind;
        let element = match self.types.resolve(expected) {
            TypeKind::Slice { element } => Some(*element),
            TypeKind::TextView => None,
            _ => return false,
        };
        // A text literal is constant storage that outlives every call.
        if element.is_none()
            && !writable
            && matches!(
                arg.kind,
                HirExprKind::Literal(crate::hir::LiteralAst::String(_))
            )
        {
            return true;
        }
        let text_literal = matches!(
            arg.kind,
            HirExprKind::Literal(crate::hir::LiteralAst::String(_))
        );
        if element.is_none() && text_literal {
            // Only a writable view reaches here: a literal is a temporary.
        } else if element.is_none() || !Self::is_array_literal(arg) {
            let fits = match (element, self.types.resolve(arg.ty.id)) {
                (
                    Some(element),
                    TypeKind::Array { element: found, .. } | TypeKind::Slice { element: found },
                ) => self.types.is_equivalent(element, *found),
                (None, TypeKind::OwnedText { .. } | TypeKind::TextView) => true,
                _ => false,
            };
            if !fits {
                return false;
            }
            if matches!(place_base(arg).kind, HirExprKind::Local(_)) {
                return true;
            }
        }
        self.push_error(
            DiagnosticCode::UnsupportedConstruct,
            arg.span,
            "semantic_gate.view_argument_temporary",
            &[
                ("position", (index + 1).to_string()),
                ("name", name.to_string()),
            ],
        );
        true
    }

    /// The root of a view argument and its state when the argument ran.
    pub(super) fn view_root(&self, arg: &HirExpr) -> Option<ViewRoot> {
        let HirExprKind::Local(local) = place_base(arg).kind else {
            return None;
        };
        let state = *self.affine_states.get(&local)?;
        Some((local, state, arg.span))
    }

    /// Every view's root is still owned when the call starts: a later argument
    /// may not have moved it. An earlier move was reported at the argument.
    pub(super) fn check_view_roots(&mut self, roots: &[ViewRoot]) {
        for (local, state, span) in roots {
            if self.affine_states.get(local) != Some(state) {
                self.check_affine_read(*local, *span);
            }
        }
    }

    /// Two arguments that reach one root local may not both be passed by
    /// address when one of them is written: a `UBAH` view or `INOUT` array
    /// against a view, an `INOUT` array or the whole local. Values copied out
    /// first (`a[0]`, `array_len(a)`) reach no root. Two whole locals are
    /// compared in `check_call_pass_modes`.
    pub(super) fn check_view_overlap(
        &mut self,
        params: &[crate::types::TypeId],
        modes: &[crate::ast::ParamMode],
        args: &[HirExpr],
    ) {
        let by_address = |this: &Self, idx: usize| {
            matches!(args[idx].kind, HirExprKind::Local(_))
                || modes.get(idx) == Some(&crate::ast::ParamMode::Inout)
                || params.get(idx).is_some_and(|id| this.is_view(*id))
        };
        for later in 1..args.len().min(modes.len()) {
            let HirExprKind::Local(root) = place_base(&args[later]).kind else {
                continue;
            };
            for earlier in 0..later {
                if !matches!(place_base(&args[earlier]).kind, HirExprKind::Local(other) if other == root)
                    || (matches!(args[earlier].kind, HirExprKind::Local(_))
                        && matches!(args[later].kind, HirExprKind::Local(_)))
                    || (modes[earlier] != crate::ast::ParamMode::Inout
                        && modes[later] != crate::ast::ParamMode::Inout)
                    || !by_address(self, earlier)
                    || !by_address(self, later)
                {
                    continue;
                }
                let span = args[later].span;
                if !self.diagnostics.iter().any(|d| {
                    d.template() == "semantic_gate.inout_alias_conflict" && d.primary_span == span
                }) {
                    self.push_error(
                        DiagnosticCode::InoutAliasConflict,
                        span,
                        "semantic_gate.inout_alias_conflict",
                        &[],
                    );
                }
                break;
            }
        }
    }

    /// Reading a moved aggregate local is rejected; field/index reads reach
    /// here through their base and are non-consuming.
    pub(super) fn check_affine_read(&mut self, local: crate::hir::LocalId, span: Span) {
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
}
