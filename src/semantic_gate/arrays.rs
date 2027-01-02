//! Array checks: length, literal elements and constant index bounds. Sealed child of semantic_gate; callers use SemanticContext only. Add array rules here.
use super::context::SemanticContext;
use super::metadata::CallableSignatures;
use crate::hir::{
    BinaryOpAst, HirCallableKind, HirCallableSignature, HirExpr, HirExprKind, LiteralAst,
};
use crate::messages::label;
use crate::span::{DiagnosticCode, Span};

impl SemanticContext {
    /// Typing of `array_len(a)` (AR-3): exactly one argument that is a readable
    /// fixed array whose elements are not owned text (FUT-29 keeps text
    /// element arrays rejected). The length is the compile-time constant `N`.
    pub(super) fn check_array_len(&mut self, args: &[HirExpr], span: Span) {
        if args.len() != 1 {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.function_argument_count_mismatch",
                &[
                    ("name", "array_len".to_string()),
                    ("expected", "1".to_string()),
                    ("got", args.len().to_string()),
                ],
            );
            return;
        }
        let arg = &args[0];
        if self.is_unknown_type(arg.ty.id) {
            return;
        }
        if !matches!(arg.kind, HirExprKind::Part { .. }) && !self.is_readable_array(arg) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                arg.span,
                "semantic_gate.index_base_not_local_array",
                &[("base", self.type_label(arg.ty.id))],
            );
            return;
        }
        if let crate::types::TypeKind::Array { element, .. }
        | crate::types::TypeKind::Slice { element } = self.types.resolve(arg.ty.id)
        {
            if self.text_capacity(*element).is_some() {
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    arg.span,
                    "semantic_gate.function_argument_type_mismatch",
                    &[
                        ("name", "array_len".to_string()),
                        ("position", "1".to_string()),
                        ("expected", label::FIXED_ARRAY_NON_TEXT.to_string()),
                        ("actual", self.type_label(arg.ty.id)),
                    ],
                );
            }
        }
    }

    pub(super) fn check_index_expression(&mut self, base: &HirExpr, index: &HirExpr, span: Span) {
        // An unknown base or index type must never reach codegen: lowering
        // reports the root cause, and the gate refuses what slips through.
        if self.is_unknown_type(base.ty.id) || self.is_unknown_type(index.ty.id) {
            self.push_error(
                DiagnosticCode::UnknownType,
                span,
                "semantic_gate.array_index_type_unknown",
                &[],
            );
            return;
        }

        if !self.is_readable_array(base) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.index_base_not_local_array",
                &[("base", self.type_label(base.ty.id))],
            );
        }

        if !self.is_integer_type(index.ty.id) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.array_index_not_integer",
                &[("index", self.type_label(index.ty.id))],
            );
        }

        self.check_constant_index_bounds(base, index, span);

        // LG-006: an index that is not an integer literal needs the runtime bounds
        // guard, and so does every index through a view.
        if self.is_view(base.ty.id)
            || !matches!(
                index.kind,
                HirExprKind::Literal(LiteralAst::Integer(_) | LiteralAst::TypedInteger { .. })
            )
        {
            self.check_target_runtime_failure(
                "semantic_gate.dynamic_index_unavailable_on_target",
                span,
                &[],
            );
        }
    }

    /// Reject a constant fixed-array index outside `[0, len)`.
    fn check_constant_index_bounds(&mut self, base: &HirExpr, index: &HirExpr, span: Span) {
        let crate::types::TypeKind::Array { len, .. } = self.types.resolve(base.ty.id) else {
            return;
        };
        let len = *len;
        let Some(value) = Self::fold_constant_index(index) else {
            return;
        };
        if value >= 0 && (value as u128) < len as u128 {
            return;
        }
        self.push_error(
            DiagnosticCode::IndexOutOfBounds,
            span,
            "semantic_gate.array_index_out_of_bounds",
            &[("value", value.to_string()), ("len", len.to_string())],
        );
    }

    /// A part that stands where a view is read: its base, its two `I64`
    /// bounds and, for a fixed array, a range that is wrong already here.
    pub(super) fn check_part(&mut self, part: &HirExpr, signatures: &CallableSignatures) {
        use crate::types::TypeKind;
        let HirExprKind::Part {
            base,
            start,
            end,
            inclusive,
            ..
        } = &part.kind
        else {
            return;
        };
        self.check_expression(base, signatures);
        let i64_type = self.types.primitive(crate::types::PrimitiveType::I64);
        for bound in [start, end] {
            self.check_expression(bound, signatures);
            let actual = self.value_type_against(i64_type, bound);
            if !self.types_compatible(i64_type, actual) {
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    part.span,
                    "semantic_gate.array_index_not_integer",
                    &[("index", self.type_label(actual))],
                );
            }
        }
        if self.is_unknown_type(base.ty.id) {
            return;
        }
        if self.is_unknown_type(part.ty.id) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                part.span,
                "semantic_gate.index_base_not_local_array",
                &[("base", self.type_label(base.ty.id))],
            );
            return;
        }
        if let TypeKind::Array { len, .. } = *self.types.resolve(base.ty.id) {
            if let (Some(start), Some(end)) = (
                Self::fold_constant_index(start),
                Self::fold_constant_index(end),
            ) {
                let outside = if *inclusive {
                    end as u128 >= len as u128
                } else {
                    end as u128 > len as u128
                };
                if start < 0 || start > end || outside {
                    let sign = if *inclusive { "=" } else { "<" };
                    self.push_error(
                        DiagnosticCode::IndexOutOfBounds,
                        part.span,
                        "semantic_gate.view_part_range",
                        &[
                            ("start", start.to_string()),
                            ("sign", sign.to_string()),
                            ("end", end.to_string()),
                            ("length", len.to_string()),
                        ],
                    );
                }
                return;
            }
        }
        self.check_target_runtime_failure(
            "semantic_gate.dynamic_index_unavailable_on_target",
            part.span,
            &[],
        );
    }

    /// The arguments of one call that are parts, by position: `None` when the
    /// part is not one a view is read from there, so the ordinary check rejects
    /// it. `Some(false)` is a built-in that would write through it.
    pub(super) fn part_argument(
        &self,
        callable: Option<&HirCallableSignature>,
        index: usize,
        arg: &HirExpr,
    ) -> Option<bool> {
        if !matches!(arg.kind, HirExprKind::Part { .. }) {
            return None;
        }
        let callable = callable?;
        if callable.kind != HirCallableKind::Builtin {
            let view = callable
                .params
                .get(index)
                .is_some_and(|id| self.is_view(*id));
            return (view && callable.kind == HirCallableKind::Function).then_some(true);
        }
        let text = matches!(
            self.types.resolve(arg.ty.id),
            crate::types::TypeKind::TextView
        );
        match (callable.name.as_str(), index) {
            ("text_append" | "text_copy" | "text_slice", 0)
            | ("text_clear" | "text_push_byte" | "text_append_i64" | "stdin_read_line", 0)
            | ("file_read_text", 1)
            | ("file_read_at", 2) => Some(false),
            ("array_len", 0) => (!text).then_some(true),
            (
                "print" | "text_len" | "text_scalar_count" | "text_byte_at" | "text_eq"
                | "file_exists" | "file_read_text" | "file_read_at" | "file_write_text"
                | "stdout_write" | "stderr_write",
                0,
            )
            | ("text_eq" | "text_append" | "text_copy" | "text_slice" | "file_write_text", 1) => {
                text.then_some(true)
            }
            _ => None,
        }
    }

    /// Fold the integer-constant index forms the HIR can express: integer
    /// literals, unary negation, and checked `+ - *` over folded operands.
    /// A result outside i64 is not folded (runtime wraps; the dynamic guard
    /// covers it), so folding never disagrees with runtime semantics.
    fn fold_constant_index(expr: &HirExpr) -> Option<i64> {
        match &expr.kind {
            HirExprKind::Literal(LiteralAst::Integer(value)) => Some(*value),
            HirExprKind::Literal(LiteralAst::TypedInteger { value, .. }) => {
                i64::try_from(*value).ok()
            }
            HirExprKind::Unary {
                op: crate::hir::UnaryOpAst::Negate,
                expr: inner,
            } => Self::fold_constant_index(inner)?.checked_neg(),
            HirExprKind::Binary { left, op, right } => {
                let left = Self::fold_constant_index(left)?;
                let right = Self::fold_constant_index(right)?;
                match op {
                    BinaryOpAst::Add => left.checked_add(right),
                    BinaryOpAst::Sub => left.checked_sub(right),
                    BinaryOpAst::Mul => left.checked_mul(right),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(super) fn is_view(&self, id: crate::types::TypeId) -> bool {
        use crate::types::TypeKind;
        matches!(
            self.types.resolve(id),
            TypeKind::Slice { .. } | TypeKind::TextView
        )
    }

    pub(super) fn is_array_view(&self, id: crate::types::TypeId) -> bool {
        matches!(self.types.resolve(id), crate::types::TypeKind::Slice { .. })
    }

    /// A local whose inferred type is a view, or an array holding one.
    pub(super) fn check_stored_view(&mut self, ty: crate::types::TypeId, span: crate::span::Span) {
        let mut inner = ty;
        let mut key = "semantic_gate.view_local";
        while let crate::types::TypeKind::Array { element, .. } = self.types.resolve(inner) {
            inner = *element;
            key = "semantic_gate.view_element";
        }
        if self.is_view(inner) {
            let view = self.type_label(inner);
            self.push_error(
                crate::span::DiagnosticCode::ViewPositionForbidden,
                span,
                key,
                &[("type", view)],
            );
        }
    }

    /// An array place, call result or view parameter: what element reads and
    /// `array_len` take.
    fn is_readable_array(&self, base: &HirExpr) -> bool {
        if matches!(base.kind, HirExprKind::Local(_)) && self.is_array_view(base.ty.id) {
            return true;
        }
        matches!(
            base.kind,
            HirExprKind::Local(_)
                | HirExprKind::Field { .. }
                | HirExprKind::Index { .. }
                | HirExprKind::Call { .. }
                | HirExprKind::CallRef { .. }
                | HirExprKind::Try { .. }
        ) && matches!(
            self.types.resolve(base.ty.id),
            crate::types::TypeKind::Array { .. }
        )
    }

    /// Element checks of an array literal (shared by the initializer position
    /// and the rejected positions).
    pub(super) fn check_array_literal(&mut self, expr: &HirExpr, signatures: &CallableSignatures) {
        if let HirExprKind::ArrayFill { value } = &expr.kind {
            self.check_array_fill(expr, value, signatures);
            return;
        }
        let HirExprKind::ArrayLiteral { elements } = &expr.kind else {
            return;
        };
        for element in elements {
            self.check_array_element(element, signatures);
        }
        self.check_array_literal_elements(elements, expr.span);
        // An array literal stores its affine elements: that moves them.
        let mut moved = Vec::new();
        for element in elements {
            if self.is_affine_type(element.ty.id) {
                self.consume_sequential(element, &mut moved);
            }
        }
    }

    /// A nested literal stays inside the permitted initializer context.
    fn check_array_element(&mut self, element: &HirExpr, signatures: &CallableSignatures) {
        if matches!(
            element.kind,
            HirExprKind::ArrayLiteral { .. } | HirExprKind::ArrayFill { .. }
        ) {
            self.check_array_literal(element, signatures);
        } else {
            self.check_expression(element, signatures);
        }
    }

    /// A fill copies its value into every slot, so only `None` may be owned.
    fn check_array_fill(
        &mut self,
        fill: &HirExpr,
        value: &HirExpr,
        signatures: &CallableSignatures,
    ) {
        self.check_array_element(value, signatures);
        if let crate::types::TypeKind::Array { element, .. } = self.types.resolve(fill.ty.id) {
            let element = *element;
            // Range-checks literals against the element type.
            self.value_type_against(element, value);
        }
        if self.is_affine_type(value.ty.id) && !self.is_none_value(value, signatures) {
            self.push_error(
                DiagnosticCode::UseAfterMove,
                value.span,
                "semantic_gate.aggregate_use_after_move",
                &[],
            );
        }
    }

    /// `None`, or arrays of nothing else. A built variant is its constructor
    /// called with the tag alone; `None` is tag 0 of an `Option`.
    fn is_none_value(&self, value: &HirExpr, signatures: &CallableSignatures) -> bool {
        match &value.kind {
            HirExprKind::ArrayFill { value } => self.is_none_value(value, signatures),
            HirExprKind::ArrayLiteral { elements } => elements
                .iter()
                .all(|element| self.is_none_value(element, signatures)),
            HirExprKind::Call { callee, args } => signatures.get(callee).is_some_and(|callable| {
                args.len() == 1
                    && matches!(
                        self.constructed_variant(callable, args),
                        Some((_, enum_name, variant))
                            if enum_name == "Option" && variant == "None"
                    )
            }),
            _ => false,
        }
    }

    fn check_array_literal_elements(&mut self, elements: &[HirExpr], _span: Span) {
        // A literal-polymorphic element takes the type of the others (Rule A), so
        // a leading one defers to the first non-literal integer element.
        let Some(first) = elements
            .iter()
            .find(|element| !self.is_unknown_type(self.expression_effective_type(element)))
        else {
            return;
        };
        let expected = if self.is_literal_polymorphic(first) {
            elements
                .iter()
                .find(|element| {
                    !self.is_literal_polymorphic(element)
                        && self.is_integer_type(self.expression_effective_type(element))
                })
                .unwrap_or(first)
        } else {
            first
        };
        let expected = self.expression_effective_type(expected);

        for (idx, element) in elements.iter().enumerate() {
            let actual = self.expression_effective_type(element);
            if self.is_unknown_type(actual) {
                continue;
            }

            if self.is_integer_type(expected) && self.is_literal_polymorphic(element) {
                self.check_lpe_literals(element, expected, false);
            } else if self.is_integer_type(expected)
                && self.is_integer_type(actual)
                && !self.types.is_equivalent(expected, actual)
            {
                self.push_implicit_integer_conversion(expected, actual, element.span);
            } else if !self.types_compatible(expected, actual)
                && !self.report_function_ref_mismatch(element.span, expected, actual)
            {
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    element.span,
                    "semantic_gate.array_literal_element_mismatch",
                    &[
                        ("position", (idx + 1).to_string()),
                        ("expected", self.type_label(expected)),
                        ("actual", self.type_label(actual)),
                    ],
                );
            }
        }
    }
}
