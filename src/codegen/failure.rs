//! Runtime failure codes, emergency records and cached failure functions. Boundary: selects behavior via target policy; extend with new failure kinds.
use super::*;

/// Runtime failures that share the D1 failure action (hosted exit 70 plus an
/// emergency record, freestanding `llvm.trap`). The integer failures also trap
/// on targets without a runtime record (`OD-LEX-BC-02` S-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RuntimeFailure {
    IndexOutOfBounds,
    TextCapacityExceeded,
    TextRangeOutOfBounds,
    TextScalarBoundary,
    TextInvalidByte,
    IntegerDivideByZero,
    ShiftCountNegative,
}

impl RuntimeFailure {
    pub(super) fn code(self) -> crate::span::DiagnosticCode {
        match self {
            Self::IndexOutOfBounds => crate::span::DiagnosticCode::IndexOutOfBounds,
            Self::TextCapacityExceeded => crate::span::DiagnosticCode::TextCapacityExceeded,
            Self::TextRangeOutOfBounds => crate::span::DiagnosticCode::TextRangeOutOfBounds,
            Self::TextScalarBoundary => crate::span::DiagnosticCode::TextScalarBoundary,
            Self::TextInvalidByte => crate::span::DiagnosticCode::TextInvalidByte,
            Self::IntegerDivideByZero => crate::span::DiagnosticCode::IntegerDivideByZero,
            Self::ShiftCountNegative => crate::span::DiagnosticCode::ShiftCountNegative,
        }
    }

    fn function_name(self) -> &'static str {
        match self {
            Self::IndexOutOfBounds => INDEX_OOB_FAILURE_FN,
            Self::TextCapacityExceeded => TEXT_CAPACITY_FAILURE_FN,
            Self::TextRangeOutOfBounds => "__logicodex_text_range",
            Self::TextScalarBoundary => "__logicodex_text_scalar_boundary",
            Self::TextInvalidByte => "__logicodex_text_invalid_byte",
            Self::IntegerDivideByZero => "__logicodex_integer_divide_by_zero",
            Self::ShiftCountNegative => "__logicodex_shift_count_negative",
        }
    }

    pub(super) fn record_global_name(self) -> &'static str {
        match self {
            Self::IndexOutOfBounds => "ldx_index_oob_record",
            Self::TextCapacityExceeded => "ldx_text_capacity_record",
            Self::TextRangeOutOfBounds => "ldx_text_range_record",
            Self::TextScalarBoundary => "ldx_text_scalar_boundary_record",
            Self::TextInvalidByte => "ldx_text_invalid_byte_record",
            Self::IntegerDivideByZero => "ldx_integer_divide_by_zero_record",
            Self::ShiftCountNegative => "ldx_shift_count_negative_record",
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
            Self::IntegerDivideByZero => ("integer division", "integer `/` or `%`"),
            Self::ShiftCountNegative => ("shift count", "integer shift"),
        }
    }
}

/// D1 minimum emergency record for an index failure: stable numeric identity
/// in decimal ASCII, one line, written with a single `write` to fd 2. Detailed
/// encoding is deferred to OD-DIAG-7.
pub fn index_oob_emergency_record() -> String {
    runtime_emergency_record(crate::span::DiagnosticCode::IndexOutOfBounds)
}

/// D1 minimum emergency record for a runtime failure code (`1001`..`1007`).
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
        self.host_failure_fn(RuntimeFailure::TextCapacityExceeded)
    }

    /// The failure function for `failure` on the compiler's own target triple.
    pub(super) fn host_failure_fn(
        &mut self,
        failure: RuntimeFailure,
    ) -> Result<FunctionValue<'ctx>> {
        let triple = inkwell::targets::TargetMachine::get_default_triple();
        let triple = triple.as_str().to_string_lossy().into_owned();
        self.runtime_failure_fn_for(failure, &triple)
    }

    /// Continue only when `ok`; otherwise take the runtime failure action.
    pub(super) fn emit_runtime_guard(
        &mut self,
        ok: IntValue<'ctx>,
        failure: RuntimeFailure,
        func: FunctionValue<'ctx>,
        label: &str,
    ) -> Result<()> {
        let failure_fn = self.host_failure_fn(failure)?;
        let ok_bb = self
            .context
            .append_basic_block(func, &format!("{label}_ok"));
        let fail_bb = self
            .context
            .append_basic_block(func, &format!("{label}_fail"));
        self.builder
            .build_conditional_branch(ok, ok_bb, fail_bb)
            .context("runtime guard branch")?;
        self.builder.position_at_end(fail_bb);
        self.builder
            .build_call(failure_fn, &[], "")
            .context("runtime guard failure call")?;
        self.builder
            .build_unreachable()
            .context("runtime guard failure unreachable")?;
        self.builder.position_at_end(ok_bb);
        Ok(())
    }

    pub(super) fn runtime_failure_fn_for(
        &mut self,
        failure: RuntimeFailure,
        native_triple: &str,
    ) -> Result<FunctionValue<'ctx>> {
        if let Some(existing) = self.module.get_function(failure.function_name()) {
            return Ok(existing);
        }
        runtime_failure_action(self.target, native_triple, failure)?;
        let policy = TargetPolicy::select(self.target, native_triple);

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

        policy.emit_failure_body(self, failure)?;
        self.builder
            .build_unreachable()
            .context("index failure unreachable")?;
        if let Some(block) = resume {
            self.builder.position_at_end(block);
        }
        Ok(func)
    }
}
