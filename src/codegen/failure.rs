use super::*;

/// Runtime failures that share the D1 failure action (hosted exit 70 plus an
/// emergency record, freestanding `llvm.trap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RuntimeFailure {
    IndexOutOfBounds,
    TextCapacityExceeded,
    TextRangeOutOfBounds,
    TextScalarBoundary,
    TextInvalidByte,
}

impl RuntimeFailure {
    fn code(self) -> crate::span::DiagnosticCode {
        match self {
            Self::IndexOutOfBounds => crate::span::DiagnosticCode::IndexOutOfBounds,
            Self::TextCapacityExceeded => crate::span::DiagnosticCode::TextCapacityExceeded,
            Self::TextRangeOutOfBounds => crate::span::DiagnosticCode::TextRangeOutOfBounds,
            Self::TextScalarBoundary => crate::span::DiagnosticCode::TextScalarBoundary,
            Self::TextInvalidByte => crate::span::DiagnosticCode::TextInvalidByte,
        }
    }

    fn function_name(self) -> &'static str {
        match self {
            Self::IndexOutOfBounds => INDEX_OOB_FAILURE_FN,
            Self::TextCapacityExceeded => TEXT_CAPACITY_FAILURE_FN,
            Self::TextRangeOutOfBounds => "__logicodex_text_range",
            Self::TextScalarBoundary => "__logicodex_text_scalar_boundary",
            Self::TextInvalidByte => "__logicodex_text_invalid_byte",
        }
    }

    fn record_global_name(self) -> &'static str {
        match self {
            Self::IndexOutOfBounds => "ldx_index_oob_record",
            Self::TextCapacityExceeded => "ldx_text_capacity_record",
            Self::TextRangeOutOfBounds => "ldx_text_range_record",
            Self::TextScalarBoundary => "ldx_text_scalar_boundary_record",
            Self::TextInvalidByte => "ldx_text_invalid_byte_record",
        }
    }

    /// (failure description, rejected feature) for the unsupported-target error.
    pub(super) fn unsupported_subject(self) -> (&'static str, &'static str) {
        match self {
            Self::IndexOutOfBounds => ("array bounds", "dynamic array indexing"),
            Self::TextCapacityExceeded => ("text capacity", "text_append"),
            Self::TextRangeOutOfBounds => ("text range", "text_slice"),
            Self::TextScalarBoundary => ("text scalar boundary", "text_slice"),
            Self::TextInvalidByte => ("text byte", "text_push_byte"),
        }
    }
}

/// D1 minimum emergency record for an index failure: stable numeric identity
/// in decimal ASCII, one line, written with a single `write` to fd 2. Detailed
/// encoding is deferred to OD-DIAG-7.
pub fn index_oob_emergency_record() -> String {
    runtime_emergency_record(crate::span::DiagnosticCode::IndexOutOfBounds)
}

/// D1 minimum emergency record for a runtime failure code (`1001`..`1005`).
pub fn runtime_emergency_record(code: crate::span::DiagnosticCode) -> String {
    format!(
        "logicodex-rt:{}\n",
        code.runtime_id()
            .expect("runtime emergency record requires a runtime failure code")
    )
}

