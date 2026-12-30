//! Function-reference checks (P0-6): a function used as a value, a call through one, and signature mismatches. Sealed child of semantic_gate. Add function-value rules here.
use super::context::SemanticContext;
use super::metadata::CallableSignatures;
use crate::hir::{BinaryOpAst, HirCallableKind, HirExpr, HirExprKind};
use crate::span::{DiagnosticCode, Span};
use crate::types::{CallableId, TypeId, TypeKind};

impl SemanticContext {
    pub(super) fn is_function_ref(&self, id: TypeId) -> bool {
        matches!(self.types.resolve(id), TypeKind::FunctionRef { .. })
    }

    /// A function reference whose type differs from the one expected. A value
    /// that is not a function keeps the type error of its place. Shows both
    /// types, with modes. Returns `true` when it reported.
    pub(super) fn report_function_ref_mismatch(
        &mut self,
        span: Span,
        expected: TypeId,
        actual: TypeId,
    ) -> bool {
        if !self.is_function_ref(actual) {
            return false;
        }
        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.function_ref_mismatch",
            &[
                ("expected", self.type_label(expected)),
                ("actual", self.type_label(actual)),
            ],
        );
        true
    }

    /// Any comparison of two functions, whatever their types. Returns `true`
    /// when it reported.
    pub(super) fn report_function_ref_comparison(
        &mut self,
        op: &BinaryOpAst,
        left: &HirExpr,
        right: &HirExpr,
        span: Span,
    ) -> bool {
        let operator = match op {
            BinaryOpAst::Eq => "==",
            BinaryOpAst::NotEq => "!=",
            BinaryOpAst::Lt => "<",
            BinaryOpAst::Lte => "<=",
            BinaryOpAst::Gt => ">",
            BinaryOpAst::Gte => ">=",
            _ => return false,
        };
        let functions = [left, right]
            .map(|operand| self.is_function_ref(self.expression_effective_type(operand)));
        if functions != [true, true] {
            return false;
        }
        self.push_error(
            DiagnosticCode::UnsupportedConstruct,
            span,
            "semantic_gate.function_ref_comparison",
            &[("operator", operator.to_string())],
        );
        true
    }

    /// A function named as a value. An `extern` function is not a value.
    pub(super) fn check_function_value(
        &mut self,
        callable: CallableId,
        span: Span,
        signatures: &CallableSignatures,
    ) {
        match signatures.get(&callable) {
            Some(signature) if signature.kind == HirCallableKind::UserExtern => {
                let name = signature.name.clone();
                self.push_error(
                    DiagnosticCode::UnsupportedConstruct,
                    span,
                    "semantic_gate.function_ref_extern",
                    &[("name", name)],
                );
            }
            Some(signature) => {
                let view = signature.params.iter().find(|id| self.is_view(**id));
                if let Some(view) = view {
                    let view = self.type_label(*view);
                    self.push_error(
                        DiagnosticCode::ViewPositionForbidden,
                        span,
                        "semantic_gate.view_function_value",
                        &[("type", view)],
                    );
                }
            }
            None => self.push_missing_callable_metadata(callable, span),
        }
    }

    /// A call through a function reference checks its arguments against the
    /// signature in the type, exactly like a direct call.
    pub(super) fn check_reference_call(
        &mut self,
        name: Option<&str>,
        callee: &HirExpr,
        args: &[HirExpr],
        span: Span,
    ) {
        let TypeKind::FunctionRef { params, .. } = self.types.resolve(callee.ty.id).clone() else {
            if let HirExprKind::Field { field_name, .. } = &callee.kind {
                if !self.is_unknown_type(callee.ty.id) {
                    self.push_error(
                        DiagnosticCode::TypeMismatch,
                        span,
                        "semantic_gate.field_not_function",
                        &[
                            ("field", field_name.to_string()),
                            ("type", self.type_label(callee.ty.id)),
                        ],
                    );
                }
            }
            return;
        };
        let name = name.map_or_else(|| self.type_label(callee.ty.id), str::to_string);
        if params.len() != args.len() {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.function_argument_count_mismatch",
                &[
                    ("name", name),
                    ("expected", params.len().to_string()),
                    ("got", args.len().to_string()),
                ],
            );
            return;
        }
        for (idx, ((_, expected), actual)) in params.iter().zip(args).enumerate() {
            let actual_ty = self.value_type_against(*expected, actual);
            if !self.types_compatible(*expected, actual_ty)
                && !self.report_function_ref_mismatch(actual.span, *expected, actual_ty)
            {
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    actual.span,
                    "semantic_gate.function_argument_type_mismatch",
                    &[
                        ("name", name.clone()),
                        ("position", (idx + 1).to_string()),
                        ("expected", self.type_label(*expected)),
                        ("actual", self.type_label(actual_ty)),
                    ],
                );
            }
        }
        let modes: Vec<_> = params
            .iter()
            .map(|(mode, _)| crate::hir::param_mode(*mode))
            .collect();
        let types: Vec<_> = params.iter().map(|(_, ty)| *ty).collect();
        self.check_call_pass_modes(&types, &modes, args);
    }
}
