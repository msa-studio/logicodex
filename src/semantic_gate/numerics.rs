//! Numeric checks: literal fit, literal-polymorphic types, operators and implicit conversions. Sealed child of semantic_gate. Add numeric rules here.
use super::context::SemanticContext;
use super::record_lpe_type;
use crate::hir::{BinaryOpAst, HirExpr, HirExprKind, LiteralAst};
use crate::messages::label;
use crate::span::{DiagnosticCode, Span};

/// One literal-polymorphic node: the type the gate assigned it (Rule A) and
/// the type HIR stamped on it. They must be equal (A26b3-2 §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LpeTypeObservation {
    pub span: Span,
    /// Address of the observed `HirExpr` inside the borrowed `LoweredModule`:
    /// a stable node identity for the duration of the call (spans are not
    /// unique, e.g. a parenthesized operand shares its parent's span).
    pub node: usize,
    pub gate_ty: crate::types::TypeId,
    pub hir_ty: crate::types::TypeId,
}

impl SemanticContext {
    /// Literal-polymorphic expression (A26b3-1 Q26B3-1): an unsuffixed integer
    /// literal, a negation of one, or an arithmetic/bitwise/shift operator over
    /// two of them.
    pub(super) fn is_literal_polymorphic(&self, expr: &HirExpr) -> bool {
        match &expr.kind {
            // An `Unknown`-stamped literal stays a wildcard, not a literal.
            HirExprKind::Literal(LiteralAst::Integer(_)) => self.is_integer_type(expr.ty.id),
            HirExprKind::Unary {
                op: crate::hir::UnaryOpAst::Negate,
                expr: inner,
            } => self.is_literal_polymorphic(inner),
            HirExprKind::Binary { left, op, right } => {
                Self::is_integer_arithmetic_op(op)
                    && self.is_literal_polymorphic(left)
                    && self.is_literal_polymorphic(right)
            }
            _ => false,
        }
    }

    pub(super) fn is_integer_arithmetic_op(op: &BinaryOpAst) -> bool {
        matches!(
            op,
            BinaryOpAst::Add
                | BinaryOpAst::Sub
                | BinaryOpAst::Mul
                | BinaryOpAst::Div
                | BinaryOpAst::Mod
                | BinaryOpAst::BitAnd
                | BinaryOpAst::BitOr
                | BinaryOpAst::BitXor
                | BinaryOpAst::ShiftLeft
                | BinaryOpAst::ShiftRight
        )
    }

    /// Range-check every unsuffixed literal of a literal-polymorphic expression
    /// against the integer type `id` it took. A negation directly over a literal
    /// is folded first, so `-128` is checked as `-128`. Folded constant results
    /// are not checked (A26b3-1 Rule A item 6).
    pub(super) fn check_lpe_literals(
        &mut self,
        expr: &HirExpr,
        id: crate::types::TypeId,
        negated: bool,
    ) {
        match &expr.kind {
            HirExprKind::Literal(LiteralAst::Integer(value)) => {
                record_lpe_type(id, expr);
                let value = i128::from(*value);
                let value = if negated { -value } else { value };
                self.check_integer_literal_fits(value, id, expr.span);
            }
            HirExprKind::Unary {
                op: crate::hir::UnaryOpAst::Negate,
                expr: inner,
            } => {
                record_lpe_type(id, expr);
                self.check_lpe_literals(inner, id, !negated)
            }
            HirExprKind::Binary { left, right, .. } => {
                record_lpe_type(id, expr);
                self.check_lpe_literals(left, id, false);
                self.check_lpe_literals(right, id, false);
            }
            _ => {}
        }
    }

