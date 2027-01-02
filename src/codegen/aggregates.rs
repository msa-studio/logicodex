//! Array and struct lowering: literals, indexed loads and stores, bounds guards, struct registration and constructors. Extend for new aggregate shapes.
use super::*;

/// An array part that is evaluated and not yet checked.
pub(super) struct ArrayPart<'ctx> {
    element: BasicTypeEnum<'ctx>,
    data: PointerValue<'ctx>,
    len: IntValue<'ctx>,
    start: IntValue<'ctx>,
    end: IntValue<'ctx>,
    inclusive: bool,
}

/// Loads and stores that a struct copy may write in line; a larger one is a call.
const MAX_INLINE_COPIES: usize = 512;

/// The scalars and arrays in `ty`, counted no further than just above `limit`.
fn inline_copies(ty: BasicTypeEnum<'_>, limit: usize) -> usize {
    let BasicTypeEnum::StructType(struct_ty) = ty else {
        return 1;
    };
    let mut count = 0;
    for field in struct_ty.get_field_types() {
        if count > limit {
            break;
        }
        count += inline_copies(field, limit - count);
    }
    count
}

impl<'ctx> LlvmCompiler<'ctx> {
    pub(super) fn local_array_info(
        &self,
        base: &crate::hir::HirExpr,
    ) -> Result<(
        inkwell::types::ArrayType<'ctx>,
        BasicTypeEnum<'ctx>,
        crate::types::TypeRef,
        PointerValue<'ctx>,
    )> {
        match &base.kind {
            crate::hir::HirExprKind::Local(local_id) => {
                let ty = *self
                    .hir_local_types
                    .get(&local_id.0)
                    .ok_or_else(|| anyhow!("array index base local has no type"))?;
                let ptr = self.local_ptr(local_id.0)?;
                let types = self
                    .types
                    .as_ref()
                    .ok_or_else(|| anyhow!("array index: TypeRegistry not attached"))?;

                match types.resolve(ty.id) {
                    TypeKind::Array { element, len } => {
                        let element_ref = crate::types::TypeRef { id: *element };
                        let element_ty = self.aggregate_field_llvm(element_ref)?;
                        let array_ty = element_ty.array_type(*len as u32);
                        Ok((array_ty, element_ty, element_ref, ptr))
                    }
                    other => Err(anyhow!("index base is not a fixed array: {:?}", other)),
                }
            }
            _ => Err(anyhow!(
                "index base must be a local fixed array in Collections Foundation Stage 0"
            )),
        }
    }

