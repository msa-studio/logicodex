//! Lowers HIR expressions: literals, locals, operators, casts, results, options, fields, and concurrency primitives. Extend with new expression kinds here.
use super::*;

impl<'ctx> LlvmCompiler<'ctx> {
    pub(super) fn emit_hir_expr(
        &mut self,
        expr: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        use crate::hir::HirExprKind;
        match &expr.kind {
            HirExprKind::Literal(lit) => self.emit_hir_literal(lit),
            HirExprKind::Local(local_id) => self.emit_hir_local(expr, local_id),
            HirExprKind::Global(_symbol_id) => Err(anyhow!(
                "global symbol expression reached LLVM lowering; the semantic gate rejects a declaration used as a value"
            )),
            HirExprKind::Binary { left, op, right } => {
                self.emit_hir_binary(expr, left, op, right, func)
            }
            HirExprKind::Unary { op, expr } => self.emit_hir_unary(op, expr, func),
            HirExprKind::Call { callee, args } => self.emit_hir_call(*callee, args, func),
            HirExprKind::CallRef {
 callee, args, .. } => self.emit_hir_call_ref(callee, args, func),
            HirExprKind::FunctionRef { callable } => self.emit_hir_function_ref(*callable),
            HirExprKind::Try { value, plan, .. } => self.emit_hir_try(value, plan.as_ref(), func),
            HirExprKind::ResultOk { .. }
            | HirExprKind::ResultErr { .. }
            | HirExprKind::OptionSome { .. }
            | HirExprKind::OptionNone => Err(anyhow!(
                "bare Option/Result constructor reached LLVM lowering; the monomorphizer builds every instance"
            )),
            HirExprKind::Field {
                base, field_index, ..
            } => self.emit_hir_field(base, field_index, func),
            HirExprKind::Cast { expr, target } => self.emit_hir_cast(expr, target, func),
            // ─── Threading expressions — LLVM codegen ───
            HirExprKind::Spawn {
                actor_name,
                actor_callable,
                args,
            } => self.emit_hir_spawn(actor_name, actor_callable, args, func),
            HirExprKind::Join { actor_name } => self.emit_hir_join(actor_name, func),
            HirExprKind::ChannelCreate { capacity } => self.emit_hir_channel_create(capacity, func),
            HirExprKind::ChannelSend { channel, value } => {
                self.emit_hir_channel_send(channel, value, func)
            }
            HirExprKind::ChannelRecv { channel } => self.emit_hir_channel_recv(channel, func),
            // ─── Backpressure + scheduler ───
            HirExprKind::ChannelTrySend {
                channel_name,
                value,
            } => self.emit_hir_channel_try_send(channel_name, value, func),
            HirExprKind::ChannelTryRecv { channel_name } => {
                self.emit_hir_channel_try_recv(channel_name)
            }
            HirExprKind::Yield => self.emit_hir_yield(),
            HirExprKind::Sleep { duration_ms } => self.emit_hir_sleep(duration_ms, func),
            HirExprKind::ChannelTimeoutRecv {
                channel_name,
                timeout_ms,
            } => self.emit_hir_channel_timeout_recv(channel_name, timeout_ms, func),
            HirExprKind::Index { base, index } => self.emit_hir_index_load(base, index, func),
            HirExprKind::Part { .. } => Err(anyhow!(
                "[PartPosition] a part reached LLVM outside a view argument"
            )),
            HirExprKind::ArrayLiteral { .. } | HirExprKind::ArrayFill { .. } => Err(anyhow!(
                "array literal outside a typed local initializer reached LLVM lowering; the semantic gate rejects it"
            )),
        }
    }

