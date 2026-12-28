//! Lowers a checked `?`: holds the operand, returns the failure from the function, yields the payload. No semantic policy; semantic_gate judged the plan.
use super::*;

impl<'ctx> LlvmCompiler<'ctx> {
    pub(super) fn emit_hir_try(
        &mut self,
        value: &crate::hir::HirExpr,
        plan: Option<&crate::hir::HirTryPlan>,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        use crate::hir::HirStmt;
        let plan = plan.ok_or_else(|| {
            anyhow!("a `?` reached code generation without a plan; the semantic gate rejects it")
        })?;
        // The operand runs once, here, before anything to its right.
        self.entry_alloca_next = true;
        self.emit_hir_stmt(
            &HirStmt::Let {
                local: plan.hold,
                ty: value.ty,
                value: Some(value.clone()),
            },
            func,
        )?;
        let test = self.emit_hir_expr(&plan.test, func)?;
        let succeeded = self.i64_to_bool(test, "try_ok")?;
        let ok_bb = self.context.append_basic_block(func, "try.ok");
        let fail_bb = self.context.append_basic_block(func, "try.fail");
        self.builder
            .build_conditional_branch(succeeded, ok_bb, fail_bb)
            .context("try branch")?;
        self.builder.position_at_end(fail_bb);
        let failure = plan.failure.as_ref().ok_or_else(|| {
            anyhow!("a `?` reached code generation with nothing to return; the semantic gate rejects it")
        })?;
        self.emit_hir_stmt(&HirStmt::Return(Some((**failure).clone())), func)?;
        self.builder.position_at_end(ok_bb);
        self.emit_hir_expr(&plan.payload, func)
    }
}