    /// `local_array_info` for a field, element or call base, which evaluates to
    /// the array's address. For reads only: stores stay local-only.
    pub(super) fn computed_array_info(
        &mut self,
        base: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<(
        inkwell::types::ArrayType<'ctx>,
        BasicTypeEnum<'ctx>,
        crate::types::TypeRef,
        PointerValue<'ctx>,
    )> {
        let element = match self.types.as_ref().map(|types| types.resolve(base.ty.id)) {
            Some(TypeKind::Array { element, .. }) => crate::types::TypeRef { id: *element },
            _ => return Err(anyhow!("index base is not a fixed array")),
        };
        let array_ty = self
            .array_llvm_type(base.ty)?
            .ok_or_else(|| anyhow!("index base has no array layout"))?;
        let element_ty = self.aggregate_field_llvm(element)?;
        let address = self.emit_hir_expr(base, func)?;
        let ptr = self.int_to_array_ptr(address, array_ty)?;
        Ok((array_ty, element_ty, element, ptr))
    }

    pub(super) fn emit_hir_array_literal_init(
        &mut self,
        ty: crate::types::TypeRef,
        alloca: PointerValue<'ctx>,
        elements: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let types = self
            .types
            .as_ref()
            .ok_or_else(|| anyhow!("array literal init: TypeRegistry not attached"))?;

        let (element_ref, len) = match types.resolve(ty.id) {
            TypeKind::Array { element, len } => (crate::types::TypeRef { id: *element }, *len),
            other => {
                return Err(anyhow!(
                    "array literal initializer used for non-array type: {:?}",
                    other
                ))
            }
        };

        if elements.len() != len {
            return Err(anyhow!(
                "array literal length mismatch: declared {}, got {}",
                len,
                elements.len()
            ));
        }

        let element_ty = self.aggregate_field_llvm(element_ref)?;
        let array_ty = element_ty.array_type(len as u32);
        let zero = self.i64_type.const_int(0, false);

        for (i, element) in elements.iter().enumerate() {
            let idx = self.i64_type.const_int(i as u64, false);
            let slot = unsafe {
                self.builder
                    .build_in_bounds_gep(array_ty, alloca, &[zero, idx], "array_init_slot")
                    .context("array literal element gep")?
            };
            // A nested literal or fill initializes its slot in place.
            if self.emit_hir_array_init(element_ref, slot, element, func)? {
                continue;
            }
            let value = self.emit_hir_expr(element, func)?;
            if let Some(inner) = self.aggregate_llvm_type(element_ref)? {
                // A struct or nested array element is copied from its source.
                self.emit_copy_from(slot, value, inner, func)?;
                continue;
            }
            let value = self.wrap_to_width(value, element_ref)?;
            let value = self.narrow_for_storage(value, element_ref)?;
            self.builder
                .build_store(slot, value)
                .context("array literal element store")?;
        }

        Ok(())
    }

    /// Initializes the array at `dst` from a literal or a fill; `false` when
    /// `value` is neither.
    pub(super) fn emit_hir_array_init(
        &mut self,
        ty: crate::types::TypeRef,
        dst: PointerValue<'ctx>,
        value: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<bool> {
        match &value.kind {
            crate::hir::HirExprKind::ArrayLiteral { elements } => {
                self.emit_hir_array_literal_init(ty, dst, elements, func)?
            }
            crate::hir::HirExprKind::ArrayFill { value } => {
                self.emit_hir_array_fill(ty, dst, value, func)?
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// `[v; N]`: `v` runs once, also for `N = 0`, then one IR loop stores it.
    fn emit_hir_array_fill(
        &mut self,
        ty: crate::types::TypeRef,
        dst: PointerValue<'ctx>,
        value: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let (element_ref, len) = match self.types.as_ref().map(|types| types.resolve(ty.id)) {
            Some(TypeKind::Array { element, len }) => {
                (crate::types::TypeRef { id: *element }, *len)
            }
            _ => return Err(anyhow!("array fill used for a non-array type")),
        };
        let element_ty = self.aggregate_field_llvm(element_ref)?;
        let array_ty = element_ty.array_type(len as u32);

        // Either the address of the aggregate to copy, or the scalar to store.
        let nested = matches!(
            value.kind,
            crate::hir::HirExprKind::ArrayLiteral { .. }
                | crate::hir::HirExprKind::ArrayFill { .. }
        );
        // A nested value is built in slot 0, so no second element is on the stack.
        let built_in_slot = nested && len > 0;
        let (source, scalar) = if nested {
            let held = if built_in_slot {
                let zero = self.i64_type.const_zero();
                unsafe {
                    self.builder
                        .build_in_bounds_gep(array_ty, dst, &[zero, zero], "afill_first")?
                }
            } else {
                self.create_entry_alloca_typed(func, "fill_value", element_ty)
            };
            self.emit_hir_array_init(element_ref, held, value, func)?;
            (Some(held), None)
        } else {
            let emitted = self.emit_hir_expr(value, func)?;
            if self.aggregate_llvm_type(element_ref)?.is_some() {
                let held = self.builder.build_int_to_ptr(
                    emitted,
                    self.i64_type.ptr_type(AddressSpace::default()),
                    "fill_src",
                )?;
                (Some(held), None)
            } else {
                let emitted = self.wrap_to_width(emitted, element_ref)?;
                (None, Some(self.narrow_for_storage(emitted, element_ref)?))
            }
        };

        let zero = self.i64_type.const_zero();
        let start = self.i64_type.const_int(u64::from(built_in_slot), false);
        let preheader = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("array fill: no insertion block"))?;
        let cond_bb = self.context.append_basic_block(func, "afill.cond");
        let body_bb = self.context.append_basic_block(func, "afill.body");
        let exit_bb = self.context.append_basic_block(func, "afill.exit");
        self.builder.build_unconditional_branch(cond_bb)?;

        self.builder.position_at_end(cond_bb);
        let index = self.builder.build_phi(self.i64_type, "afill_i")?;
        index.add_incoming(&[(&start, preheader)]);
        let index_val = index.as_basic_value().into_int_value();
        let more = self.builder.build_int_compare(
            IntPredicate::ULT,
            index_val,
            self.i64_type.const_int(len as u64, false),
            "afill_more",
        )?;
        self.builder
            .build_conditional_branch(more, body_bb, exit_bb)?;

        self.builder.position_at_end(body_bb);
        let slot = unsafe {
            self.builder
                .build_in_bounds_gep(array_ty, dst, &[zero, index_val], "afill_slot")?
        };
        if let Some(source) = source {
            self.emit_copy(slot, source, element_ty, "afill_v", func)?;
        } else if let Some(scalar) = scalar {
            self.builder.build_store(slot, scalar)?;
        }
        let next = self.builder.build_int_add(
            index_val,
            self.i64_type.const_int(1, false),
            "afill_next",
        )?;
        let tail = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("array fill: no insertion block"))?;
        self.builder.build_unconditional_branch(cond_bb)?;
        index.add_incoming(&[(&next, tail)]);
        self.builder.position_at_end(exit_bb);
        Ok(())
    }

    pub(super) fn emit_hir_index_load(
        &mut self,
        base: &crate::hir::HirExpr,
        index: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let (slot, element_ty, element_ref) =
            self.emit_element_slot(base, index, func, "array_index_slot")?;
        if element_ty.is_array_type() || element_ty.is_struct_type() {
            // An aggregate element is the address of its slot.
            return self
                .builder
                .build_ptr_to_int(slot, self.i64_type, "array_element_addr")
                .context("array element address");
        }
        let storage_ty = self.bits_storage_type(element_ty);
        let align = match storage_ty {
            BasicTypeEnum::IntType(int) => self.hardware_alignment(base, int),
            _ => None,
        };
        let loaded = if align.is_some() {
            self.emit_mmio_volatile_read(storage_ty, slot, "array_index_load", align)?
        } else {
            self.builder
                .build_load(storage_ty, slot, "array_index_load")
                .context("array index load")?
        };
        self.widen_from_storage(loaded.into_int_value(), element_ref)
    }

    /// Address of `base[index]` after the bounds guard (aggregate elements).
    pub(super) fn emit_hir_index_slot(
        &mut self,
        base: &crate::hir::HirExpr,
        index: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        let (slot, ..) = self
            .emit_element_slot(base, index, func, "array_place_slot")
            .context("array place gep")?;
        Ok(slot)
    }

    pub(super) fn is_view_type(&self, id: crate::types::TypeId) -> bool {
        let kind = self.types.as_ref().map(|types| types.resolve(id));
        matches!(kind, Some(TypeKind::Slice { .. } | TypeKind::TextView))
    }

    /// Data address and run-time length of the view parameter `base`; `None`
    /// for every other expression.
    pub(super) fn view_parts(
        &self,
        base: &crate::hir::HirExpr,
    ) -> Result<Option<(PointerValue<'ctx>, IntValue<'ctx>)>> {
        let crate::hir::HirExprKind::Local(local) = &base.kind else {
            return Ok(None);
        };
        let Some(len) = self.view_lens.get(&local.0).copied() else {
            return Ok(None);
        };
        let address = self
            .builder
            .build_load(self.i64_type, self.local_ptr(local.0)?, "view_load")?
            .into_int_value();
        let pointer = self.context.ptr_type(AddressSpace::default());
        let data = self
            .builder
            .build_int_to_ptr(address, pointer, "view_data")?;
        Ok(Some((data, len)))
    }

    /// The two ABI words of a view argument: a caller's view as it is, or a
    /// whole fixed-array place with its constant length.
    pub(super) fn emit_view_argument(
        &mut self,
        arg: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<(PointerValue<'ctx>, IntValue<'ctx>)> {
        if let Some(parts) = self.view_parts(arg)? {
            return Ok(parts);
        }
        let array_ty = self
            .array_llvm_type(arg.ty)?
            .ok_or_else(|| anyhow!("view argument is not a fixed array"))?;
        let address = self.emit_hir_expr(arg, func)?;
        let data = self.int_to_array_ptr(address, array_ty)?;
        let len = self.i64_type.const_int(u64::from(array_ty.len()), false);
        Ok((data, len))
    }

    /// Evaluate the base and both bounds of an array part. Nothing is checked
    /// yet: that happens after every argument of the call ran.
    pub(super) fn emit_array_part(
        &mut self,
        part: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
    ) -> Result<ArrayPart<'ctx>> {
        let crate::hir::HirExprKind::Part {
            base,
            start,
            end,
            inclusive,
            ..
        } = &part.kind
        else {
            return Err(anyhow!("view argument is not a part"));
        };
        let element = match self.types.as_ref().map(|types| types.resolve(part.ty.id)) {
            Some(TypeKind::Slice { element }) => crate::types::TypeRef { id: *element },
            _ => return Err(anyhow!("part is not an array view")),
        };
        let element = self.aggregate_field_llvm(element)?;
        let (data, len) = self.emit_view_argument(base, func)?;
        let start = self.emit_hir_expr(start, func)?;
        let end = self.emit_hir_expr(end, func)?;
        Ok(ArrayPart {
            element,
            data,
            len,
            start,
            end,
            inclusive: *inclusive,
        })
    }

    /// Check `0 <= start <= end <= len`, or `end < len` when the end is included,
    /// and give the two words of the view.
    pub(super) fn form_array_part(
        &mut self,
        part: ArrayPart<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<(PointerValue<'ctx>, IntValue<'ctx>)> {
        // Unsigned compares also reject negative bounds; nothing can overflow.
        let ok = self.range_is_valid(part.start, part.end, part.len, part.inclusive)?;
        let failure = self.index_oob_failure_fn()?;
        let ok_bb = self.context.append_basic_block(func, "part_ok");
        let fail_bb = self.context.append_basic_block(func, "part_fail");
        self.builder.build_conditional_branch(ok, ok_bb, fail_bb)?;
        self.builder.position_at_end(fail_bb);
        self.builder.build_call(failure, &[], "")?;
        self.builder.build_unreachable()?;
        self.builder.position_at_end(ok_bb);
        let data = unsafe {
            self.builder
                .build_in_bounds_gep(part.element, part.data, &[part.start], "part_data")?
        };
        let end = self.end_behind(part.end, part.inclusive)?;
        let len = self.builder.build_int_sub(end, part.start, "part_len")?;
        Ok((data, len))
    }

    /// The first place behind a range. Call it after the check: an included end
    /// is below a length there, so `end + 1` cannot overflow.
    pub(super) fn end_behind(
        &self,
        end: IntValue<'ctx>,
        inclusive: bool,
    ) -> Result<IntValue<'ctx>> {
        if !inclusive {
            return Ok(end);
        }
        let one = end.get_type().const_int(1, false);
        Ok(self.builder.build_int_add(end, one, "range_end_behind")?)
    }

    /// `i1`: `0 <= start <= end <= len`, or `end < len` when the end is included.
    pub(super) fn range_is_valid(
        &self,
        start: IntValue<'ctx>,
        end: IntValue<'ctx>,
        len: IntValue<'ctx>,
        inclusive: bool,
    ) -> Result<IntValue<'ctx>> {
        let end_rule = if inclusive {
            IntPredicate::ULT
        } else {
            IntPredicate::ULE
        };
        let end_ok = self
            .builder
            .build_int_compare(end_rule, end, len, "range_end_ok")?;
        let start_ok =
            self.builder
                .build_int_compare(IntPredicate::ULE, start, end, "range_start_ok")?;
        Ok(self.builder.build_and(start_ok, end_ok, "range_ok")?)
    }

    /// Address of `base[index]` after the bounds guard, for a fixed array or a
    /// view, with the element's LLVM and HIR types.
    fn emit_element_slot(
        &mut self,
        base: &crate::hir::HirExpr,
        index: &crate::hir::HirExpr,
        func: FunctionValue<'ctx>,
        name: &str,
    ) -> Result<(
        PointerValue<'ctx>,
        BasicTypeEnum<'ctx>,
        crate::types::TypeRef,
    )> {
        if let Some((data, len)) = self.view_parts(base)? {
            let element = match self.types.as_ref().map(|types| types.resolve(base.ty.id)) {
                Some(TypeKind::Slice { element }) => crate::types::TypeRef { id: *element },
                _ => return Err(anyhow!("view base is not a view")),
            };
            let element_ty = self.aggregate_field_llvm(element)?;
            let idx = self.emit_hir_expr(index, func)?;
            self.emit_index_bounds_guard(idx, len, func)?;
            let slot = unsafe {
                self.builder
                    .build_in_bounds_gep(element_ty, data, &[idx], name)
                    .context("view index gep")?
            };
            return Ok((slot, element_ty, element));
        }
        let (array_ty, element_ty, element, ptr) =
            if matches!(base.kind, crate::hir::HirExprKind::Local(_)) {
                self.local_array_info(base)?
            } else {
                self.computed_array_info(base, func)?
            };
        let zero = self.i64_type.const_int(0, false);
        let idx = self.emit_hir_expr(index, func)?;
        let len = self.i64_type.const_int(u64::from(array_ty.len()), false);
        self.emit_index_bounds_guard(idx, len, func)?;
        let slot = unsafe {
            self.builder
                .build_in_bounds_gep(array_ty, ptr, &[zero, idx], name)
                .context("array index gep")?
        };
        Ok((slot, element_ty, element))
    }

    /// LLVM `[N x T]` type of a HIR fixed-array type; `None` for every other type.
    pub(super) fn array_llvm_type(
        &self,
        ty: crate::types::TypeRef,
    ) -> Result<Option<inkwell::types::ArrayType<'ctx>>> {
        match self.types.as_ref().map(|types| types.resolve(ty.id)) {
            Some(TypeKind::Array { .. }) => Ok(Some(self.hir_type_to_llvm(ty)?.into_array_type())),
            _ => Ok(None),
        }
    }

    pub(super) fn int_to_array_ptr(
        &self,
        address: IntValue<'ctx>,
        array_ty: inkwell::types::ArrayType<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        self.builder
            .build_int_to_ptr(
                address,
                array_ty.ptr_type(AddressSpace::default()),
                "array_src",
            )
            .context("array address int->ptr")
    }

    /// Copy a fixed array with an explicit IR loop (element-wise, recursive for
    /// nested arrays). Never `llvm.memcpy`/`memmove`/`memset` and never a
    /// first-class `[N x T]` load or store, so no backend aggregate move can
    /// introduce a libc symbol (LG-001, A8-1/A12-2 precedent). Floats copy as
    /// their bit pattern. Leaves the builder after the loop.
    pub(super) fn emit_array_copy(
        &mut self,
        dst: PointerValue<'ctx>,
        src: PointerValue<'ctx>,
        array_ty: inkwell::types::ArrayType<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let zero = self.i64_type.const_zero();
        let len = self.i64_type.const_int(array_ty.len() as u64, false);
        let preheader = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("array copy: no insertion block"))?;
        let cond_bb = self.context.append_basic_block(func, "acopy.cond");
        let body_bb = self.context.append_basic_block(func, "acopy.body");
        let exit_bb = self.context.append_basic_block(func, "acopy.exit");
        self.builder
            .build_unconditional_branch(cond_bb)
            .context("array copy entry branch")?;

        self.builder.position_at_end(cond_bb);
        let index = self
            .builder
            .build_phi(self.i64_type, "acopy_i")
            .context("array copy index phi")?;
        index.add_incoming(&[(&zero, preheader)]);
        let index_val = index.as_basic_value().into_int_value();
        let more = self
            .builder
            .build_int_compare(IntPredicate::ULT, index_val, len, "acopy_more")
            .context("array copy compare")?;
        self.builder
            .build_conditional_branch(more, body_bb, exit_bb)
            .context("array copy branch")?;

        self.builder.position_at_end(body_bb);
        let dst_slot = unsafe {
            self.builder
                .build_in_bounds_gep(array_ty, dst, &[zero, index_val], "acopy_dst")
                .context("array copy dst gep")?
        };
        let src_slot = unsafe {
            self.builder
                .build_in_bounds_gep(array_ty, src, &[zero, index_val], "acopy_src")
                .context("array copy src gep")?
        };
        self.emit_copy(
            dst_slot,
            src_slot,
            array_ty.get_element_type(),
            "acopy_v",
            func,
        )?;
        let next = self
            .builder
            .build_int_add(index_val, self.i64_type.const_int(1, false), "acopy_next")
            .context("array copy increment")?;
        let tail = self
            .builder
            .get_insert_block()
            .ok_or_else(|| anyhow!("array copy: no insertion block"))?;
        self.builder
            .build_unconditional_branch(cond_bb)
            .context("array copy back edge")?;
        index.add_incoming(&[(&next, tail)]);
        self.builder.position_at_end(exit_bb);
        Ok(())
    }