impl<'ctx> LlvmCompiler<'ctx> {
    /// Get or create the per-module noreturn index-failure function, applying
    /// the accepted D1 action for the active codegen target (see
    /// [`index_failure_action`]). `Native` is the compiler's hosted target and
    /// is described by the LLVM default triple the native object is emitted
    /// for, never by Rust compiler `cfg`.
    pub(super) fn index_oob_failure_fn(&mut self) -> Result<FunctionValue<'ctx>> {
        let triple = inkwell::targets::TargetMachine::get_default_triple();
        let triple = triple.as_str().to_string_lossy().into_owned();
        self.index_oob_failure_fn_for(&triple)
    }

    pub(super) fn index_oob_failure_fn_for(
        &mut self,
        native_triple: &str,
    ) -> Result<FunctionValue<'ctx>> {
        self.runtime_failure_fn_for(RuntimeFailure::IndexOutOfBounds, native_triple)
    }

    pub(super) fn text_capacity_failure_fn(&mut self) -> Result<FunctionValue<'ctx>> {
        self.text_failure_fn(RuntimeFailure::TextCapacityExceeded)
    }

    pub(super) fn text_failure_fn(
        &mut self,
        failure: RuntimeFailure,
    ) -> Result<FunctionValue<'ctx>> {
        let triple = inkwell::targets::TargetMachine::get_default_triple();
        let triple = triple.as_str().to_string_lossy().into_owned();
        self.runtime_failure_fn_for(failure, &triple)
    }

    fn runtime_failure_fn_for(
        &mut self,
        failure: RuntimeFailure,
        native_triple: &str,
    ) -> Result<FunctionValue<'ctx>> {
        if let Some(existing) = self.module.get_function(failure.function_name()) {
            return Ok(existing);
        }
        let action = runtime_failure_action(self.target, native_triple, failure)?;

        let resume = self.builder.get_insert_block();
        let void_ty = self.context.void_type();
        let func = self.module.add_function(
            failure.function_name(),
            void_ty.fn_type(&[], false),
            Some(inkwell::module::Linkage::Internal),
        );
        for name in ["noreturn", "cold", "nounwind"] {
            func.add_attribute(
                inkwell::attributes::AttributeLoc::Function,
                self.context.create_enum_attribute(
                    inkwell::attributes::Attribute::get_named_enum_kind_id(name),
                    0,
                ),
            );
        }
        let entry = self.context.append_basic_block(func, "entry");
        self.builder.position_at_end(entry);

        if action == IndexFailureAction::Trap {
            let trap = self.module.get_function("llvm.trap").unwrap_or_else(|| {
                self.module
                    .add_function("llvm.trap", void_ty.fn_type(&[], false), None)
            });
            self.builder
                .build_call(trap, &[], "")
                .context("index failure trap")?;
        } else {
            let record = runtime_emergency_record(failure.code());
            let msg = self
                .builder
                .build_global_string_ptr(&record, failure.record_global_name())
                .context("index failure record")?
                .as_pointer_value();
            let msg = self
                .builder
                .build_ptr_to_int(msg, self.i64_type, "record_addr")
                .context("record address")?;
            let i64_ty = self.i64_type;
            // rt_sigprocmask(SIG_BLOCK, &{SIGPIPE}, NULL, 8): a closed or broken
            // stderr must surface as a write error, never as a fatal signal.
            let mask = self
                .builder
                .build_alloca(i64_ty, "sigpipe_mask")
                .context("sigpipe mask slot")?;
            self.builder
                .build_store(mask, i64_ty.const_int(LINUX_X86_64_SIGPIPE_MASK, false))
                .context("sigpipe mask store")?;
            let mask = self
                .builder
                .build_ptr_to_int(mask, i64_ty, "sigpipe_mask_addr")
                .context("sigpipe mask address")?;
            let sigprocmask_ty = i64_ty.fn_type(&[i64_ty.into(); 5], false);
            let sigprocmask_asm = self.context.create_inline_asm(
                sigprocmask_ty,
                "syscall".to_string(),
                "={ax},{ax},{di},{si},{dx},{r10},~{rcx},~{r11},~{memory},~{dirflag},~{fpsr},~{flags}"
                    .to_string(),
                true,
                false,
                None,
                false,
            );
            self.builder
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
            let write_asm = self.context.create_inline_asm(
                write_ty,
                "syscall".to_string(),
                "={ax},{ax},{di},{si},{dx},~{rcx},~{r11},~{memory},~{dirflag},~{fpsr},~{flags}"
                    .to_string(),
                true,
                false,
                None,
                false,
            );
            // write(2, record, len); the result is deliberately ignored.
            self.builder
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
            let exit_asm = self.context.create_inline_asm(
                exit_ty,
                "syscall".to_string(),
                "={ax},{ax},{di},~{rcx},~{r11},~{memory},~{dirflag},~{fpsr},~{flags}".to_string(),
                true,
                false,
                None,
                false,
            );
            // exit_group(70)
            self.builder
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
        }
        self.builder
            .build_unreachable()
            .context("index failure unreachable")?;
        if let Some(block) = resume {
            self.builder.position_at_end(block);
        }
        Ok(func)
    }
}
