//! Numeric lowering: bool and i64 conversion, float arithmetic, numeric casts and width wrapping. Extend for new numeric types.
use super::*;

impl<'ctx> LlvmCompiler<'ctx> {
    /// Detect if a callee name is a struct constructor (e.g., "Color" → packed u32).
    pub(super) fn compare_to_i64(
        &self,
        predicate: IntPredicate,
        left: IntValue<'ctx>,
        right: IntValue<'ctx>,
        name: &str,
    ) -> Result<IntValue<'ctx>> {
        let cmp = self
            .builder
            .build_int_compare(predicate, left, right, name)
            .context("failed to build comparison")?;
        Ok(self.bool_to_i64(cmp))
    }

    pub(super) fn i64_to_bool(&self, value: IntValue<'ctx>, name: &str) -> Result<IntValue<'ctx>> {
        self.builder
            .build_int_compare(IntPredicate::NE, value, self.i64_type.const_zero(), name)
            .context("failed to normalize integer to bool")
    }

    pub(super) fn bool_to_i64(&self, value: IntValue<'ctx>) -> IntValue<'ctx> {
        self.builder
            .build_int_z_extend(value, self.i64_type, "booltoint")
            .expect("zext from i1 to i64 is valid")
    }
}

impl<'ctx> LlvmCompiler<'ctx> {
    /// NU-6 float `+ - * /` and comparisons on working bit patterns; `None` for
    /// operators the gate rejects on floats (`%`, bitwise, shifts, logical).
    /// `!=` is the unordered `une` so that `NaN != NaN` holds; every other
    /// comparison is ordered.
    pub(super) fn emit_float_binary(
        &self,
        op: &crate::hir::BinaryOpAst,
        l: IntValue<'ctx>,
        r: IntValue<'ctx>,
        prim: PrimitiveType,
    ) -> Option<Result<IntValue<'ctx>>> {
        use crate::hir::BinaryOpAst as Op;
        use inkwell::FloatPredicate as P;
        let predicate = match op {
            Op::Eq => P::OEQ,
            Op::NotEq => P::UNE,
            Op::Lt => P::OLT,
            Op::Lte => P::OLE,
            Op::Gt => P::OGT,
            Op::Gte => P::OGE,
            Op::Add | Op::Sub | Op::Mul | Op::Div => {
                return Some((|| {
                    let (lf, rf) = (
                        self.working_to_float(l, prim)?,
                        self.working_to_float(r, prim)?,
                    );
                    let b = &self.builder;
                    let result = match op {
                        Op::Add => b.build_float_add(lf, rf, "faddtmp")?,
                        Op::Sub => b.build_float_sub(lf, rf, "fsubtmp")?,
                        Op::Mul => b.build_float_mul(lf, rf, "fmultmp")?,
                        _ => b.build_float_div(lf, rf, "fdivtmp")?,
                    };
                    self.float_abi_to_working(result)
                })());
            }
            _ => return None,
        };
        Some((|| {
            let (lf, rf) = (
                self.working_to_float(l, prim)?,
                self.working_to_float(r, prim)?,
            );
            let cmp = self
                .builder
                .build_float_compare(predicate, lf, rf, "fcmptmp")?;
            Ok(self.bool_to_i64(cmp))
        })())
    }

    /// Working float bits of `ty` as a native LLVM float value.
    pub(super) fn working_to_float(
        &self,
        bits: IntValue<'ctx>,
        prim: PrimitiveType,
    ) -> Result<inkwell::values::FloatValue<'ctx>> {
        let value = if prim == PrimitiveType::F32 {
            let narrow = self
                .builder
                .build_int_truncate(bits, self.context.i32_type(), "f32_bits_trunc")
                .context("f32 bits truncate")?;
            self.builder
                .build_bit_cast(narrow, self.context.f32_type(), "f32_val")
                .context("f32 from bits")?
        } else {
            self.builder
                .build_bit_cast(bits, self.context.f64_type(), "f64_val")
                .context("f64 from bits")?
        };
        Ok(value.into_float_value())
    }

    /// NU-3 casts involving a float on either side. Integer -> float rounds to
    /// nearest (`sitofp`/`uitofp`); float -> integer saturates and maps NaN to 0
    /// (`llvm.fpto[su]i.sat`, lowered inline without libm); `F32` <-> `F64`
    /// uses `fpext`/`fptrunc`.
    pub(super) fn emit_float_cast(
        &self,
        value: IntValue<'ctx>,
        source: crate::types::TypeRef,
        target: crate::types::TypeRef,
    ) -> Result<IntValue<'ctx>> {
        let prim_of = |ty: crate::types::TypeRef| match self.types.as_ref()?.resolve(ty.id) {
            TypeKind::Primitive(p) => Some(*p),
            _ => None,
        };
        match (prim_of(source), prim_of(target)) {
            (Some(from), Some(to)) => self.lower_numeric_cast(value, from, to),
            _ => Ok(value),
        }
    }

    /// Primitive-level lowering of a cast where at least one side is a float.
    pub(super) fn lower_numeric_cast(
        &self,
        value: IntValue<'ctx>,
        from: PrimitiveType,
        to: PrimitiveType,
    ) -> Result<IntValue<'ctx>> {
        let is_float = |p: PrimitiveType| matches!(p, PrimitiveType::F32 | PrimitiveType::F64);
        let float_type = |p: PrimitiveType| {
            if p == PrimitiveType::F32 {
                self.context.f32_type()
            } else {
                self.context.f64_type()
            }
        };
        match (is_float(from), is_float(to)) {
            (false, true) => {
                let converted = if from.is_unsigned_int() {
                    self.builder
                        .build_unsigned_int_to_float(value, float_type(to), "uint_to_float")
                } else {
                    self.builder
                        .build_signed_int_to_float(value, float_type(to), "int_to_float")
                }
                .context("integer to float cast")?;
                self.float_abi_to_working(converted)
            }
            (true, false) => {
                let bits = to
                    .int_bits()
                    .ok_or_else(|| anyhow!("float cast target {:?} is not an integer", to))?;
                let unsigned = to.is_unsigned_int();
                let float = self.working_to_float(value, from)?;
                let int_ty = wrap_width_int_type(self.context, bits)?;
                let intrinsic = if unsigned {
                    "llvm.fptoui.sat"
                } else {
                    "llvm.fptosi.sat"
                };
                let decl = inkwell::intrinsics::Intrinsic::find(intrinsic)
                    .ok_or_else(|| anyhow!("missing LLVM intrinsic {intrinsic}"))?
                    .get_declaration(&self.module, &[int_ty.into(), float.get_type().into()])
                    .ok_or_else(|| anyhow!("cannot declare LLVM intrinsic {intrinsic}"))?;
                let saturated = self
                    .builder
                    .build_call(decl, &[float.into()], "float_to_int_sat")
                    .context("float to integer cast")?
                    .try_as_basic_value()
                    .basic()
                    .ok_or_else(|| anyhow!("saturating cast returned no value"))?
                    .into_int_value();
                if bits >= 64 {
                    Ok(saturated)
                } else if unsigned {
                    self.builder
                        .build_int_z_extend(saturated, self.i64_type, "sat_zext")
                        .context("saturating cast widen")
                } else {
                    self.builder
                        .build_int_s_extend(saturated, self.i64_type, "sat_sext")
                        .context("saturating cast widen")
                }
            }
            (true, true) if from != to => {
                let float = self.working_to_float(value, from)?;
                let converted = if to == PrimitiveType::F64 {
                    self.builder
                        .build_float_ext(float, self.context.f64_type(), "f32_to_f64")
                } else {
                    self.builder
                        .build_float_trunc(float, self.context.f32_type(), "f64_to_f32")
                }
                .context("float width cast")?;
                self.float_abi_to_working(converted)
            }
            _ => Ok(value),
        }
    }

    /// Emulate fixed-width integer semantics on the uniform i64 working value:
    /// truncate to the type's bit width then re-extend (sign- or zero-extend)
    /// back to i64, so the value wraps exactly as a register of that width would.
    /// A no-op for 64-bit ints and non-integer types.
    pub(super) fn wrap_to_width(
        &self,
        value: IntValue<'ctx>,
        ty: crate::types::TypeRef,
    ) -> Result<IntValue<'ctx>> {
        let prim = match self.types.as_ref() {
            Some(t) => match t.resolve(ty.id) {
                TypeKind::Primitive(p) => *p,
                _ => return Ok(value),
            },
            None => return Ok(value),
        };
        let bits = match prim.int_bits() {
            Some(b) if b < 64 => b,
            _ => return Ok(value),
        };
        let narrow_ty = wrap_width_int_type(self.context, bits)?;
        let truncated = self
            .builder
            .build_int_truncate(value, narrow_ty, "wrap_trunc")
            .context("wrap truncate")?;
        let extended = if prim.is_unsigned_int() {
            self.builder
                .build_int_z_extend(truncated, self.i64_type, "wrap_zext")
                .context("wrap zext")?
        } else {
            self.builder
                .build_int_s_extend(truncated, self.i64_type, "wrap_sext")
                .context("wrap sext")?
        };
        Ok(extended)
    }
}