    pub(super) fn push_implicit_integer_conversion(
        &mut self,
        expected: crate::types::TypeId,
        actual: crate::types::TypeId,
        span: Span,
    ) {
        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.implicit_integer_conversion",
            &[
                ("expected", self.type_label(expected)),
                ("actual", self.type_label(actual)),
            ],
        );
    }

    pub(super) fn check_integer_literal_fits(
        &mut self,
        value: i128,
        id: crate::types::TypeId,
        span: Span,
    ) {
        if !self.integer_literal_fits(value, id) {
            self.push_error(
                DiagnosticCode::LiteralOutOfRange,
                span,
                "semantic_gate.literal_out_of_range",
                &[("value", value.to_string()), ("type", self.type_label(id))],
            );
        }
    }

    /// A decimal literal must round to a finite value of its type (overflow to
    /// infinity is an error). Subnormal and underflow-to-zero results are
    /// accepted as the correctly rounded IEEE-754 value.
    pub(super) fn check_float_literal_finite(
        &mut self,
        bits: u64,
        ty: crate::types::PrimitiveType,
        span: Span,
    ) {
        let finite = match ty {
            crate::types::PrimitiveType::F32 => f32::from_bits(bits as u32).is_finite(),
            _ => f64::from_bits(bits).is_finite(),
        };
        if !finite {
            let id = self.types.primitive(ty);
            self.push_error(
                DiagnosticCode::LiteralOutOfRange,
                span,
                "semantic_gate.float_literal_out_of_range",
                &[("type", self.type_label(id))],
            );
        }
    }

    pub(super) fn check_binary_operator(
        &mut self,
        op: &BinaryOpAst,
        left: &HirExpr,
        right: &HirExpr,
        span: Span,
    ) {
        if matches!(op, BinaryOpAst::Div | BinaryOpAst::Mod) {
            if matches!(
                &right.kind,
                HirExprKind::Literal(LiteralAst::Integer(0))
                    | HirExprKind::Literal(LiteralAst::TypedInteger { value: 0, .. })
            ) {
                self.push_error(
                    DiagnosticCode::DivisionByZero,
                    span,
                    "semantic_gate.division_by_zero",
                    &[],
                );
            }
        }

        if self.is_float_type(left.ty.id) || self.is_float_type(right.ty.id) {
            self.check_float_binary_operator(op, left, right, span);
            return;
        }

        if self.is_unknown_type(left.ty.id) || self.is_unknown_type(right.ty.id) {
            return;
        }

        match op {
            BinaryOpAst::Add
            | BinaryOpAst::Sub
            | BinaryOpAst::Mul
            | BinaryOpAst::Div
            | BinaryOpAst::Mod
            | BinaryOpAst::BitAnd
            | BinaryOpAst::BitOr
            | BinaryOpAst::BitXor
            | BinaryOpAst::ShiftLeft
            | BinaryOpAst::ShiftRight => {
                let (left_ty, right_ty) = (
                    self.expression_effective_type(left),
                    self.expression_effective_type(right),
                );
                if !(self.is_integer_type(left_ty) && self.is_integer_type(right_ty)) {
                    self.push_binary_operator_error(span, label::INTEGER, left_ty, right_ty);
                } else {
                    // NU-3: operands (and a shift count) share one integer type.
                    self.check_integer_operands_match(left, right, span);
                    if matches!(op, BinaryOpAst::ShiftLeft | BinaryOpAst::ShiftRight) {
                        self.check_literal_shift_count(left_ty, right_ty, right);
                    }
                }
            }
            BinaryOpAst::Lt | BinaryOpAst::Lte | BinaryOpAst::Gt | BinaryOpAst::Gte => {
                let (left_ty, right_ty) = (
                    self.expression_effective_type(left),
                    self.expression_effective_type(right),
                );
                if !(self.is_integer_type(left_ty) && self.is_integer_type(right_ty)) {
                    self.push_binary_operator_error(
                        span,
                        label::INTEGER_COMPARISON,
                        left_ty,
                        right_ty,
                    );
                } else {
                    self.check_integer_operands_match(left, right, span);
                }
            }
            BinaryOpAst::LogicalAnd | BinaryOpAst::LogicalOr => {
                if !(self.is_bool_type(left.ty.id) && self.is_bool_type(right.ty.id)) {
                    self.push_binary_operator_error(span, label::BOOL, left.ty.id, right.ty.id);
                }
            }
            BinaryOpAst::Eq | BinaryOpAst::NotEq => {
                if self.text_capacity(left.ty.id).is_some()
                    || self.text_capacity(right.ty.id).is_some()
                {
                    // TX-8: text equality across capacities and with a literal.
                    if !(self.is_text_operand(left) && self.is_text_operand(right)) {
                        self.push_binary_operator_error(span, label::TEXT, left.ty.id, right.ty.id);
                    }
                } else if self.is_integer_type(self.expression_effective_type(left))
                    && self.is_integer_type(self.expression_effective_type(right))
                {
                    self.check_integer_operands_match(left, right, span);
                } else if !self.types_compatible(left.ty.id, right.ty.id) {
                    self.push_binary_operator_error(span, label::MATCHING, left.ty.id, right.ty.id);
                }
            }
        }
    }

    /// S-4: a literal count must be in `0..width` of the shifted type. A count
    /// that does not fit, or has another type, is already reported elsewhere.
    fn check_literal_shift_count(
        &mut self,
        left_ty: crate::types::TypeId,
        right_ty: crate::types::TypeId,
        right: &HirExpr,
    ) {
        let Some(count) = right.integer_literal() else {
            return;
        };
        let same_type =
            self.is_literal_polymorphic(right) || self.types.is_equivalent(left_ty, right_ty);
        let Some(bits) = (match self.types.resolve(left_ty) {
            crate::types::TypeKind::Primitive(prim) => prim.int_bits(),
            _ => None,
        }) else {
            return;
        };
        let max = i128::from(bits) - 1;
        if !same_type || !self.integer_literal_fits(count, left_ty) || (0..=max).contains(&count) {
            return;
        }
        self.push_error(
            DiagnosticCode::LiteralOutOfRange,
            right.span,
            "semantic_gate.shift_count_out_of_range",
            &[
                ("count", count.to_string()),
                ("type", self.type_label(left_ty)),
                ("max", max.to_string()),
            ],
        );
    }

    /// NU-6: `+ - * /` and the six comparisons accept two operands of the same
    /// float type. `%`, bitwise operators and shifts stay unsupported. An
    /// `Unknown` partner is rejected here so codegen never applies an integer
    /// operation to float bits. Float division is never folded or inspected.
    fn check_float_binary_operator(
        &mut self,
        op: &BinaryOpAst,
        left: &HirExpr,
        right: &HirExpr,
        span: Span,
    ) {
        let either_unknown = self.is_unknown_type(left.ty.id) || self.is_unknown_type(right.ty.id);
        match op {
            BinaryOpAst::Mod
            | BinaryOpAst::BitAnd
            | BinaryOpAst::BitOr
            | BinaryOpAst::BitXor
            | BinaryOpAst::ShiftLeft
            | BinaryOpAst::ShiftRight => self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.float_operation_unsupported",
                &[
                    ("left", self.type_label(left.ty.id)),
                    ("right", self.type_label(right.ty.id)),
                ],
            ),
            BinaryOpAst::LogicalAnd | BinaryOpAst::LogicalOr => {
                if either_unknown {
                    self.push_binary_operator_error(span, label::MATCHING, left.ty.id, right.ty.id);
                } else {
                    self.push_binary_operator_error(span, label::BOOL, left.ty.id, right.ty.id);
                }
            }
            _ => {
                if either_unknown {
                    self.push_binary_operator_error(span, label::MATCHING, left.ty.id, right.ty.id);
                } else if !(self.is_numeric_type(left.ty.id) && self.is_numeric_type(right.ty.id)) {
                    self.push_binary_operator_error(span, label::NUMERIC, left.ty.id, right.ty.id);
                } else if !self.types.is_equivalent(left.ty.id, right.ty.id) {
                    self.push_binary_operator_error(span, label::MATCHING, left.ty.id, right.ty.id);
                }
            }
        }
    }

    /// NU-3 for integer binary operators (A26b3-1 Q26B3-2 item 8): both operands
    /// have the same integer type. A literal-polymorphic operand opposite a
    /// non-literal one takes that type and is range-checked against it (Rule A
    /// item 2); two literal-polymorphic operands are `I64` and need no check.
    fn check_integer_operands_match(&mut self, left: &HirExpr, right: &HirExpr, span: Span) {
        let (left_ty, right_ty) = (
            self.expression_effective_type(left),
            self.expression_effective_type(right),
        );
        match (
            self.is_literal_polymorphic(left),
            self.is_literal_polymorphic(right),
        ) {
            (true, true) => {}
            (true, false) => self.check_lpe_literals(left, right_ty, false),
            (false, true) => self.check_lpe_literals(right, left_ty, false),
            (false, false) => {
                if !self.types.is_equivalent(left_ty, right_ty) {
                    self.push_binary_operator_error(span, label::MATCHING, left_ty, right_ty);
                }
            }
        }
    }

    pub(super) fn check_unary_operator(
        &mut self,
        op: &crate::hir::UnaryOpAst,
        operand: &HirExpr,
        span: Span,
    ) {
        if self.is_unknown_type(operand.ty.id) {
            return;
        }

        match op {
            crate::hir::UnaryOpAst::Negate => {
                if !self.is_numeric_type(operand.ty.id) {
                    self.push_unary_operator_error(span, label::NUMERIC, operand.ty.id);
                }
            }
            crate::hir::UnaryOpAst::LogicalNot => {
                if !self.is_bool_type(operand.ty.id) {
                    self.push_unary_operator_error(span, label::BOOL, operand.ty.id);
                }
            }
            crate::hir::UnaryOpAst::AddressOf | crate::hir::UnaryOpAst::Deref => {}
        }
    }

    fn push_binary_operator_error(
        &mut self,
        span: Span,
        expected: &str,
        left: crate::types::TypeId,
        right: crate::types::TypeId,
    ) {
        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.binary_operand_types",
            &[
                ("expected", expected.to_string()),
                ("left", self.type_label(left)),
                ("right", self.type_label(right)),
            ],
        );
    }

    fn push_unary_operator_error(
        &mut self,
        span: Span,
        expected: &str,
        actual: crate::types::TypeId,
    ) {
        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.unary_operand_type",
            &[
                ("expected", expected.to_string()),
                ("actual", self.type_label(actual)),
            ],
        );
    }
}