    /// Copy one stored value of LLVM type `ty`: structs field by field, arrays
    /// element by element, scalars by one load and store. Same restrictions as
    /// `emit_array_copy`.
    fn emit_copy(
        &mut self,
        dst: PointerValue<'ctx>,
        src: PointerValue<'ctx>,
        ty: BasicTypeEnum<'ctx>,
        name: &str,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        match ty {
            BasicTypeEnum::ArrayType(array_ty) => self.emit_array_copy(dst, src, array_ty, func),
            BasicTypeEnum::StructType(struct_ty) => {
                if inline_copies(ty, MAX_INLINE_COPIES) > MAX_INLINE_COPIES {
                    let copy = self.struct_copy_fn(struct_ty)?;
                    self.builder
                        .build_call(copy, &[dst.into(), src.into()], "")
                        .context("struct copy call")?;
                    return Ok(());
                }
                self.emit_field_copies(dst, src, struct_ty, func)
            }
            scalar => {
                let value = self
                    .builder
                    .build_load(self.bits_storage_type(scalar), src, name)
                    .context("array copy load")?;
                self.builder
                    .build_store(dst, value)
                    .context("array copy store")?;
                Ok(())
            }
        }
    }

    fn emit_field_copies(
        &mut self,
        dst: PointerValue<'ctx>,
        src: PointerValue<'ctx>,
        struct_ty: StructType<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        for (i, field) in struct_ty.get_field_types().into_iter().enumerate() {
            let src_field = self
                .builder
                .build_struct_gep(struct_ty, src, i as u32, "scopy_src")?;
            let dst_field = self
                .builder
                .build_struct_gep(struct_ty, dst, i as u32, "scopy_dst")?;
            self.emit_copy(dst_field, src_field, field, "scopy_v", func)?;
        }
        Ok(())
    }