impl<'ctx> LlvmCompiler<'ctx> {
    /// S-2 and S-3 on working values. A literal divisor needs no guard: the gate
    /// rejects zero, and `-1` is lowered without a division.
    pub(super) fn emit_int_div_rem(
        &mut self,
        remainder: bool,
        unsigned: bool,
        l: IntValue<'ctx>,
        r: IntValue<'ctx>,
        divisor: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let literal = divisor.integer_literal();
        if !unsigned && literal == Some(-1) {
            return if remainder {
                Ok(self.i64_type.const_zero())
            } else {
                self.builder.build_int_neg(l, "divneg").context("div by -1")
            };
        }
        let guarded = !matches!(literal, Some(value) if value != 0);
        if guarded {
            let nonzero = self
                .builder
                .build_int_compare(IntPredicate::NE, r, self.i64_type.const_zero(), "nonzero")
                .context("divisor check")?;
            self.emit_integer_guard(nonzero, RuntimeFailure::IntegerDivideByZero, func)?;
        }
        if unsigned {
            return if remainder {
                self.builder.build_int_unsigned_rem(l, r, "modtmp")
            } else {
                self.builder.build_int_unsigned_div(l, r, "divtmp")
            }
            .context("unsigned div/rem");
        }
        // `sdiv`/`srem` must never see `MIN / -1`, so a runtime `-1` divides by 1.
        let (r, minus_one) = if guarded {
            let minus_one = self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    r,
                    self.i64_type.const_all_ones(),
                    "is_minus_one",
                )
                .context("divisor -1 check")?;
            let safe = self
                .builder
                .build_select(minus_one, self.i64_type.const_int(1, false), r, "divisor")
                .context("safe divisor")?
                .into_int_value();
            (safe, Some(minus_one))
        } else {
            (r, None)
        };
        if remainder {
            // `x % 1` is already the required 0.
            return self
                .builder
                .build_int_signed_rem(l, r, "modtmp")
                .context("mod");
        }
        let quotient = self
            .builder
            .build_int_signed_div(l, r, "divtmp")
            .context("div")?;
        match minus_one {
            Some(minus_one) => {
                let negated = self.builder.build_int_neg(l, "divneg")?;
                Ok(self
                    .builder
                    .build_select(minus_one, negated, quotient, "quotient")
                    .context("wrapped quotient")?
                    .into_int_value())
            }
            None => Ok(quotient),
        }
    }

    /// S-4 on working values: a literal count in `0..width` is a plain shift; a
    /// runtime count fails when negative and saturates at the type width.
    pub(super) fn emit_int_shift(
        &mut self,
        left_shift: bool,
        value: IntValue<'ctx>,
        count: IntValue<'ctx>,
        ty: crate::types::TypeRef,
        count_expr: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let width = self.int_width(ty);
        let signed = !self.is_unsigned_type(ty);
        let shift = |compiler: &Self, amount| {
            if left_shift {
                compiler.builder.build_left_shift(value, amount, "shltmp")
            } else {
                compiler
                    .builder
                    .build_right_shift(value, amount, signed, "shrtmp")
            }
            .context("shift")
        };
        if matches!(count_expr.integer_literal(), Some(n) if (0..i128::from(width)).contains(&n)) {
            return shift(self, count);
        }
        if !self.is_unsigned_type(count_expr.ty) {
            let non_negative = self
                .builder
                .build_int_compare(
                    IntPredicate::SGE,
                    count,
                    self.i64_type.const_zero(),
                    "count_non_negative",
                )
                .context("shift count check")?;
            self.emit_integer_guard(non_negative, RuntimeFailure::ShiftCountNegative, func)?;
        }
        let over = self
            .builder
            .build_int_compare(
                IntPredicate::UGE,
                count,
                self.i64_type.const_int(width.into(), false),
                "count_over",
            )
            .context("shift width check")?;
        // A signed right shift saturates to the sign fill; the others to 0.
        let sign_fill = signed && !left_shift;
        let saturated = self
            .i64_type
            .const_int(if sign_fill { 63 } else { 0 }, false);
        let amount = self
            .builder
            .build_select(over, saturated, count, "shift_amount")
            .context("safe shift count")?
            .into_int_value();
        let shifted = shift(self, amount)?;
        if sign_fill {
            return Ok(shifted);
        }
        Ok(self
            .builder
            .build_select(over, self.i64_type.const_zero(), shifted, "shift_result")
            .context("over-width shift")?
            .into_int_value())
    }

    /// Continue only when `ok`; otherwise take the runtime failure action.
    pub(super) fn emit_integer_guard(
        &mut self,
        ok: IntValue<'ctx>,
        failure: RuntimeFailure,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        // `text_failure_fn` builds the failure function for any `RuntimeFailure`.
        let failure_fn = self.text_failure_fn(failure)?;
        let ok_bb = self.context.append_basic_block(func, "int_guard_ok");
        let fail_bb = self.context.append_basic_block(func, "int_guard_fail");
        self.builder
            .build_conditional_branch(ok, ok_bb, fail_bb)
            .context("integer guard branch")?;
        self.builder.position_at_end(fail_bb);
        self.builder
            .build_call(failure_fn, &[], "")
            .context("integer guard failure call")?;
        self.builder
            .build_unreachable()
            .context("integer guard failure unreachable")?;
        self.builder.position_at_end(ok_bb);
        Ok(())
    }

    fn int_width(&self, ty: crate::types::TypeRef) -> u32 {
        match self.types.as_ref().map(|types| types.resolve(ty.id)) {
            Some(TypeKind::Primitive(prim)) => prim.int_bits().map_or(64, u32::from),
            _ => 64,
        }
    }
}
