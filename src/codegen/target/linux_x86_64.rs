//! Linux x86_64 hosted policy: syscall numbers and inline-asm emitters for I/O syscalls, print write, failure body and SIGPIPE blocking. Sole home for these platform specifics.
use super::*;

pub(in crate::codegen) const LINUX_X86_64_SYS_READ: u64 = 0;
pub(in crate::codegen) const LINUX_X86_64_SYS_WRITE: u64 = 1;
pub(in crate::codegen) const LINUX_X86_64_SYS_OPEN: u64 = 2;
pub(in crate::codegen) const LINUX_X86_64_SYS_CLOSE: u64 = 3;
const LINUX_X86_64_SYS_PREAD64: u64 = 17;
const LINUX_X86_64_SYS_RT_SIGPROCMASK: u64 = 14;
const LINUX_X86_64_SYS_EXIT_GROUP: u64 = 231;
const LINUX_SIG_BLOCK: u64 = 0;
const LINUX_KERNEL_SIGSET_BYTES: u64 = 8;
/// Bit for SIGPIPE (signal 13) in the kernel sigset: `1 << (13 - 1)`.
const LINUX_X86_64_SIGPIPE_MASK: u64 = 1 << 12;

pub(super) fn syscall_nr(call: HostedSyscall) -> u64 {
    match call {
        HostedSyscall::Read => LINUX_X86_64_SYS_READ,
        HostedSyscall::Write => LINUX_X86_64_SYS_WRITE,
        HostedSyscall::Open => LINUX_X86_64_SYS_OPEN,
        HostedSyscall::Close => LINUX_X86_64_SYS_CLOSE,
        HostedSyscall::Pread => LINUX_X86_64_SYS_PREAD64,
    }
}

pub(super) fn emit_failure_body<'ctx>(
    c: &mut LlvmCompiler<'ctx>,
    failure: RuntimeFailure,
) -> Result<()> {
    let record = runtime_emergency_record(failure.code());
    let msg = c
        .builder
        .build_global_string_ptr(&record, failure.record_global_name())
        .context("index failure record")?
        .as_pointer_value();
    let msg = c
        .builder
        .build_ptr_to_int(msg, c.i64_type, "record_addr")
        .context("record address")?;
    let i64_ty = c.i64_type;
    // rt_sigprocmask(SIG_BLOCK, &{SIGPIPE}, NULL, 8): a closed or broken
    // stderr must surface as a write error, never as a fatal signal.
    let mask = c
        .builder
        .build_alloca(i64_ty, "sigpipe_mask")
        .context("sigpipe mask slot")?;
    c.builder
        .build_store(mask, i64_ty.const_int(LINUX_X86_64_SIGPIPE_MASK, false))
        .context("sigpipe mask store")?;
    let mask = c
        .builder
        .build_ptr_to_int(mask, i64_ty, "sigpipe_mask_addr")
        .context("sigpipe mask address")?;
    let sigprocmask_ty = i64_ty.fn_type(&[i64_ty.into(); 5], false);
    let sigprocmask_asm = c.context.create_inline_asm(
        sigprocmask_ty,
        "syscall".to_string(),
        "={ax},{ax},{di},{si},{dx},{r10},~{rcx},~{r11},~{memory},~{dirflag},~{fpsr},~{flags}"
            .to_string(),
        true,
        false,
        None,
        false,
    );
    c.builder
        .build_indirect_call(
            sigprocmask_ty,
            sigprocmask_asm,
            &[
                i64_ty
                    .const_int(LINUX_X86_64_SYS_RT_SIGPROCMASK, false)
                    .into(),
                i64_ty.const_int(LINUX_SIG_BLOCK, false).into(),
                mask.into(),
                i64_ty.const_zero().into(),
                i64_ty.const_int(LINUX_KERNEL_SIGSET_BYTES, false).into(),
            ],
            "",
        )
        .context("index failure sigprocmask")?;
    let write_ty = i64_ty.fn_type(&[i64_ty.into(); 4], false);
    let write_asm = c.context.create_inline_asm(
        write_ty,
        "syscall".to_string(),
        "={ax},{ax},{di},{si},{dx},~{rcx},~{r11},~{memory},~{dirflag},~{fpsr},~{flags}".to_string(),
        true,
        false,
        None,
        false,
    );
    // write(2, record, len); the result is deliberately ignored.
    c.builder
        .build_indirect_call(
            write_ty,
            write_asm,
            &[
                i64_ty.const_int(LINUX_X86_64_SYS_WRITE, false).into(),
                i64_ty.const_int(2, false).into(),
                msg.into(),
                i64_ty.const_int(record.len() as u64, false).into(),
            ],
            "",
        )
        .context("index failure write")?;
    let exit_ty = i64_ty.fn_type(&[i64_ty.into(); 2], false);
    let exit_asm = c.context.create_inline_asm(
        exit_ty,
        "syscall".to_string(),
        "={ax},{ax},{di},~{rcx},~{r11},~{memory},~{dirflag},~{fpsr},~{flags}".to_string(),
        true,
        false,
        None,
        false,
    );
    // exit_group(70)
    c.builder
        .build_indirect_call(
            exit_ty,
            exit_asm,
            &[
                i64_ty.const_int(LINUX_X86_64_SYS_EXIT_GROUP, false).into(),
                i64_ty
                    .const_int(HOSTED_RUNTIME_FAILURE_STATUS as u64, false)
                    .into(),
            ],
            "",
        )
        .context("index failure exit")?;
    Ok(())
}

