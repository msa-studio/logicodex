//! Type checks: value types, integer ranges, casts, field access, struct declarations and assignment targets. Sealed child of semantic_gate. Add type rules here.
use super::context::SemanticContext;
use super::{lpe_trace_active, record_lpe_type};
use crate::hir::{BinaryOpAst, HirExpr, HirExprKind, LiteralAst};
use crate::span::{DiagnosticCode, Span};

impl SemanticContext {
    /// Value type used when checking `value` against `expected`. A string
    /// literal where `STR[N]` is expected is the only construction form: it
    /// is accepted as `expected` when its UTF-8 byte length fits `N`.
    pub(super) fn value_type_against(
        &mut self,
        expected: crate::types::TypeId,
        value: &HirExpr,
    ) -> crate::types::TypeId {
        if let (Some(capacity), HirExprKind::Literal(crate::hir::LiteralAst::String(text))) =
            (self.text_capacity(expected), &value.kind)
        {
            self.check_text_literal_fits(text.len(), capacity, value.span);
            return expected;
        }
        if self.is_integer_type(expected) {
            // Rule A (A26b3-1): a literal-polymorphic expression takes the
            // expected integer type and each literal is range-checked there.
            if self.is_literal_polymorphic(value) {
                self.check_lpe_literals(value, expected, false);
                return expected;
            }
            // NU-3: any other integer value must have exactly the expected type.
            let actual = self.expression_effective_type(value);
            if self.is_integer_type(actual) && !self.types.is_equivalent(expected, actual) {
                self.push_implicit_integer_conversion(expected, actual, value.span);
                return expected;
            }
        }
        self.check_payload_flow(expected, value);
        self.expression_effective_type(value)
    }

    pub(super) fn integer_literal_fits(&self, value: i128, id: crate::types::TypeId) -> bool {
        crate::hir::const_eval::integer_fits(&self.types, value, id)
    }

    /// For a variant constructor: the fields its arguments fill, and the enum
    /// and variant names.
    pub(super) fn constructed_variant(
        &self,
        callable: &crate::hir::HirCallableSignature,
        args: &[crate::hir::HirExpr],
    ) -> Option<(Vec<usize>, String, String)> {
        use crate::types::layout::LayoutEngine;
        if callable.kind != crate::hir::HirCallableKind::Constructor {
            return None;
        }
        let crate::types::TypeKind::Struct(id) = self.types.resolve(callable.return_type) else {
            return None;
        };
        let layout = self.types.get_struct_layout(*id)?;
        let crate::hir::HirExprKind::Literal(crate::hir::LiteralAst::Integer(tag)) =
            args.first()?.kind
        else {
            return None;
        };
        let (enum_name, variants) = self.types.tagged_variants(&layout.name)?;
        let variant = variants.get(usize::try_from(tag).ok()?)?;
        let fields = LayoutEngine::constructor_fields(layout, tag);
        Some((fields, enum_name.clone(), variant.clone()))
    }

    pub(super) fn check_struct_declaration(
        &mut self,
        struct_decl: &crate::hir::HirStructDecl,
        span: Span,
    ) {
        let mut seen_fields = std::collections::BTreeSet::new();

        // LG-004: codegen routes these constructor names to the Raylib packed
        // layouts, so a user struct of the same name would silently miscompile.
        if crate::ffi::raylib::is_struct_constructor(&struct_decl.name) {
            self.push_error(
                DiagnosticCode::DuplicateDefinition,
                span,
                "semantic_gate.struct_name_reserved",
                &[("name", struct_decl.name.to_string())],
            );
        }

        for field in &struct_decl.fields {
            self.check_text_array_site(field.ty.id, span);
            if !seen_fields.insert(field.name.clone()) {
                self.push_error(
                    DiagnosticCode::LayoutError,
                    span,
                    "semantic_gate.struct_field_duplicate",
                    &[
                        ("field", field.name.to_string()),
                        ("struct", struct_decl.name.to_string()),
                    ],
                );
            }

            if self.is_unknown_type(field.ty.id) {
                self.push_error(
                    DiagnosticCode::LayoutError,
                    span,
                    "semantic_gate.struct_field_unknown_type",
                    &[
                        ("struct", struct_decl.name.to_string()),
                        ("field", field.name.to_string()),
                    ],
                );
                continue;
            }

            match self.types.resolve(field.ty.id) {
                crate::types::TypeKind::Struct(layout_id) => {
                    if let Some(layout) = self.types.get_struct_layout(*layout_id) {
                        if layout.name == struct_decl.name {
                            self.push_error(
                                DiagnosticCode::LayoutError,
                                span,
                                "semantic_gate.struct_recursive_field",
                                &[
                                    ("struct", struct_decl.name.to_string()),
                                    ("field", field.name.to_string()),
                                ],
                            );
                        }
                    }
                }
                crate::types::TypeKind::Never => {
                    self.push_error(
                        DiagnosticCode::LayoutError,
                        span,
                        "semantic_gate.struct_field_never",
                        &[
                            ("struct", struct_decl.name.to_string()),
                            ("field", field.name.to_string()),
                        ],
                    );
                }
                _ => {}
            }
        }
    }

