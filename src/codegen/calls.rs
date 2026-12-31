//! Lowers HIR call expressions to LLVM calls. Boundary: callee resolution only; declarations live in abi and functions.
use super::aggregates::contains_call;
use super::*;
use crate::hir::exchange_callable;

enum PendingPart<'ctx> {
    Array(super::aggregates::ArrayPart<'ctx>),
    Text(super::text::TextRead<'ctx>),
}

impl<'ctx> LlvmCompiler<'ctx> {
    pub(super) fn emit_hir_call(
        &mut self,
        callee: crate::types::CallableId,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        use crate::hir::HirCallableKind;

        // Resolve the callee by its exact frozen CallableId. The language
        // id-space is independent of the FFI registry, and the registry is
        // never consulted as a semantic fallback here.
        let signature = self
            .callable_signatures
            .get(&callee)
            .cloned()
            .ok_or_else(|| {
                anyhow!(
                    "HIR call: frozen callable metadata missing at LLVM entry for CallableId {}",
                    callee.0
                )
            })?;
        let ret_ty = crate::types::TypeRef {
            id: signature.return_type,
        };
        let builtin = signature.kind == HirCallableKind::Builtin;
        let name = Some(signature.name.clone());

        // Builtin: `print` lowers to a Call here — route to the runtime print fn.
        if builtin && name.as_deref() == Some("print") {
            let mut last = self.i64_type.const_int(0, false);
            for arg in args {
                if let Some(len) = self.emit_print_text(arg, func)? {
                    last = len;
                    continue;
                }
                let val = self.emit_hir_expr(arg, func)?;
                let print_fn = match self.types.as_ref().map(|t| t.resolve(arg.ty.id)) {
                    Some(TypeKind::Primitive(PrimitiveType::U64)) => self.declare_runtime_func(
                        "logicodex_print_u64",
                        self.context
                            .void_type()
                            .fn_type(&[self.i64_type.into()], false),
                    ),
                    _ => self.print_fn,
                };
                self.builder
                    .build_call(print_fn, &[val.into()], "printtmp")
                    .context("failed to build print call")?;
                last = val;
            }
            return Ok(last);
        }

        if let Some((_, swap)) = exchange_callable(&signature.name).filter(|_| builtin) {
            return self.emit_hir_exchange(swap, args, func);
        }

        if builtin {
            if let Some(value) = self.emit_text_intrinsic(signature.name.as_str(), args, func)? {
                return Ok(value);
            }
        }
        if builtin {
            if let Some(value) = self.emit_io_intrinsic(signature.name.as_str(), args, func)? {
                return Ok(value);
            }
        }

        // Runtime ABI builtins (std/runtime profile), provided by the linked
        // runtime assembly: logicodex_sleep(ms:i64)->i64 (nanosleep) and
        // logicodex_yield()->i64 (sched_yield). Declared on demand, called direct.
        if builtin && name.as_deref() == Some("logicodex_sleep") {
            let sleep_fn = self.declare_runtime_func(
                "logicodex_sleep",
                self.i64_type.fn_type(&[self.i64_type.into()], false),
            );
            let arg_val = if let Some(a) = args.first() {
                self.emit_hir_expr(a, func)?
            } else {
                return Err(anyhow!(
                    "unsupported codegen path: logicodex_sleep requires one duration argument"
                ));
            };
            let call_site = self
                .builder
                .build_call(sleep_fn, &[arg_val.into()], "sleep_call")
                .context("failed to build logicodex_sleep call")?;
            return match call_site.try_as_basic_value().basic() {
                Some(BasicValueEnum::IntValue(iv)) => Ok(iv),
                _ => Ok(self.i64_type.const_int(0, false)),
            };
        }
        if builtin && name.as_deref() == Some("logicodex_yield") {
            let yield_fn =
                self.declare_runtime_func("logicodex_yield", self.i64_type.fn_type(&[], false));
            let call_site = self
                .builder
                .build_call(yield_fn, &[], "yield_call")
                .context("failed to build logicodex_yield call")?;
            return match call_site.try_as_basic_value().basic() {
                Some(BasicValueEnum::IntValue(iv)) => Ok(iv),
                _ => Ok(self.i64_type.const_int(0, false)),
            };
        }

        // Struct constructor routing is authorized by the frozen callable kind.
        if signature.kind == HirCallableKind::Constructor {
            return self.emit_hir_struct_constructor(&signature.name, args, func);
        }

        // Resolve the LLVM function declared for this exact frozen identity
        // (user functions and user externs are predeclared before any body).
        let llvm_func = *self.hir_callable_funcs.get(&callee.0).ok_or_else(|| {
            anyhow!(
                "HIR call: frozen callee '{}' (CallableId {}, kind {:?}) has no LLVM declaration",
                signature.name,
                callee.0,
                signature.kind
            )
        })?;

        self.emit_resolved_call(
            signature.name.as_str(),
            &signature.params,
            &signature.param_modes,
            ret_ty,
            CallTarget::Direct(llvm_func),
            args,
            func,
        )
    }

    /// A function named as a value: the address of its LLVM function, as the
    /// i64 working value.
    pub(super) fn emit_hir_function_ref(
        &mut self,
        callable: crate::types::CallableId,
    ) -> Result<IntValue<'ctx>> {
        let function = self.hir_callable_funcs.get(&callable.0).copied();
        let function = function
            .ok_or_else(|| anyhow!("function reference: {} is not declared", callable.0))?;
        self.builder
            .build_ptr_to_int(
                function.as_global_value().as_pointer_value(),
                self.i64_type,
                "fn_ref",
            )
            .context("function reference address")
    }

    /// A call through a function-reference value: the callee runs first, then
    /// the arguments, then the indirect call with the ABI of its type.
    pub(super) fn emit_hir_call_ref(
        &mut self,
        callee: &crate::hir::HirExpr,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let (params, ret) = {
            let types = self
                .types
                .as_ref()
                .ok_or_else(|| anyhow!("function reference call: TypeRegistry not attached"))?;
            match types.resolve(callee.ty.id) {
                TypeKind::FunctionRef {
                    params,
                    return_type,
                } => (params.clone(), *return_type),
                _ => {
                    return Err(anyhow!(
                        "call through a value that is not a function reference reached LLVM lowering; the semantic gate rejects it"
                    ))
                }
            }
        };
        let address = self.emit_hir_expr(callee, func)?;
        let pointer = self
            .builder
            .build_int_to_ptr(
                address,
                self.i64_type.ptr_type(AddressSpace::default()),
                "fn_ref_ptr",
            )
            .context("function reference to pointer")?;
        let ids: Vec<TypeId> = params.iter().map(|(_, ty)| *ty).collect();
        let modes: Vec<crate::ast::ParamMode> = params
            .iter()
            .map(|(mode, _)| crate::hir::param_mode(*mode))
            .collect();
        let ret_ty = crate::types::TypeRef { id: ret };
        let fn_type = self.llvm_function_type(&ids, &modes, ret_ty)?;
        self.emit_resolved_call(
            "fn_ref",
            &ids,
            &modes,
            ret_ty,
            CallTarget::Indirect(pointer, fn_type),
            args,
            func,
        )
    }

    /// Arguments, hidden destinations and result of a call whose callee and
    /// signature are known; shared by direct and indirect calls.
    fn emit_resolved_call(
        &mut self,
        name: &str,
        params: &[TypeId],
        param_modes: &[crate::ast::ParamMode],
        ret_ty: crate::types::TypeRef,
        target: CallTarget<'ctx>,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let fn_type = target.fn_type();
        let name = Some(name.to_string());
        // Struct-return ABI: if the callee returns a struct, allocate the result
        // buffer in the caller frame and pass it as the hidden sret argument.
        let sret_buf = match self.resolve_struct_llvm(ret_ty)? {
            Some(st) => Some(self.create_entry_alloca_typed(func, "sret_buf", st.into())),
            None => None,
        };

        // LG-001: an array-returning callee takes a hidden destination first.
        let array_ret = match self.array_llvm_type(ret_ty)? {
            Some(array_ty) => Some((
                self.create_entry_alloca_typed(func, "array_ret_buf", array_ty.into()),
                array_ty,
            )),
            None => None,
        };

        // Evaluate arguments and emit the call.
        let mut llvm_args: Vec<BasicValueEnum<'ctx>> = Vec::new();
        if let Some(buf) = sret_buf {
            llvm_args.push(buf.into());
        }
        if let Some((buf, _)) = array_ret {
            llvm_args.push(buf.into());
        }
        // Length words of text views, filled in after every argument ran.
        let mut text_lengths = Vec::new();
        // Parts, checked and formed after every argument ran, left to right.
        let mut parts = Vec::new();
        for (idx, arg) in args.iter().enumerate() {
            let mode = param_modes
                .get(idx)
                .copied()
                .unwrap_or(crate::ast::ParamMode::Let);
            if mode == crate::ast::ParamMode::Inout
                && !params.get(idx).is_some_and(|id| self.is_view_type(*id))
            {
                // Pass the caller's own alloca; semantic_gate guarantees a whole local.
                let crate::hir::HirExprKind::Local(local) = &arg.kind else {
                    return Err(anyhow!(
                        "[InoutArgumentNotLocal] inout argument to '{}' is not a whole local at LLVM entry",
                        name.as_deref().unwrap_or("call")
                    ));
                };
                llvm_args.push(self.local_ptr(local.0)?.into());
                continue;
            }
            // `UBAH STR[]`: the caller's text storage and its capacity.
            if mode == crate::ast::ParamMode::Inout
                && params.get(idx).is_some_and(|id| self.is_text_view(*id))
            {
                let (data, _, capacity) = self.text_value("UBAH STR[]", args, idx, func)?;
                llvm_args.push(data.into());
                llvm_args.push(capacity.into());
                continue;
            }
            // A view is the caller's own storage and its length: no copy, so
            // nothing is held across later arguments.
            if matches!(arg.kind, crate::hir::HirExprKind::Part { .. }) {
                let part = if params.get(idx).is_some_and(|id| self.is_text_view(*id)) {
                    let text = self.text_read(arg, func)?;
                    PendingPart::Text(text.ok_or_else(|| anyhow!("part is not a text"))?)
                } else {
                    PendingPart::Array(self.emit_array_part(arg, func)?)
                };
                parts.push((llvm_args.len(), part));
                let pointer = self.context.ptr_type(AddressSpace::default());
                llvm_args.push(pointer.const_null().into());
                llvm_args.push(self.i64_type.const_zero().into());
                continue;
            }
            if params.get(idx).is_some_and(|id| self.is_text_view(*id)) {
                let (data, text) = self.emit_text_view_argument(arg, func)?;
                llvm_args.push(data.into());
                text_lengths.push((llvm_args.len(), text));
                llvm_args.push(self.i64_type.const_zero().into());
                continue;
            }
            if params.get(idx).is_some_and(|id| self.is_view_type(*id)) {
                let (data, len) = self.emit_view_argument(arg, func)?;
                llvm_args.push(data.into());
                llvm_args.push(len.into());
                continue;
            }
            let call_follows = args[idx + 1..].iter().any(contains_call);
            if let Some(array_ty) = params
                .get(idx)
                .map(|param| crate::types::TypeRef { id: *param })
                .map(|param| self.array_llvm_type(param))
                .transpose()?
                .flatten()
            {
                // LG-001: pass a pointer to the caller's own storage; the callee copies.
                let address = self.emit_hir_expr(arg, func)?;
                let param = crate::types::TypeRef { id: params[idx] };
                let address = self.hold_operand(arg, address, param, call_follows, func)?;
                llvm_args.push(self.int_to_array_ptr(address, array_ty)?.into());
                continue;
            }
            // Owned text parameters are passed as a fresh by-value copy.
            let val = match params
                .get(idx)
                .and_then(|param| self.text_capacity_of(*param))
            {
                Some(capacity) => self.emit_text_temp(capacity, arg, func)?,
                None => {
                    let value = self.emit_hir_expr(arg, func)?;
                    match params.get(idx) {
                        Some(&id) => self.hold_operand(
                            arg,
                            value,
                            crate::types::TypeRef { id },
                            call_follows,
                            func,
                        )?,
                        None => value,
                    }
                }
            };
            // Narrow the i64 working value to the callee's real parameter width.
            let val = match (val, fn_type.get_param_types().get(llvm_args.len()).copied()) {
                (value, Some(inkwell::types::BasicMetadataTypeEnum::IntType(param_ty)))
                    if value.get_type().get_bit_width() > param_ty.get_bit_width() =>
                {
                    if param_ty.get_bit_width() == 1 {
                        // `Bool` parameter (F-BOOL-001): compare-ne-zero, not truncate.
                        self.builder
                            .build_int_compare(
                                IntPredicate::NE,
                                value,
                                value.get_type().const_zero(),
                                "arg_bool",
                            )
                            .context("call argument bool narrow")?
                    } else {
                        self.builder
                            .build_int_truncate(value, param_ty, "arg_trunc")
                            .context("call argument truncate")?
                    }
                }
                (value, _) => value,
            };
            let val: BasicValueEnum<'ctx> =
                match fn_type.get_param_types().get(llvm_args.len()).copied() {
                    Some(inkwell::types::BasicMetadataTypeEnum::FloatType(float_ty)) => {
                        let prim = if float_ty == self.context.f32_type() {
                            PrimitiveType::F32
                        } else {
                            PrimitiveType::F64
                        };
                        self.working_to_float(val, prim)?.into()
                    }
                    _ => val.into(),
                };
            llvm_args.push(val);
        }
        for (slot, text) in text_lengths {
            llvm_args[slot] = self.read_text_len(text)?.into();
        }
        for (slot, part) in parts {
            let (data, len) = match part {
                PendingPart::Array(part) => self.form_array_part(part, func)?,
                PendingPart::Text(text) => {
                    let text = self.form_text(text, func)?;
                    (self.read_text_bytes(text)?, self.read_text_len(text)?)
                }
            };
            llvm_args[slot] = data.into();
            llvm_args[slot + 1] = len.into();
        }
        let label = name.as_deref().unwrap_or("call");
        let call_args = llvm_args
            .iter()
            .map(|a| (*a).into())
            .collect::<Vec<inkwell::values::BasicMetadataValueEnum>>();
        let call_site = match target {
            CallTarget::Direct(llvm_func) => {
                self.builder
                    .build_call(llvm_func, &call_args, &format!("call_{}", label))
            }
            CallTarget::Indirect(pointer, fn_type) => self.builder.build_indirect_call(
                fn_type,
                pointer,
                &call_args,
                &format!("call_{}", label),
            ),
        }
        .with_context(|| format!("failed to build call to '{}'", label))?;

        if let Some((buf, _)) = array_ret {
            return self
                .builder
                .build_ptr_to_int(buf, self.i64_type, "array_ret_addr")
                .context("array return address");
        }
        match call_site.try_as_basic_value().basic() {
            Some(BasicValueEnum::IntValue(iv)) => {
                let widened = self.widen_from_storage(iv, ret_ty)?;
                self.wrap_to_width(widened, ret_ty)
            }
            Some(BasicValueEnum::FloatValue(fv)) => self.float_abi_to_working(fv),
            _ => Ok(self.i64_type.const_int(0, false)),
        }
    }
}

/// The callee of a resolved call.
enum CallTarget<'ctx> {
    Direct(FunctionValue<'ctx>),
    Indirect(PointerValue<'ctx>, inkwell::types::FunctionType<'ctx>),
}

impl<'ctx> CallTarget<'ctx> {
    fn fn_type(&self) -> inkwell::types::FunctionType<'ctx> {
        match self {
            CallTarget::Direct(function) => function.get_type(),
            CallTarget::Indirect(_, fn_type) => *fn_type,
        }
    }
}
