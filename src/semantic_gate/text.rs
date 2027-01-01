//! Text checks: owned text declarations, text arrays, capacity and text intrinsic specs. Sealed child of semantic_gate. Add text rules here.
use super::context::SemanticContext;
use super::io::TargetClass;
use crate::hir::{HirExpr, HirExprKind, HirItem, HirModule};
use crate::span::{DiagnosticCode, Span};

/// M13 D8: largest owned-text capacity accepted in Stage B.
const MAX_OWNED_TEXT_CAPACITY: u32 = 4096;

/// Argument shape of a `text_*` intrinsic (RFC-B-TEXT TX-9).
#[derive(Clone, Copy)]
pub(super) enum TextArg {
    /// Owned text value.
    Text,
    /// Owned text value or a string literal that must fit the destination.
    Source,
    /// Integer value.
    Integer,
}

/// Parameter shapes of the Stage B text intrinsics; the destination of every
/// in-place form is the first argument (`INOUT`, enforced by the D7 modes).
pub(super) fn text_intrinsic_spec(name: &str) -> Option<&'static [TextArg]> {
    use TextArg::{Integer, Source, Text};
    Some(match name {
        "text_len" | "text_scalar_count" => &[Text],
        "text_eq" => &[Text, Text],
        "text_append" | "text_copy" => &[Text, Source],
        "text_clear" => &[Text],
        "text_slice" => &[Text, Text, Integer, Integer],
        "text_byte_at" => &[Text, Integer],
        "text_push_byte" | "text_append_i64" => &[Text, Integer],
        _ => return None,
    })
}

impl SemanticContext {
    /// M13 D8: every interned owned-text capacity must be in `1..=4096`, and
    /// owned text never crosses an `extern` declaration (Stage B).
    pub(super) fn check_owned_text_declarations(&mut self, module: &HirModule) {
        for index in 0..self.types.len() {
            if let Some(crate::types::TypeKind::OwnedText { capacity }) =
                self.types.get(crate::types::TypeId(index as u32))
            {
                let capacity = *capacity;
                if !(1..=MAX_OWNED_TEXT_CAPACITY).contains(&capacity) {
                    self.push_error(
                        DiagnosticCode::TextCapacityInvalid,
                        self.symbols
                            .text_type_spans
                            .get(&crate::types::TypeId(index as u32))
                            .copied()
                            .unwrap_or_else(Span::unknown),
                        "semantic_gate.text_capacity_out_of_range",
                        &[("max_capacity", MAX_OWNED_TEXT_CAPACITY.to_string())],
                    );
                }
            }
        }
        for item in &module.items {
            let HirItem::ExternFunction(ext) = &item.node else {
                continue;
            };
            let uses_text = ext
                .params
                .iter()
                .chain(std::iter::once(&ext.return_type))
                .any(|ty| self.text_capacity(*ty).is_some());
            if uses_text {
                // Same rejection as `TypeInspector::validate_ffi_type`, which is
                // FutureReserved and must stay unwired from production.
                self.push_error(
                    DiagnosticCode::FfiBoundaryViolation,
                    item.span,
                    "semantic_gate.extern_owned_text_type",
                    &[("name", ext.name.to_string())],
                );
                continue;
            }
            // LG-007 (A26b2-1 Q26B2-9): an extern signature allows only what
            // `type_id_to_llvm` lowers. One diagnostic per extern; a struct by
            // value is reported earlier by the callable integrity check.
            let signature_types: Vec<crate::types::TypeId> = ext
                .params
                .iter()
                .copied()
                .chain(std::iter::once(ext.return_type))
                .collect();
            if signature_types
                .iter()
                .any(|ty| self.contains_text_array(*ty))
            {
                self.push_error(
                    DiagnosticCode::UnsupportedConstruct,
                    item.span,
                    "semantic_gate.text_array_element_unsupported",
                    &[],
                );
            } else if let Some(bad) = signature_types
                .iter()
                .copied()
                .find(|ty| !self.is_extern_signature_type(*ty))
                .or_else(|| {
                    // C can return a number that is no variant. A `match` would
                    // take its last arm in silence, so C returns an integer.
                    matches!(
                        self.types.resolve(ext.return_type),
                        crate::types::TypeKind::Enum(_)
                    )
                    .then_some(ext.return_type)
                })
            {
                self.push_error(
                    DiagnosticCode::FfiBoundaryViolation,
                    item.span,
                    "semantic_gate.extern_signature_type_unsupported",
                    &[
                        ("name", ext.name.to_string()),
                        ("type", self.type_label(bad)),
                    ],
                );
            }
        }
    }