    /// `(dst, src)` copies one large struct. Its large fields have a function of
    /// their own, so the code stays as small as the declarations.
    fn struct_copy_fn(&mut self, struct_ty: StructType<'ctx>) -> Result<FunctionValue<'ctx>> {
        if let Some((_, built)) = self.struct_copies.iter().find(|(ty, _)| *ty == struct_ty) {
            return Ok(*built);
        }
        let resume = self.builder.get_insert_block();
        let ptr = self.context.i8_type().ptr_type(AddressSpace::default());
        let copy = self.module.add_function(
            &format!("__ldx_copy_{}", self.struct_copies.len()),
            self.context
                .void_type()
                .fn_type(&[ptr.into(), ptr.into()], false),
            Some(inkwell::module::Linkage::Internal),
        );
        self.struct_copies.push((struct_ty, copy));
        let entry = self.context.append_basic_block(copy, "entry");
        self.builder.position_at_end(entry);
        let [dst, src] = [0, 1].map(|index| copy.get_nth_param(index));
        let (Some(dst), Some(src)) = (dst, src) else {
            return Err(anyhow!("struct copy function has no parameters"));
        };
        self.emit_field_copies(
            dst.into_pointer_value(),
            src.into_pointer_value(),
            struct_ty,
            copy,
        )?;
        self.builder.build_return(None).context("struct copy end")?;
        if let Some(block) = resume {
            self.builder.position_at_end(block);
        }
        Ok(copy)
    }

    /// Zero a tagged instance by copying a constant: the copies of it later
    /// read every byte, and no `memset` symbol may appear.
    fn emit_zeroed(
        &mut self,
        dst: PointerValue<'ctx>,
        ty: inkwell::types::StructType<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let zero = self.module.add_global(ty, None, "tagged_zero");
        zero.set_initializer(&ty.const_zero());
        zero.set_constant(true);
        zero.set_linkage(inkwell::module::Linkage::Private);
        self.emit_copy(dst, zero.as_pointer_value(), ty.into(), "zero_v", func)
    }

    /// Copy the aggregate at address `address` into `dst`.
    pub(super) fn emit_copy_from(
        &mut self,
        dst: PointerValue<'ctx>,
        address: IntValue<'ctx>,
        ty: BasicTypeEnum<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let src = self.builder.build_int_to_ptr(
            address,
            self.i64_type.ptr_type(AddressSpace::default()),
            "copy_src",
        )?;
        self.emit_copy(dst, src, ty, "copy_v", func)
    }

    /// Address of a `replace` / `swap` place; indexes run once and are checked.
    fn emit_place_ptr(
        &mut self,
        place: &crate::hir::HirExpr,
        ty: BasicTypeEnum<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        use crate::hir::HirExprKind;
        // Text, structs and arrays evaluate to their address.
        if self.text_capacity_of(place.ty.id).is_none()
            && self.aggregate_llvm_type(place.ty)?.is_none()
        {
            return match &place.kind {
                HirExprKind::Local(local) if !self.hw_decl_addrs.contains_key(&local.0) => {
                    self.local_ptr(local.0)
                }
                HirExprKind::Field {
                    base, field_index, ..
                } => self.struct_field_ptr(base, *field_index, func),
                HirExprKind::Index { base, index } => self.emit_hir_index_slot(base, index, func),
                _ => Err(anyhow!("replace/swap: unsupported place")),
            };
        }
        let address = self.emit_hir_expr(place, func)?;
        Ok(self.builder.build_int_to_ptr(
            address,
            ty.ptr_type(AddressSpace::default()),
            "exchange_place",
        )?)
    }

    /// `swap` exchanges two places; `replace` stores a value and returns the
    /// old one. Both addresses are known before any byte moves.
    pub(super) fn emit_hir_exchange(
        &mut self,
        swap: bool,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        let [place, value] = args else {
            return Err(anyhow!("replace/swap takes two arguments"));
        };
        let ty = self.aggregate_field_llvm(place.ty)?;
        let slot = self.emit_place_ptr(place, ty, func)?;
        let old = self.create_entry_alloca_typed(func, "exchange_old", ty);
        if swap {
            let other = self.emit_place_ptr(value, ty, func)?;
            self.emit_copy(old, slot, ty, "swap_v", func)?;
            self.emit_copy(slot, other, ty, "swap_v", func)?;
            self.emit_copy(other, old, ty, "swap_v", func)?;
            return Ok(self.i64_type.const_zero());
        }
        let in_memory = self.aggregate_llvm_type(place.ty)?.is_some();
        if let Some(capacity) = self.text_capacity_of(place.ty.id) {
            let new = self.new_text_storage(func, capacity, "exchange_new")?;
            self.emit_text_into(new, capacity, value, func)?;
            self.emit_copy(old, slot, ty, "replace_v", func)?;
            self.emit_copy(slot, new, ty, "replace_v", func)?;
        } else if in_memory {
            let address = self.emit_hir_expr(value, func)?;
            self.emit_copy(old, slot, ty, "replace_v", func)?;
            self.emit_copy_from(slot, address, ty, func)?;
        } else {
            let new = self.emit_hir_expr(value, func)?;
            let new = self.wrap_to_width(new, place.ty)?;
            let new = self.narrow_for_storage(new, place.ty)?;
            self.emit_copy(old, slot, ty, "replace_v", func)?;
            self.builder.build_store(slot, new)?;
            let loaded = self
                .builder
                .build_load(self.bits_storage_type(ty), old, "replaced")?;
            return self.widen_from_storage(loaded.into_int_value(), place.ty);
        }
        Ok(self
            .builder
            .build_ptr_to_int(old, self.i64_type, "replaced_addr")?)
    }

    /// OD-LEX-HF7-01 3.2: an aggregate operand that is an existing place keeps
    /// its value when a later operand of the same operation makes a call.
    pub(super) fn hold_operand(
        &mut self,
        operand: &crate::hir::HirExpr,
        address: IntValue<'ctx>,
        ty: crate::types::TypeRef,
        call_follows: bool,
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        use crate::hir::HirExprKind;
        let is_place = matches!(
            operand.kind,
            HirExprKind::Local(_) | HirExprKind::Field { .. } | HirExprKind::Index { .. }
        );
        if !call_follows || !is_place {
            return Ok(address);
        }
        let Some(aggregate) = self.aggregate_llvm_type(ty)? else {
            return Ok(address);
        };
        let held = self.create_entry_alloca_typed(func, "held_operand", aggregate);
        self.emit_copy_from(held, address, aggregate, func)?;
        Ok(self
            .builder
            .build_ptr_to_int(held, self.i64_type, "held_addr")?)
    }

    pub(super) fn emit_hir_index_store(
        &mut self,
        base: &crate::hir::HirExpr,
        index: &crate::hir::HirExpr,
        value: IntValue<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let (slot, _, element_ref) = self
            .emit_element_slot(base, index, func, "array_assign_slot")
            .context("array assign gep")?;
        let value = self.wrap_to_width(value, element_ref)?;
        let value = self.narrow_for_storage(value, element_ref)?;
        let align = self.hardware_alignment(base, value.get_type());
        if align.is_some() {
            return self.emit_mmio_volatile_write(slot, value.into(), align);
        }
        self.builder
            .build_store(slot, value)
            .context("array assign store")?;
        Ok(())
    }

    /// Guard a dynamic fixed-array index: `idx <u len` or call the noreturn
    /// failure function. An index that is an LLVM constant below `len` (the
    /// gate rejects every other constant index) is provably in bounds and
    /// needs no guard, so constant-index programs stay target-independent. The unsigned compare rejects negative i64 indices.
    /// Leaves the builder positioned in the in-bounds continuation block, so
    /// the `inbounds` GEP emitted next is dominated by the guard.
    fn emit_index_bounds_guard(
        &mut self,
        idx: IntValue<'ctx>,
        len: IntValue<'ctx>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        let idx = match idx.get_type().get_bit_width() {
            64 => idx,
            w if w < 64 => self
                .builder
                .build_int_s_extend(idx, self.i64_type, "array_index_sext")
                .context("array index widen")?,
            w => {
                return Err(anyhow!(
                    "array index of {w} bits exceeds the i64 index model"
                ))
            }
        };
        // A view's length is not a constant, so it is always guarded.
        if let (Some(idx), Some(len)) = (
            idx.get_zero_extended_constant(),
            len.get_zero_extended_constant(),
        ) {
            if idx < len {
                return Ok(());
            }
        }
        let failure = self.index_oob_failure_fn()?;
        let in_bounds = self
            .builder
            .build_int_compare(IntPredicate::ULT, idx, len, "array_in_bounds")
            .context("array bounds compare")?;
        let ok_bb = self.context.append_basic_block(func, "array_bounds_ok");
        let fail_bb = self.context.append_basic_block(func, "array_bounds_fail");
        self.builder
            .build_conditional_branch(in_bounds, ok_bb, fail_bb)
            .context("array bounds branch")?;
        self.builder.position_at_end(fail_bb);
        self.builder
            .build_call(failure, &[], "")
            .context("array bounds failure call")?;
        self.builder
            .build_unreachable()
            .context("array bounds failure unreachable")?;
        self.builder.position_at_end(ok_bb);
        Ok(())
    }

