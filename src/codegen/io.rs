use super::*;

// =========================================================================
// Stage B PR-17 files and I/O lowering (RFC-B-IO IO-3..IO-7, D15).
//
// Raw Linux x86_64 syscalls only (`read`, `write`, `open`, `close`), no libc,
// no heap, no handle. Each intrinsic calls one module-internal helper, built
// on first use, that returns the byte count `n >= 0` or `-(tag + 1)` where
// `tag` is the `IoError` variant index (IO-2). Helpers carry internal
// linkage, so a program without I/O gains no symbol and a freestanding object
// gains no undefined symbol. Availability is decided by `semantic_gate` only;
// the target test below is a defensive internal error, not a second authority.
// =========================================================================
pub(super) const LINUX_X86_64_SYS_READ: u64 = 0;
pub(super) const LINUX_X86_64_SYS_OPEN: u64 = 2;
const LINUX_X86_64_SYS_PREAD64: u64 = 17;
pub(super) const LINUX_X86_64_SYS_CLOSE: u64 = 3;
/// IO-6: consecutive `EINTR` results retried per syscall before `Interrupted`.
pub(super) const IO_EINTR_RETRIES: u64 = 8;
/// IO-7: path scratch (including the NUL) built on the stack inside `open`.
const IO_PATH_SCRATCH: u64 = 4096;
/// IO-6: `O_WRONLY | O_CREAT | O_TRUNC` and mode 0644.
pub(super) const IO_OPEN_WRITE_FLAGS: u64 = 0x241;
pub(super) const IO_OPEN_WRITE_MODE: u64 = 0o644;
/// `IoError` variant indices (IO-2 order).
pub(super) const IO_TAG_NOT_FOUND: i64 = 0;
pub(super) const IO_TAG_PERMISSION_DENIED: i64 = 1;
const IO_TAG_TOO_LARGE: i64 = 2;
const IO_TAG_INVALID_UTF8: i64 = 3;
const IO_TAG_END_OF_INPUT: i64 = 4;
pub(super) const IO_TAG_INTERRUPTED: i64 = 5;
pub(super) const IO_TAG_OTHER: i64 = 6;
const IO_NAMES: [&str; 7] = [
    "file_read_text",
    "file_read_at",
    "file_write_text",
    "file_exists",
    "stdin_read_line",
    "stdout_write",
    "stderr_write",
];

/// The helper return that encodes `IoError` variant `tag`.
pub(super) const fn io_code(tag: i64) -> i64 {
    -(tag + 1)
}

