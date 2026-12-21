//! Lowers HIR if, while and loop into LLVM basic blocks. Boundary: branching structure only; conditions come from expressions.
use super::context::LoopTarget;
use super::*;

impl<'ctx> LlvmCompiler<'ctx> {
    pub(super) fn emit_hir_if(
        &mut self,
        condition: &crate::hir::HirExpr,
        then_branch: &crate::hir::HirBlock,
        else_branch: Option<&crate::hir::HirBlock>,
        control_origin: crate::hir::HirControlOrigin,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let cond_val = self.emit_hir_expr(condition, func)?;
        let cond_bool = self.i64_to_bool(cond_val, "ifcond")?;
        let then_bb = self.context.append_basic_block(func, "then");
        let else_bb = self.context.append_basic_block(func, "else");
        let merge_bb = self.context.append_basic_block(func, "ifcont");
        self.builder
            .build_conditional_branch(cond_bool, then_bb, else_bb)
            .context("if branch")?;

        let mut merge_reachable = false;

        self.builder.position_at_end(then_bb);
        self.emit_hir_block(then_branch, func)?;
        if !self.current_block_has_terminator() {
            self.builder
                .build_unconditional_branch(merge_bb)
                .context("then→merge")?;
            merge_reachable = true;
        }

        self.builder.position_at_end(else_bb);
        if let Some(else_b) = else_branch {
            self.emit_hir_block(else_b, func)?;
        } else if control_origin == crate::hir::HirControlOrigin::LoweredExhaustiveMatch {
            // Exhaustive lowered match: the missing else is statically unreachable.
            self.builder
                .build_unreachable()
                .context("exhaustive match else unreachable")?;
        }
        if !self.current_block_has_terminator() {
            self.builder
                .build_unconditional_branch(merge_bb)
                .context("else→merge")?;
            merge_reachable = true;
        }

        self.builder.position_at_end(merge_bb);
        if !merge_reachable {
            self.builder
                .build_unreachable()
                .context("unreachable if merge")?;
        }
        Ok(())
    }

    pub(super) fn emit_hir_while(
        &mut self,
        condition: &crate::hir::HirExpr,
        body: &crate::hir::HirBlock,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let cond_bb = self.context.append_basic_block(func, "while.cond");
        let body_bb = self.context.append_basic_block(func, "while.body");
        let end_bb = self.context.append_basic_block(func, "while.end");
        self.builder
            .build_unconditional_branch(cond_bb)
            .context("while→cond")?;

        self.builder.position_at_end(cond_bb);
        let cond_val = self.emit_hir_expr(condition, func)?;
        let cond_bool = self.i64_to_bool(cond_val, "whilecond")?;
        self.builder
            .build_conditional_branch(cond_bool, body_bb, end_bb)
            .context("while branch")?;

        self.builder.position_at_end(body_bb);
        self.loop_targets.push(LoopTarget {
            continue_block: cond_bb,
            break_block: end_bb,
        });
        self.emit_hir_block(body, func)?;
        self.loop_targets.pop();
        if !self.current_block_has_terminator() {
            self.builder
                .build_unconditional_branch(cond_bb)
                .context("while body→cond")?;
        }

        self.builder.position_at_end(end_bb);
        Ok(())
    }

    pub(super) fn emit_hir_loop(
        &mut self,
        body: &crate::hir::HirBlock,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let body_bb = self.context.append_basic_block(func, "loop.body");
        let end_bb = self.context.append_basic_block(func, "loop.end");
        self.builder
            .build_unconditional_branch(body_bb)
            .context("loop→body")?;

        self.builder.position_at_end(body_bb);
        self.loop_targets.push(LoopTarget {
            continue_block: body_bb,
            break_block: end_bb,
        });
        self.emit_hir_block(body, func)?;
        self.loop_targets.pop();
        if !self.current_block_has_terminator() {
            self.builder
                .build_unconditional_branch(body_bb)
                .context("loop body→body")?;
        }

        self.builder.position_at_end(end_bb);
        Ok(())
    }
}