    // ─── Struct registration ───
    /// Register a HIR struct declaration, creating its LLVM struct type.
    pub(super) fn register_hir_struct(
        &mut self,
        struct_decl: &crate::hir::HirStructDecl,
    ) -> Result<()> {
        let field_types: Result<Vec<_>> = struct_decl
            .fields
            .iter()
            .map(|f| self.aggregate_field_llvm(f.ty))
            .collect();
        let field_types = field_types?;
        let struct_type = self.context.struct_type(&field_types, false);
        // TODO(inkwell-0.4.0): StructType::set_name() is not available; name set via symbol table only
        self.hir_struct_types
            .insert(struct_decl.symbol.0, struct_type);
        // Also store by name if we can resolve it
        self.hir_struct_names.insert(
            format!("Struct_{}", struct_decl.symbol.0),
            struct_decl.symbol.0,
        );
        Ok(())
    }

    /// Emit a struct constructor call: `StructName(field1, ...)` → struct value.
    /// Supports: Color(r,g,b,a) → packed u32, Vector2(x,y) → 8-byte struct,
    ///           Rectangle(x,y,w,h) → 16-byte struct.
    pub(super) fn emit_hir_struct_constructor(
        &mut self,
        struct_name: &str,
        args: &[crate::hir::HirExpr],
        func: FunctionValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        match struct_name {
            // ─── Color(r,g,b,a) → packed u32 → i64 ───
            "Color" if args.len() == 4 => {
                let mut packed: u32 = 0;
                for (i, arg) in args.iter().enumerate() {
                    match &arg.kind {
                        crate::hir::HirExprKind::Literal(crate::hir::LiteralAst::Integer(v))
                            if *v >= 0 && *v <= 255 =>
                        {
                            packed |= (*v as u32) << (24 - i * 8);
                        }
                        _ => {
                            return Err(anyhow!(
                                "Color constructor with a non-literal argument reached LLVM lowering; the semantic gate rejects it"
                            ));
                        }
                    }
                }
                Ok(self.i64_type.const_int(packed as u64, false))
            }

            // ─── Vector2(x: f32, y: f32) → 8-byte struct → i64 ───
            "Vector2" if args.len() == 2 => {
                // Use a 2×f32 struct instead of vec_type (inkwell 0.4.0 compat)
                let vec2_type = self.context.struct_type(
                    &[
                        self.context.f32_type().into(),
                        self.context.f32_type().into(),
                    ],
                    false,
                );
                let alloca = self.create_entry_alloca_typed(
                    func,
                    &format!("vec2_{}_tmp", struct_name),
                    vec2_type.into(),
                );
                for (i, arg) in args.iter().enumerate() {
                    let val = self.emit_hir_expr(arg, func)?;
                    // Cast i64 arg to f32 via bitcast: truncate i64 → i32, then bitcast to f32
                    let i32_val = self
                        .builder
                        .build_int_truncate(
                            val,
                            self.context.i32_type(),
                            &format!("vec2_i32_{}", i),
                        )
                        .unwrap_or(val);
                    let f32_val = self
                        .builder
                        .build_bit_cast(
                            i32_val,
                            self.context.f32_type(),
                            &format!("vec2_f32_{}", i),
                        )
                        .context("Vector2 i32→f32 bitcast")?;
                    let field_ptr = unsafe {
                        self.builder
                            .build_struct_gep(
                                vec2_type,
                                alloca,
                                i as u32,
                                &format!("vec2_field_{}", i),
                            )
                            .context("Vector2 field gep")?
                    };
                    self.builder
                        .build_store(field_ptr, f32_val)
                        .context("Vector2 field store")?;
                }
                // For by-value return on x86_64: pack into i64
                let ptr_as_int = self
                    .builder
                    .build_ptr_to_int(alloca, self.i64_type, "vec2_ptr")
                    .context("Vector2 ptr to int")?;
                Ok(ptr_as_int)
            }

            // ─── Rectangle(x, y, width, height: f32) → 16-byte struct ───
            "Rectangle" if args.len() == 4 => {
                let rect_type = self.context.struct_type(
                    &[
                        self.context.f32_type().into(),
                        self.context.f32_type().into(),
                        self.context.f32_type().into(),
                        self.context.f32_type().into(),
                    ],
                    false,
                );
                let alloca = self.create_entry_alloca_typed(func, "rect_tmp", rect_type.into());
                for (i, arg) in args.iter().enumerate() {
                    let val = self.emit_hir_expr(arg, func)?;
                    // Cast i64 arg to f32: truncate i64 → i32, then bitcast to f32
                    let i32_val = self
                        .builder
                        .build_int_truncate(
                            val,
                            self.context.i32_type(),
                            &format!("rect_i32_{}", i),
                        )
                        .unwrap_or(val);
                    let f32_val = self
                        .builder
                        .build_bit_cast(
                            i32_val,
                            self.context.f32_type(),
                            &format!("rect_f32_{}", i),
                        )
                        .context("Rectangle i32→f32 bitcast")?;
                    let field_ptr = unsafe {
                        self.builder
                            .build_struct_gep(
                                rect_type,
                                alloca,
                                i as u32,
                                &format!("rect_field_{}", i),
                            )
                            .context("Rectangle field gep")?
                    };
                    self.builder
                        .build_store(field_ptr, f32_val)
                        .context("Rectangle field store")?;
                }
                // Return pointer as i64 (pass-by-reference pattern)
                let ptr_as_int = self
                    .builder
                    .build_ptr_to_int(alloca, self.i64_type, "rect_ptr")
                    .context("Rectangle ptr to int")?;
                Ok(ptr_as_int)
            }

            // ─── Generic user struct (registry layout) ───
            _ => {
                let id = self
                    .types
                    .as_ref()
                    .and_then(|t| t.find_struct_by_name(struct_name).map(|(id, _)| id));
                let tag = match args.first().map(|arg| &arg.kind) {
                    Some(crate::hir::HirExprKind::Literal(crate::hir::LiteralAst::Integer(
                        tag,
                    ))) => Some(*tag),
                    _ => None,
                };
                let layout = match id.map(|id| self.storage_layout(id)).transpose()?.flatten() {
                    // A tagged constructor is generated with a literal tag.
                    Some(l) if !LayoutEngine::is_tagged(&l) || tag.is_some() => l,
                    _ => {
                        return Err(anyhow!(
                            "unsupported codegen path: struct constructor requires a resolved struct layout"
                        ));
                    }
                };
                let struct_type = self.struct_llvm_type(&layout)?;
                let alloca = self.create_entry_alloca_typed(
                    func,
                    &format!("struct_{}_tmp", struct_name),
                    struct_type.into(),
                );
                // Variants share storage: a constructor passes the tag and the
                // values of its own variant only.
                let fields = match tag.filter(|_| LayoutEngine::is_tagged(&layout)) {
                    Some(tag) => {
                        self.emit_zeroed(alloca, struct_type, func)?;
                        LayoutEngine::constructor_fields(&layout, tag)
                    }
                    None => (0..args.len()).collect(),
                };
                for (position, arg) in args.iter().enumerate() {
                    let i = *fields
                        .get(position)
                        .ok_or_else(|| anyhow!("struct constructor has too many arguments"))?;
                    if let Some(capacity) = layout
                        .fields
                        .get(i)
                        .and_then(|field| self.text_capacity_of(field.ty))
                    {
                        // Inline text field: copy the contents into the aggregate.
                        let field_ptr = self
                            .field_ptr(&layout, struct_type, alloca, i, &format!("field_{}", i))
                            .context("struct text field gep")?;
                        self.emit_text_into(field_ptr, capacity, arg, func)?;
                        continue;
                    }
                    let field_ref = layout.fields.get(i).map(|f| self.type_ref(f.ty));
                    let val = self.emit_hir_expr(arg, func)?;
                    let val = match field_ref {
                        Some(field_ref) => {
                            let wrapped = self.wrap_to_width(val, field_ref)?;
                            self.narrow_for_storage(wrapped, field_ref)?
                        }
                        None => val,
                    };
                    let field_ptr = self
                        .field_ptr(&layout, struct_type, alloca, i, &format!("field_{}", i))
                        .context("struct field gep")?;

                    self.store_struct_field(field_ptr, val, field_ref, func)
                        .context("struct field store")?;
                }
                let ptr_as_int = self
                    .builder
                    .build_ptr_to_int(
                        alloca,
                        self.i64_type,
                        &format!("struct_{}_ptr", struct_name),
                    )
                    .context("struct ptr to int")?;
                Ok(ptr_as_int)
            }
        }
    }
}