pub(super) fn emit_syscall_helper_body<'ctx>(
    c: &mut LlvmCompiler<'ctx>,
    function: FunctionValue<'ctx>,
    param_count: usize,
) -> Result<()> {
    let i64_ty = c.i64_type;
    let ty = i64_ty.fn_type(&vec![i64_ty.into(); param_count], false);
    let registers = if param_count == 5 {
        "{ax},{di},{si},{dx},{r10}"
    } else {
        "{ax},{di},{si},{dx}"
    };
    let asm = c.context.create_inline_asm(
        ty,
        "syscall".to_string(),
        format!(
            "={{ax}},{registers},~{{rcx}},~{{r11}},~{{memory}},~{{dirflag}},~{{fpsr}},~{{flags}}"
        ),
        true,
        false,
        None,
        false,
    );
    let args: Vec<inkwell::values::BasicMetadataValueEnum<'ctx>> = (0..param_count as u32)
        .map(|i| LlvmCompiler::io_param(function, i).map(Into::into))
        .collect::<Result<_>>()?;
    let result = c
        .builder
        .build_indirect_call(ty, asm, &args, "io_sys")
        .context("io syscall")?
        .try_as_basic_value()
        .basic()
        .ok_or_else(|| anyhow!("syscall returned no value"))?
        .into_int_value();
    c.io_ret(result)
}

pub(super) fn emit_print_write<'ctx>(
    c: &mut LlvmCompiler<'ctx>,
    buffer: IntValue<'ctx>,
    total: IntValue<'ctx>,
) -> Result<()> {
    let i64_ty = c.i64_type;
    let write_ty = i64_ty.fn_type(&[i64_ty.into(); 4], false);
    let write_asm = c.context.create_inline_asm(
        write_ty,
        "syscall".to_string(),
        "={ax},{ax},{di},{si},{dx},~{rcx},~{r11},~{memory},~{dirflag},~{fpsr},~{flags}".to_string(),
        true,
        false,
        None,
        false,
    );
    // write(1, line, len + 1); like integer `print`, the result is ignored.
    c.builder
        .build_indirect_call(
            write_ty,
            write_asm,
            &[
                i64_ty.const_int(LINUX_X86_64_SYS_WRITE, false).into(),
                i64_ty.const_int(1, false).into(),
                buffer.into(),
                total.into(),
            ],
            "",
        )
        .context("print write")?;
    Ok(())
}