    /// `true` when `id` is, or wraps in an array/`Option`/`Result`, an array of
    /// owned text (LG-003). Struct fields are declaration sites of their own.
    /// Traversal is visited-set bounded, never depth-bounded: no nesting depth
    /// can make an unsupported type look supported.
    pub(super) fn contains_text_array(&self, id: crate::types::TypeId) -> bool {
        let mut visited = std::collections::HashSet::new();
        self.contains_text_array_in(id, &mut visited)
    }

    fn contains_text_array_in(
        &self,
        id: crate::types::TypeId,
        visited: &mut std::collections::HashSet<crate::types::TypeId>,
    ) -> bool {
        if !visited.insert(id) {
            return false;
        }
        match self.types.resolve(id) {
            crate::types::TypeKind::Array { element, .. }
            | crate::types::TypeKind::Slice { element } => {
                self.text_capacity(*element).is_some()
                    || self.contains_text_array_in(*element, visited)
            }
            crate::types::TypeKind::Option { some } => self.contains_text_array_in(*some, visited),
            crate::types::TypeKind::Result { ok, err } => {
                self.contains_text_array_in(*ok, visited)
                    || self.contains_text_array_in(*err, visited)
            }
            _ => false,
        }
    }

    /// `true` when a value of `id` owns text at any depth (visited-set bounded).
    pub(super) fn contains_owned_text(&self, id: crate::types::TypeId) -> bool {
        let mut visited = std::collections::HashSet::new();
        self.contains_owned_text_in(id, &mut visited)
    }

    fn contains_owned_text_in(
        &self,
        id: crate::types::TypeId,
        visited: &mut std::collections::HashSet<crate::types::TypeId>,
    ) -> bool {
        if !visited.insert(id) {
            return false;
        }
        match self.types.resolve(id) {
            crate::types::TypeKind::OwnedText { .. } => true,
            crate::types::TypeKind::Array { element, .. } => {
                self.contains_owned_text_in(*element, visited)
            }
            crate::types::TypeKind::Option { some } => self.contains_owned_text_in(*some, visited),
            crate::types::TypeKind::Result { ok, err } => {
                self.contains_owned_text_in(*ok, visited)
                    || self.contains_owned_text_in(*err, visited)
            }
            crate::types::TypeKind::Struct(layout) => {
                self.types.get_struct_layout(*layout).is_some_and(|layout| {
                    layout
                        .fields
                        .iter()
                        .any(|field| self.contains_owned_text_in(field.ty, visited))
                })
            }
            _ => false,
        }
    }

    /// LG-003 at one declaration site, with the real span.
    pub(super) fn check_text_array_site(&mut self, ty: crate::types::TypeId, span: Span) {
        if self.contains_text_array(ty) {
            self.push_error(
                DiagnosticCode::UnsupportedConstruct,
                span,
                "semantic_gate.text_array_element_unsupported",
                &[],
            );
        }
    }

    /// LG-003 backstop over every interned type: a text array that no
    /// declaration site reported still never reaches codegen.
    pub(super) fn check_text_array_backstop(&mut self) {
        if self
            .diagnostics
            .iter()
            .any(|d| d.template() == "semantic_gate.text_array_element_unsupported")
        {
            return;
        }
        let found = (0..self.types.len()).any(|index| {
            matches!(
                self.types.get(crate::types::TypeId(index as u32)),
                Some(crate::types::TypeKind::Array { element, .. })
                    if self.text_capacity(*element).is_some()
            )
        });
        if found {
            self.push_error(
                DiagnosticCode::UnsupportedConstruct,
                Span::unknown(),
                "semantic_gate.text_array_element_unsupported",
                &[],
            );
        }
    }

