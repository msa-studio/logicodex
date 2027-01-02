//! Declares and emits HIR functions, extern functions and the native entry wrapper. Extension point: predeclare_callables for new callable kinds.
use super::*;

impl<'ctx> LlvmCompiler<'ctx> {
    /// Fail-closed defensive check that the frozen signature indexed by a
    /// carried CallableId is the expected Function of the expected name and
    /// shape. `semantic_gate` has already enforced this; codegen only refuses
    /// to emit if the invariant is broken.
    pub(super) fn expect_frozen_function(
        &self,
        callable: crate::types::CallableId,
        name: &str,
        params: Option<&[TypeId]>,
        return_type: TypeId,
    ) -> Result<()> {
        let matches = self
            .callable_signatures
            .get(&callable)
            .is_some_and(|signature| {
                signature.callable == callable
                    && signature.kind == crate::hir::HirCallableKind::Function
                    && signature.name == name
                    && params.is_none_or(|params| signature.params == params)
                    && signature.return_type == return_type
                    && !signature.is_variadic
            });
        if matches {
            Ok(())
        } else {
            Err(anyhow!(
                "[CallableMetadataIntegrity] `{name}`: frozen metadata for exact CallableId {} \
                 is missing or inconsistent at LLVM entry",
                callable.0
            ))
        }
    }

    /// Declare a HIR function's LLVM signature and bind it to the exact frozen
    /// CallableId it carries, so forward and recursive calls resolve before
    /// any body is emitted.
    pub(super) fn declare_hir_function(
        &mut self,
        function: &crate::hir::HirFunction,
    ) -> Result<FunctionValue<'ctx>> {
        let callable = function.callable;
        let params: Vec<TypeId> = function.params.iter().map(|param| param.ty.id).collect();
        self.expect_frozen_function(
            callable,
            &function.name,
            Some(&params),
            function.return_type.id,
        )?;
        if let Some(func) = self.hir_callable_funcs.get(&callable.0) {
            return Ok(*func);
        }