    /// Call result stamps equal the frozen callable return type: lowering
    /// stamps them from the frozen table, and `check_lowered_module` rejects a
    /// stale stamp before this is consulted.
    ///
    /// Integer arithmetic is typed here by Rule A (A26b3-1): HIR stamps an
    /// unsuffixed literal `I64`, so a literal-polymorphic operand takes the type
    /// of the other operand, and a negation keeps its operand's type.
    fn is_lpe_trace_candidate(expr: &HirExpr) -> bool {
        match &expr.kind {
            HirExprKind::Literal(LiteralAst::Integer(_)) => true,
            HirExprKind::Unary {
                op: crate::hir::UnaryOpAst::Negate,
                expr: inner,
            } => Self::is_lpe_trace_candidate(inner),
            HirExprKind::Binary { left, op, right } => {
                Self::is_integer_arithmetic_op(op)
                    && Self::is_lpe_trace_candidate(left)
                    && Self::is_lpe_trace_candidate(right)
            }
            _ => false,
        }
    }

    pub(super) fn expression_effective_type(&self, expr: &HirExpr) -> crate::types::TypeId {
        let ty = self.expression_effective_type_untraced(expr);
        if lpe_trace_active() && Self::is_lpe_trace_candidate(expr) {
            record_lpe_type(ty, expr);
        }
        ty
    }

    fn expression_effective_type_untraced(&self, expr: &HirExpr) -> crate::types::TypeId {
        match &expr.kind {
            HirExprKind::Unary {
                op: crate::hir::UnaryOpAst::Negate,
                expr: inner,
            } => {
                let inner_ty = self.expression_effective_type(inner);
                if self.is_integer_type(inner_ty) {
                    inner_ty
                } else {
                    expr.ty.id
                }
            }
            HirExprKind::Binary { left, op, right } if Self::is_integer_arithmetic_op(op) => {
                let left_ty = self.expression_effective_type(left);
                let right_ty = self.expression_effective_type(right);
                if self.is_enum_type(left_ty) || self.is_enum_type(right_ty) {
                    // The operand is already reported; no result type follows from it.
                    self.types.unknown()
                } else if !(self.is_integer_type(left_ty) && self.is_integer_type(right_ty)) {
                    expr.ty.id
                } else if left_ty != right_ty
                    // The right side first: chains grow to the left.
                    && !self.is_literal_polymorphic(right)
                    && self.is_literal_polymorphic(left)
                {
                    right_ty
                } else {
                    left_ty
                }
            }
            _ => expr.ty.id,
        }
    }

    pub(super) fn check_cast_expression(
        &mut self,
        source: &HirExpr,
        target: crate::types::TypeRef,
        span: Span,
    ) {
        if self.is_unknown_type(source.ty.id) || self.is_unknown_type(target.id) {
            return;
        }

        if self.is_allowed_cast(source.ty.id, target.id) {
            return;
        }

        // DF-9: a conversion to or from `I64` is a type mismatch.
        let (from, to) = (source.ty.id, target.id);
        if (self.is_builtin_instance(from) && self.is_i64_type(to))
            || (self.is_i64_type(from) && self.is_builtin_instance(to))
        {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.binding_type_mismatch",
                &[
                    ("expected", self.type_label(to)),
                    ("actual", self.type_label(from)),
                ],
            );
            return;
        }

