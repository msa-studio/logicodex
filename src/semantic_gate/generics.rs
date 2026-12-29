//! Generic instance checks: payload flow and affine copy rules for monomorphized items. Sealed child of semantic_gate. Add generic rules here.
use super::context::SemanticContext;
use crate::hir::{HirExpr, HirExprKind};
use crate::span::{Diagnostic, DiagnosticCode};

impl SemanticContext {
    /// `Some`/`Ok`/`Err` payloads flow into the payload type of the expected
    /// `Option`/`Result` (NU-3). Only integer payload mismatches are added here;
    /// a bare constructor's own `i64` type is judged by the caller.
    pub(super) fn check_payload_flow(&mut self, expected: crate::types::TypeId, value: &HirExpr) {
        let (HirExprKind::OptionSome { value: payload }
        | HirExprKind::ResultOk { value: payload }
        | HirExprKind::ResultErr { value: payload }) = &value.kind
        else {
            return;
        };
        let target = match (&value.kind, self.types.resolve(expected)) {
            (HirExprKind::OptionSome { .. }, crate::types::TypeKind::Option { some }) => *some,
            (HirExprKind::ResultOk { .. }, crate::types::TypeKind::Result { ok, .. }) => *ok,
            (HirExprKind::ResultErr { .. }, crate::types::TypeKind::Result { err, .. }) => *err,
            _ => return,
        };
        if self.is_integer_type(target) {
            self.value_type_against(target, payload);
        }
    }

    /// D13: a generic function is checked at every concrete instance (HIR
    /// names an instance `generic<Args>`). A use-after-move inside an instance
    /// whose signature is affine means the generic body copies `T`; it is
    /// reported as `GenericAffineCopy`, naming the instance and the generic.
    /// The same body passes at a Copy instance because nothing moves there.
    pub(super) fn check_generic_affine_copy(
        &mut self,
        function: &crate::hir::HirFunction,
        first: usize,
    ) {
        let Some((generic, _)) = function.name.split_once('<') else {
            return;
        };
        let affine_signature = function
            .params
            .iter()
            .any(|param| self.is_affine_type(param.ty.id))
            || self.is_affine_type(function.return_type.id);
        if !affine_signature {
            return;
        }
        for index in first..self.diagnostics.len() {
            let copied = matches!(
                self.diagnostics[index].code,
                DiagnosticCode::UseAfterMove
                    | DiagnosticCode::MoveFromMaybeMovedValue
                    | DiagnosticCode::PartialMoveNotSupported
            );
            if copied {
                let previous = &self.diagnostics[index];
                let mut diagnostic = Diagnostic::from_catalog(
                    DiagnosticCode::GenericAffineCopy,
                    previous.severity,
                    "semantic_gate.generic_affine_copy",
                    vec![
                        ("instance", function.name.clone()),
                        ("generic", generic.to_string()),
                    ],
                    previous.primary_span,
                );
                diagnostic.notes = previous.notes.clone();
                self.diagnostics[index] = diagnostic;
            }
        }
    }
}
