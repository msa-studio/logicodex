//! Text value lowering: storage layout, literals, copy, append, slice, equality, scalar counting and guards. Extend for new text operations.
use super::*;

// =========================================================================
// M13 D8 owned text `STR[N]`.
//
// A text local owns dedicated entry-block storage `{ i32 len, [N x i8] }`;
// its i64 local slot holds the storage address (the uniform i64 value model
// also used for aggregates). Construction, assignment, by-value argument and
// return copies write contents into storage. Bytes are copied with explicit
// IR loops, never `llvm.memcpy`, so no object gains an external `memcpy`
// symbol and no allocator or libc call is introduced.
// =========================================================================

/// A text to read: owned storage, or the two words of a `STR[]` view.
#[derive(Clone, Copy)]
pub(super) enum TextRead<'ctx> {
    Owned(PointerValue<'ctx>, u32),
    View(PointerValue<'ctx>, IntValue<'ctx>),
    /// A part that is evaluated and not yet checked; `form_text` makes it a
    /// view. The base is owned text (`capacity`) or a view (`len`).
    Part {
        base: PointerValue<'ctx>,
        capacity: Option<u32>,
        len: IntValue<'ctx>,
        start: IntValue<'ctx>,
        end: IntValue<'ctx>,
        inclusive: bool,
    },
}

impl<'ctx> LlvmCompiler<'ctx> {
    pub(super) fn is_part(expr: &crate::hir::HirExpr) -> bool {
        matches!(expr.kind, crate::hir::HirExprKind::Part { .. })
    }

    pub(super) fn is_text_view(&self, id: TypeId) -> bool {
        let kind = self.types.as_ref().map(|types| types.resolve(id));
        matches!(kind, Some(TypeKind::TextView))
    }

    fn is_writable_text_view(&self, expr: &crate::hir::HirExpr) -> bool {
        matches!(&expr.kind, crate::hir::HirExprKind::Local(local) if self.writable_text_views.contains(&local.0))
    }

    pub(super) fn is_text_type(&self, id: TypeId) -> bool {
        self.text_capacity_of(id).is_some() || self.is_text_view(id)
    }

    /// Evaluate a text value or view parameter; `None` for every other type.
    pub(super) fn text_read(
        &mut self,
        expr: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<Option<TextRead<'ctx>>> {
        if let crate::hir::HirExprKind::Part {
            base,
            start,
            end,
            inclusive,
            ..
        } = &expr.kind
        {
            let zero = self.i64_type.const_zero();
            let (base, capacity, len) = match self.text_read(base, func)? {
                Some(TextRead::Owned(text, capacity)) => (text, Some(capacity), zero),
                Some(TextRead::View(data, len)) => (data, None, len),
                _ => return Err(anyhow!("[TextView] the base of a part is not a text")),
            };
            return Ok(Some(TextRead::Part {
                base,
                capacity,
                len,
                start: self.emit_hir_expr(start, func)?,
                end: self.emit_hir_expr(end, func)?,
                inclusive: *inclusive,
            }));
        }
        if self.is_text_view(expr.ty.id) {
            let (data, len) = self
                .view_parts(expr)?
                .ok_or_else(|| anyhow!("[TextView] value is not a view parameter"))?;
            // A writable view is the storage itself: its length is loaded on
            // each read. Capacity 0 marks it, no `STR[N]` has that size.
            return Ok(Some(if self.is_writable_text_view(expr) {
                TextRead::Owned(data, 0)
            } else {
                TextRead::View(data, len)
            }));
        }
        let Some(capacity) = self.text_capacity_of(expr.ty.id) else {
            return Ok(None);
        };
        let int = self.emit_hir_expr(expr, func)?;
        let text = self.text_ptr_from_int(int, capacity)?;
        Ok(Some(TextRead::Owned(text, capacity)))
    }

    /// Read the current length of a part's base, check the range, and give the
    /// view. Every other read is returned as it is.
    pub(super) fn form_text(
        &mut self,
        text: TextRead<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<TextRead<'ctx>> {
        let TextRead::Part {
            base,
            capacity,
            len,
            start,
            end,
            inclusive,
        } = text
        else {
            return Ok(text);
        };
        let base = match capacity {
            Some(capacity) => TextRead::Owned(base, capacity),
            None => TextRead::View(base, len),
        };
        let len = self.read_text_len(base)?;
        let bytes = self.read_text_bytes(base)?;
        let end = self.emit_text_range_guard(bytes, len, start, end, inclusive, func)?;
        let data = self.byte_at(bytes, start)?;
        let len = self.builder.build_int_sub(end, start, "part_len")?;
        Ok(TextRead::View(data, len))
    }

