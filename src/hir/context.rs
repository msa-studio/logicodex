//! LoweringContext: mutable state for AST-to-HIR lowering plus enum annotation checks. No semantic validation of meaning; that belongs to semantic_gate. Add shared lowering state here.
use super::*;

pub struct LoweringContext<'a> {
    pub symbols: &'a mut SymbolTable,
    pub types: &'a mut TypeRegistry,
    pub diagnostics: Vec<Diagnostic>,
    /// The module currently being lowered. Empty for the root module (whose
    /// symbols stay raw for backward compatibility); a dotted name like "math"
    /// for an imported module (whose Logicodex function names are mangled into
    /// the reserved __ldx_mod_* namespace). Set by lower_module_as before each
    /// module is lowered.
    pub current_module: String,
    /// Expected enum annotation for the function currently being lowered.
    ///
    /// P0 keeps enum ABI as scalar I64, so this preserves just enough source
    /// enum identity to reject `return Other::Ready` from `-> Status`.
    pub current_return_enum: Option<String>,
}

impl<'a> LoweringContext<'a> {
    /// Mangle a Logicodex function name for the current module. Root ("")
    /// returns the name raw; a named module returns the reserved mangled form.
    /// Used at definition sites and for same-module unqualified call resolution
    /// so the two always agree.
    pub(super) fn module_fn_name(&self, name: &str) -> String {
        crate::hir::lowering::generics::defined_name(&self.current_module, name)
    }

    /// Resolve an unqualified call target by name. Inside a non-root module, a
    /// bare name first resolves to the same-module mangled symbol (so a public
    /// function can call a private same-module helper); failing that, it falls
    /// back to a raw lookup (builtins like print, runtime ABI). Returns None if
    /// neither exists -- the caller emits a clear error, never a silent Unit.
    pub(super) fn resolve_unqualified_callable(&self, name: &str) -> Option<CallableId> {
        if !self.current_module.is_empty() {
            let mangled = self.module_fn_name(name);
            if let Some(id) = self.symbols.lookup_callable(&mangled) {
                return Some(id);
            }
        }
        self.symbols.lookup_callable(name)
    }

    pub(super) fn enum_annotation_name(&self, ty: &TypeAst) -> Option<String> {
        match ty {
            TypeAst::Named(name) if self.types.has_enum(name) => Some(name.clone()),
            _ => None,
        }
    }

    fn callable_return_enum_for_expr(&self, expr: &ExprAst) -> Option<String> {
        match expr {
            ExprAst::Call { callee, .. } => match callee.as_ref() {
                ExprAst::Variable(name) => self
                    .resolve_unqualified_callable(name)
                    .and_then(|callee| self.symbols.callable_return_enum(callee))
                    .map(str::to_string),
                _ => None,
            },
            ExprAst::QualifiedCall {
                module, function, ..
            } => {
                let mangled = crate::module_loader::mangle_symbol(module, function);
                self.symbols
                    .lookup_callable(&mangled)
                    .and_then(|callee| self.symbols.callable_return_enum(callee))
                    .map(str::to_string)
            }
            _ => None,
        }
    }

    pub(super) fn check_expr_matches_expected_enum(
        &mut self,
        expected: &str,
        expr: &ExprAst,
        span: Span,
        context: &str,
    ) {
        match expr {
            ExprAst::EnumVariant { enum_name, variant } if enum_name != expected => {
                self.push_lowering_diagnostic(
                    DiagnosticCode::EnumTypeMismatch,
                    span,
                    "hir.enum_variant_mismatch",
                    &[
                        ("enum_name", enum_name.to_string()),
                        ("variant", variant.to_string()),
                        ("expected", expected.to_string()),
                        ("context", context.to_string()),
                    ],
                );
            }
            ExprAst::Call { .. } | ExprAst::QualifiedCall { .. } => {
                if let Some(actual) = self.callable_return_enum_for_expr(expr) {
                    if actual != expected {
                        self.push_lowering_diagnostic(
                            DiagnosticCode::EnumTypeMismatch,
                            span,
                            "hir.call_returns_wrong_enum",
                            &[
                                ("actual", actual.to_string()),
                                ("expected", expected.to_string()),
                                ("context", context.to_string()),
                            ],
                        );
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn check_call_argument_enum_qualifiers(
        &mut self,
        callee: CallableId,
        args: &[ExprAst],
        span: Span,
    ) {
        let expected_params = self
            .symbols
            .callable_param_enums(callee)
            .map(|p| p.to_vec());

        let Some(expected_params) = expected_params else {
            return;
        };

        for (idx, arg) in args.iter().enumerate() {
            let Some(Some(expected)) = expected_params.get(idx) else {
                continue;
            };

            self.check_expr_matches_expected_enum(expected, arg, span, "argument");
        }
    }
}
