//! `?` lowering: keeps the operand and the monomorphizer's plan. Syntactic only; whether `?` is allowed is semantic_gate's. Add `?` forms here.
use crate::hir::model::*;
use crate::hir::LoweringContext;
use crate::span::Span;

impl LoweringContext<'_> {
    /// Lowers `value?`. The operand runs once, into the hidden local of the plan.
    pub(in crate::hir) fn lower_try_expr(
        &mut self,
        value: ExprAst,
        plan: Option<Box<TryPlanAst>>,
        operand: Option<String>,
        returned: Option<String>,
        span: Span,
    ) -> HirExpr {
        let value = self.lower_expr(value, span);
        let Some(plan) = plan else {
            // Rejected by the gate. It keeps the type of its operand, so no
            // second error follows from the name it was bound to.
            return HirExpr {
                ty: value.ty,
                kind: HirExprKind::Try {
                    value: Box::new(value),
                    plan: None,
                    operand,
                    returned,
                },
                span,
            };
        };
        let hold = self.symbols.define_local(plan.hold, value.ty);
        let test = self.lower_expr(plan.test, span);
        let failure = plan
            .failure
            .map(|failure| Box::new(self.lower_expr(failure, span)));
        let payload = self.lower_expr(plan.payload, span);
        HirExpr {
            ty: payload.ty,
            kind: HirExprKind::Try {
                value: Box::new(value),
                plan: Some(HirTryPlan {
                    hold,
                    test: Box::new(test),
                    failure,
                    payload: Box::new(payload),
                }),
                operand,
                returned,
            },
            span,
        }
    }
}