    fn text_read_arg(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        index: usize,
        func: FunctionValue<'ctx>,
    ) -> Result<TextRead<'ctx>> {
        let read = self.text_read_arg_unformed(name, args, index, func)?;
        self.form_text(read, func)
    }

    /// For a built-in with a later argument: call `form_text` after it ran.
    fn text_read_arg_unformed(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        index: usize,
        func: FunctionValue<'ctx>,
    ) -> Result<TextRead<'ctx>> {
        let read = match args.get(index) {
            Some(arg) => self.text_read(arg, func)?,
            None => None,
        };
        read.ok_or_else(|| {
            anyhow!("[TextIntrinsic] `{name}` argument {index} is not text at LLVM entry")
        })
    }

    pub(super) fn read_text_len(&self, text: TextRead<'ctx>) -> Result<IntValue<'ctx>> {
        match text {
            TextRead::Owned(ptr, capacity) => self.load_text_len(ptr, capacity),
            TextRead::View(_, len) => Ok(len),
            TextRead::Part { .. } => Err(anyhow!("[TextView] part is read before it is formed")),
        }
    }

    pub(super) fn read_text_bytes(&self, text: TextRead<'ctx>) -> Result<PointerValue<'ctx>> {
        match text {
            TextRead::Owned(ptr, capacity) => self.text_bytes_ptr(ptr, capacity),
            TextRead::View(data, _) => Ok(data),
            TextRead::Part { .. } => Err(anyhow!("[TextView] part is read before it is formed")),
        }
    }

    /// The first ABI word of a `STR[]` argument, and where its length comes
    /// from. The length of owned text is read only after every argument ran.
    pub(super) fn emit_text_view_argument(
        &mut self,
        arg: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<(PointerValue<'ctx>, TextRead<'ctx>)> {
        if let Some(bytes) = Self::string_literal_bytes(arg) {
            let init = self.context.const_string(bytes, false);
            let global = self.module.add_global(init.get_type(), None, "view_text");
            global.set_initializer(&init);
            global.set_constant(true);
            global.set_linkage(inkwell::module::Linkage::Private);
            let data = global.as_pointer_value();
            let len = self.i64_type.const_int(bytes.len() as u64, false);
            return Ok((data, TextRead::View(data, len)));
        }
        let read = self
            .text_read(arg, func)?
            .ok_or_else(|| anyhow!("view argument is not a text"))?;
        let data = match read {
            TextRead::Owned(text, _) => {
                let offset = crate::types::layout::LayoutEngine::TEXT_BYTES_OFFSET as u64;
                self.byte_at(text, self.i64_type.const_int(offset, false))?
            }
            TextRead::View(data, _) => data,
            TextRead::Part { .. } => return Err(anyhow!("[TextView] part is not formed")),
        };
        Ok((data, read))
    }

    /// `llvm.stacksave` / `llvm.stackrestore` around a run-time sized buffer.
    fn call_stack_intrinsic(
        &self,
        name: &str,
        args: &[inkwell::values::BasicMetadataValueEnum<'ctx>],
    ) -> Result<inkwell::values::CallSiteValue<'ctx>> {
        let pointer = self.context.ptr_type(AddressSpace::default());
        let decl = inkwell::intrinsics::Intrinsic::find(name)
            .and_then(|i| i.get_declaration(&self.module, &[pointer.into()]))
            .ok_or_else(|| anyhow!("missing LLVM intrinsic {name}"))?;
        self.builder
            .build_call(decl, args, "")
            .context("stack intrinsic call")
    }

    pub(super) fn text_capacity_of(&self, id: TypeId) -> Option<u32> {
        match self.types.as_ref()?.get(id)? {
            TypeKind::OwnedText { capacity } => Some(*capacity),
            _ => None,
        }
    }

    pub(super) fn text_struct_type(&self, capacity: u32) -> inkwell::types::StructType<'ctx> {
        let bytes = self.context.i8_type().array_type(capacity);
        self.context
            .struct_type(&[self.context.i32_type().into(), bytes.into()], false)
    }

    pub(super) fn i8_ptr_type(&self) -> inkwell::types::PointerType<'ctx> {
        self.context
            .i8_type()
            .ptr_type(inkwell::AddressSpace::default())
    }

    /// Address of field `field_index` of the struct value `base` (an i64 address).
    pub(super) fn struct_field_ptr(
        &mut self,
        base: &crate::hir::HirExpr,
        field_index: usize,
        func: FunctionValue<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        let base_val = self.emit_hir_expr(base, func)?;
        let layout = self.struct_layout(base.ty.id)?.ok_or_else(|| {
            anyhow!("unsupported codegen path: field access requires a resolved struct layout")
        })?;
        let struct_type = self.struct_llvm_type(&layout)?;
        let ptr = self
            .builder
            .build_int_to_ptr(
                base_val,
                struct_type.ptr_type(AddressSpace::default()),
                "field_base_ptr",
            )
            .context("field base int->ptr")?;
        self.field_ptr(&layout, struct_type, ptr, field_index, "field_ptr")
            .context("field gep")
    }

    pub(super) fn text_ptr_from_int(
        &self,
        value: IntValue<'ctx>,
        capacity: u32,
    ) -> Result<PointerValue<'ctx>> {
        self.builder
            .build_int_to_ptr(
                value,
                self.text_struct_type(capacity)
                    .ptr_type(inkwell::AddressSpace::default()),
                "text_ptr",
            )
            .context("text storage int->ptr")
    }

    fn text_len_slot(&self, text: PointerValue<'ctx>, capacity: u32) -> Result<PointerValue<'ctx>> {
        self.builder
            .build_struct_gep(self.text_struct_type(capacity), text, 0, "text_len_slot")
            .context("text len gep")
    }

    pub(super) fn text_bytes_ptr(
        &self,
        text: PointerValue<'ctx>,
        capacity: u32,
    ) -> Result<PointerValue<'ctx>> {
        self.builder
            .build_struct_gep(self.text_struct_type(capacity), text, 1, "text_bytes")
            .context("text bytes gep")
    }

    pub(super) fn load_text_len(
        &self,
        text: PointerValue<'ctx>,
        capacity: u32,
    ) -> Result<IntValue<'ctx>> {
        let slot = self.text_len_slot(text, capacity)?;
        let len = self
            .builder
            .build_load(self.context.i32_type(), slot, "text_len")
            .context("text len load")?
            .into_int_value();
        self.builder
            .build_int_z_extend(len, self.i64_type, "text_len64")
            .context("text len widen")
    }

    pub(super) fn store_text_len(
        &self,
        text: PointerValue<'ctx>,
        capacity: u32,
        len: IntValue<'ctx>,
    ) -> Result<()> {
        let slot = self.text_len_slot(text, capacity)?;
        let len = self
            .builder
            .build_int_truncate(len, self.context.i32_type(), "text_len32")
            .context("text len narrow")?;
        self.builder
            .build_store(slot, len)
            .context("text len store")?;
        Ok(())
    }

    pub(super) fn byte_at(
        &self,
        base: PointerValue<'ctx>,
        index: IntValue<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        // SAFETY: indices are bounded by the capacity guards emitted by callers.
        unsafe {
            self.builder
                .build_in_bounds_gep(self.context.i8_type(), base, &[index], "text_byte")
                .context("text byte gep")
        }
    }

    /// Entry-block storage for one text value of `capacity`, with `len = 0`.
    pub(super) fn new_text_storage(
        &self,
        func: FunctionValue<'ctx>,
        capacity: u32,
        name: &str,
    ) -> Result<PointerValue<'ctx>> {
        let storage =
            self.create_entry_alloca_typed(func, name, self.text_struct_type(capacity).into());
        self.store_text_len(storage, capacity, self.i64_type.const_zero())?;
        Ok(storage)
    }

    /// `dst[dst_offset + i] = src[i]` for `i in 0..count`, as an explicit loop.
    fn emit_byte_copy(
        &self,
        dst: PointerValue<'ctx>,
        dst_offset: IntValue<'ctx>,
        src: PointerValue<'ctx>,
        count: IntValue<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let pre = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("text copy outside a block"))?;
        let header = self.context.append_basic_block(func, "text_copy_head");
        let body = self.context.append_basic_block(func, "text_copy_body");
        let done = self.context.append_basic_block(func, "text_copy_done");
        self.builder
            .build_unconditional_branch(header)
            .context("text copy enter")?;
        self.builder.position_at_end(header);
        let index = self
            .builder
            .build_phi(self.i64_type, "text_copy_i")
            .context("text copy phi")?;
        let more = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                index.as_basic_value().into_int_value(),
                count,
                "text_copy_more",
            )
            .context("text copy compare")?;
        self.builder
            .build_conditional_branch(more, body, done)
            .context("text copy branch")?;
        self.builder.position_at_end(body);
        let i = index.as_basic_value().into_int_value();
        let from = self.byte_at(src, i)?;
        let at = self
            .builder
            .build_int_add(dst_offset, i, "text_copy_at")
            .context("text copy offset")?;
        let to = self.byte_at(dst, at)?;
        let byte = self
            .builder
            .build_load(self.context.i8_type(), from, "text_copy_byte")
            .context("text copy load")?;
        self.builder
            .build_store(to, byte)
            .context("text copy store")?;
        let next = self
            .builder
            .build_int_add(i, self.i64_type.const_int(1, false), "text_copy_next")
            .context("text copy increment")?;
        let body_end = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("text copy lost its block"))?;
        self.builder
            .build_unconditional_branch(header)
            .context("text copy back edge")?;
        index.add_incoming(&[(&self.i64_type.const_zero(), pre), (&next, body_end)]);
        self.builder.position_at_end(done);
        Ok(())
    }

    pub(super) fn string_literal_bytes(expr: &crate::hir::HirExpr) -> Option<&[u8]> {
        match &expr.kind {
            crate::hir::HirExprKind::Literal(crate::hir::LiteralAst::String(text)) => {
                Some(text.as_bytes())
            }
            _ => None,
        }
    }

    /// Store `bytes` at `dst[offset..]` with constant-length stores.
    pub(super) fn emit_literal_bytes(
        &self,
        dst: PointerValue<'ctx>,
        offset: IntValue<'ctx>,
        bytes: &[u8],
    ) -> Result<()> {
        for (i, byte) in bytes.iter().enumerate() {
            let at = self
                .builder
                .build_int_add(offset, self.i64_type.const_int(i as u64, false), "lit_at")
                .context("literal offset")?;
            let to = self.byte_at(dst, at)?;
            self.builder
                .build_store(
                    to,
                    self.context.i8_type().const_int(u64::from(*byte), false),
                )
                .context("literal byte store")?;
        }
        Ok(())
    }

    /// Write the contents of `expr` (a string literal or a text value) into
    /// the text storage `dst` of the same capacity.
    pub(super) fn emit_text_into(
        &mut self,
        dst: PointerValue<'ctx>,
        capacity: u32,
        expr: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let dst_bytes = self.text_bytes_ptr(dst, capacity)?;
        if let Some(bytes) = Self::string_literal_bytes(expr) {
            self.emit_literal_bytes(dst_bytes, self.i64_type.const_zero(), bytes)?;
            self.store_text_len(
                dst,
                capacity,
                self.i64_type.const_int(bytes.len() as u64, false),
            )?;
            return Ok(());
        }
        let src_int = self.emit_hir_expr(expr, func)?;
        let src = self.text_ptr_from_int(src_int, capacity)?;
        let len = self.load_text_len(src, capacity)?;
        let src_bytes = self.text_bytes_ptr(src, capacity)?;
        self.emit_byte_copy(dst_bytes, self.i64_type.const_zero(), src_bytes, len, func)?;
        self.store_text_len(dst, capacity, len)
    }

    /// A fresh by-value copy of `expr` as an i64 storage address.
    pub(super) fn emit_text_temp(
        &mut self,
        capacity: u32,
        expr: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let temp = self.new_text_storage(func, capacity, "text_arg")?;
        self.emit_text_into(temp, capacity, expr, func)?;
        self.builder
            .build_ptr_to_int(temp, self.i64_type, "text_arg_addr")
            .context("text temp address")
    }

    /// Hosted `print` of text: the bytes followed by one `\n`, in a single
    /// `write(1, ..)`. Returns the byte count (without the newline), or `None`
    /// when `arg` is not text or the target has no hosted write: a literal then
    /// keeps its previous lowering, owned text is rejected.
    pub(super) fn emit_print_text(
        &mut self,
        arg: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<Option<IntValue<'ctx>>> {
        let literal = Self::string_literal_bytes(arg).map(<[u8]>::len);
        let owned = self.is_text_type(arg.ty.id);
        if literal.is_none() && !owned {
            return Ok(None);
        }
        let triple = inkwell::targets::TargetMachine::get_default_triple();
        let triple = triple.as_str().to_string_lossy().into_owned();
        let policy = TargetPolicy::select(self.target, &triple);
        let hosted = policy.has_hosted_write();
        if !hosted {
            if owned {
                return Err(anyhow!(
                    "print of owned text on a non-hosted-Linux-x86_64 target reached LLVM lowering; the semantic gate rejects it"
                ));
            }
            return Ok(None);
        }
        let mut saved_stack = None;
        let (buffer, len, total) = match literal {
            Some(len) => {
                let crate::hir::HirExprKind::Literal(crate::hir::LiteralAst::String(text)) =
                    &arg.kind
                else {
                    unreachable!("literal length implies a string literal");
                };
                let line = self
                    .builder
                    .build_global_string_ptr(&format!("{text}\n"), "print_text")
                    .context("print literal")?
                    .as_pointer_value();
                let total = self.i64_type.const_int(len as u64 + 1, false);
                (line, self.i64_type.const_int(len as u64, false), total)
            }
            None => {
                let src = self
                    .text_read(arg, func)?
                    .ok_or_else(|| anyhow!("print argument is not text"))?;
                let src = self.form_text(src, func)?;
                let len = self.read_text_len(src)?;
                let src_bytes = self.read_text_bytes(src)?;
                let line = match src {
                    TextRead::Owned(_, capacity) if capacity > 0 => self.create_entry_alloca_typed(
                        func,
                        "print_line",
                        self.context.i8_type().array_type(capacity + 1).into(),
                    ),
                    // A view may be a literal of any length.
                    TextRead::Part { .. } => unreachable!("print argument is formed"),
                    TextRead::Owned(..) | TextRead::View(..) => {
                        saved_stack = self
                            .call_stack_intrinsic("llvm.stacksave", &[])?
                            .try_as_basic_value()
                            .basic();
                        let size = self.builder.build_int_add(
                            len,
                            self.i64_type.const_int(1, false),
                            "print_size",
                        )?;
                        self.builder.build_array_alloca(
                            self.context.i8_type(),
                            size,
                            "print_line",
                        )?
                    }
                };
                self.emit_byte_copy(line, self.i64_type.const_zero(), src_bytes, len, func)?;
                self.builder
                    .build_store(
                        self.byte_at(line, len)?,
                        self.context.i8_type().const_int(10, false),
                    )
                    .context("print newline")?;
                let total = self
                    .builder
                    .build_int_add(len, self.i64_type.const_int(1, false), "print_total")
                    .context("print length")?;
                (line, len, total)
            }
        };
        let buffer = self
            .builder
            .build_ptr_to_int(buffer, self.i64_type, "print_addr")
            .context("print address")?;
        policy.emit_print_write(self, buffer, total)?;
        if let Some(saved) = saved_stack {
            self.call_stack_intrinsic("llvm.stackrestore", &[saved.into()])?;
        }
        Ok(Some(len))
    }

    /// Lower `array_len`, `text_len`, `text_append` and `text_eq`; `None` for other names.
    pub(super) fn emit_text_intrinsic(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<Option<IntValue<'ctx>>> {
        match name {
            "array_len" => {
                if matches!(args[0].kind, crate::hir::HirExprKind::Part { .. }) {
                    let part = self.emit_array_part(&args[0], func)?;
                    return Ok(Some(self.form_array_part(part, func)?.1));
                }
                if let Some((_, len)) = self.view_parts(&args[0])? {
                    return Ok(Some(len));
                }
                // AR-3: the length is the compile-time constant `N`. A local is
                // not evaluated; a computed base runs once, as an element read does.
                let (array_ty, ..) = if matches!(args[0].kind, crate::hir::HirExprKind::Local(_)) {
                    self.local_array_info(&args[0])?
                } else {
                    self.computed_array_info(&args[0], func)?
                };
                Ok(Some(
                    self.i64_type.const_int(u64::from(array_ty.len()), false),
                ))
            }
            "text_len" => {
                let text = self.text_read_arg(name, args, 0, func)?;
                Ok(Some(self.read_text_len(text)?))
            }
            "text_append" | "text_copy" => {
                // `semantic_gate` guarantees a whole local or a writable view.
                let (dst, capacity, limit) = self.text_value(name, args, 0, func)?;
                let src = &args[1];
                // A part's bounds may change `dst`, so then it is read after them.
                let early = if Self::is_part(src) {
                    None
                } else {
                    Some(self.append_target(name, dst, capacity)?)
                };
                let literal = Self::string_literal_bytes(src);
                let (src_len, src_bytes) = match literal {
                    Some(bytes) => (self.i64_type.const_int(bytes.len() as u64, false), None),
                    None => {
                        let text = self.text_read_arg(name, args, 1, func)?;
                        let len = self.read_text_len(text)?;
                        (len, Some(self.read_text_bytes(text)?))
                    }
                };
                let (dst_len, dst_bytes) = match early {
                    Some(target) => target,
                    None => self.append_target(name, dst, capacity)?,
                };
                let total = self
                    .builder
                    .build_int_add(dst_len, src_len, "text_total")
                    .context("text append total")?;
                let fits = self
                    .builder
                    .build_int_compare(IntPredicate::ULE, total, limit, "text_fits")
                    .context("text capacity compare")?;
                let failure = self.text_capacity_failure_fn()?;
                let ok_bb = self.context.append_basic_block(func, "text_append_ok");
                let fail_bb = self.context.append_basic_block(func, "text_append_fail");
                self.builder
                    .build_conditional_branch(fits, ok_bb, fail_bb)
                    .context("text capacity branch")?;
                self.builder.position_at_end(fail_bb);
                self.builder
                    .build_call(failure, &[], "")
                    .context("text capacity failure call")?;
                self.builder
                    .build_unreachable()
                    .context("text capacity failure unreachable")?;
                self.builder.position_at_end(ok_bb);
                match (literal, src_bytes) {
                    (Some(bytes), _) => self.emit_literal_bytes(dst_bytes, dst_len, bytes)?,
                    (None, Some(src_bytes)) => {
                        self.emit_byte_copy(dst_bytes, dst_len, src_bytes, src_len, func)?
                    }
                    (None, None) => unreachable!("non-literal source has a byte pointer"),
                }
                self.store_text_len(dst, capacity, total)?;
                Ok(Some(self.i64_type.const_zero()))
            }
            "text_clear" => {
                let (dst, capacity, _) = self.text_value(name, args, 0, func)?;
                self.store_text_len(dst, capacity, self.i64_type.const_zero())?;
                Ok(Some(self.i64_type.const_zero()))
            }
            "text_scalar_count" => self.emit_text_scalar_count(name, args, func).map(Some),
            "text_byte_at" => self.emit_text_byte_at(name, args, func).map(Some),
            "text_push_byte" => self.emit_text_push_byte(name, args, func).map(Some),
            "text_slice" => self.emit_text_slice(name, args, func).map(Some),
            "text_append_i64" => self.emit_text_append_i64(name, args, func).map(Some),
            "text_eq" => self
                .emit_text_equality(name, &args[0], &args[1], func)
                .map(Some),
            _ => Ok(None),
        }
    }

    /// Where `text_append` writes. `text_copy` replaces the contents: it
    /// appends to the empty text.
    fn append_target(
        &self,
        name: &str,
        dst: PointerValue<'ctx>,
        capacity: u32,
    ) -> Result<(IntValue<'ctx>, PointerValue<'ctx>)> {
        let len = if name == "text_copy" {
            self.i64_type.const_zero()
        } else {
            self.load_text_len(dst, capacity)?
        };
        Ok((len, self.text_bytes_ptr(dst, capacity)?))
    }

    /// Continue in a new block only when `ok` holds; otherwise call the
    /// noreturn D1 failure function for `failure`.
    fn emit_text_guard(
        &mut self,
        ok: IntValue<'ctx>,
        failure: RuntimeFailure,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let failure_fn = self.text_failure_fn(failure)?;
        let ok_bb = self.context.append_basic_block(func, "text_guard_ok");
        let fail_bb = self.context.append_basic_block(func, "text_guard_fail");
        self.builder
            .build_conditional_branch(ok, ok_bb, fail_bb)
            .context("text guard branch")?;
        self.builder.position_at_end(fail_bb);
        self.builder
            .build_call(failure_fn, &[], "")
            .context("text guard failure call")?;
        self.builder
            .build_unreachable()
            .context("text guard failure unreachable")?;
        self.builder.position_at_end(ok_bb);
        Ok(())
    }

    /// The range and boundary checks of `text_slice` and of a text part. Gives the
    /// first offset behind the range, which differs from `end` when that is included.
    fn emit_text_range_guard(
        &mut self,
        bytes: PointerValue<'ctx>,
        len: IntValue<'ctx>,
        start: IntValue<'ctx>,
        end: IntValue<'ctx>,
        inclusive: bool,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        // Unsigned compares reject negative offsets: `start <= end <= len`, or
        // `end < len` when the end is included.
        let end_rule = if inclusive {
            IntPredicate::ULT
        } else {
            IntPredicate::ULE
        };
        let end_ok = self
            .builder
            .build_int_compare(end_rule, end, len, "text_end_ok")
            .context("text slice end compare")?;
        let start_ok = self
            .builder
            .build_int_compare(IntPredicate::ULE, start, end, "text_start_ok")
            .context("text slice start compare")?;
        let range_ok = self
            .builder
            .build_and(start_ok, end_ok, "text_range_ok")
            .context("text slice range")?;
        self.emit_text_guard(range_ok, RuntimeFailure::TextRangeOutOfBounds, func)?;
        let end = self.end_behind(end, inclusive)?;
        // Both ends must sit on a scalar boundary: offset == len, or the byte
        // there is not a continuation byte. At offset == len there may be no
        // byte at all, so the load has a block of its own.
        let mut boundary_ok = None;
        for offset in [start, end] {
            let inside = self
                .builder
                .build_int_compare(IntPredicate::ULT, offset, len, "text_offset_inside")
                .context("text offset compare")?;
            let pre = self
                .builder
                .get_insert_block()
                .ok_or_else(|| anyhow!("text offset outside a block"))?;
            let look = self.context.append_basic_block(func, "text_offset_look");
            let done = self.context.append_basic_block(func, "text_offset_done");
            self.builder
                .build_conditional_branch(inside, look, done)
                .context("text offset branch")?;
            self.builder.position_at_end(look);
            let cont = self.emit_is_continuation_byte(bytes, offset)?;
            let lead = self
                .builder
                .build_not(cont, "text_offset_lead")
                .context("text offset negate")?;
            self.builder
                .build_unconditional_branch(done)
                .context("text offset join")?;
            self.builder.position_at_end(done);
            let good = self
                .builder
                .build_phi(self.bool_type, "text_offset_good")
                .context("text offset phi")?;
            good.add_incoming(&[(&self.bool_type.const_int(1, false), pre), (&lead, look)]);
            let good = good.as_basic_value().into_int_value();
            boundary_ok = Some(match boundary_ok {
                Some(prev) => self
                    .builder
                    .build_and(prev, good, "text_boundary_ok")
                    .context("text boundary combine")?,
                None => good,
            });
        }
        let boundary_ok = boundary_ok.expect("two offsets checked");
        self.emit_text_guard(boundary_ok, RuntimeFailure::TextScalarBoundary, func)?;
        Ok(end)
    }

    /// A text to write: its storage, the capacity of its LLVM type and the
    /// capacity to check, which a `UBAH STR[]` view knows only at run time.
    pub(super) fn text_value(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        index: usize,
        func: FunctionValue<'ctx>,
    ) -> Result<(PointerValue<'ctx>, u32, IntValue<'ctx>)> {
        if let Some(arg) = args.get(index).filter(|a| self.is_writable_text_view(a)) {
            let (data, capacity) = self
                .view_parts(arg)?
                .ok_or_else(|| anyhow!("[TextView] value is not a view parameter"))?;
            return Ok((data, 0, capacity));
        }
        let capacity = self.text_arg_capacity(name, args, index)?;
        let int = self.emit_hir_expr(&args[index], func)?;
        let limit = self.i64_type.const_int(u64::from(capacity), false);
        Ok((self.text_ptr_from_int(int, capacity)?, capacity, limit))
    }

    fn emit_text_byte_at(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let text = self.text_read_arg_unformed(name, args, 0, func)?;
        let index = self.emit_hir_expr(&args[1], func)?;
        let text = self.form_text(text, func)?;
        let len = self.read_text_len(text)?;
        // Unsigned compare also rejects negative indices.
        let ok = self
            .builder
            .build_int_compare(IntPredicate::ULT, index, len, "text_index_ok")
            .context("text index compare")?;
        self.emit_text_guard(ok, RuntimeFailure::TextRangeOutOfBounds, func)?;
        let bytes = self.read_text_bytes(text)?;
        let byte = self
            .builder
            .build_load(
                self.context.i8_type(),
                self.byte_at(bytes, index)?,
                "text_byte_at",
            )
            .context("text byte load")?
            .into_int_value();
        self.builder
            .build_int_z_extend(byte, self.i64_type, "text_byte_at64")
            .context("text byte widen")
    }

    fn emit_text_push_byte(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let (dst, capacity, limit) = self.text_value(name, args, 0, func)?;
        let value = self.emit_hir_expr(&args[1], func)?;
        // TX-7: ASCII only keeps every `STR[N]` valid UTF-8.
        let ascii = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                value,
                self.i64_type.const_int(128, false),
                "text_byte_ascii",
            )
            .context("text byte ascii compare")?;
        self.emit_text_guard(ascii, RuntimeFailure::TextInvalidByte, func)?;
        let len = self.load_text_len(dst, capacity)?;
        let room = self
            .builder
            .build_int_compare(IntPredicate::ULT, len, limit, "text_push_room")
            .context("text push capacity compare")?;
        self.emit_text_guard(room, RuntimeFailure::TextCapacityExceeded, func)?;
        let byte = self
            .builder
            .build_int_truncate(value, self.context.i8_type(), "text_push_byte8")
            .context("text byte narrow")?;
        let bytes = self.text_bytes_ptr(dst, capacity)?;
        self.builder
            .build_store(self.byte_at(bytes, len)?, byte)
            .context("text push store")?;
        let next = self
            .builder
            .build_int_add(len, self.i64_type.const_int(1, false), "text_push_len")
            .context("text push length")?;
        self.store_text_len(dst, capacity, next)?;
        Ok(self.i64_type.const_zero())
    }

    /// Number of bytes that are not UTF-8 continuation bytes (`10xxxxxx`).
    fn emit_text_scalar_count(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let text = self.text_read_arg(name, args, 0, func)?;
        let len = self.read_text_len(text)?;
        let bytes = self.read_text_bytes(text)?;
        let pre = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("text scalar count outside a block"))?;
        let head = self.context.append_basic_block(func, "text_scalars_head");
        let body = self.context.append_basic_block(func, "text_scalars_body");
        let done = self.context.append_basic_block(func, "text_scalars_done");
        self.builder
            .build_unconditional_branch(head)
            .context("text scalar enter")?;
        self.builder.position_at_end(head);
        let index = self
            .builder
            .build_phi(self.i64_type, "text_scalars_i")
            .context("text scalar index phi")?;
        let count = self
            .builder
            .build_phi(self.i64_type, "text_scalars_n")
            .context("text scalar count phi")?;
        let i = index.as_basic_value().into_int_value();
        let n = count.as_basic_value().into_int_value();
        let more = self
            .builder
            .build_int_compare(IntPredicate::ULT, i, len, "text_scalars_more")
            .context("text scalar bound")?;
        self.builder
            .build_conditional_branch(more, body, done)
            .context("text scalar branch")?;
        self.builder.position_at_end(body);
        let cont = self.emit_is_continuation_byte(bytes, i)?;
        let lead = self
            .builder
            .build_not(cont, "text_scalar_lead")
            .context("text scalar lead")?;
        let lead = self
            .builder
            .build_int_z_extend(lead, self.i64_type, "text_scalar_lead64")
            .context("text scalar widen")?;
        let n_next = self
            .builder
            .build_int_add(n, lead, "text_scalars_next_n")
            .context("text scalar add")?;
        let i_next = self
            .builder
            .build_int_add(i, self.i64_type.const_int(1, false), "text_scalars_next_i")
            .context("text scalar increment")?;
        let body_end = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("text scalar count lost its block"))?;
        self.builder
            .build_unconditional_branch(head)
            .context("text scalar back edge")?;
        let zero = self.i64_type.const_zero();
        index.add_incoming(&[(&zero, pre), (&i_next, body_end)]);
        count.add_incoming(&[(&zero, pre), (&n_next, body_end)]);
        self.builder.position_at_end(done);
        Ok(n)
    }

    /// `i1`: `bytes[index]` is a UTF-8 continuation byte.
    fn emit_is_continuation_byte(
        &self,
        bytes: PointerValue<'ctx>,
        index: IntValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let i8_type = self.context.i8_type();
        let byte = self
            .builder
            .build_load(i8_type, self.byte_at(bytes, index)?, "text_cont_byte")
            .context("text continuation load")?
            .into_int_value();
        let top = self
            .builder
            .build_and(byte, i8_type.const_int(0xC0, false), "text_cont_top")
            .context("text continuation mask")?;
        self.builder
            .build_int_compare(
                IntPredicate::EQ,
                top,
                i8_type.const_int(0x80, false),
                "text_cont",
            )
            .context("text continuation compare")
    }

    /// `text_slice(dst, src, start, end)`: `dst = src[start, end)` in bytes.
    fn emit_text_slice(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let (dst, dst_cap, limit) = self.text_value(name, args, 0, func)?;
        let src = self.text_read_arg_unformed(name, args, 1, func)?;
        let start = self.emit_hir_expr(&args[2], func)?;
        let end = self.emit_hir_expr(&args[3], func)?;
        let src = self.form_text(src, func)?;
        let src_len = self.read_text_len(src)?;
        let src_bytes = self.read_text_bytes(src)?;
        self.emit_text_range_guard(src_bytes, src_len, start, end, false, func)?;
        let new_len = self
            .builder
            .build_int_sub(end, start, "text_slice_len")
            .context("text slice length")?;
        let fits = self
            .builder
            .build_int_compare(IntPredicate::ULE, new_len, limit, "text_slice_fits")
            .context("text slice capacity compare")?;
        self.emit_text_guard(fits, RuntimeFailure::TextCapacityExceeded, func)?;
        let dst_bytes = self.text_bytes_ptr(dst, dst_cap)?;
        let from = self.byte_at(src_bytes, start)?;
        self.emit_byte_copy(dst_bytes, self.i64_type.const_zero(), from, new_len, func)?;
        self.store_text_len(dst, dst_cap, new_len)?;
        Ok(self.i64_type.const_zero())
    }

    /// `text_append_i64(dst, n)`: decimal digits of `n`, `-` first when negative.
    fn emit_text_append_i64(
        &mut self,
        name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        const MAX_DIGITS: u32 = 20;
        let i64_type = self.i64_type;
        let i8_type = self.context.i8_type();
        let (dst, capacity, limit) = self.text_value(name, args, 0, func)?;
        let value = self.emit_hir_expr(&args[1], func)?;
        let negative = self
            .builder
            .build_int_compare(IntPredicate::SLT, value, i64_type.const_zero(), "i64_neg")
            .context("i64 sign")?;
        // `0 - MIN` wraps to 2^63, which is the correct unsigned magnitude.
        let flipped = self
            .builder
            .build_int_sub(i64_type.const_zero(), value, "i64_flip")
            .context("i64 negate")?;
        let magnitude = self
            .builder
            .build_select(negative, flipped, value, "i64_magnitude")
            .context("i64 magnitude")?
            .into_int_value();
        let scratch = self.create_entry_alloca_typed(
            func,
            "i64_digits",
            i8_type.array_type(MAX_DIGITS).into(),
        );
        let pre = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("text append i64 outside a block"))?;
        let head = self.context.append_basic_block(func, "i64_digits_head");
        let done = self.context.append_basic_block(func, "i64_digits_done");
        self.builder
            .build_unconditional_branch(head)
            .context("i64 digits enter")?;
        self.builder.position_at_end(head);
        let rest = self
            .builder
            .build_phi(i64_type, "i64_rest")
            .context("i64 rest phi")?;
        let used = self
            .builder
            .build_phi(i64_type, "i64_used")
            .context("i64 used phi")?;
        let m = rest.as_basic_value().into_int_value();
        let n = used.as_basic_value().into_int_value();
        let ten = i64_type.const_int(10, false);
        let digit = self
            .builder
            .build_int_unsigned_rem(m, ten, "i64_digit")
            .context("i64 rem")?;
        let ch = self
            .builder
            .build_int_truncate(
                self.builder
                    .build_int_add(digit, i64_type.const_int(48, false), "i64_ascii")
                    .context("i64 ascii")?,
                i8_type,
                "i64_ch",
            )
            .context("i64 char")?;
        let slot = self
            .builder
            .build_int_sub(
                i64_type.const_int(u64::from(MAX_DIGITS - 1), false),
                n,
                "i64_slot",
            )
            .context("i64 slot")?;
        self.builder
            .build_store(self.byte_at(scratch, slot)?, ch)
            .context("i64 digit store")?;
        let m_next = self
            .builder
            .build_int_unsigned_div(m, ten, "i64_next")
            .context("i64 div")?;
        let n_next = self
            .builder
            .build_int_add(n, i64_type.const_int(1, false), "i64_used_next")
            .context("i64 used")?;
        let again = self
            .builder
            .build_int_compare(IntPredicate::NE, m_next, i64_type.const_zero(), "i64_again")
            .context("i64 loop test")?;
        let head_end = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("text append i64 lost its block"))?;
        self.builder
            .build_conditional_branch(again, head, done)
            .context("i64 loop branch")?;
        rest.add_incoming(&[(&magnitude, pre), (&m_next, head_end)]);
        used.add_incoming(&[(&i64_type.const_zero(), pre), (&n_next, head_end)]);
        self.builder.position_at_end(done);
        let digits = n_next;
        let sign = self
            .builder
            .build_int_z_extend(negative, i64_type, "i64_sign")
            .context("i64 sign widen")?;
        let dst_len = self.load_text_len(dst, capacity)?;
        let added = self
            .builder
            .build_int_add(digits, sign, "i64_added")
            .context("i64 added")?;
        let total = self
            .builder
            .build_int_add(dst_len, added, "i64_total")
            .context("i64 total")?;
        let fits = self
            .builder
            .build_int_compare(IntPredicate::ULE, total, limit, "i64_fits")
            .context("i64 capacity compare")?;
        self.emit_text_guard(fits, RuntimeFailure::TextCapacityExceeded, func)?;
        let dst_bytes = self.text_bytes_ptr(dst, capacity)?;
        let first = self
            .builder
            .build_int_sub(
                i64_type.const_int(u64::from(MAX_DIGITS), false),
                digits,
                "i64_first",
            )
            .context("i64 first digit")?;
        let from = self.byte_at(scratch, first)?;
        let at = self
            .builder
            .build_int_add(dst_len, sign, "i64_at")
            .context("i64 offset")?;
        self.emit_byte_copy(dst_bytes, at, from, digits, func)?;
        let minus_bb = self.context.append_basic_block(func, "i64_minus");
        let end_bb = self.context.append_basic_block(func, "i64_end");
        self.builder
            .build_conditional_branch(negative, minus_bb, end_bb)
            .context("i64 sign branch")?;
        self.builder.position_at_end(minus_bb);
        self.builder
            .build_store(
                self.byte_at(dst_bytes, dst_len)?,
                i8_type.const_int(u64::from(b'-'), false),
            )
            .context("i64 minus store")?;
        self.builder
            .build_unconditional_branch(end_bb)
            .context("i64 minus join")?;
        self.builder.position_at_end(end_bb);
        self.store_text_len(dst, capacity, total)?;
        Ok(i64_type.const_zero())
    }

    /// Byte equality of two text operands (`text_eq`, `==`, `!=`). A string
    /// literal operand is materialised in a temporary of its own length.
    pub(super) fn emit_text_equality(
        &mut self,
        name: &str,
        left: &crate::hir::HirExpr,
        right: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        // Owned operands stay addresses until both are evaluated.
        let mut operand = |this: &mut Self,
                           expr: &crate::hir::HirExpr|
         -> Result<Result<(IntValue<'ctx>, u32), TextRead<'ctx>>> {
            match Self::string_literal_bytes(expr) {
                Some(bytes) => {
                    let capacity = (bytes.len() as u32).max(1);
                    Ok(Ok((this.emit_text_temp(capacity, expr, func)?, capacity)))
                }
                None if this.is_text_view(expr.ty.id) => Ok(Err(this.text_read_arg_unformed(
                    name,
                    std::slice::from_ref(expr),
                    0,
                    func,
                )?)),
                None => {
                    let capacity = this.text_arg_capacity(name, std::slice::from_ref(expr), 0)?;
                    Ok(Ok((this.emit_hir_expr(expr, func)?, capacity)))
                }
            }
        };
        {
            let a = operand(self, left)?;
            let b = operand(self, right)?;
            let read = |this: &Self, operand| -> Result<TextRead<'ctx>> {
                Ok(match operand {
                    Ok((int, capacity)) => {
                        TextRead::Owned(this.text_ptr_from_int(int, capacity)?, capacity)
                    }
                    Err(view) => view,
                })
            };
            let a = read(self, a)?;
            let b = read(self, b)?;
            let a = self.form_text(a, func)?;
            let b = self.form_text(b, func)?;
            let len_a = self.read_text_len(a)?;
            let len_b = self.read_text_len(b)?;
            let bytes_a = self.read_text_bytes(a)?;
            let bytes_b = self.read_text_bytes(b)?;
            let result = self.create_entry_alloca(func, "text_eq_result");
            self.builder
                .build_store(result, self.i64_type.const_zero())
                .context("text eq init")?;
            let same_len = self
                .builder
                .build_int_compare(IntPredicate::EQ, len_a, len_b, "text_same_len")
                .context("text eq length")?;
            let head = self.context.append_basic_block(func, "text_eq_head");
            let body = self.context.append_basic_block(func, "text_eq_body");
            let equal = self.context.append_basic_block(func, "text_eq_equal");
            let done = self.context.append_basic_block(func, "text_eq_done");
            let pre = self
                .builder
                .get_insert_block()
                .ok_or_else(|| anyhow!("text eq outside a block"))?;
            self.builder
                .build_conditional_branch(same_len, head, done)
                .context("text eq length branch")?;
            self.builder.position_at_end(head);
            let index = self
                .builder
                .build_phi(self.i64_type, "text_eq_i")
                .context("text eq phi")?;
            let i = index.as_basic_value().into_int_value();
            let more = self
                .builder
                .build_int_compare(IntPredicate::ULT, i, len_a, "text_eq_more")
                .context("text eq bound")?;
            self.builder
                .build_conditional_branch(more, body, equal)
                .context("text eq loop branch")?;
            self.builder.position_at_end(body);
            let byte_a = self
                .builder
                .build_load(self.context.i8_type(), self.byte_at(bytes_a, i)?, "ea")
                .context("text eq load a")?
                .into_int_value();
            let byte_b = self
                .builder
                .build_load(self.context.i8_type(), self.byte_at(bytes_b, i)?, "eb")
                .context("text eq load b")?
                .into_int_value();
            let same = self
                .builder
                .build_int_compare(IntPredicate::EQ, byte_a, byte_b, "text_same_byte")
                .context("text eq byte")?;
            let next = self
                .builder
                .build_int_add(i, self.i64_type.const_int(1, false), "text_eq_next")
                .context("text eq increment")?;
            let body_end = self
                .builder
                .get_insert_block()
                .ok_or_else(|| anyhow!("text eq lost its block"))?;
            self.builder
                .build_conditional_branch(same, head, done)
                .context("text eq byte branch")?;
            index.add_incoming(&[(&self.i64_type.const_zero(), pre), (&next, body_end)]);
            self.builder.position_at_end(equal);
            self.builder
                .build_store(result, self.i64_type.const_int(1, false))
                .context("text eq true")?;
            self.builder
                .build_unconditional_branch(done)
                .context("text eq finish")?;
            self.builder.position_at_end(done);
            let value = self
                .builder
                .build_load(self.i64_type, result, "text_eq_value")
                .context("text eq result")?
                .into_int_value();
            Ok(value)
        }
    }

    fn text_arg_capacity(
        &self,
        name: &str,
        args: &[crate::hir::HirExpr],
        index: usize,
    ) -> Result<u32> {
        args.get(index)
            .and_then(|arg| self.text_capacity_of(arg.ty.id))
            .ok_or_else(|| {
                anyhow!("[TextIntrinsic] `{name}` argument {index} is not owned text at LLVM entry")
            })
    }
}
