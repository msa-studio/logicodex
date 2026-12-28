//! `?` checks: operand kind, function return kind, error type and the operand's move, as for a `match`. Add `?` rules here.
use super::context::SemanticContext;
use super::metadata::CallableSignatures;
use crate::hir::HirExpr;
use crate::span::DiagnosticCode;
use crate::types::{TypeId, TypeKind};

/// An instance of `Option` or `Result`.
struct Carrier {
    /// `Option` or `Result`.
    generic: String,
    /// The error type as written in source; `None` for `Option`.
    error: Option<String>,
}

impl SemanticContext {
    /// Judges one `?`. The first rule that fails is the only error of the `?`;
    /// an error in its own operand is reported alone.
    pub(super) fn check_try(
        &mut self,
        expr: &HirExpr,
        value: &HirExpr,
        operand: Option<&str>,
        returned: Option<&str>,
        signatures: &CallableSignatures,
    ) {
        let known = self.diagnostics.len();
        self.check_expression(value, signatures);
        if self.diagnostics.len() > known {
            return;
        }
        if self.symbols.in_top_level {
            self.push_error(
                DiagnosticCode::UnsupportedConstruct,
                expr.span,
                "semantic_gate.try_top_level",
                &[],
            );
            return;
        }
        let Some(from) = self.carrier(value.ty.id) else {
            let label = self.try_label(value.ty.id, operand);
            self.push_error(
                DiagnosticCode::TypeMismatch,
                expr.span,
                "semantic_gate.try_operand",
                &[("type", label)],
            );
            return;
        };
        let returns = self.current_return_type;
        let Some(to) = returns.and_then(|ty| self.carrier(ty)) else {
            let label = returns.map_or_else(String::new, |ty| self.try_label(ty, returned));
            self.push_error(
                DiagnosticCode::TypeMismatch,
                expr.span,
                "semantic_gate.try_function_return",
                &[("type", label)],
            );
            return;
        };
        if from.generic != to.generic {
            let operand = self.type_label(value.ty.id);
            let label = returns.map_or_else(String::new, |ty| self.type_label(ty));
            self.push_error(
                DiagnosticCode::TypeMismatch,
                expr.span,
                "semantic_gate.try_kind_mismatch",
                &[("operand", operand), ("type", label)],
            );
            return;
        }
        if from.error != to.error {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                expr.span,
                "semantic_gate.try_error_type",
                &[
                    ("actual", from.error.unwrap_or_default()),
                    ("expected", to.error.unwrap_or_default()),
                ],
            );
            return;
        }
        // The operand is consumed as the value of a `match` is: an owned payload
        // moves the whole local, a field or an element cannot be moved out.
        if self.is_affine_type(value.ty.id) {
            self.consume_local_source(value, None);
        }
    }

    /// `Option` or `Result` with its error type, when `id` is an instance.
    fn carrier(&self, id: TypeId) -> Option<Carrier> {
        let TypeKind::Struct(layout) = self.types.resolve(id) else {
            return None;
        };
        let name = &self.types.get_struct_layout(*layout)?.name;
        let (generic, _) = self.types.tagged_variants(name)?;
        let error = match generic.as_str() {
            "Option" => None,
            "Result" => self.types.tagged_type_args(name)?.get(1).cloned(),
            _ => return None,
        };
        Some(Carrier {
            generic: generic.clone(),
            error,
        })
    }

    /// A plain enum is an integer in the layout: its source name is kept for the message.
    fn try_label(&self, id: TypeId, source: Option<&str>) -> String {
        match source {
            Some(source) if !matches!(self.types.resolve(id), TypeKind::Struct(_)) => {
                source.to_string()
            }
            _ => self.type_label(id),
        }
    }
}
