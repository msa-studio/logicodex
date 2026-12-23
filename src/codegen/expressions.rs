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
            HirExprKind::ResultOk { value } => self.emit_hir_result_ok(value, func),
            HirExprKind::ResultErr { value } => self.emit_hir_result_err(value, func),
            HirExprKind::OptionSome { value } => self.emit_hir_option_some(value, func),
            HirExprKind::OptionNone => Ok(self.i64_type.const_int(0, false)),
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
            HirExprKind::Join { actor_name } => self.emit_hir_join(actor_name),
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
            HirExprKind::ArrayLiteral { .. } => Err(anyhow!(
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
        let loaded = if self.hw_zone_depth > 0 {
            self.emit_mmio_volatile_read(storage_ty, ptr, &name)?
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
            && [left, right]
                .iter()
                .any(|e| self.text_capacity_of(e.ty.id).is_some())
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

    fn emit_hir_result_ok(
        &mut self,
        value: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let payload = self.emit_hir_expr(value, func)?;
        let one = self.i64_type.const_int(1, false);
        let shifted = self
            .builder
            .build_left_shift(payload, one, "result_ok_payload")
            .context("result ok payload shift")?;
        let encoded = self
            .builder
            .build_or(shifted, one, "result_ok_tagged")
            .context("result ok tag")?;
        Ok(encoded)
    }

    fn emit_hir_result_err(
        &mut self,
        value: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let payload = self.emit_hir_expr(value, func)?;
        let one = self.i64_type.const_int(1, false);
        let encoded = self
            .builder
            .build_left_shift(payload, one, "result_err_tagged")
            .context("result err payload shift")?;
        Ok(encoded)
    }

    fn emit_hir_option_some(
        &mut self,
        value: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let payload = self.emit_hir_expr(value, func)?;
        let one = self.i64_type.const_int(1, false);
        let shifted = self
            .builder
            .build_left_shift(payload, one, "option_some_payload")
            .context("option some payload shift")?;
        let encoded = self
            .builder
            .build_or(shifted, one, "option_some_tagged")
            .context("option some tag")?;
        Ok(encoded)
    }

    fn emit_hir_field(
        &mut self,
        base: &crate::hir::HirExpr,
        field_index: &usize,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let base_val = self.emit_hir_expr(base, func)?;
        let layout = match self.types.as_ref() {
            Some(t) => match t.resolve(base.ty.id) {
                crate::types::TypeKind::Struct(lid) => t.get_struct_layout(*lid).cloned(),
                _ => None,
            },
            None => None,
        };
        let layout = match layout {
            Some(l) => l,
            None => {
                return Err(anyhow!(
                    "unsupported codegen path: field access requires a resolved struct layout"
                ));
            }
        };
        let mut field_llvm: Vec<BasicTypeEnum<'ctx>> = Vec::with_capacity(layout.fields.len());
        for f in &layout.fields {
            field_llvm.push(self.aggregate_field_llvm(crate::types::TypeRef { id: f.ty })?);
        }
        let struct_type = self.context.struct_type(&field_llvm, false);
        let field_ty = field_llvm
            .get(*field_index)
            .copied()
            .unwrap_or_else(|| self.i64_type.into());
        let ptr = self
            .builder
            .build_int_to_ptr(
                base_val,
                struct_type.ptr_type(AddressSpace::default()),
                "field_base_ptr",
            )
            .context("field base int->ptr")?;
        let field_ptr = unsafe {
            self.builder
                .build_struct_gep(struct_type, ptr, *field_index as u32, "field_ptr")
                .context("field gep")?
        };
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
        // and the transitional Option/Result ABI casts are bit-identical.
        let value = self.emit_hir_expr(expr, func)?;
        if self.float_primitive(expr.ty).is_some() || self.float_primitive(*target).is_some() {
            return self.emit_float_cast(value, expr.ty, *target);
        }
        self.wrap_to_width(value, *target)
    }

    fn emit_hir_spawn(
        &mut self,
        actor_name: &str,
        actor_callable: &crate::types::CallableId,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        // ABI-1: logicodex_spawn takes a *function pointer* (not a name),
        // so the runtime can pthread_create it directly with no name
        // lookup/table — minimal C, smallest attack surface (zero-trust).
        // Signature: logicodex_spawn(i8* entry) -> i64.
        //   return >= 0 : success (provenance: C-runtime / OS)
        //   return <  0 : failure, origin encoded for the future
        //                 error-code system (C-runtime vs OS vs semantic).
        let i8ptr = self.context.i8_type().ptr_type(AddressSpace::default());
        let spawn_fn = self.declare_runtime_func(
            "logicodex_spawn",
            self.i64_type.fn_type(&[i8ptr.into()], false),
        );
        // Route to the actor's lowered function by the exact CallableId
        // the spawn node carries and take its address. The body was
        // lowered to a real HIR function and predeclared under that id.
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
        // B.1b capture: an actor with arguments captures channel
        // handle(s). We build a ctx buffer holding the i64 handles, a
        // small ctx-unpacking wrapper `__actor_<name>__ctx(i8* ctx)`
        // that loads them and calls the real actor, and dispatch via
        // logicodex_spawn_ctx(wrapper, ctx). An actor with no arguments
        // keeps the old niladic logicodex_spawn(entry) path.
        let call_site = if args.is_empty() {
            let entry_ptr = actor_fn.as_global_value().as_pointer_value();
            let entry_i8 = self
                .builder
                .build_bit_cast(entry_ptr, i8ptr, "actor_entry_i8")
                .context("bitcast actor entry to i8*")?;
            self.builder
                .build_call(spawn_fn, &[entry_i8.into()], "spawn_call")
                .context("spawn call")?
        } else {
            self.emit_spawn_ctx_call(actor_name, actor_fn, args, i8ptr, func)?
        };
        let handle = match call_site.try_as_basic_value().basic() {
            Some(BasicValueEnum::IntValue(iv)) => iv,
            _ => self.i64_type.const_int(0, false),
        };
        // ABI-1 join-by-handle: store the spawn handle in a
        // compiler-managed per-actor slot so a later JOIN can load it.
        // The mapping actor-name -> handle lives here in codegen; the C
        // runtime never sees a name. Reuse one slot per actor name.
        let slot = match self.actor_handles.get(actor_name) {
            Some(ptr) => *ptr,
            None => {
                let ptr = self
                    .builder
                    .build_alloca(self.i64_type, &format!("__handle_{actor_name}"))
                    .context("alloc actor handle slot")?;
                self.actor_handles.insert(actor_name.to_string(), ptr);
                ptr
            }
        };
        self.builder
            .build_store(slot, handle)
            .context("store actor handle")?;
        Ok(handle)
    }

    fn emit_spawn_ctx_call(
        &mut self,
        actor_name: &str,
        actor_fn: FunctionValue<'ctx>,
        args: &[crate::hir::HirExpr],
        i8ptr: inkwell::types::PointerType<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<inkwell::values::CallSiteValue<'ctx>> {
        // Evaluate each captured handle argument (i64) in the
        // CURRENT block (main's scope), before we move the builder.
        let mut handle_vals: Vec<IntValue<'ctx>> = Vec::with_capacity(args.len());
        for arg in args {
            // emit_hir_expr returns the i64 channel handle directly.
            let hv = self.emit_hir_expr(arg, func)?;
            handle_vals.push(hv);
        }
        let n = handle_vals.len() as u32;
        // ctx type: an array of i64 handles. Allocate it in main's
        // frame and fill it with the evaluated handles.
        let arr_ty = self.i64_type.array_type(n);
        let ctx_alloca = self
            .builder
            .build_alloca(arr_ty, &format!("__ctx_{actor_name}"))
            .context("alloc actor ctx")?;
        let i64_zero = self.i64_type.const_int(0, false);
        for (i, hv) in handle_vals.iter().enumerate() {
            let idx = self.i64_type.const_int(i as u64, false);
            let slot = unsafe {
                self.builder
                    .build_in_bounds_gep(arr_ty, ctx_alloca, &[i64_zero, idx], "ctx_slot")
                    .context("ctx gep")?
            };
            self.builder
                .build_store(slot, *hv)
                .context("store captured handle into ctx")?;
        }
        // Build (once per actor) the ctx-unpacking wrapper.
        let wrapper_sym = format!("__actor_{actor_name}__ctx");
        let wrapper_fn = match self.module.get_function(&wrapper_sym) {
            Some(f) => f,
            None => {
                let saved_block = self.builder.get_insert_block();
                let wrapper_ty = self.context.void_type().fn_type(&[i8ptr.into()], false);
                let wf = self.module.add_function(&wrapper_sym, wrapper_ty, None);
                let wentry = self.context.append_basic_block(wf, "entry");
                self.builder.position_at_end(wentry);
                // ctx i8* -> array pointer
                let ctx_param = wf.get_nth_param(0).unwrap().into_pointer_value();
                let arr_ptr = self
                    .builder
                    .build_bit_cast(
                        ctx_param,
                        arr_ty.ptr_type(AddressSpace::default()),
                        "ctx_as_arr",
                    )
                    .context("bitcast ctx to array ptr")?
                    .into_pointer_value();
                // Load each handle and pass to the real actor fn.
                let mut call_args: Vec<inkwell::values::BasicMetadataValueEnum<'ctx>> =
                    Vec::with_capacity(n as usize);
                let wzero = self.i64_type.const_int(0, false);
                for i in 0..n {
                    let widx = self.i64_type.const_int(i as u64, false);
                    let slot = unsafe {
                        self.builder
                            .build_in_bounds_gep(arr_ty, arr_ptr, &[wzero, widx], "wctx_slot")
                            .context("wrapper ctx gep")?
                    };
                    let hv = self
                        .builder
                        .build_load(self.i64_type, slot, "wctx_handle")
                        .context("load captured handle")?;
                    call_args.push(hv.into());
                }
                self.builder
                    .build_call(actor_fn, &call_args, "actor_call")
                    .context("call real actor from wrapper")?;
                self.builder
                    .build_return(None)
                    .context("wrapper ret void")?;
                // Restore builder to main's block.
                if let Some(b) = saved_block {
                    self.builder.position_at_end(b);
                }
                wf
            }
        };
        // spawn_ctx(wrapper, ctx)
        let spawn_ctx_fn = self.declare_runtime_func(
            "logicodex_spawn_ctx",
            self.i64_type.fn_type(&[i8ptr.into(), i8ptr.into()], false),
        );
        let wrapper_i8 = self
            .builder
            .build_bit_cast(
                wrapper_fn.as_global_value().as_pointer_value(),
                i8ptr,
                "wrapper_i8",
            )
            .context("bitcast wrapper to i8*")?;
        let ctx_i8 = self
            .builder
            .build_bit_cast(ctx_alloca, i8ptr, "ctx_i8")
            .context("bitcast ctx to i8*")?;
        let call_site = self
            .builder
            .build_call(
                spawn_ctx_fn,
                &[wrapper_i8.into(), ctx_i8.into()],
                "spawn_ctx_call",
            )
            .context("spawn_ctx call")?;
        Ok(call_site)
    }

    fn emit_hir_join(&mut self, actor_name: &str) -> Result<IntValue<'ctx>> {
        // handle stored by the matching SPAWN from the compiler-managed
        // per-actor slot. The C runtime is given a plain handle, never a
        // name (zero-trust: no name lookup/table in C).
        let join_fn = self.declare_runtime_func(
            "logicodex_join",
            self.i64_type.fn_type(&[self.i64_type.into()], false),
        );
        // If no SPAWN preceded this JOIN, there is no slot. Pass handle 0
        // so the runtime returns INVALID_HANDLE — an honest failure with
        // provenance, never UB.
        let handle = match self.actor_handles.get(actor_name) {
            Some(slot) => self
                .builder
                .build_load(self.i64_type, *slot, "actor_handle")
                .context("load actor handle")?
                .into_int_value(),
            None => self.i64_type.const_int(0, false),
        };
        let call_site = self
            .builder
            .build_call(join_fn, &[handle.into()], "join_call")
            .context("join call")?;
        match call_site.try_as_basic_value().basic() {
            Some(BasicValueEnum::IntValue(iv)) => Ok(iv),
            _ => Ok(self.i64_type.const_int(0, false)),
        }
    }

    fn emit_hir_channel_create(
        &mut self,
        capacity: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        // ABI-1: logicodex_channel_create(i64 capacity) -> i64 handle.
        // The handle is an opaque value (a malloc'd channel struct
        // pointer, cast to i64 by the runtime). It flows into an ordinary
        // variable via BINA; send/recv later load it as a plain handle.
        let create_fn = self.declare_runtime_func(
            "logicodex_channel_create",
            self.i64_type.fn_type(&[self.i64_type.into()], false),
        );
        let cap = self.emit_hir_expr(capacity, func)?;
        let call_site = self
            .builder
            .build_call(create_fn, &[cap.into()], "channel_create_call")
            .context("channel create call")?;
        match call_site.try_as_basic_value().basic() {
            Some(BasicValueEnum::IntValue(iv)) => Ok(iv),
            _ => Ok(self.i64_type.const_int(0, false)),
        }
    }

    fn emit_hir_channel_send(
        &mut self,
        channel: &crate::hir::HirExpr,
        value: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        // ABI-1 by-handle: logicodex_channel_send(i64 handle, i64 value)
        // -> i64 status. Evaluate the channel expr to its handle; the
        // runtime never sees a name.
        let send_fn = self.declare_runtime_func(
            "logicodex_channel_send",
            self.i64_type
                .fn_type(&[self.i64_type.into(), self.i64_type.into()], false),
        );
        let handle = self.emit_hir_expr(channel, func)?;
        let val = self.emit_hir_expr(value, func)?;
        let call_site = self
            .builder
            .build_call(send_fn, &[handle.into(), val.into()], "send_call")
            .context("send call")?;
        match call_site.try_as_basic_value().basic() {
            Some(BasicValueEnum::IntValue(iv)) => Ok(iv),
            _ => Ok(self.i64_type.const_int(0, false)),
        }
    }

    fn emit_hir_channel_recv(
        &mut self,
        channel: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        // ABI-1 by-handle: logicodex_channel_recv(i64 handle, i64* out)
        // -> i64 status. The received value is written to a stack slot
        // and loaded back; we return the value (B.1 keeps it simple).
        let recv_fn = self.declare_runtime_func(
            "logicodex_channel_recv",
            self.i64_type.fn_type(
                &[
                    self.i64_type.into(),
                    self.i64_type.ptr_type(AddressSpace::default()).into(),
                ],
                false,
            ),
        );
        let handle = self.emit_hir_expr(channel, func)?;
        // Always in the entry block: a `while` condition is emitted before its loop.
        let out_slot = self.create_entry_alloca(func, "recv_out");
        self.builder
            .build_call(recv_fn, &[handle.into(), out_slot.into()], "recv_call")
            .context("recv call")?;
        let out = self
            .builder
            .build_load(self.i64_type, out_slot, "recv_value")
            .context("load recv value")?
            .into_int_value();
        Ok(out)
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