        let modes: Vec<crate::ast::ParamMode> =
            function.params.iter().map(|param| param.mode).collect();
        let fn_type = self.llvm_function_type(&params, &modes, function.return_type)?;
        let func = self.module.add_function(&function.name, fn_type, None);
        // LLVM recognizes C library functions by name. A Logicodex function
        // named `sqrt` or `abs` is the program's own code, not the C one.
        func.add_attribute(
            inkwell::attributes::AttributeLoc::Function,
            self.context.create_enum_attribute(
                inkwell::attributes::Attribute::get_named_enum_kind_id("nobuiltin"),
                0,
            ),
        );
        self.hir_callable_funcs.insert(callable.0, func);
        Ok(func)
    }

    /// The LLVM signature of a Logicodex function with these parameter modes
    /// and types: the one ABI shared by a declaration and an indirect call.
    pub(super) fn llvm_function_type(
        &self,
        params: &[TypeId],
        modes: &[crate::ast::ParamMode],
        return_type: crate::types::TypeRef,
    ) -> Result<inkwell::types::FunctionType<'ctx>> {
        // 1. Determine LLVM parameter types
        let mut param_types: Vec<BasicTypeEnum<'ctx>> = Vec::new();
        // `inout` is an ABI detail: a pointer to the caller's storage. It is
        // never a HIR type.
        for (index, id) in params.iter().enumerate() {
            let param = crate::types::TypeRef { id: *id };
            let mode = modes.get(index).copied().unwrap_or_default();
            if mode == crate::ast::ParamMode::Inout && !self.is_view_type(*id) {
                param_types.push(self.i64_type.ptr_type(AddressSpace::default()).into());
            } else if self.is_view_type(*id) {
                // A view is two words: element address, then run-time length.
                param_types.push(self.context.ptr_type(AddressSpace::default()).into());
                param_types.push(self.i64_type.into());
            } else if self.array_llvm_type(param)?.is_some() {
                // LG-001: a by-value fixed array arrives as a pointer to the
                // caller's storage; the callee copies it in its entry block.
                param_types.push(self.i64_type.ptr_type(AddressSpace::default()).into());
            } else {
                param_types.push(self.hir_type_to_llvm(param)?);
            }
        }

        // 1b. Struct-return ABI (sret): a struct-returning function takes a
        // hidden leading pointer to a caller-allocated buffer, fills it, and
        // returns that pointer (as i64).
        let sret_struct = self.resolve_struct_llvm(return_type)?;
        if let Some(st) = sret_struct {
            param_types.insert(0, st.ptr_type(AddressSpace::default()).into());
        }

        // 2. Determine return type. A Unit-returning function must be an LLVM
        // `void` function (not i8) so the implicit `ret void` terminator below
        // matches the declared type and passes module verification.
        let array_return = self.array_llvm_type(return_type)?;
        if array_return.is_some() {
            // LG-001: hidden destination pointer first; the function returns void.
            param_types.insert(0, self.i64_type.ptr_type(AddressSpace::default()).into());
        }
        let is_unit_return = return_type.id == self.unit_type_id() || array_return.is_some();
        let fn_type = if is_unit_return {
            let meta_params: Vec<inkwell::types::BasicMetadataTypeEnum<'ctx>> =
                param_types.iter().map(|t| (*t).into()).collect();
            self.context.void_type().fn_type(&meta_params, false)
        } else {
            let ret_type = self.hir_type_to_llvm(return_type)?;
            self.basic_type_fn_type(ret_type, &param_types, false)?
        };

        Ok(fn_type)
    }

    pub(super) fn emit_hir_function(
        &mut self,
        function: &crate::hir::HirFunction,
        _target: CompilationTarget,
    ) -> Result<()> {
        use crate::hir::HirParam;

        let func = self.declare_hir_function(function)?;
        let sret_struct = self.resolve_struct_llvm(function.return_type)?;
        let entry = self.context.append_basic_block(func, "entry");
        self.builder.position_at_end(entry);

        // Record the sret buffer pointer (param 0) for the return handler.
        self.current_sret = sret_struct.map(|st| {
            let pv = func.get_nth_param(0).unwrap().into_pointer_value();
            (pv, st)
        });
        self.current_array_ret = match self.array_llvm_type(function.return_type)? {
            Some(array_ty) => Some((
                func.get_nth_param(0).unwrap().into_pointer_value(),
                array_ty,
            )),
            None => None,
        };
        self.current_return_ty = Some(function.return_type);
        let param_offset = if self.current_sret.is_some() || self.current_array_ret.is_some() {
            1
        } else {
            0
        };

        // 4. Clear locals from previous function
        self.hir_local_allocs.clear();
        self.view_lens.clear();
        self.writable_text_views.clear();

        // 5. Allocate parameters as local variables
        let mut next = param_offset as u32;
        for (idx, HirParam { local, ty, mode }) in function.params.iter().enumerate() {
            let param_val = func
                .get_nth_param(next)
                .ok_or_else(|| anyhow!("function param {} out of range", idx))?;
            next += 1;
            if self.is_view_type(ty.id) {
                let len = func
                    .get_nth_param(next)
                    .ok_or_else(|| anyhow!("view param {} has no length", idx))?;
                next += 1;
                let address = self.builder.build_ptr_to_int(
                    param_val.into_pointer_value(),
                    self.i64_type,
                    "view_addr",
                )?;
                let slot = self.create_entry_alloca(func, &format!("param_{}", idx));
                self.builder.build_store(slot, address)?;
                self.hir_local_types.insert(local.0, *ty);
                self.hir_local_allocs.insert(local.0, slot);
                self.view_lens.insert(local.0, len.into_int_value());
                if *mode == crate::ast::ParamMode::Inout && self.is_text_view(ty.id) {
                    self.writable_text_views.insert(local.0);
                }
                continue;
            }
            if *mode == crate::ast::ParamMode::Inout {
                // The incoming pointer is the caller's alloca: bind it as this
                // local's storage so reads and writes go through it.
                self.hir_local_types.insert(local.0, *ty);
                self.hir_local_allocs
                    .insert(local.0, param_val.into_pointer_value());
                continue;
            }
            if let Some(array_ty) = self.array_llvm_type(*ty)? {
                // LG-001 callee copy: the incoming pointer is read-only by
                // contract. Copy it into the callee's own alloca; every later
                // read and write uses that alloca.
                let copy = self.create_entry_alloca_typed(
                    func,
                    &format!("param_{}_copy", idx),
                    array_ty.into(),
                );
                self.emit_array_copy(copy, param_val.into_pointer_value(), array_ty, func)?;
                self.hir_local_types.insert(local.0, *ty);
                self.hir_local_allocs.insert(local.0, copy);
                continue;
            }
            if let Some(struct_ty) = self.resolve_struct_llvm(*ty)? {
                // OD-LEX-HF7-01 callee copy; an owned text parameter is a copy already.
                if self.text_capacity_of(ty.id).is_none() {
                    let copy = self.create_entry_alloca_typed(
                        func,
                        &format!("param_{}_copy", idx),
                        struct_ty.into(),
                    );
                    self.emit_copy_from(copy, param_val.into_int_value(), struct_ty.into(), func)?;
                    let address =
                        self.builder
                            .build_ptr_to_int(copy, self.i64_type, "param_struct_addr")?;
                    let slot = self.create_entry_alloca(func, &format!("param_{}", idx));
                    self.builder.build_store(slot, address)?;
                    self.hir_local_types.insert(local.0, *ty);
                    self.hir_local_allocs.insert(local.0, slot);
                    continue;
                }
            }
            // Float parameters arrive as native floats and are kept as their bit pattern.
            let param_val = match param_val {
                BasicValueEnum::FloatValue(fv) => {
                    let bits = if fv.get_type() == self.context.f32_type() {
                        self.builder
                            .build_bit_cast(fv, self.context.i32_type(), "param_f32_bits")
                    } else {
                        self.builder
                            .build_bit_cast(fv, self.i64_type, "param_f64_bits")
                    }
                    .context("float parameter bits")?;
                    bits
                }
                other => other,
            };
            // Fixed-width parameters arrive and are stored at their real width.
            let alloca = match param_val {
                BasicValueEnum::IntValue(iv)
                    if self.narrow_int_primitive(*ty).is_some() || self.is_bool_type(*ty) =>
                {
                    self.create_entry_alloca_typed(
                        func,
                        &format!("param_{}", idx),
                        iv.get_type().into(),
                    )
                }
                _ => self.create_entry_alloca(func, &format!("param_{}", idx)),
            };
            self.builder
                .build_store(alloca, param_val)
                .context("failed to store parameter")?;
            self.hir_local_types.insert(local.0, *ty);
            self.hir_local_allocs.insert(local.0, alloca);
        }

        // 6. Emit function body
        self.emit_hir_block(&function.body, func)?;

        // 7. Ensure the function has a terminator (implicit return if needed)
        if !self.current_block_has_terminator() {
            // A non-entry block with no LLVM uses is a dead merge block (e.g.
            // the continuation of an `if/else` whose branches both return).
            // Blocks reachable only from other dead blocks are conservatively
            // treated as live.
            let block = self
                .builder
                .get_insert_block()
                .ok_or_else(|| anyhow!("no insertion block at function end"))?;
            let is_entry = func.get_first_basic_block() == Some(block);
            if !is_entry && block.get_first_use().is_none() {
                self.builder
                    .build_unreachable()
                    .context("failed to build unreachable terminator for dead block")?;
            } else if function.return_type.id == self.unit_type_id() {
                self.builder
                    .build_return(None)
                    .context("failed to build implicit void return")?;
            } else if let Some((sret_ptr, _)) = self.current_sret {
                let ret = self
                    .builder
                    .build_ptr_to_int(sret_ptr, self.i64_type, "sret_ret")
                    .context("sret implicit return")?;
                self.builder
                    .build_return(Some(&ret))
                    .context("failed to build implicit sret return")?;
            } else {
                self.current_sret = None;
                self.current_return_ty = None;
                return Err(anyhow!(
                    "[ImplicitReturnFallthrough] `{}`: non-Unit function body reaches its end without an explicit return",
                    function.name
                ));
            }
        }

        self.current_sret = None;
        self.current_array_ret = None;
        self.current_return_ty = None;
        Ok(())
    }

    /// Native and freestanding entry only: the synthesized top-level `main` is a
    /// `void` function, so the caller saw whatever happened to be in the return
    /// register. Rename it and emit a `main()` of the type that the caller reads,
    /// which calls it and returns 0. Ordinary function return semantics are untouched.
    pub(super) fn wrap_entry_point(&mut self, status: IntType<'ctx>) -> Result<()> {
        let Some(body) = self.module.get_function("main") else {
            return Ok(());
        };
        // Only a zero-parameter, Unit-returning `main` is wrapped; a user
        // `main` with parameters or a value return keeps its own signature.
        if body.count_params() != 0 || body.get_type().get_return_type().is_some() {
            return Ok(());
        }
        body.as_global_value().set_name("__ldx_user_main");
        let entry_fn = self
            .module
            .add_function("main", status.fn_type(&[], false), None);
        let block = self.context.append_basic_block(entry_fn, "entry");
        self.builder.position_at_end(block);
        self.builder
            .build_call(body, &[], "")
            .context("failed to call top-level body")?;
        self.builder
            .build_return(Some(&status.const_zero()))
            .context("failed to build entry return 0")?;
        Ok(())
    }

    /// Every function of the program but the entry point gets internal linkage.
    pub(super) fn hide_own_functions(&mut self) {
        for func in self.hir_callable_funcs.values() {
            if func.count_basic_blocks() > 0 && func.get_name().to_bytes() != b"main" {
                func.set_linkage(inkwell::module::Linkage::Internal);
            }
        }
    }

    /// Declare a HIR extern function in the LLVM module.
    pub(super) fn emit_hir_extern_function(
        &mut self,
        extern_fn: &crate::hir::HirExternFunction,
    ) -> Result<()> {
        // Build the signature from the HIR extern node itself. Do NOT look the
        // CallableId up in the FFI CallableRegistry: user externs live in the
        // SymbolTable, and that id-space is independent of the registry's, so a
        // lookup would alias an unrelated registered fn (e.g. a Raylib symbol).
        let signature = CallableSignature {
            name: extern_fn.name.clone(),
            params: extern_fn.params.clone(),
            return_type: extern_fn.return_type,
            abi: crate::ffi::CallingConvention::C,
            safety: crate::ffi::CallableSafety::UnsafeRequired,
            is_extern: true,
            is_variadic: extern_fn.is_variadic,
        };
        let func = self.declare_extern_func(&signature)?;
        self.hir_callable_funcs.insert(extern_fn.callable.0, func);
        Ok(())
    }

    // ─── CallableRegistry predeclaration ───
    /// Pre-declare all callable functions from the CallableRegistry.
    /// Must be called before codegen if CallableRegistry is attached.
    pub(super) fn predeclare_callables(&mut self) -> Result<()> {
        // Previously this eagerly declared EVERY signature in the FFI
        // CallableRegistry (all ~55 Raylib functions) into the LLVM module,
        // whether or not the program used them -- producing ~55 dead `declare`
        // lines in the IR for a program that calls none of them, and (before the
        // extern-routing fix) leaking undefined references like SetTargetFPS into
        // the object file.
        //
        // It is no longer needed: emit_hir_call resolves a callee by name and
        // declares it on demand via declare_extern_func the first time it is
        // actually called. So a Raylib function is declared exactly when used,
        // and a program that uses none declares none. This is left as an explicit
        // no-op (rather than deleted) to keep the call site dan the recorded
        // design intent visible.
        self.callables_predeclared = true;
        Ok(())
    }
}