/// Whether evaluating `expr` makes a call.
pub(super) fn contains_call(expr: &crate::hir::HirExpr) -> bool {
    use crate::hir::HirExprKind as K;
    match &expr.kind {
        K::Call { .. } | K::CallRef { .. } => true,
        K::FunctionRef { .. }
        | K::Literal(_)
        | K::Local(_)
        | K::Global(_)
        | K::OptionNone
        | K::Join { .. }
        | K::ChannelTryRecv { .. }
        | K::Yield => false,
        K::Binary { left, right, .. } => contains_call(left) || contains_call(right),
        K::Unary { expr, .. } | K::Cast { expr, .. } => contains_call(expr),
        K::Try { value, .. }
        | K::ResultOk { value }
        | K::ResultErr { value }
        | K::OptionSome { value }
        | K::ChannelTrySend { value, .. } => contains_call(value),
        K::Field { base, .. } => contains_call(base),
        K::Index { base, index } => contains_call(base) || contains_call(index),
        K::Part {
            base, start, end, ..
        } => contains_call(base) || contains_call(start) || contains_call(end),
        K::Spawn { args, .. } => args.iter().any(contains_call),
        K::ArrayLiteral { elements } => elements.iter().any(contains_call),
        K::ArrayFill { value } => contains_call(value),
        K::ChannelCreate { capacity } => contains_call(capacity),
        K::ChannelSend { channel, value } => contains_call(channel) || contains_call(value),
        K::ChannelRecv { channel } => contains_call(channel),
        K::Sleep { duration_ms } => contains_call(duration_ms),
        K::ChannelTimeoutRecv { timeout_ms, .. } => contains_call(timeout_ms),
    }
}