        self.push_error(
            DiagnosticCode::InvalidCast,
            span,
            "semantic_gate.invalid_cast",
            &[
                ("source", self.type_label(source.ty.id)),
                ("target", self.type_label(target.id)),
            ],
        );
    }

    fn is_allowed_cast(&self, source: crate::types::TypeId, target: crate::types::TypeId) -> bool {
        (self.types.is_equivalent(source, target) && !self.is_enum_type(source))
            || (self.is_integer_type(source) && self.is_integer_type(target))
            // A plain enum casts to an integer type: its tag.
            || (self.is_enum_type(source) && self.is_integer_type(target))
            // NU-3: integer -> float rounds, float -> integer saturates (NaN -> 0),
            // float -> float converts between binary32 and binary64.
            || (self.is_numeric_type(source) && self.is_numeric_type(target))
    }

    /// An `Option`/`Result` instance: source text cannot spell its struct name.
    fn is_builtin_instance(&self, id: crate::types::TypeId) -> bool {
        let crate::types::TypeKind::Struct(layout_id) = self.types.resolve(id) else {
            return false;
        };
        self.types
            .get_struct_layout(*layout_id)
            .is_some_and(|layout| {
                layout.name.starts_with("Option<") || layout.name.starts_with("Result<")
            })
    }

    pub(super) fn check_field_access(&mut self, base: &HirExpr, field_name: &str, span: Span) {
        if self.is_unknown_type(base.ty.id) {
            return;
        }

        match self.types.resolve(base.ty.id) {
            crate::types::TypeKind::Struct(layout_id) => {
                if let Some(layout) = self.types.get_struct_layout(*layout_id) {
                    if layout.fields.iter().any(|field| field.name == field_name) {
                        return;
                    }

                    self.push_error(
                        DiagnosticCode::TypeMismatch,
                        span,
                        "semantic_gate.struct_field_not_found",
                        &[
                            ("field", field_name.to_string()),
                            ("base", self.type_label(base.ty.id)),
                        ],
                    );
                }
            }
            _ => {
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    span,
                    "semantic_gate.field_access_base_not_struct",
                    &[("base", self.type_label(base.ty.id))],
                );
            }
        }
    }

    /// `t = ...`, `swap` and `replace` may not replace a `UBAH STR[]` view.
    pub(super) fn report_text_view_replaced(&mut self, target: &HirExpr, span: Span) -> bool {
        let HirExprKind::Local(local) = target.kind else {
            return false;
        };
        if !matches!(
            self.types.resolve(target.ty.id),
            crate::types::TypeKind::TextView
        ) || self.symbols.read_only_params.contains(&local)
        {
            return false;
        }
        let name = self.symbols.param_names.get(&local).cloned();
        let reported = self.diagnostics.len();
        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.view_text_replaced",
            &[("name", name.unwrap_or_else(|| format!("#{}", local.0)))],
        );
        // Every instance of a generic function repeats the same write.
        if self.diagnostics[..reported].contains(&self.diagnostics[reported]) {
            self.diagnostics.pop();
        }
        true
    }

    pub(super) fn check_assignment_target(&mut self, target: &HirExpr, span: Span) {
        let label = match target.kind {
            HirExprKind::Local(local) if self.symbols.read_only_locals.contains(&local) => {
                "loop variable"
            }
            // The pointer and length of a view are not storage of the caller:
            // `xs = ys` would let `xs` write where only `ys` may read.
            HirExprKind::Local(local)
                if self.is_array_view(target.ty.id)
                    && !self.symbols.read_only_params.contains(&local) =>
            {
                let name = self.symbols.param_names.get(&local).cloned();
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    span,
                    "semantic_gate.view_replaced",
                    &[("name", name.unwrap_or_else(|| format!("#{}", local.0)))],
                );
                return;
            }
            _ if self.is_assignment_target(target) => return,
            _ => self.assignment_target_label(target),
        };
        self.push_not_writable(label, span);
    }

    pub(super) fn push_not_writable(&mut self, target: &str, span: Span) {
        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.assignment_target_not_writable",
            &[("target", target.to_string())],
        );
    }

    fn is_assignment_target(&self, target: &HirExpr) -> bool {
        match &target.kind {
            HirExprKind::Local(_) | HirExprKind::Index { .. } | HirExprKind::Field { .. } => true,
            _ => false,
        }
    }

    fn assignment_target_label(&self, target: &HirExpr) -> &'static str {
        match &target.kind {
            HirExprKind::Literal(_) => "literal",
            HirExprKind::Local(_) => "local",
            HirExprKind::Global(_) => "global",
            HirExprKind::Binary { .. } => "binary expression",
            HirExprKind::Unary { .. } => "unary expression",
            HirExprKind::Call { .. } | HirExprKind::CallRef { .. } => "call result",
            HirExprKind::FunctionRef { .. } => "function reference",
            HirExprKind::Try { .. } => "`?` result",
            HirExprKind::Field { .. } => "field",
            HirExprKind::Index { .. } | HirExprKind::Part { .. } => "index",
            HirExprKind::ArrayLiteral { .. } | HirExprKind::ArrayFill { .. } => "array literal",
            HirExprKind::Cast { .. } => "cast result",
            HirExprKind::ResultOk { .. } => "Result::Ok",
            HirExprKind::ResultErr { .. } => "Result::Err",
            HirExprKind::OptionSome { .. } => "Option::Some",
            HirExprKind::OptionNone => "Option::None",
            HirExprKind::Spawn { .. } => "spawn result",
            HirExprKind::Join { .. } => "join result",
            HirExprKind::ChannelCreate { .. } => "channel creation",
            HirExprKind::ChannelSend { .. } => "channel send",
            HirExprKind::ChannelRecv { .. } => "channel receive",
            HirExprKind::ChannelTrySend { .. } => "channel try_send",
            HirExprKind::ChannelTryRecv { .. } => "channel try_recv",
            HirExprKind::Yield => "yield",
            HirExprKind::Sleep { .. } => "sleep",
            HirExprKind::ChannelTimeoutRecv { .. } => "channel timeout_recv",
        }
    }

    pub(super) fn is_condition_type(&self, id: crate::types::TypeId) -> bool {
        self.is_bool_type(id) || self.is_unknown_type(id)
    }

    pub(super) fn is_bool_type(&self, id: crate::types::TypeId) -> bool {
        matches!(
            self.types.resolve(id),
            crate::types::TypeKind::Primitive(crate::types::PrimitiveType::Bool)
        )
    }

    /// True if a TypeId resolves to any integer primitive (I8..U64). Used to
    /// treat integer operands of differing widths as compatible under the
    /// uniform-i64 codegen model.
    pub(super) fn is_integer_type(&self, id: crate::types::TypeId) -> bool {
        use crate::types::{PrimitiveType, TypeKind};
        matches!(
            self.types.resolve(id),
            TypeKind::Primitive(
                PrimitiveType::I8
                    | PrimitiveType::I16
                    | PrimitiveType::I32
                    | PrimitiveType::I64
                    | PrimitiveType::U8
                    | PrimitiveType::U16
                    | PrimitiveType::U32
                    | PrimitiveType::U64
            )
        )
    }

    pub(super) fn is_enum_type(&self, id: crate::types::TypeId) -> bool {
        matches!(self.types.resolve(id), crate::types::TypeKind::Enum(_))
    }

    pub(super) fn is_float_type(&self, id: crate::types::TypeId) -> bool {
        use crate::types::{PrimitiveType, TypeKind};
        matches!(
            self.types.resolve(id),
            TypeKind::Primitive(PrimitiveType::F32 | PrimitiveType::F64)
        )
    }

    pub(super) fn is_numeric_type(&self, id: crate::types::TypeId) -> bool {
        self.is_integer_type(id) || self.is_float_type(id)
    }

    /// True if a TypeId is the not-yet-inferred Unknown type. Call results carry
    /// Unknown today (return-type inference is not wired), so treat it as a
    /// wildcard rather than a hard binary-operand mismatch.
    pub(super) fn is_unknown_type(&self, id: crate::types::TypeId) -> bool {
        matches!(self.types.resolve(id), crate::types::TypeKind::Unknown)
    }

    pub(super) fn types_compatible(
        &self,
        expected: crate::types::TypeId,
        actual: crate::types::TypeId,
    ) -> bool {
        self.types.is_equivalent(expected, actual)
            || self.is_unknown_type(expected)
            || self.is_unknown_type(actual)
    }

    fn is_i64_type(&self, id: crate::types::TypeId) -> bool {
        matches!(
            self.types.resolve(id),
            crate::types::TypeKind::Primitive(crate::types::PrimitiveType::I64)
        )
    }

    pub(super) fn is_unit_type(&self, id: crate::types::TypeId) -> bool {
        matches!(
            self.types.resolve(id),
            crate::types::TypeKind::Primitive(crate::types::PrimitiveType::Unit)
        )
    }

    /// LEX-HF-4 (`OD-LEX-HF4-01`): the types `print` and `==`/`!=` accept. A new
    /// type is rejected until listed here. Floats compare but do not print.
    fn is_printable_type(&self, id: crate::types::TypeId) -> bool {
        use crate::types::{PrimitiveType, TypeKind};
        match self.types.resolve(id) {
            TypeKind::Primitive(PrimitiveType::String)
            | TypeKind::Primitive(PrimitiveType::Bool)
            | TypeKind::Enum(_)
            | TypeKind::OwnedText { .. }
            | TypeKind::TextView => true,
            // Outside the directive's table: behaviour deliberately unchanged.
            TypeKind::Pointer { .. }
            | TypeKind::Function(_)
            | TypeKind::Never
            | TypeKind::Unknown => true,
            _ => self.is_integer_type(id),
        }
    }

    fn is_text_without_bytes(&self, e: &HirExpr, ty: crate::types::TypeId) -> bool {
        matches!(
            self.types.resolve(ty),
            crate::types::TypeKind::Primitive(crate::types::PrimitiveType::String)
        ) && !matches!(e.kind, HirExprKind::Literal(_))
    }

    /// Two `STR` operands carry lengths only; `""` is the one value a length decides.
    fn is_text_pair_without_bytes(&self, left: &HirExpr, right: &HirExpr) -> bool {
        [left, right].into_iter().all(|e| {
            matches!(
                self.types.resolve(self.expression_effective_type(e)),
                crate::types::TypeKind::Primitive(crate::types::PrimitiveType::String)
            ) && !matches!(&e.kind, HirExprKind::Literal(crate::hir::LiteralAst::String(t)) if t.is_empty())
        })
    }

    /// Text patterns a lowered `match` arm compares with a value that has no text.
    pub(super) fn text_arms_without_bytes(&self, e: &HirExpr) -> Vec<String> {
        let HirExprKind::Binary { left, op, right } = &e.kind else {
            return Vec::new();
        };
        if !matches!(op, BinaryOpAst::Eq) {
            let mut arms = self.text_arms_without_bytes(left);
            arms.extend(self.text_arms_without_bytes(right));
            return arms;
        }
        match &right.kind {
            HirExprKind::Literal(crate::hir::LiteralAst::String(text))
                if self.is_text_pair_without_bytes(left, right) =>
            {
                vec![text.clone()]
            }
            _ => Vec::new(),
        }
    }

    fn report_text_without_bytes(&mut self, span: Span, operator: &str) {
        self.push_error(
            DiagnosticCode::UnsupportedConstruct,
            span,
            "semantic_gate.str_text_unavailable",
            &[("operator", operator.to_string())],
        );
    }

    pub(super) fn check_print_argument_types(&mut self, args: &[HirExpr]) {
        for arg in args {
            let ty = self.expression_effective_type(arg);
            if self.is_text_without_bytes(arg, ty) {
                self.report_text_without_bytes(arg.span, "print");
            } else if !self.is_printable_type(ty) {
                self.push_error(
                    DiagnosticCode::UnsupportedConstruct,
                    arg.span,
                    "semantic_gate.print_type_unsupported",
                    &[("type", self.type_label(ty))],
                );
            }
        }
    }

    pub(super) fn check_equality_operand_types(
        &mut self,
        op: &BinaryOpAst,
        left: &HirExpr,
        right: &HirExpr,
        span: Span,
    ) {
        let operator = match op {
            BinaryOpAst::Eq => "==",
            BinaryOpAst::NotEq => "!=",
            _ => return,
        };
        let unsupported = [left, right]
            .map(|operand| self.expression_effective_type(operand))
            .into_iter()
            .find(|&ty| !(self.is_printable_type(ty) || self.is_float_type(ty)));
        if self.is_text_pair_without_bytes(left, right) {
            self.report_text_without_bytes(span, operator);
        } else if let Some(ty) = unsupported {
            self.push_error(
                DiagnosticCode::UnsupportedConstruct,
                span,
                "semantic_gate.equality_type_unsupported",
                &[
                    ("operator", operator.to_string()),
                    ("type", self.type_label(ty)),
                ],
            );
        }
    }

    pub(super) fn type_label(&self, id: crate::types::TypeId) -> String {
        self.types.display_name(id)
    }
}
