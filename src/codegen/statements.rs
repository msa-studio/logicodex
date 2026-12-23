//! Lowers HIR blocks and statements, dispatching to expression and control-flow emitters. Extension point: emit_hir_stmt for new statement kinds.
use super::aggregates::contains_call;
use super::*;

impl<'ctx> LlvmCompiler<'ctx> {
    pub(super) fn emit_hir_block(
        &mut self,
        block: &crate::hir::HirBlock,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        for stmt in &block.statements {
            if self.current_block_has_terminator() {
                break;
            }
            self.emit_hir_stmt(&stmt.node, func)?;
        }
        Ok(())
    }

    fn emit_hir_stmt(
        &mut self,
        stmt: &crate::hir::HirStmt,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        use crate::hir::HirStmt;
        match stmt {
            HirStmt::Let { local, ty, value } => {
                let alloca_ty = self.hir_type_to_llvm(*ty)?;
                let name = format!("local_{}", local.0);
                // Inside a loop an in-place alloca would grow the stack every turn.
                let alloca = if self.loop_targets.is_empty() {
                    self.builder
                        .build_alloca(alloca_ty, &name)
                        .context("failed to allocate local")?
                } else {
                    self.create_entry_alloca_typed(func, &name, alloca_ty)
                };

                if let Some(capacity) = self.text_capacity_of(ty.id) {
                    let storage =
                        self.new_text_storage(func, capacity, &format!("text_{}", local.0))?;
                    if let Some(val_expr) = value {
                        self.emit_text_into(storage, capacity, val_expr, func)?;
                    }
                    let address = self
                        .builder
                        .build_ptr_to_int(storage, self.i64_type, "text_addr")
                        .context("text local address")?;
                    self.builder
                        .build_store(alloca, address)
                        .context("failed to store text local address")?;
                } else if let Some(struct_ty) = self.resolve_struct_llvm(*ty)? {
                    // OD-LEX-HF7-01: the local owns its bytes; the slot keeps their address.
                    let storage = self.create_entry_alloca_typed(
                        func,
                        &format!("struct_{}", local.0),
                        struct_ty.into(),
                    );
                    if let Some(val_expr) = value {
                        let address = self.emit_hir_expr(val_expr, func)?;
                        self.emit_copy_from(storage, address, struct_ty.into(), func)?;
                    }
                    let address =
                        self.builder
                            .build_ptr_to_int(storage, self.i64_type, "struct_addr")?;
                    self.builder.build_store(alloca, address)?;
                } else if let Some(val_expr) = value {
                    if let crate::hir::HirExprKind::ArrayLiteral { elements } = &val_expr.kind {
                        self.emit_hir_array_literal_init(*ty, alloca, elements, func)?;
                    } else if let Some(array_ty) = self.array_llvm_type(*ty)? {
                        // LG-001: `let a: [T; N] = <array value>` copies the source.
                        let address = self.emit_hir_expr(val_expr, func)?;
                        let src = self.int_to_array_ptr(address, array_ty)?;
                        self.emit_array_copy(alloca, src, array_ty, func)?;
                    } else {
                        let val = self.emit_hir_expr(val_expr, func)?;
                        let val = self.wrap_to_width(val, *ty)?;
                        let val = self.narrow_for_storage(val, *ty)?;
                        self.builder
                            .build_store(alloca, val)
                            .context("failed to store let value")?;
                    }
                }

                self.hir_local_allocs.insert(local.0, alloca);
                self.hir_local_types.insert(local.0, *ty);
                Ok(())
            }
            HirStmt::Assign { target, value } => {
                let mmio = matches!(&target.kind, crate::hir::HirExprKind::Local(local_id)
                    if self.hw_decl_addrs.contains_key(&local_id.0));
                if let Some(aggregate) = self.aggregate_llvm_type(target.ty)?.filter(|_| !mmio) {
                    // LG-001 / OD-LEX-HF7-01: copy the source bytes into the place.
                    let address = self.emit_hir_expr(value, func)?;
                    let address =
                        self.hold_operand(value, address, target.ty, contains_call(target), func)?;
                    let dst = match &target.kind {
                        crate::hir::HirExprKind::Local(local_id) => {
                            let slot = self.local_ptr(local_id.0)?;
                            if aggregate.is_struct_type() {
                                // Never rebound: an `inout` slot holds the caller's address.
                                let held = self
                                    .builder
                                    .build_load(self.i64_type, slot, "struct_dst_addr")?
                                    .into_int_value();
                                self.builder.build_int_to_ptr(
                                    held,
                                    self.i64_type.ptr_type(AddressSpace::default()),
                                    "struct_dst",
                                )?
                            } else {
                                slot
                            }
                        }
                        crate::hir::HirExprKind::Index { base, index } => {
                            self.emit_hir_index_slot(base, index, func)?
                        }
                        crate::hir::HirExprKind::Field {
                            base, field_index, ..
                        } if aggregate.is_struct_type() => {
                            self.struct_field_ptr(base, *field_index, func)?
                        }
                        _ => {
                            return Err(anyhow!(
                                "array assignment target is not a local or an array element"
                            ))
                        }
                    };
                    self.emit_copy_from(dst, address, aggregate, func)?;
                    return Ok(());
                }
                if let (Some(capacity), crate::hir::HirExprKind::Local(local_id)) =
                    (self.text_capacity_of(target.ty.id), &target.kind)
                {
                    // Rewrite the owned storage in place (also for `inout`).
                    let slot = self.local_ptr(local_id.0)?;
                    let address = self
                        .builder
                        .build_load(self.i64_type, slot, "text_dst_addr")
                        .context("text assign address")?
                        .into_int_value();
                    let dst = self.text_ptr_from_int(address, capacity)?;
                    self.emit_text_into(dst, capacity, value, func)?;
                    return Ok(());
                }
                if let (
                    Some(capacity),
                    crate::hir::HirExprKind::Field {
                        base, field_index, ..
                    },
                ) = (self.text_capacity_of(target.ty.id), &target.kind)
                {
                    // Inline text field: rewrite the field bytes in place.
                    let dst = self.struct_field_ptr(base, *field_index, func)?;
                    self.emit_text_into(dst, capacity, value, func)?;
                    return Ok(());
                }
                let val = self.emit_hir_expr(value, func)?;
                match &target.kind {
                    crate::hir::HirExprKind::Local(local_id) => {
                        let val = match self.hir_local_types.get(&local_id.0).copied() {
                            Some(lty) => {
                                let wrapped = self.wrap_to_width(val, lty)?;
                                if self.hw_decl_addrs.contains_key(&local_id.0) {
                                    wrapped
                                } else {
                                    self.narrow_for_storage(wrapped, lty)?
                                }
                            }
                            None => val,
                        };
                        let ptr = self.local_ptr(local_id.0)?;
                        if self.hw_zone_depth > 0 {
                            self.emit_mmio_volatile_write(ptr, val.into())?;
                        } else {
                            self.builder
                                .build_store(ptr, val)
                                .context("failed to store assign value")?;
                        }
                    }
                    crate::hir::HirExprKind::Index { base, index } => {
                        self.emit_hir_index_store(base, index, val, func)?;
                    }
                    crate::hir::HirExprKind::Field {
                        base, field_index, ..
                    } => {
                        // p.field = val: int->ptr the struct i64, gep field, store.
                        let base_val = self.emit_hir_expr(base, func)?;
                        let layout = match self.types.as_ref() {
                            Some(t) => match t.resolve(base.ty.id) {
                                crate::types::TypeKind::Struct(lid) => {
                                    t.get_struct_layout(*lid).cloned()
                                }
                                _ => None,
                            },
                            None => None,
                        };
                        if let Some(layout) = layout {
                            let mut field_llvm: Vec<BasicTypeEnum<'ctx>> =
                                Vec::with_capacity(layout.fields.len());
                            for f in &layout.fields {
                                field_llvm.push(
                                    self.aggregate_field_llvm(crate::types::TypeRef { id: f.ty })?,
                                );
                            }
                            let struct_type = self.context.struct_type(&field_llvm, false);
                            let ptr = self
                                .builder
                                .build_int_to_ptr(
                                    base_val,
                                    struct_type.ptr_type(AddressSpace::default()),
                                    "assign_base_ptr",
                                )
                                .context("field assign int->ptr")?;
                            let field_ptr = unsafe {
                                self.builder
                                    .build_struct_gep(
                                        struct_type,
                                        ptr,
                                        *field_index as u32,
                                        "assign_field_ptr",
                                    )
                                    .context("field assign gep")?
                            };
                            let fty = crate::types::TypeRef {
                                id: layout.fields[*field_index].ty,
                            };
                            let val = self.wrap_to_width(val, fty)?;
                            let val = self.narrow_for_storage(val, fty)?;
                            self.builder
                                .build_store(field_ptr, val)
                                .context("field assign store")?;
                        }
                    }
                    _ => {}
                }
                Ok(())
            }
            HirStmt::If {
                condition,
                then_branch,
                else_branch,
                control_origin,
            } => self.emit_hir_if(
                condition,
                then_branch,
                else_branch.as_ref(),
                *control_origin,
                func,
            ),
            HirStmt::While { condition, body } => self.emit_hir_while(condition, body, func),
            HirStmt::Loop { body } => self.emit_hir_loop(body, func),
            HirStmt::Break { .. } => {
                let target = self
                    .loop_targets
                    .last()
                    .ok_or_else(|| anyhow!("break outside loop"))?
                    .break_block;
                self.builder
                    .build_unconditional_branch(target)
                    .context("failed to build break")?;
                Ok(())
            }
            HirStmt::Continue { .. } => {
                let target = self
                    .loop_targets
                    .last()
                    .ok_or_else(|| anyhow!("continue outside loop"))?
                    .continue_block;
                self.builder
                    .build_unconditional_branch(target)
                    .context("failed to build continue")?;
                Ok(())
            }
            HirStmt::UnsafeBlock(block) => self.emit_hir_block(block, func),
            HirStmt::HardwareZone(block) => self.emit_hardware_zone(block, func),
            HirStmt::HardwareDecl { local, ty, address } => {
                // MMIO register: address-backed (no alloca). local_ptr resolves
                // it to inttoptr(address); reads/writes are volatile in a zone.
                self.hw_decl_addrs.insert(local.0, *address);
                self.hir_local_types.insert(local.0, *ty);
                Ok(())
            }
            HirStmt::Expr(expr) => {
                let _ = self.emit_hir_expr(expr, func)?;
                Ok(())
            }
            HirStmt::Return(expr) => {
                if let (Some(val_expr), Some((dest, array_ty))) = (expr, self.current_array_ret) {
                    // LG-001: copy the returned array into the hidden destination.
                    let address = self.emit_hir_expr(val_expr, func)?;
                    let src = self.int_to_array_ptr(address, array_ty)?;
                    self.emit_array_copy(dest, src, array_ty, func)?;
                    self.builder
                        .build_return(None)
                        .context("failed to build array return")?;
                    return Ok(());
                }
                if let (Some(val_expr), Some((sret_ptr, _)), Some(capacity)) = (
                    expr,
                    self.current_sret,
                    self.current_return_ty
                        .and_then(|ty| self.text_capacity_of(ty.id)),
                ) {
                    self.emit_text_into(sret_ptr, capacity, val_expr, func)?;
                    let ret = self
                        .builder
                        .build_ptr_to_int(sret_ptr, self.i64_type, "sret_ret")
                        .context("text sret ptr->int")?;
                    self.builder
                        .build_return(Some(&ret))
                        .context("failed to build text return")?;
                    return Ok(());
                }
                if let Some(val_expr) = expr {
                    let val = self.emit_hir_expr(val_expr, func)?;
                    if let Some((sret_ptr, struct_ty)) = self.current_sret {
                        self.emit_copy_from(sret_ptr, val, struct_ty.into(), func)?;
                        let ret = self
                            .builder
                            .build_ptr_to_int(sret_ptr, self.i64_type, "sret_ret")
                            .context("sret ptr->int")?;
                        self.builder
                            .build_return(Some(&ret))
                            .context("failed to build sret return")?;
                    } else {
                        let val = match self.current_return_ty {
                            Some(rty) => {
                                let wrapped = self.wrap_to_width(val, rty)?;
                                let narrowed = self.narrow_for_storage(wrapped, rty)?;
                                self.bits_to_abi_value(narrowed, rty)?
                            }
                            None => val.into(),
                        };
                        self.builder
                            .build_return(Some(&val))
                            .context("failed to build return")?;
                    }
                } else {
                    self.builder
                        .build_return(None)
                        .context("failed to build void return")?;
                }
                Ok(())
            }
        }
    }
}
