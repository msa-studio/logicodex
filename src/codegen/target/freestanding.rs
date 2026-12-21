//! Freestanding target policy: failure body traps without any system call. Extend here for bare-metal specific lowering.
use super::*;

pub(super) fn emit_failure_body<'ctx>(c: &mut LlvmCompiler<'ctx>) -> Result<()> {
    let void_ty = c.context.void_type();
    let trap = c.module.get_function("llvm.trap").unwrap_or_else(|| {
        c.module
            .add_function("llvm.trap", void_ty.fn_type(&[], false), None)
    });
    c.builder
        .build_call(trap, &[], "")
        .context("index failure trap")?;
    Ok(())
}