impl<'ctx> LlvmCompiler<'ctx> {
    pub(super) fn io_const(&self, value: i64) -> IntValue<'ctx> {
        self.i64_type.const_int(value as u64, true)
    }

    pub(super) fn io_cmp(
        &self,
        pred: IntPredicate,
        a: IntValue<'ctx>,
        b: IntValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        self.builder
            .build_int_compare(pred, a, b, "io_cmp")
            .context("io compare")
    }

    pub(super) fn io_add(&self, a: IntValue<'ctx>, b: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        self.builder.build_int_add(a, b, "io_add").context("io add")
    }

    fn io_sub(&self, a: IntValue<'ctx>, b: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        self.builder.build_int_sub(a, b, "io_sub").context("io sub")
    }

    pub(super) fn io_select(
        &self,
        cond: IntValue<'ctx>,
        yes: IntValue<'ctx>,
        no: IntValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        self.builder
            .build_select(cond, yes, no, "io_select")
            .context("io select")
            .map(|value| value.into_int_value())
    }

    pub(super) fn io_and(&self, a: IntValue<'ctx>, b: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        self.builder.build_and(a, b, "io_and").context("io and")
    }

    fn io_or(&self, a: IntValue<'ctx>, b: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        self.builder.build_or(a, b, "io_or").context("io or")
    }

    pub(super) fn io_call(
        &self,
        callee: FunctionValue<'ctx>,
        args: &[IntValue<'ctx>],
    ) -> Result<IntValue<'ctx>> {
        let args: Vec<inkwell::values::BasicMetadataValueEnum<'ctx>> =
            args.iter().map(|arg| (*arg).into()).collect();
        self.builder
            .build_call(callee, &args, "io_call")
            .context("io call")?
            .try_as_basic_value()
            .basic()
            .map(|value| value.into_int_value())
            .ok_or_else(|| anyhow!("io helper returned no value"))
    }

    fn io_byte_ptr(&self, addr: IntValue<'ctx>) -> Result<PointerValue<'ctx>> {
        self.builder
            .build_int_to_ptr(addr, self.i8_ptr_type(), "io_ptr")
            .context("io int to ptr")
    }

    fn io_load_byte(&self, addr: IntValue<'ctx>, index: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        let base = self.io_byte_ptr(addr)?;
        let byte = self
            .builder
            .build_load(
                self.context.i8_type(),
                self.byte_at(base, index)?,
                "io_byte",
            )
            .context("io byte load")?
            .into_int_value();
        self.builder
            .build_int_z_extend(byte, self.i64_type, "io_byte64")
            .context("io byte widen")
    }

    fn io_slot(&self, init: i64) -> Result<PointerValue<'ctx>> {
        let slot = self
            .builder
            .build_alloca(self.i64_type, "io_slot")
            .context("io slot")?;
        self.builder
            .build_store(slot, self.io_const(init))
            .context("io slot init")?;
        Ok(slot)
    }

    fn io_get(&self, slot: PointerValue<'ctx>) -> Result<IntValue<'ctx>> {
        Ok(self
            .builder
            .build_load(self.i64_type, slot, "io_get")
            .context("io slot load")?
            .into_int_value())
    }

    fn io_set(&self, slot: PointerValue<'ctx>, value: IntValue<'ctx>) -> Result<()> {
        self.builder
            .build_store(slot, value)
            .context("io slot store")?;
        Ok(())
    }

    pub(super) fn io_ret(&self, value: IntValue<'ctx>) -> Result<()> {
        self.builder
            .build_return(Some(&value))
            .context("io return")?;
        Ok(())
    }

    fn io_branch(
        &self,
        cond: IntValue<'ctx>,
        yes: BasicBlock<'ctx>,
        no: BasicBlock<'ctx>,
    ) -> Result<()> {
        self.builder
            .build_conditional_branch(cond, yes, no)
            .context("io branch")?;
        Ok(())
    }

    fn io_jump(&self, target: BasicBlock<'ctx>) -> Result<()> {
        self.builder
            .build_unconditional_branch(target)
            .context("io jump")?;
        Ok(())
    }

    /// Build the internal helper `name` once. `body` runs with the builder at
    /// the entry block; the caller's insertion point is restored afterwards.
    pub(super) fn io_helper(
        &mut self,
        name: &str,
        param_count: usize,
        body: impl FnOnce(&mut Self, FunctionValue<'ctx>) -> Result<()>,
    ) -> Result<FunctionValue<'ctx>> {
        if let Some(existing) = self.module.get_function(name) {
            return Ok(existing);
        }
        let saved = self.builder.get_insert_block();
        let params = vec![self.i64_type.into(); param_count];
        let function = self.module.add_function(
            name,
            self.i64_type.fn_type(&params, false),
            Some(inkwell::module::Linkage::Internal),
        );
        let entry = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(entry);
        let built = body(self, function);
        if let Some(block) = saved {
            self.builder.position_at_end(block);
        }
        built?;
        Ok(function)
    }

    pub(super) fn io_param(function: FunctionValue<'ctx>, index: u32) -> Result<IntValue<'ctx>> {
        function
            .get_nth_param(index)
            .map(|param| param.into_int_value())
            .ok_or_else(|| anyhow!("io helper parameter {index} missing"))
    }

    /// `syscall(nr, a, b, c)`: one raw `syscall` instruction, negative errno on failure.
    fn io_syscall_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        self.io_syscall_helper_n("__ldx_io_syscall", 4)
    }

    /// `syscall(nr, a, b, c, d)`: as above with a fourth argument in `r10`
    /// (`pread64` needs it for the offset).
    fn io_syscall4_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        self.io_syscall_helper_n("__ldx_io_syscall4", 5)
    }

    fn io_syscall_helper_n(
        &mut self,
        name: &str,
        param_count: usize,
    ) -> Result<FunctionValue<'ctx>> {
        self.io_helper(name, param_count, |this, function| {
            let i64_ty = this.i64_type;
            let ty = i64_ty.fn_type(&vec![i64_ty.into(); param_count], false);
            let registers = if param_count == 5 {
                "{ax},{di},{si},{dx},{r10}"
            } else {
                "{ax},{di},{si},{dx}"
            };
            let asm = this.context.create_inline_asm(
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
                .map(|i| Self::io_param(function, i).map(Into::into))
                .collect::<Result<_>>()?;
            let result = this
                .builder
                .build_indirect_call(ty, asm, &args, "io_sys")
                .context("io syscall")?
                .try_as_basic_value()
                .basic()
                .ok_or_else(|| anyhow!("syscall returned no value"))?
                .into_int_value();
            this.io_ret(result)
        })
    }

    /// IO-6 retry: call `sys`; a result of `-EINTR` is retried up to
    /// `IO_EINTR_RETRIES` more times, then returned (the caller maps it to
    /// `Interrupted`). Any other result, including a short count, returns at once.
    pub(super) fn io_retry_helper(
        &mut self,
        name: &str,
        sys: FunctionValue<'ctx>,
    ) -> Result<FunctionValue<'ctx>> {
        let param_count = sys.count_params() as usize;
        self.io_helper(name, param_count, |this, function| {
            let attempts = this.io_slot(0)?;
            let again = this.context.append_basic_block(function, "attempt");
            let retry = this.context.append_basic_block(function, "retry");
            let done = this.context.append_basic_block(function, "done");
            this.io_jump(again)?;
            this.builder.position_at_end(again);
            let args = (0..param_count as u32)
                .map(|i| Self::io_param(function, i))
                .collect::<Result<Vec<_>>>()?;
            let result = this.io_call(sys, &args)?;
            let interrupted = this.io_cmp(IntPredicate::EQ, result, this.io_const(-4))?;
            let spent = this.io_get(attempts)?;
            let has_budget = this.io_cmp(
                IntPredicate::ULT,
                spent,
                this.i64_type.const_int(IO_EINTR_RETRIES, false),
            )?;
            let go_again = this.io_and(interrupted, has_budget)?;
            this.io_branch(go_again, retry, done)?;
            this.builder.position_at_end(retry);
            let next = this.io_add(spent, this.io_const(1))?;
            this.io_set(attempts, next)?;
            this.io_jump(again)?;
            this.builder.position_at_end(done);
            this.io_ret(result)
        })
    }

    fn io_retry(&mut self) -> Result<FunctionValue<'ctx>> {
        let sys = self.io_syscall_helper()?;
        self.io_retry_helper("__ldx_io_retry", sys)
    }

    fn io_retry4(&mut self) -> Result<FunctionValue<'ctx>> {
        let sys = self.io_syscall4_helper()?;
        self.io_retry_helper("__ldx_io_retry4", sys)
    }

    /// IO-6 errno mapping for a negative syscall result: `-(tag + 1)`.
    pub(super) fn io_errno_code(&self, result: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        let is = |value: i64| self.io_cmp(IntPredicate::EQ, result, self.io_const(value));
        let permission = self.io_or(is(-13)?, is(-1)?)?;
        let mut code = self.io_const(io_code(IO_TAG_OTHER));
        code = self.io_select(is(-4)?, self.io_const(io_code(IO_TAG_INTERRUPTED)), code)?;
        code = self.io_select(
            permission,
            self.io_const(io_code(IO_TAG_PERMISSION_DENIED)),
            code,
        )?;
        self.io_select(is(-2)?, self.io_const(io_code(IO_TAG_NOT_FOUND)), code)
    }

    /// `write_all(fd, addr, len)`: continue short writes until every byte is
    /// written (progress is not counted against the `EINTR` bound).
    pub(super) fn io_write_all_helper(
        &mut self,
        name: &str,
        retry: FunctionValue<'ctx>,
    ) -> Result<FunctionValue<'ctx>> {
        self.io_helper(name, 3, |this, function| {
            let fd = Self::io_param(function, 0)?;
            let addr = Self::io_param(function, 1)?;
            let len = Self::io_param(function, 2)?;
            let written = this.io_slot(0)?;
            let head = this.context.append_basic_block(function, "head");
            let step = this.context.append_basic_block(function, "step");
            let failed = this.context.append_basic_block(function, "failed");
            let advance = this.context.append_basic_block(function, "advance");
            let done = this.context.append_basic_block(function, "done");
            this.io_jump(head)?;
            this.builder.position_at_end(head);
            let off = this.io_get(written)?;
            let more = this.io_cmp(IntPredicate::ULT, off, len)?;
            this.io_branch(more, step, done)?;
            this.builder.position_at_end(step);
            let at = this.io_add(addr, off)?;
            let left = this.io_sub(len, off)?;
            let result = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_WRITE, false),
                    fd,
                    at,
                    left,
                ],
            )?;
            let bad = this.io_cmp(IntPredicate::SLE, result, this.io_const(0))?;
            this.io_branch(bad, failed, advance)?;
            this.builder.position_at_end(failed);
            // A zero-byte write of a non-empty range cannot make progress.
            let negative = this.io_cmp(IntPredicate::SLT, result, this.io_const(0))?;
            let code = this.io_select(
                negative,
                this.io_errno_code(result)?,
                this.io_const(io_code(IO_TAG_OTHER)),
            )?;
            this.io_ret(code)?;
            this.builder.position_at_end(advance);
            let next = this.io_add(off, result)?;
            this.io_set(written, next)?;
            this.io_jump(head)?;
            this.builder.position_at_end(done);
            this.io_ret(len)
        })
    }

    fn io_write_all(&mut self) -> Result<FunctionValue<'ctx>> {
        let retry = self.io_retry()?;
        self.io_write_all_helper("__ldx_io_write_all", retry)
    }

    /// IO-7: build the NUL-terminated path in stack scratch, reject a NUL byte
    /// or an over-long path with `Other` before any syscall, then `open`.
    fn io_open_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        let retry = self.io_retry()?;
        self.io_helper("__ldx_io_open", 4, |this, function| {
            let path = Self::io_param(function, 0)?;
            let len = Self::io_param(function, 1)?;
            let flags = Self::io_param(function, 2)?;
            let mode = Self::io_param(function, 3)?;
            let scratch = this
                .builder
                .build_alloca(
                    this.context.i8_type().array_type(IO_PATH_SCRATCH as u32),
                    "io_path",
                )
                .context("io path scratch")?;
            let scratch_addr = this
                .builder
                .build_ptr_to_int(scratch, this.i64_type, "io_path_addr")
                .context("io path address")?;
            let index = this.io_slot(0)?;
            let reject = this.context.append_basic_block(function, "reject");
            let scan = this.context.append_basic_block(function, "scan");
            let copy = this.context.append_basic_block(function, "copy");
            let advance = this.context.append_basic_block(function, "advance");
            let terminate = this.context.append_basic_block(function, "terminate");
            let too_long = this.io_cmp(
                IntPredicate::UGE,
                len,
                this.i64_type.const_int(IO_PATH_SCRATCH, false),
            )?;
            this.io_branch(too_long, reject, scan)?;
            this.builder.position_at_end(reject);
            this.io_ret(this.io_const(io_code(IO_TAG_OTHER)))?;
            this.builder.position_at_end(scan);
            let i = this.io_get(index)?;
            let more = this.io_cmp(IntPredicate::ULT, i, len)?;
            this.io_branch(more, copy, terminate)?;
            this.builder.position_at_end(copy);
            let byte = this.io_load_byte(path, i)?;
            let is_nul = this.io_cmp(IntPredicate::EQ, byte, this.io_const(0))?;
            let narrow = this
                .builder
                .build_int_truncate(byte, this.context.i8_type(), "io_path_byte")
                .context("io path byte narrow")?;
            this.builder
                .build_store(this.byte_at(scratch, i)?, narrow)
                .context("io path byte store")?;
            this.io_branch(is_nul, reject, advance)?;
            this.builder.position_at_end(advance);
            let next = this.io_add(i, this.io_const(1))?;
            this.io_set(index, next)?;
            this.io_jump(scan)?;
            this.builder.position_at_end(terminate);
            this.builder
                .build_store(
                    this.byte_at(scratch, len)?,
                    this.context.i8_type().const_zero(),
                )
                .context("io path terminator")?;
            let result = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_OPEN, false),
                    scratch_addr,
                    flags,
                    mode,
                ],
            )?;
            let failed = this.io_cmp(IntPredicate::SLT, result, this.io_const(0))?;
            let code = this.io_errno_code(result)?;
            let value = this.io_select(failed, code, result)?;
            this.io_ret(value)
        })
    }

    /// `close(fd)`: not retried, result ignored (IO-6).
    fn io_close(&mut self, fd: IntValue<'ctx>) -> Result<()> {
        let sys = self.io_syscall_helper()?;
        self.io_call(
            sys,
            &[
                self.i64_type.const_int(LINUX_X86_64_SYS_CLOSE, false),
                fd,
                self.io_const(0),
                self.io_const(0),
            ],
        )?;
        Ok(())
    }

    /// IO-5 validator: `1` when `[addr, addr + len)` is well-formed UTF-8
    /// (no overlong forms, no surrogates, nothing above U+10FFFF), else `0`.
    fn io_utf8_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        self.io_helper("__ldx_io_utf8_valid", 2, |this, function| {
            let addr = Self::io_param(function, 0)?;
            let len = Self::io_param(function, 1)?;
            let index = this.io_slot(0)?;
            let head = this.context.append_basic_block(function, "head");
            let lead = this.context.append_basic_block(function, "lead");
            let multi = this.context.append_basic_block(function, "multi");
            let ascii = this.context.append_basic_block(function, "ascii");
            let check = this.context.append_basic_block(function, "check");
            let invalid = this.context.append_basic_block(function, "invalid");
            let valid = this.context.append_basic_block(function, "valid");
            this.io_jump(head)?;
            this.builder.position_at_end(head);
            let i = this.io_get(index)?;
            let more = this.io_cmp(IntPredicate::ULT, i, len)?;
            this.io_branch(more, lead, valid)?;
            this.builder.position_at_end(lead);
            let b0 = this.io_load_byte(addr, i)?;
            let is_ascii = this.io_cmp(IntPredicate::ULT, b0, this.io_const(0x80))?;
            this.io_branch(is_ascii, ascii, multi)?;
            this.builder.position_at_end(ascii);
            let next = this.io_add(i, this.io_const(1))?;
            this.io_set(index, next)?;
            this.io_jump(head)?;

            this.builder.position_at_end(multi);
            let in_range = |lo: i64, hi: i64, value: IntValue<'ctx>| -> Result<IntValue<'ctx>> {
                this.io_and(
                    this.io_cmp(IntPredicate::UGE, value, this.io_const(lo))?,
                    this.io_cmp(IntPredicate::ULE, value, this.io_const(hi))?,
                )
            };
            let eq = |value: i64| this.io_cmp(IntPredicate::EQ, b0, this.io_const(value));
            let two = in_range(0xC2, 0xDF, b0)?;
            let e0 = eq(0xE0)?;
            let ed = eq(0xED)?;
            let three = in_range(0xE0, 0xEF, b0)?;
            let f0 = eq(0xF0)?;
            let f4 = eq(0xF4)?;
            let four = in_range(0xF0, 0xF4, b0)?;
            let mut need = this.io_const(0);
            need = this.io_select(two, this.io_const(1), need)?;
            need = this.io_select(three, this.io_const(2), need)?;
            need = this.io_select(four, this.io_const(3), need)?;
            let lo = this.io_select(
                e0,
                this.io_const(0xA0),
                this.io_select(f0, this.io_const(0x90), this.io_const(0x80))?,
            )?;
            let hi = this.io_select(
                ed,
                this.io_const(0x9F),
                this.io_select(f4, this.io_const(0x8F), this.io_const(0xBF))?,
            )?;
            let has_need = this.io_cmp(IntPredicate::UGT, need, this.io_const(0))?;
            let end = this.io_add(i, need)?;
            let fits = this.io_cmp(IntPredicate::ULT, end, len)?;
            let sized = this.io_and(has_need, fits)?;
            this.io_branch(sized, check, invalid)?;

            this.builder.position_at_end(check);
            let b1 = this.io_load_byte(addr, this.io_add(i, this.io_const(1))?)?;
            let ok1 = this.io_and(
                this.io_cmp(IntPredicate::UGE, b1, lo)?,
                this.io_cmp(IntPredicate::ULE, b1, hi)?,
            )?;
            // Continuation bytes 2 and 3 are read at `i + 1` when not needed,
            // which is inside the buffer, so no read ever leaves `len`.
            let mut all = ok1;
            for position in [2i64, 3] {
                let needed = this.io_cmp(IntPredicate::UGE, need, this.io_const(position))?;
                let at = this.io_select(
                    needed,
                    this.io_add(i, this.io_const(position))?,
                    this.io_add(i, this.io_const(1))?,
                )?;
                let byte = this.io_load_byte(addr, at)?;
                let continuation = in_range(0x80, 0xBF, byte)?;
                let not_needed = this.io_cmp(IntPredicate::ULT, need, this.io_const(position))?;
                all = this.io_and(all, this.io_or(not_needed, continuation)?)?;
            }
            let after = this.io_add(end, this.io_const(1))?;
            this.io_set(index, after)?;
            this.io_branch(all, head, invalid)?;

            this.builder.position_at_end(invalid);
            this.io_ret(this.io_const(0))?;
            this.builder.position_at_end(valid);
            this.io_ret(this.io_const(1))
        })
    }

    /// `file_read_text`: open, read up to `cap` bytes, use one scratch byte to
    /// detect byte `cap + 1` (`TooLarge` takes precedence), close on every
    /// path, then validate the bytes (IO-3, IO-5, D15).
    fn io_file_read_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        let open = self.io_open_helper()?;
        let retry = self.io_retry()?;
        let utf8 = self.io_utf8_helper()?;
        self.io_helper("__ldx_io_file_read", 4, |this, function| {
            let path = Self::io_param(function, 0)?;
            let path_len = Self::io_param(function, 1)?;
            let buf = Self::io_param(function, 2)?;
            let cap = Self::io_param(function, 3)?;
            let fd = this.io_call(open, &[path, path_len, this.io_const(0), this.io_const(0)])?;
            let opened = this.context.append_basic_block(function, "opened");
            let open_failed = this.context.append_basic_block(function, "open_failed");
            let opened_ok = this.io_cmp(IntPredicate::SGE, fd, this.io_const(0))?;
            this.io_branch(opened_ok, opened, open_failed)?;
            this.builder.position_at_end(open_failed);
            this.io_ret(fd)?;
            this.builder.position_at_end(opened);
            let total = this.io_slot(0)?;
            let failure = this.io_slot(0)?;
            let probe = this
                .builder
                .build_alloca(this.context.i8_type(), "io_probe")
                .context("io probe")?;
            let probe_addr = this
                .builder
                .build_ptr_to_int(probe, this.i64_type, "io_probe_addr")
                .context("io probe address")?;
            let head = this.context.append_basic_block(function, "head");
            let fill = this.context.append_basic_block(function, "fill");
            let fill_checked = this.context.append_basic_block(function, "fill_checked");
            let fill_more = this.context.append_basic_block(function, "fill_more");
            let full = this.context.append_basic_block(function, "full");
            let full_checked = this.context.append_basic_block(function, "full_checked");
            let too_large = this.context.append_basic_block(function, "too_large");
            let done = this.context.append_basic_block(function, "done");
            let fail = this.context.append_basic_block(function, "fail");
            let read_failed = this.context.append_basic_block(function, "read_failed");
            let probe_failed = this.context.append_basic_block(function, "probe_failed");
            this.io_jump(head)?;
            this.builder.position_at_end(head);
            let have = this.io_get(total)?;
            let room = this.io_cmp(IntPredicate::ULT, have, cap)?;
            this.io_branch(room, fill, full)?;

            this.builder.position_at_end(fill);
            let at = this.io_add(buf, have)?;
            let left = this.io_sub(cap, have)?;
            let read = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_READ, false),
                    fd,
                    at,
                    left,
                ],
            )?;
            let negative = this.io_cmp(IntPredicate::SLT, read, this.io_const(0))?;
            this.io_branch(negative, read_failed, fill_checked)?;
            this.builder.position_at_end(read_failed);
            this.io_set(failure, this.io_errno_code(read)?)?;
            this.io_jump(fail)?;
            this.builder.position_at_end(fill_checked);
            let end_of_file = this.io_cmp(IntPredicate::EQ, read, this.io_const(0))?;
            this.io_branch(end_of_file, done, fill_more)?;
            this.builder.position_at_end(fill_more);
            let grown = this.io_add(have, read)?;
            this.io_set(total, grown)?;
            this.io_jump(head)?;

            this.builder.position_at_end(full);
            let extra = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_READ, false),
                    fd,
                    probe_addr,
                    this.io_const(1),
                ],
            )?;
            let probe_negative = this.io_cmp(IntPredicate::SLT, extra, this.io_const(0))?;
            this.io_branch(probe_negative, probe_failed, full_checked)?;
            this.builder.position_at_end(probe_failed);
            this.io_set(failure, this.io_errno_code(extra)?)?;
            this.io_jump(fail)?;
            this.builder.position_at_end(full_checked);
            let more_data = this.io_cmp(IntPredicate::SGT, extra, this.io_const(0))?;
            this.io_branch(more_data, too_large, done)?;
            this.builder.position_at_end(too_large);
            this.io_set(failure, this.io_const(io_code(IO_TAG_TOO_LARGE)))?;
            this.io_jump(fail)?;

            this.builder.position_at_end(fail);
            this.io_close(fd)?;
            this.io_ret(this.io_get(failure)?)?;

            this.builder.position_at_end(done);
            this.io_close(fd)?;
            let count = this.io_get(total)?;
            let well_formed = this.io_call(utf8, &[buf, count])?;
            let good = this.io_cmp(IntPredicate::NE, well_formed, this.io_const(0))?;
            let value = this.io_select(good, count, this.io_const(io_code(IO_TAG_INVALID_UTF8)))?;
            this.io_ret(value)
        })
    }

    fn io_not(&self, value: IntValue<'ctx>) -> Result<IntValue<'ctx>> {
        self.builder.build_not(value, "io_not").context("io not")
    }

    /// IO-9 scanner over `[addr, addr + len)`: `-1` when an invalid UTF-8
    /// sequence lies inside the bytes, else `2 * prefix + cut`, where `prefix`
    /// is the length of the leading complete scalars and `cut` is `1` when a
    /// well-formed but unfinished scalar starts at `prefix` and the bytes end
    /// before it completes. Never reads outside `[addr, addr + len)`.
    fn io_utf8_prefix_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        self.io_helper("__ldx_io_utf8_prefix", 2, |this, function| {
            let addr = Self::io_param(function, 0)?;
            let len = Self::io_param(function, 1)?;
            let index = this.io_slot(0)?;
            let head = this.context.append_basic_block(function, "head");
            let lead = this.context.append_basic_block(function, "lead");
            let multi = this.context.append_basic_block(function, "multi");
            let ascii = this.context.append_basic_block(function, "ascii");
            let whole = this.context.append_basic_block(function, "whole");
            let invalid = this.context.append_basic_block(function, "invalid");
            let clean = this.context.append_basic_block(function, "clean");
            let cut = this.context.append_basic_block(function, "cut");
            this.io_jump(head)?;
            this.builder.position_at_end(head);
            let i = this.io_get(index)?;
            let more = this.io_cmp(IntPredicate::ULT, i, len)?;
            this.io_branch(more, lead, clean)?;
            this.builder.position_at_end(lead);
            let b0 = this.io_load_byte(addr, i)?;
            let is_ascii = this.io_cmp(IntPredicate::ULT, b0, this.io_const(0x80))?;
            this.io_branch(is_ascii, ascii, multi)?;
            this.builder.position_at_end(ascii);
            let next = this.io_add(i, this.io_const(1))?;
            this.io_set(index, next)?;
            this.io_jump(head)?;

            this.builder.position_at_end(multi);
            let eq = |value: i64| this.io_cmp(IntPredicate::EQ, b0, this.io_const(value));
            let two = this.io_range(b0, 0xC2, 0xDF)?;
            let e0 = eq(0xE0)?;
            let ed = eq(0xED)?;
            let three = this.io_range(b0, 0xE0, 0xEF)?;
            let f0 = eq(0xF0)?;
            let f4 = eq(0xF4)?;
            let four = this.io_range(b0, 0xF0, 0xF4)?;
            let mut need = this.io_const(0);
            need = this.io_select(two, this.io_const(1), need)?;
            need = this.io_select(three, this.io_const(2), need)?;
            need = this.io_select(four, this.io_const(3), need)?;
            let lo = this.io_select(
                e0,
                this.io_const(0xA0),
                this.io_select(f0, this.io_const(0x90), this.io_const(0x80))?,
            )?;
            let hi = this.io_select(
                ed,
                this.io_const(0x9F),
                this.io_select(f4, this.io_const(0x8F), this.io_const(0xBF))?,
            )?;
            // An invalid lead byte, or any required continuation byte that is
            // present and out of range, is invalid. A required byte past the
            // end is the cut case; its index is never read (it falls back to `i`).
            let no_need = this.io_cmp(IntPredicate::EQ, need, this.io_const(0))?;
            let mut bad = no_need;
            for position in [1i64, 2, 3] {
                let step = this.io_const(position);
                let needed = this.io_cmp(IntPredicate::UGE, need, step)?;
                let at = this.io_add(i, step)?;
                let present = this.io_and(needed, this.io_cmp(IntPredicate::ULT, at, len)?)?;
                let byte = this.io_load_byte(addr, this.io_select(present, at, i)?)?;
                let (floor, ceiling) = if position == 1 {
                    (lo, hi)
                } else {
                    (this.io_const(0x80), this.io_const(0xBF))
                };
                let in_range = this.io_and(
                    this.io_cmp(IntPredicate::UGE, byte, floor)?,
                    this.io_cmp(IntPredicate::ULE, byte, ceiling)?,
                )?;
                let wrong = this.io_and(present, this.io_not(in_range)?)?;
                bad = this.io_or(bad, wrong)?;
            }
            this.io_branch(bad, invalid, whole)?;

            this.builder.position_at_end(whole);
            let end = this.io_add(i, need)?;
            let complete = this.io_cmp(IntPredicate::ULT, end, len)?;
            let after = this.io_add(end, this.io_const(1))?;
            this.io_set(index, after)?;
            this.io_branch(complete, head, cut)?;

            this.builder.position_at_end(invalid);
            this.io_ret(this.io_const(-1))?;
            this.builder.position_at_end(clean);
            let done = this.io_get(index)?;
            this.io_ret(this.io_add(done, done)?)?;
            this.builder.position_at_end(cut);
            this.io_ret(this.io_add(this.io_add(i, i)?, this.io_const(1))?)
        })
    }

    fn io_range(&self, value: IntValue<'ctx>, lo: i64, hi: i64) -> Result<IntValue<'ctx>> {
        self.io_and(
            self.io_cmp(IntPredicate::UGE, value, self.io_const(lo))?,
            self.io_cmp(IntPredicate::ULE, value, self.io_const(hi))?,
        )
    }

    /// `file_read_at(path, offset, buf)`: a negative offset is `Other` before
    /// any syscall; then `open`, `pread64` until `cap` bytes or EOF, `close`.
    /// The result is the longest prefix of whole scalars (A28-2 section 2).
    fn io_file_read_at_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        let open = self.io_open_helper()?;
        let retry = self.io_retry4()?;
        let scan = self.io_utf8_prefix_helper()?;
        self.io_helper("__ldx_io_file_read_at", 5, |this, function| {
            let path = Self::io_param(function, 0)?;
            let path_len = Self::io_param(function, 1)?;
            let offset = Self::io_param(function, 2)?;
            let buf = Self::io_param(function, 3)?;
            let cap = Self::io_param(function, 4)?;
            let negative_offset = this.context.append_basic_block(function, "negative_offset");
            let start = this.context.append_basic_block(function, "start");
            let negative = this.io_cmp(IntPredicate::SLT, offset, this.io_const(0))?;
            this.io_branch(negative, negative_offset, start)?;
            this.builder.position_at_end(negative_offset);
            this.io_ret(this.io_const(io_code(IO_TAG_OTHER)))?;
            this.builder.position_at_end(start);
            let fd = this.io_call(open, &[path, path_len, this.io_const(0), this.io_const(0)])?;
            let opened = this.context.append_basic_block(function, "opened");
            let open_failed = this.context.append_basic_block(function, "open_failed");
            let opened_ok = this.io_cmp(IntPredicate::SGE, fd, this.io_const(0))?;
            this.io_branch(opened_ok, opened, open_failed)?;
            this.builder.position_at_end(open_failed);
            this.io_ret(fd)?;
            this.builder.position_at_end(opened);
            let total = this.io_slot(0)?;
            let probe = this
                .builder
                .build_alloca(this.context.i8_type(), "io_probe")
                .context("io probe")?;
            let probe_addr = this
                .builder
                .build_ptr_to_int(probe, this.i64_type, "io_probe_addr")
                .context("io probe address")?;
            let head = this.context.append_basic_block(function, "head");
            let fill = this.context.append_basic_block(function, "fill");
            let fill_checked = this.context.append_basic_block(function, "fill_checked");
            let fill_more = this.context.append_basic_block(function, "fill_more");
            let read_failed = this.context.append_basic_block(function, "read_failed");
            let scanned = this.context.append_basic_block(function, "scanned");
            let invalid = this.context.append_basic_block(function, "invalid");
            let sound = this.context.append_basic_block(function, "sound");
            let unfinished = this.context.append_basic_block(function, "unfinished");
            let probe_more = this.context.append_basic_block(function, "probe_more");
            let probe_failed = this.context.append_basic_block(function, "probe_failed");
            let probe_checked = this.context.append_basic_block(function, "probe_checked");
            let at_eof = this.context.append_basic_block(function, "at_eof");
            let more_file = this.context.append_basic_block(function, "more_file");
            let whole = this.context.append_basic_block(function, "whole");
            this.io_jump(head)?;
            this.builder.position_at_end(head);
            let have = this.io_get(total)?;
            let room = this.io_cmp(IntPredicate::ULT, have, cap)?;
            this.io_branch(room, fill, scanned)?;

            this.builder.position_at_end(fill);
            let at = this.io_add(buf, have)?;
            let left = this.io_sub(cap, have)?;
            let from = this.io_add(offset, have)?;
            let read = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_PREAD64, false),
                    fd,
                    at,
                    left,
                    from,
                ],
            )?;
            let read_negative = this.io_cmp(IntPredicate::SLT, read, this.io_const(0))?;
            this.io_branch(read_negative, read_failed, fill_checked)?;
            this.builder.position_at_end(read_failed);
            this.io_close(fd)?;
            this.io_ret(this.io_errno_code(read)?)?;
            this.builder.position_at_end(fill_checked);
            let read_eof = this.io_cmp(IntPredicate::EQ, read, this.io_const(0))?;
            this.io_branch(read_eof, scanned, fill_more)?;
            this.builder.position_at_end(fill_more);
            let grown = this.io_add(have, read)?;
            this.io_set(total, grown)?;
            this.io_jump(head)?;

            // `total < cap` here means the file ended inside the window.
            this.builder.position_at_end(scanned);
            let count = this.io_get(total)?;
            let verdict = this.io_call(scan, &[buf, count])?;
            // An empty window with room is plain EOF: `Ok(0)`. With no room
            // (`cap == 0`) data may remain, so it takes the unfinished path.
            let empty_eof = this.io_and(
                this.io_cmp(IntPredicate::EQ, count, this.io_const(0))?,
                this.io_cmp(IntPredicate::UGT, cap, this.io_const(0))?,
            )?;
            let no_room = this.io_cmp(IntPredicate::EQ, cap, this.io_const(0))?;
            let verdict = this.io_select(no_room, this.io_const(1), verdict)?;
            let bad = this.io_cmp(IntPredicate::SLT, verdict, this.io_const(0))?;
            let prefix = this
                .builder
                .build_right_shift(verdict, this.io_const(1), true, "io_prefix")
                .context("io prefix")?;
            let cut = this.io_and(
                this.io_cmp(
                    IntPredicate::EQ,
                    this.io_and(verdict, this.io_const(1))?,
                    this.io_const(1),
                )?,
                this.io_not(bad)?,
            )?;
            let routed = this.context.append_basic_block(function, "routed");
            this.io_branch(empty_eof, whole, routed)?;
            this.builder.position_at_end(routed);
            this.io_branch(bad, invalid, sound)?;
            this.builder.position_at_end(sound);
            this.io_branch(cut, unfinished, whole)?;

            this.builder.position_at_end(invalid);
            this.io_close(fd)?;
            this.io_ret(this.io_const(io_code(IO_TAG_INVALID_UTF8)))?;
            this.builder.position_at_end(whole);
            this.io_close(fd)?;
            let whole_len = this.io_select(empty_eof, this.io_const(0), prefix)?;
            this.io_ret(whole_len)?;

            // A scalar is unfinished at the end of the window: EOF makes it
            // invalid, the buffer end does not. One byte probe tells them apart.
            this.builder.position_at_end(unfinished);
            let full = this.io_cmp(IntPredicate::UGE, count, cap)?;
            this.io_branch(full, probe_more, at_eof)?;
            this.builder.position_at_end(probe_more);
            let beyond = this.io_add(offset, cap)?;
            let extra = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_PREAD64, false),
                    fd,
                    probe_addr,
                    this.io_const(1),
                    beyond,
                ],
            )?;
            let probe_negative = this.io_cmp(IntPredicate::SLT, extra, this.io_const(0))?;
            this.io_branch(probe_negative, probe_failed, probe_checked)?;
            this.builder.position_at_end(probe_failed);
            this.io_close(fd)?;
            this.io_ret(this.io_errno_code(extra)?)?;
            this.builder.position_at_end(probe_checked);
            let more_data = this.io_cmp(IntPredicate::SGT, extra, this.io_const(0))?;
            this.io_branch(more_data, more_file, at_eof)?;

            this.builder.position_at_end(at_eof);
            this.io_close(fd)?;
            // `count == 0` here only for `cap == 0` and no data at all: `Ok(0)`.
            let nothing = this.io_cmp(IntPredicate::EQ, count, this.io_const(0))?;
            this.io_ret(this.io_select(
                nothing,
                this.io_const(0),
                this.io_const(io_code(IO_TAG_INVALID_UTF8)),
            )?)?;
            this.builder.position_at_end(more_file);
            this.io_close(fd)?;
            let none_fit = this.io_cmp(IntPredicate::EQ, prefix, this.io_const(0))?;
            this.io_ret(this.io_select(
                none_fit,
                this.io_const(io_code(IO_TAG_TOO_LARGE)),
                prefix,
            )?)
        })
    }

    /// `file_write_text`: create or truncate (0644), write every byte, close.
    fn io_file_write_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        let open = self.io_open_helper()?;
        let write_all = self.io_write_all()?;
        self.io_helper("__ldx_io_file_write", 4, |this, function| {
            let path = Self::io_param(function, 0)?;
            let path_len = Self::io_param(function, 1)?;
            let addr = Self::io_param(function, 2)?;
            let len = Self::io_param(function, 3)?;
            let fd = this.io_call(
                open,
                &[
                    path,
                    path_len,
                    this.i64_type.const_int(IO_OPEN_WRITE_FLAGS, false),
                    this.i64_type.const_int(IO_OPEN_WRITE_MODE, false),
                ],
            )?;
            let opened = this.context.append_basic_block(function, "opened");
            let open_failed = this.context.append_basic_block(function, "open_failed");
            let opened_ok = this.io_cmp(IntPredicate::SGE, fd, this.io_const(0))?;
            this.io_branch(opened_ok, opened, open_failed)?;
            this.builder.position_at_end(open_failed);
            this.io_ret(fd)?;
            this.builder.position_at_end(opened);
            let result = this.io_call(write_all, &[fd, addr, len])?;
            this.io_close(fd)?;
            this.io_ret(result)
        })
    }

    /// `file_exists`: `1` iff `open` for read succeeds (then closes), else `0`.
    fn io_file_exists_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        let open = self.io_open_helper()?;
        self.io_helper("__ldx_io_file_exists", 2, |this, function| {
            let path = Self::io_param(function, 0)?;
            let path_len = Self::io_param(function, 1)?;
            let fd = this.io_call(open, &[path, path_len, this.io_const(0), this.io_const(0)])?;
            let opened = this.context.append_basic_block(function, "opened");
            let missing = this.context.append_basic_block(function, "missing");
            let opened_ok = this.io_cmp(IntPredicate::SGE, fd, this.io_const(0))?;
            this.io_branch(opened_ok, opened, missing)?;
            this.builder.position_at_end(missing);
            this.io_ret(this.io_const(0))?;
            this.builder.position_at_end(opened);
            this.io_close(fd)?;
            this.io_ret(this.io_const(1))
        })
    }

    /// `stdin_read_line`: one-byte reads, so nothing past the line and its
    /// newline is consumed. EOF with no byte read is `EndOfInput`; a final
    /// line without a newline is a line; byte `cap + 1` is `TooLarge`.
    fn io_stdin_line_helper(&mut self) -> Result<FunctionValue<'ctx>> {
        let retry = self.io_retry()?;
        let utf8 = self.io_utf8_helper()?;
        self.io_helper("__ldx_io_stdin_line", 2, |this, function| {
            let buf = Self::io_param(function, 0)?;
            let cap = Self::io_param(function, 1)?;
            let total = this.io_slot(0)?;
            let seen = this.io_slot(0)?;
            let probe = this
                .builder
                .build_alloca(this.context.i8_type(), "io_probe")
                .context("io probe")?;
            let probe_addr = this
                .builder
                .build_ptr_to_int(probe, this.i64_type, "io_probe_addr")
                .context("io probe address")?;
            let head = this.context.append_basic_block(function, "head");
            let failed = this.context.append_basic_block(function, "failed");
            let got = this.context.append_basic_block(function, "got");
            let eof = this.context.append_basic_block(function, "eof");
            let eof_empty = this.context.append_basic_block(function, "eof_empty");
            let data = this.context.append_basic_block(function, "data");
            let store = this.context.append_basic_block(function, "store");
            let too_large = this.context.append_basic_block(function, "too_large");
            let done = this.context.append_basic_block(function, "done");
            this.io_jump(head)?;
            this.builder.position_at_end(head);
            let read = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_READ, false),
                    this.io_const(0),
                    probe_addr,
                    this.io_const(1),
                ],
            )?;
            let negative = this.io_cmp(IntPredicate::SLT, read, this.io_const(0))?;
            this.io_branch(negative, failed, got)?;
            this.builder.position_at_end(failed);
            this.io_ret(this.io_errno_code(read)?)?;
            this.builder.position_at_end(got);
            let at_eof = this.io_cmp(IntPredicate::EQ, read, this.io_const(0))?;
            this.io_branch(at_eof, eof, data)?;
            this.builder.position_at_end(eof);
            let nothing = this.io_cmp(IntPredicate::EQ, this.io_get(seen)?, this.io_const(0))?;
            this.io_branch(nothing, eof_empty, done)?;
            this.builder.position_at_end(eof_empty);
            this.io_ret(this.io_const(io_code(IO_TAG_END_OF_INPUT)))?;
            this.builder.position_at_end(data);
            this.io_set(seen, this.io_const(1))?;
            let byte = this.io_load_byte(probe_addr, this.io_const(0))?;
            let newline = this.io_cmp(IntPredicate::EQ, byte, this.io_const(10))?;
            let take = this.context.append_basic_block(function, "take");
            this.io_branch(newline, done, take)?;
            this.builder.position_at_end(take);
            let have = this.io_get(total)?;
            let room = this.io_cmp(IntPredicate::ULT, have, cap)?;
            this.io_branch(room, store, too_large)?;
            // IO-8 (A28-2): discard the rest of the line, newline included (or
            // up to EOF), so the next call starts at the following line.
            this.builder.position_at_end(too_large);
            let drain = this.context.append_basic_block(function, "drain");
            let drain_checked = this.context.append_basic_block(function, "drain_checked");
            let drain_data = this.context.append_basic_block(function, "drain_data");
            let drain_failed = this.context.append_basic_block(function, "drain_failed");
            let drained = this.context.append_basic_block(function, "drained");
            this.io_jump(drain)?;
            this.builder.position_at_end(drain);
            let skipped = this.io_call(
                retry,
                &[
                    this.i64_type.const_int(LINUX_X86_64_SYS_READ, false),
                    this.io_const(0),
                    probe_addr,
                    this.io_const(1),
                ],
            )?;
            let drain_negative = this.io_cmp(IntPredicate::SLT, skipped, this.io_const(0))?;
            this.io_branch(drain_negative, drain_failed, drain_checked)?;
            this.builder.position_at_end(drain_failed);
            this.io_ret(this.io_errno_code(skipped)?)?;
            this.builder.position_at_end(drain_checked);
            let drain_eof = this.io_cmp(IntPredicate::EQ, skipped, this.io_const(0))?;
            this.io_branch(drain_eof, drained, drain_data)?;
            this.builder.position_at_end(drain_data);
            let dropped = this.io_load_byte(probe_addr, this.io_const(0))?;
            let drain_newline = this.io_cmp(IntPredicate::EQ, dropped, this.io_const(10))?;
            this.io_branch(drain_newline, drained, drain)?;
            this.builder.position_at_end(drained);
            this.io_ret(this.io_const(io_code(IO_TAG_TOO_LARGE)))?;
            this.builder.position_at_end(store);
            let narrow = this
                .builder
                .build_int_truncate(byte, this.context.i8_type(), "io_line_byte")
                .context("io line byte narrow")?;
            let base = this.io_byte_ptr(buf)?;
            this.builder
                .build_store(this.byte_at(base, have)?, narrow)
                .context("io line byte store")?;
            let grown = this.io_add(have, this.io_const(1))?;
            this.io_set(total, grown)?;
            this.io_jump(head)?;
            this.builder.position_at_end(done);
            let count = this.io_get(total)?;
            let well_formed = this.io_call(utf8, &[buf, count])?;
            let good = this.io_cmp(IntPredicate::NE, well_formed, this.io_const(0))?;
            let value = this.io_select(good, count, this.io_const(io_code(IO_TAG_INVALID_UTF8)))?;
            this.io_ret(value)
        })
    }

    /// Address and byte length of a read-only text argument: a string literal
    /// (copied to stack bytes) or an owned text value.
    fn emit_io_text_source(
        &mut self,
        arg: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<(IntValue<'ctx>, IntValue<'ctx>)> {
        if let Some(bytes) = Self::string_literal_bytes(arg) {
            let slot = self.create_entry_alloca_typed(
                func,
                "io_literal",
                self.context
                    .i8_type()
                    .array_type(bytes.len().max(1) as u32)
                    .into(),
            );
            self.emit_literal_bytes(slot, self.i64_type.const_zero(), bytes)?;
            let addr = self
                .builder
                .build_ptr_to_int(slot, self.i64_type, "io_literal_addr")
                .context("io literal address")?;
            return Ok((addr, self.i64_type.const_int(bytes.len() as u64, false)));
        }
        let capacity = self.text_capacity_of(arg.ty.id).ok_or_else(|| {
            anyhow!("[IoIntrinsic] text argument is not owned text at LLVM entry")
        })?;
        let int = self.emit_hir_expr(arg, func)?;
        let text = self.text_ptr_from_int(int, capacity)?;
        let len = self.load_text_len(text, capacity)?;
        let bytes = self.text_bytes_ptr(text, capacity)?;
        let addr = self
            .builder
            .build_ptr_to_int(bytes, self.i64_type, "io_text_addr")
            .context("io text address")?;
        Ok((addr, len))
    }

    /// Build the `Result<I64, IoError>` value for a helper return `r`
    /// (`n >= 0` is `Ok(n)`, `-(tag + 1)` is `Err(tag)`), as the monomorphizer's
    /// instance struct `{ tag, Ok payload, Err payload }`.
    fn emit_io_result(
        &mut self,
        result: IntValue<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let layout = self
            .types
            .as_ref()
            .and_then(|t| {
                t.find_struct_by_name(crate::hir::IO_RESULT_INSTANCE)
                    .map(|(_, l)| l.clone())
            })
            .ok_or_else(|| {
                anyhow!("[IoIntrinsic] Result<I64, IoError> instance missing at LLVM entry")
            })?;
        if layout.fields.len() != 3 {
            return Err(anyhow!(
                "[IoIntrinsic] Result<I64, IoError> layout is not tag + two payloads"
            ));
        }
        let mut field_llvm: Vec<BasicTypeEnum<'ctx>> = Vec::with_capacity(3);
        for field in &layout.fields {
            field_llvm.push(self.aggregate_field_llvm(crate::types::TypeRef { id: field.ty })?);
        }
        let struct_type = self.context.struct_type(&field_llvm, false);
        let slot = self.create_entry_alloca_typed(func, "io_result", struct_type.into());
        let failed = self.io_cmp(IntPredicate::SLT, result, self.io_const(0))?;
        let zero = self.io_const(0);
        let tag = self.io_select(failed, self.io_const(1), zero)?;
        let ok = self.io_select(failed, zero, result)?;
        let variant = self.io_sub(self.io_const(-1), result)?;
        let err = self.io_select(failed, variant, zero)?;
        for (index, value) in [tag, ok, err].into_iter().enumerate() {
            let field_ref = crate::types::TypeRef {
                id: layout.fields[index].ty,
            };
            let wrapped = self.wrap_to_width(value, field_ref)?;
            let narrowed = self.narrow_for_storage(wrapped, field_ref)?;
            let field = self
                .builder
                .build_struct_gep(struct_type, slot, index as u32, "io_result_field")
                .context("io result field")?;
            self.builder
                .build_store(field, narrowed)
                .context("io result store")?;
        }
        self.builder
            .build_ptr_to_int(slot, self.i64_type, "io_result_addr")
            .context("io result address")
    }

    /// Lower an I/O intrinsic call; `None` for any other name.
    pub(super) fn emit_io_intrinsic(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<Option<IntValue<'ctx>>> {
        if !IO_NAMES.contains(&name) {
            return Ok(None);
        }
        // Defensive only: `semantic_gate` rejects I/O on every other target
        // before codegen, so this adds no meaning (A17-1 2.4).
        if !matches!(self.target, CompilationTarget::Native) {
            return Err(anyhow!(
                "[IoUnchecked] I/O intrinsic `{name}` reached LLVM on a non-hosted target"
            ));
        }
        let result = match name {
            "file_exists" => {
                let (path, path_len) = self.emit_io_text_source(&args[0], func)?;
                let helper = self.io_file_exists_helper()?;
                return Ok(Some(self.io_call(helper, &[path, path_len])?));
            }
            "stdout_write" | "stderr_write" => {
                let (addr, len) = self.emit_io_text_source(&args[0], func)?;
                let fd = if name == "stdout_write" { 1 } else { 2 };
                let helper = self.io_write_all()?;
                self.io_call(helper, &[self.io_const(fd), addr, len])?
            }
            "file_write_text" => {
                let (path, path_len) = self.emit_io_text_source(&args[0], func)?;
                let (addr, len) = self.emit_io_text_source(&args[1], func)?;
                let helper = self.io_file_write_helper()?;
                self.io_call(helper, &[path, path_len, addr, len])?
            }
            "file_read_text" => {
                let (path, path_len) = self.emit_io_text_source(&args[0], func)?;
                let (text, capacity) = self.text_value(name, args, 1, func)?;
                let bytes = self.text_bytes_ptr(text, capacity)?;
                let buf = self
                    .builder
                    .build_ptr_to_int(bytes, self.i64_type, "io_buf_addr")
                    .context("io buffer address")?;
                let helper = self.io_file_read_helper()?;
                let cap = self.i64_type.const_int(u64::from(capacity), false);
                let result = self.io_call(helper, &[path, path_len, buf, cap])?;
                self.emit_io_buffer_length(text, capacity, result)?;
                result
            }
            "file_read_at" => {
                let (path, path_len) = self.emit_io_text_source(&args[0], func)?;
                let offset = self.emit_hir_expr(&args[1], func)?;
                let (text, capacity) = self.text_value(name, args, 2, func)?;
                let bytes = self.text_bytes_ptr(text, capacity)?;
                let buf = self
                    .builder
                    .build_ptr_to_int(bytes, self.i64_type, "io_buf_addr")
                    .context("io buffer address")?;
                let helper = self.io_file_read_at_helper()?;
                let cap = self.i64_type.const_int(u64::from(capacity), false);
                let result = self.io_call(helper, &[path, path_len, offset, buf, cap])?;
                self.emit_io_buffer_length(text, capacity, result)?;
                result
            }
            "stdin_read_line" => {
                let (text, capacity) = self.text_value(name, args, 0, func)?;
                let bytes = self.text_bytes_ptr(text, capacity)?;
                let buf = self
                    .builder
                    .build_ptr_to_int(bytes, self.i64_type, "io_buf_addr")
                    .context("io buffer address")?;
                let helper = self.io_stdin_line_helper()?;
                let cap = self.i64_type.const_int(u64::from(capacity), false);
                let result = self.io_call(helper, &[buf, cap])?;
                self.emit_io_buffer_length(text, capacity, result)?;
                result
            }
            _ => unreachable!("IO_NAMES is exhaustive"),
        };
        Ok(Some(self.emit_io_result(result, func)?))
    }

    /// D15: the buffer length is the count read on `Ok` and 0 on every `Err`.
    fn emit_io_buffer_length(
        &self,
        text: PointerValue<'ctx>,
        capacity: u32,
        result: IntValue<'ctx>,
    ) -> Result<()> {
        let failed = self.io_cmp(IntPredicate::SLT, result, self.io_const(0))?;
        let len = self.io_select(failed, self.io_const(0), result)?;
        self.store_text_len(text, capacity, len)
    }
}