    fn emit_hir_literal(&mut self, lit: &crate::hir::LiteralAst) -> Result<IntValue<'ctx>> {
        use crate::hir::LiteralAst;
        match lit {
            LiteralAst::Integer(v) => Ok(self.i64_type.const_int(*v as u64, true)),
            // The gate has range-checked `value` for `ty`; the uniform i64
            // working value is its two's-complement bit pattern.
            LiteralAst::TypedInteger { value, .. } => {
                Ok(self.i64_type.const_int(*value as u64, true))
            }
            // Floats travel as their IEEE-754 bit pattern in the i64 working
            // value (`F32` zero-extended); no float arithmetic exists yet.
            LiteralAst::Float { bits, .. } => Ok(self.i64_type.const_int(*bits, false)),
            LiteralAst::Boolean(v) => {
                Ok(self.bool_to_i64(self.bool_type.const_int(*v as u64, false)))
            }
            LiteralAst::String(s) => Ok(self.i64_type.const_int(s.len() as u64, false)),
            LiteralAst::Unit => Ok(self.i64_type.const_int(0, false)),
        }
    }

    fn emit_hir_local(
        &mut self,
        expr: &crate::hir::HirExpr,
        local_id: &crate::hir::LocalId,
    ) -> Result<IntValue<'ctx>> {
        let ptr = self.local_ptr(local_id.0)?;
        if self.array_llvm_type(expr.ty)?.is_some() {
            // LG-001: an array-valued expression is the address of its storage.
            return self
                .builder
                .build_ptr_to_int(ptr, self.i64_type, "array_addr")
                .context("array local address");
        }
        let name = format!("local_{}", local_id.0);
        let storage_ty = self.local_storage_type(local_id.0);
        let align = self.hardware_alignment(expr, storage_ty.into_int_type());
        let loaded = if align.is_some() || self.hw_zone_depth > 0 {
            self.emit_mmio_volatile_read(storage_ty, ptr, &name, align)?
        } else {
            self.builder
                .build_load(storage_ty, ptr, &name)
                .context("failed to load local")?
        };
        let loaded = loaded.into_int_value();
        match self.hir_local_types.get(&local_id.0).copied() {
            Some(lty) => self.widen_from_storage(loaded, lty),
            None => Ok(loaded),
        }
    }

    fn emit_hir_binary(
        &mut self,
        expr: &crate::hir::HirExpr,
        left: &crate::hir::HirExpr,
        op: &crate::hir::BinaryOpAst,
        right: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        use crate::hir::BinaryOpAst;
        if matches!(op, BinaryOpAst::Eq | BinaryOpAst::NotEq)
            && [left, right].iter().any(|e| self.is_text_type(e.ty.id))
        {
            // TX-8: text `==`/`!=` lower to the `text_eq` code.
            let eq = self.emit_text_equality("==", left, right, func)?;
            return match op {
                BinaryOpAst::NotEq => self
                    .builder
                    .build_xor(eq, self.i64_type.const_int(1, false), "text_ne")
                    .context("text ne"),
                _ => Ok(eq),
            };
        }
        if matches!(op, BinaryOpAst::LogicalAnd | BinaryOpAst::LogicalOr) {
            return self.emit_short_circuit(*op == BinaryOpAst::LogicalAnd, left, right, func);
        }
        let l = self.emit_hir_expr(left, func)?;
        let r = self.emit_hir_expr(right, func)?;
        if let Some(prim) = self.float_primitive(left.ty) {
            if let Some(result) = self.emit_float_binary(op, l, r, prim) {
                return result;
            }
        }
        let unsigned = self.is_unsigned_type(left.ty);
        let ordering = |signed_predicate, unsigned_predicate| {
            if unsigned {
                unsigned_predicate
            } else {
                signed_predicate
            }
        };
        let result = (match op {
            BinaryOpAst::Add => self.builder.build_int_add(l, r, "addtmp").context("add"),
            BinaryOpAst::Sub => self.builder.build_int_sub(l, r, "subtmp").context("sub"),
            BinaryOpAst::Mul => self.builder.build_int_mul(l, r, "multmp").context("mul"),
            BinaryOpAst::Div => self.emit_int_div_rem(false, unsigned, l, r, right, func),
            BinaryOpAst::Mod => self.emit_int_div_rem(true, unsigned, l, r, right, func),
            BinaryOpAst::Eq => self.compare_to_i64(IntPredicate::EQ, l, r, "eqtmp"),
            BinaryOpAst::NotEq => self.compare_to_i64(IntPredicate::NE, l, r, "netmp"),
            BinaryOpAst::Lt => {
                let predicate = ordering(IntPredicate::SLT, IntPredicate::ULT);
                self.compare_to_i64(predicate, l, r, "lttmp")
            }
            BinaryOpAst::Lte => {
                let predicate = ordering(IntPredicate::SLE, IntPredicate::ULE);
                self.compare_to_i64(predicate, l, r, "letmp")
            }
            BinaryOpAst::Gt => {
                let predicate = ordering(IntPredicate::SGT, IntPredicate::UGT);
                self.compare_to_i64(predicate, l, r, "gttmp")
            }
            BinaryOpAst::Gte => {
                let predicate = ordering(IntPredicate::SGE, IntPredicate::UGE);
                self.compare_to_i64(predicate, l, r, "getmp")
            }
            BinaryOpAst::LogicalAnd | BinaryOpAst::LogicalOr => {
                unreachable!("short-circuit operators return above")
            }
            BinaryOpAst::BitAnd => self.builder.build_and(l, r, "bitandtmp").context("bitand"),
            BinaryOpAst::BitOr => self.builder.build_or(l, r, "bitortmp").context("bitor"),
            BinaryOpAst::BitXor => self.builder.build_xor(l, r, "xortmp").context("xor"),
            BinaryOpAst::ShiftLeft => self.emit_int_shift(true, l, r, left.ty, right, func),
            BinaryOpAst::ShiftRight => self.emit_int_shift(false, l, r, left.ty, right, func),
        })?;
        self.wrap_to_width(result, expr.ty)
    }

    /// S-1: evaluate `right` only when `left` does not decide the result.
    fn emit_short_circuit(
        &mut self,
        is_and: bool,
        left: &crate::hir::HirExpr,
        right: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let l = self.emit_hir_expr(left, func)?;
        let lhs = self.i64_to_bool(l, "sc_lhs")?;
        let lhs_end = self
            .builder
            .get_insert_block()
            .context("short circuit outside a block")?;
        let rhs_bb = self.context.append_basic_block(func, "sc_rhs");
        let end_bb = self.context.append_basic_block(func, "sc_end");
        let (on_true, on_false) = if is_and {
            (rhs_bb, end_bb)
        } else {
            (end_bb, rhs_bb)
        };
        self.builder
            .build_conditional_branch(lhs, on_true, on_false)
            .context("short circuit branch")?;
        self.builder.position_at_end(rhs_bb);
        let r = self.emit_hir_expr(right, func)?;
        let rhs = self.i64_to_bool(r, "sc_rhs_bool")?;
        let rhs_end = self
            .builder
            .get_insert_block()
            .context("short circuit outside a block")?;
        self.builder
            .build_unconditional_branch(end_bb)
            .context("short circuit join")?;
        self.builder.position_at_end(end_bb);
        let decided = self.bool_type.const_int(u64::from(!is_and), false);
        let phi = self
            .builder
            .build_phi(self.bool_type, "sc_value")
            .context("short circuit phi")?;
        phi.add_incoming(&[(&decided, lhs_end), (&rhs, rhs_end)]);
        Ok(self.bool_to_i64(phi.as_basic_value().into_int_value()))
    }

    fn emit_hir_unary(
        &mut self,
        op: &crate::hir::UnaryOpAst,
        expr: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        use crate::hir::UnaryOpAst;
        let val = self.emit_hir_expr(expr, func)?;
        if let (UnaryOpAst::Negate, Some(prim)) = (op, self.float_primitive(expr.ty)) {
            // `fneg` flips only the sign bit; `0.0 - x` would turn +0.0 into +0.0.
            let float = self.working_to_float(val, prim)?;
            let negated = self.builder.build_float_neg(float, "fnegtmp")?;
            return self.float_abi_to_working(negated);
        }
        let result = (match op {
            UnaryOpAst::Negate => self.builder.build_int_neg(val, "negtmp").context("neg"),
            UnaryOpAst::LogicalNot => {
                let b = self.i64_to_bool(val, "notcond")?;
                let not_b = self.builder.build_not(b, "nottmp").context("not")?;
                Ok(self.bool_to_i64(not_b))
            }
            UnaryOpAst::AddressOf => Err(anyhow!(
                "unsupported codegen path: address-of expressions are not implemented yet"
            )),
            UnaryOpAst::Deref => Err(anyhow!(
                "unsupported codegen path: dereference expressions are not implemented yet"
            )),
        })?;
        self.wrap_to_width(result, expr.ty)
    }

    fn emit_hir_field(
        &mut self,
        base: &crate::hir::HirExpr,
        field_index: &usize,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let base_val = self.emit_hir_expr(base, func)?;
        let layout = match self.struct_layout(base.ty.id)? {
            Some(l) => l,
            None => {
                return Err(anyhow!(
                    "unsupported codegen path: field access requires a resolved struct layout"
                ));
            }
        };
        let struct_type = self.struct_llvm_type(&layout)?;
        let field_ty = match layout.fields.get(*field_index) {
            Some(f) => self.aggregate_field_llvm(crate::types::TypeRef { id: f.ty })?,
            None => self.i64_type.into(),
        };
        let ptr = self
            .builder
            .build_int_to_ptr(
                base_val,
                struct_type.ptr_type(AddressSpace::default()),
                "field_base_ptr",
            )
            .context("field base int->ptr")?;
        let field_ptr = self
            .field_ptr(&layout, struct_type, ptr, *field_index, "field_ptr")
            .context("field gep")?;
        let field_ref = crate::types::TypeRef {
            id: layout.fields[*field_index].ty,
        };
        if self.text_capacity_of(field_ref.id).is_some() {
            // Inline text: the value is the address of the field storage.
            return self
                .builder
                .build_ptr_to_int(field_ptr, self.i64_type, "text_field_addr")
                .context("text field address");
        }
        if field_ty.is_struct_type() || field_ty.is_array_type() {
            // An inline struct or array: the value is the field's address.
            return self
                .builder
                .build_ptr_to_int(field_ptr, self.i64_type, "aggregate_field_addr")
                .map_err(anyhow::Error::new);
        }
        let loaded = self
            .builder
            .build_load(self.bits_storage_type(field_ty), field_ptr, "field_val")
            .context("field load")?;
        self.widen_from_storage(loaded.into_int_value(), field_ref)
    }

    fn emit_hir_cast(
        &mut self,
        expr: &crate::hir::HirExpr,
        target: &crate::types::TypeRef,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        // NU-3: integer -> integer wraps in two's complement. The working
        // value is i64, so a narrow target truncates then re-extends
        // (sign- or zero-extend by the target's signedness). 64-bit targets
        // and identity casts are bit-identical.
        let value = self.emit_hir_expr(expr, func)?;
        if self.float_primitive(expr.ty).is_some() || self.float_primitive(*target).is_some() {
            return self.emit_float_cast(value, expr.ty, *target);
        }
        self.wrap_to_width(value, *target)
    }

    /// The count of running actors named `actor_name`, one global per name. Every
    /// `spawn` and `join` of the name uses it, in any function and any block.
    fn actor_count_global(&mut self, actor_name: &str) -> PointerValue<'ctx> {
        if let Some(existing) = self.actor_counts.get(actor_name) {
            return *existing;
        }
        let symbol = format!("__actor_{actor_name}__running");
        let global = self.module.add_global(self.i64_type, None, &symbol);
        global.set_linkage(inkwell::module::Linkage::Internal);
        global.set_initializer(&self.i64_type.const_zero());
        let count = global.as_pointer_value();
        self.actor_counts.insert(actor_name.to_string(), count);
        count
    }

    /// Calls a runtime function that gives a negative status when it fails, and
    /// stops the program then. Gives the status.
    fn emit_actor_runtime_call(
        &mut self,
        name: &str,
        args: &[BasicValueEnum<'ctx>],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let types: Vec<_> = args.iter().map(|arg| arg.get_type().into()).collect();
        let runtime_fn = self.declare_runtime_func(name, self.i64_type.fn_type(&types, false));
        let values: Vec<_> = args.iter().map(|arg| (*arg).into()).collect();
        let status = self
            .builder
            .build_call(runtime_fn, &values, "actor_rt_status")
            .context("actor runtime call")?
            .try_as_basic_value()
            .basic()
            .ok_or_else(|| anyhow!("{name} gives no status"))?
            .into_int_value();
        let ok = self
            .builder
            .build_int_compare(
                IntPredicate::SGE,
                status,
                self.i64_type.const_zero(),
                "actor_rt_ok",
            )
            .context("actor runtime status")?;
        self.emit_integer_guard(ok, RuntimeFailure::ActorRuntime, func)?;
        Ok(status)
    }

    fn emit_hir_spawn(
        &mut self,
        actor_name: &str,
        actor_callable: &crate::types::CallableId,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        // The runtime gets a function pointer, never a name: it has nothing to
        // look up. The body was lowered to a real HIR function and predeclared
        // under the exact CallableId that the spawn node carries.
        let actor_sym = format!("__actor_{actor_name}");
        self.expect_frozen_function(*actor_callable, &actor_sym, None, self.unit_type_id())?;
        let actor_fn = self
            .hir_callable_funcs
            .get(&actor_callable.0)
            .copied()
            .ok_or_else(|| {
                anyhow!(
                    "actor entry `{actor_sym}` (CallableId {}) has no LLVM declaration",
                    actor_callable.0
                )
            })?;
        let running = self.actor_count_global(actor_name);
        if args.is_empty() {
            let entry = actor_fn.as_global_value().as_pointer_value();
            return self.emit_actor_runtime_call(
                "logicodex_spawn",
                &[entry.into(), running.into()],
                func,
            );
        }
        // One 64-bit word per argument, in a buffer that is only read during
        // the call: the runtime copies it before the actor starts.
        let words_ty = self.i64_type.array_type(args.len() as u32);
        let words =
            self.create_entry_alloca_typed(func, &format!("__ctx_{actor_name}"), words_ty.into());
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            values.push(self.emit_hir_expr(arg, func)?);
        }
        for (index, value) in values.into_iter().enumerate() {
            let slot = self.actor_word(words_ty, words, index)?;
            self.builder
                .build_store(slot, value)
                .context("store actor argument")?;
        }
        let types: Vec<_> = args.iter().map(|arg| arg.ty).collect();
        let wrapper = self.actor_wrapper(actor_name, actor_fn, words_ty, &types)?;
        let size = self.i64_type.const_int(8 * args.len() as u64, false);
        self.emit_actor_runtime_call(
            "logicodex_spawn_ctx",
            &[
                wrapper.as_global_value().as_pointer_value().into(),
                words.into(),
                size.into(),
                running.into(),
            ],
            func,
        )
    }

    fn actor_word(
        &self,
        words_ty: inkwell::types::ArrayType<'ctx>,
        words: PointerValue<'ctx>,
        index: usize,
    ) -> Result<PointerValue<'ctx>> {
        let zero = self.i64_type.const_zero();
        let index = self.i64_type.const_int(index as u64, false);
        unsafe {
            self.builder
                .build_in_bounds_gep(words_ty, words, &[zero, index], "actor_word")
                .context("actor argument address")
        }
    }

    /// Builds, once per actor, `__actor_<name>__ctx(words)`: it loads every
    /// argument in its own type and calls the actor.
    fn actor_wrapper(
        &mut self,
        actor_name: &str,
        actor_fn: FunctionValue<'ctx>,
        words_ty: inkwell::types::ArrayType<'ctx>,
        types: &[crate::types::TypeRef],
    ) -> Result<FunctionValue<'ctx>> {
        let symbol = format!("__actor_{actor_name}__ctx");
        if let Some(existing) = self.actor_wrappers.get(actor_name) {
            return Ok(*existing);
        }
        let resume = self.builder.get_insert_block();
        let ptr = self.context.i8_type().ptr_type(AddressSpace::default());
        let wrapper_ty = self.context.void_type().fn_type(&[ptr.into()], false);
        let wrapper = self.module.add_function(&symbol, wrapper_ty, None);
        self.actor_wrappers.insert(actor_name.to_string(), wrapper);
        let entry = self.context.append_basic_block(wrapper, "entry");
        self.builder.position_at_end(entry);
        let words = wrapper
            .get_nth_param(0)
            .ok_or_else(|| anyhow!("actor wrapper has no parameter"))?
            .into_pointer_value();
        let mut call_args: Vec<inkwell::values::BasicMetadataValueEnum<'ctx>> =
            Vec::with_capacity(types.len());
        for (index, ty) in types.iter().enumerate() {
            let slot = self.actor_word(words_ty, words, index)?;
            let word = self
                .builder
                .build_load(self.i64_type, slot, "actor_arg")
                .context("load actor argument")?
                .into_int_value();
            let narrowed = self.narrow_for_storage(word, *ty)?;
            call_args.push(self.bits_to_abi_value(narrowed, *ty)?.into());
        }
        self.builder
            .build_call(actor_fn, &call_args, "actor_call")
            .context("call actor from its wrapper")?;
        self.builder
            .build_return(None)
            .context("actor wrapper return")?;
        if let Some(block) = resume {
            self.builder.position_at_end(block);
        }
        Ok(wrapper)
    }

    /// `join` waits until no actor of this name runs. With none it is done at once.
    fn emit_hir_join(
        &mut self,
        actor_name: &str,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let running = self.actor_count_global(actor_name);
        self.emit_actor_runtime_call("logicodex_join", &[running.into()], func)
    }

    /// The runtime gives the address of the channel as the handle.
    fn emit_hir_channel_create(
        &mut self,
        capacity: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let capacity = self.emit_hir_expr(capacity, func)?;
        self.emit_actor_runtime_call("logicodex_channel_create", &[capacity.into()], func)
    }

    fn emit_hir_channel_send(
        &mut self,
        channel: &crate::hir::HirExpr,
        value: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let handle = self.emit_hir_expr(channel, func)?;
        let value = self.emit_hir_expr(value, func)?;
        self.emit_actor_runtime_call(
            "logicodex_channel_send",
            &[handle.into(), value.into()],
            func,
        )
    }

    fn emit_hir_channel_recv(
        &mut self,
        channel: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let handle = self.emit_hir_expr(channel, func)?;
        // Always in the entry block: a `while` condition is emitted before its loop.
        let out_slot = self.create_entry_alloca(func, "recv_out");
        self.emit_actor_runtime_call(
            "logicodex_channel_recv",
            &[handle.into(), out_slot.into()],
            func,
        )?;
        Ok(self
            .builder
            .build_load(self.i64_type, out_slot, "recv_value")
            .context("load recv value")?
            .into_int_value())
    }

    fn emit_hir_channel_try_send(
        &mut self,
        channel_name: &str,
        value: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let send_fn = self.declare_runtime_func(
            "logicodex_channel_try_send",
            self.i64_type.fn_type(
                &[
                    self.context
                        .i8_type()
                        .ptr_type(AddressSpace::default())
                        .into(),
                    self.i64_type.into(),
                ],
                false,
            ),
        );
        let val = self.emit_hir_expr(value, func)?;
        let name_ptr = self
            .builder
            .build_global_string_ptr(channel_name, "trysend_channel_name")
            .context("trysend channel name")?
            .as_pointer_value();
        let call_site = self
            .builder
            .build_call(send_fn, &[name_ptr.into(), val.into()], "trysend_call")
            .context("trysend call")?;
        match call_site.try_as_basic_value().basic() {
            Some(val) => match val {
                BasicValueEnum::IntValue(iv) => Ok(iv),
                _ => Ok(self.i64_type.const_int(1, false)), // default: true (success)
            },
            None => Ok(self.i64_type.const_int(1, false)),
        }
    }

    fn emit_hir_channel_try_recv(&mut self, channel_name: &str) -> Result<IntValue<'ctx>> {
        let recv_fn = self.declare_runtime_func(
            "logicodex_channel_try_recv",
            self.i64_type.fn_type(
                &[self
                    .context
                    .i8_type()
                    .ptr_type(AddressSpace::default())
                    .into()],
                false,
            ),
        );
        let name_ptr = self
            .builder
            .build_global_string_ptr(channel_name, "tryrecv_channel_name")
            .context("tryrecv channel name")?
            .as_pointer_value();
        let call_site = self
            .builder
            .build_call(recv_fn, &[name_ptr.into()], "tryrecv_call")
            .context("tryrecv call")?;
        match call_site.try_as_basic_value().basic() {
            Some(val) => match val {
                BasicValueEnum::IntValue(iv) => Ok(iv),
                _ => Ok(self.i64_type.const_int(0, false)), // default: 0 (None)
            },
            None => Ok(self.i64_type.const_int(0, false)),
        }
    }

    fn emit_hir_yield(&mut self) -> Result<IntValue<'ctx>> {
        let yield_fn =
            self.declare_runtime_func("logicodex_yield", self.i64_type.fn_type(&[], false));
        let call_site = self
            .builder
            .build_call(yield_fn, &[], "yield_call")
            .context("yield call")?;
        match call_site.try_as_basic_value().basic() {
            Some(val) => match val {
                BasicValueEnum::IntValue(iv) => Ok(iv),
                _ => Ok(self.i64_type.const_int(0, false)),
            },
            None => Ok(self.i64_type.const_int(0, false)),
        }
    }

    fn emit_hir_sleep(
        &mut self,
        duration_ms: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let sleep_fn = self.declare_runtime_func(
            "logicodex_sleep",
            self.i64_type.fn_type(&[self.i64_type.into()], false),
        );
        let dur = self.emit_hir_expr(duration_ms, func)?;
        let call_site = self
            .builder
            .build_call(sleep_fn, &[dur.into()], "sleep_call")
            .context("sleep call")?;
        match call_site.try_as_basic_value().basic() {
            Some(val) => match val {
                BasicValueEnum::IntValue(iv) => Ok(iv),
                _ => Ok(self.i64_type.const_int(0, false)),
            },
            None => Ok(self.i64_type.const_int(0, false)),
        }
    }

    fn emit_hir_channel_timeout_recv(
        &mut self,
        channel_name: &str,
        timeout_ms: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let recv_fn = self.declare_runtime_func(
            "logicodex_timeout_recv",
            self.i64_type.fn_type(
                &[
                    self.context
                        .i8_type()
                        .ptr_type(AddressSpace::default())
                        .into(),
                    self.i64_type.into(),
                ],
                false,
            ),
        );
        let to = self.emit_hir_expr(timeout_ms, func)?;
        let name_ptr = self
            .builder
            .build_global_string_ptr(channel_name, "torecv_channel_name")
            .context("torecv channel name")?
            .as_pointer_value();
        let call_site = self
            .builder
            .build_call(recv_fn, &[name_ptr.into(), to.into()], "torecv_call")
            .context("timeout_recv call")?;
        match call_site.try_as_basic_value().basic() {
            Some(val) => match val {
                BasicValueEnum::IntValue(iv) => Ok(iv),
                _ => Ok(self.i64_type.const_int(0, false)),
            },
            None => Ok(self.i64_type.const_int(0, false)),
        }
    }
}