    /// Capacity `N` when `id` is owned text `STR[N]`.
    pub(super) fn text_capacity(&self, id: crate::types::TypeId) -> Option<u32> {
        match self.types.get(id) {
            Some(crate::types::TypeKind::OwnedText { capacity }) => Some(*capacity),
            _ => None,
        }
    }

    /// Owned text or a read view of one.
    pub(super) fn is_text(&self, id: crate::types::TypeId) -> bool {
        self.text_capacity(id).is_some()
            || matches!(self.types.get(id), Some(crate::types::TypeKind::TextView))
    }

    pub(super) fn check_text_literal_fits(&mut self, len: usize, capacity: u32, span: Span) {
        if len > capacity as usize {
            self.push_error(
                DiagnosticCode::TextLiteralExceedsCapacity,
                span,
                "semantic_gate.text_literal_exceeds_capacity",
                &[("len", len.to_string()), ("capacity", capacity.to_string())],
            );
        }
    }

    /// Typing of the `text_*` intrinsics, which are monomorphic per call site.
    pub(super) fn check_text_intrinsic(&mut self, name: &str, args: &[HirExpr], span: Span) {
        let Some(spec) = text_intrinsic_spec(name) else {
            return;
        };
        if matches!(
            name,
            "text_append"
                | "text_copy"
                | "text_append_i64"
                | "text_byte_at"
                | "text_push_byte"
                | "text_slice"
        ) {
            self.check_target_runtime_failure(
                "semantic_gate.text_operation_unavailable_on_target",
                span,
                &[("name", name.to_string())],
            );
        }
        if args.len() != spec.len() {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.text_intrinsic_argument_count",
                &[
                    ("name", name.to_string()),
                    ("arity", spec.len().to_string()),
                    ("got", args.len().to_string()),
                ],
            );
            return;
        }
        for (idx, (arg, kind)) in args.iter().zip(spec).enumerate() {
            let params = [
                ("position", (idx + 1).to_string()),
                ("name", name.to_string()),
                ("type", self.type_label(arg.ty.id)),
            ];
            match kind {
                TextArg::Integer => {
                    if !self.is_integer_type(arg.ty.id) && !self.is_unknown_type(arg.ty.id) {
                        self.push_error(
                            DiagnosticCode::TypeMismatch,
                            arg.span,
                            "semantic_gate.text_intrinsic_argument_not_integer",
                            &params,
                        );
                    }
                }
                TextArg::Source => {
                    if let HirExprKind::Literal(crate::hir::LiteralAst::String(text)) = &arg.kind {
                        if let Some(capacity) = self.text_capacity(args[0].ty.id) {
                            self.check_text_literal_fits(text.len(), capacity, arg.span);
                        }
                    } else if !self.is_text(arg.ty.id) {
                        self.push_error(
                            DiagnosticCode::TypeMismatch,
                            arg.span,
                            "semantic_gate.text_intrinsic_argument_not_owned_text",
                            &params,
                        );
                    }
                }
                TextArg::Text => {
                    if !self.is_text(arg.ty.id) {
                        self.push_error(
                            DiagnosticCode::TypeMismatch,
                            arg.span,
                            "semantic_gate.text_intrinsic_argument_not_owned_text",
                            &params,
                        );
                    }
                }
            }
        }
    }

    /// LG-005: `print` of owned text exists only on hosted Linux x86_64. An
    /// `Unspecified` target has no lowering and is never rejected here.
    pub(super) fn check_print_owned_text_target(&mut self, args: &[HirExpr], span: Span) {
        let target = self.io_gate.target;
        if matches!(
            target,
            TargetClass::HostedLinuxX86_64 | TargetClass::Unspecified
        ) {
            return;
        }
        if args.iter().any(|arg| self.is_text(arg.ty.id)) {
            self.push_error(
                DiagnosticCode::IoUnavailableOnTarget,
                span,
                "semantic_gate.print_owned_text_unavailable_on_target",
                &[("target", target.label().to_string())],
            );
        }
    }

    /// Owned text value or string literal, as accepted by `==` and `!=`.
    pub(super) fn is_text_operand(&self, expr: &HirExpr) -> bool {
        self.is_text(expr.ty.id)
            || matches!(
                &expr.kind,
                HirExprKind::Literal(crate::hir::LiteralAst::String(_))
            )
    }
}
