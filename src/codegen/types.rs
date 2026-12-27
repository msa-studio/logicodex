//! Maps HIR and primitive types to LLVM types: integers, floats, structs, storage and function types. Extend here for new type kinds.
use super::*;

impl<'ctx> LlvmCompiler<'ctx> {
    /// Map a Logicodex TypeId to an LLVM BasicTypeEnum.
    pub(super) fn type_id_to_llvm(&self, type_id: TypeId) -> Result<BasicTypeEnum<'ctx>> {
        let types = self.types.as_ref().ok_or_else(|| {
            anyhow!("type_id_to_llvm: TypeRegistry not attached — call with_callables()")
        })?;
        match types.resolve(type_id) {
            TypeKind::Primitive(PrimitiveType::Bool) => Ok(self.bool_type.into()),
            TypeKind::Primitive(prim) if prim.int_bits().is_some() => {
                Ok(self.int_llvm_type(*prim)?.into())
            }
            TypeKind::Primitive(PrimitiveType::F32) => Ok(self.context.f32_type().into()),
            TypeKind::Primitive(PrimitiveType::F64) => Ok(self.context.f64_type().into()),
            TypeKind::Primitive(PrimitiveType::Unit) => Ok(self.context.i8_type().into()), // void represented as i8
            TypeKind::Pointer { .. } => Ok(self
                .context
                .i8_type()
                .ptr_type(inkwell::AddressSpace::default())
                .into()),
            other => Err(anyhow!(
                "type {other:?} is not lowered in callable signatures; the semantic gate rejects it at the extern declaration"
            )),
        }
    }

    pub(super) fn basic_type_fn_type(
        &self,
        ret_type: BasicTypeEnum<'ctx>,
        param_types: &[BasicTypeEnum<'ctx>],
        is_variadic: bool,
    ) -> Result<inkwell::types::FunctionType<'ctx>> {
        basic_type_fn_type(ret_type, param_types, is_variadic)
    }

    /// Emit a HIR function definition into the LLVM module.
    /// If `ty` is a struct, rebuild its LLVM struct type from the registry layout.
    /// Registry layout of a struct. A tagged instance gets its size and offsets
    /// from `LayoutEngine`; codegen computes none.
    pub(super) fn struct_layout(&self, ty: TypeId) -> Result<Option<StructLayout>> {
        let Some(types) = self.types.as_ref() else {
            return Ok(None);
        };
        match types.resolve(ty) {
            crate::types::TypeKind::Struct(id) => self.storage_layout(*id),
            _ => Ok(None),
        }
    }

    pub(super) fn storage_layout(&self, id: StructLayoutId) -> Result<Option<StructLayout>> {
        let Some(types) = self.types.as_ref() else {
            return Ok(None);
        };
        match types.get_struct_layout(id) {
            Some(layout) if LayoutEngine::is_tagged(layout) => LayoutEngine::native(types)
                .tagged_layout(layout)
                .map(Some)
                .map_err(|diagnostic| anyhow!("{diagnostic:?}")),
            layout => Ok(layout.cloned()),
        }
    }

    /// A tagged instance is opaque words of the engine's size; a plain struct
    /// lists its fields. Few words stay separate fields, so copies are
    /// straight-line; many become an array, so copies loop.
    pub(super) fn struct_llvm_type(&self, layout: &StructLayout) -> Result<StructType<'ctx>> {
        if LayoutEngine::is_tagged(layout) {
            let words = u32::try_from(layout.total_size_bytes.div_ceil(8))?;
            let fields: Vec<BasicTypeEnum<'ctx>> = if words <= 8 {
                (0..words).map(|_| self.i64_type.into()).collect()
            } else {
                vec![self.i64_type.array_type(words).into()]
            };
            return Ok(self.context.struct_type(&fields, false));
        }
        let mut fields: Vec<BasicTypeEnum<'ctx>> = Vec::with_capacity(layout.fields.len());
        for field in &layout.fields {
            fields.push(self.aggregate_field_llvm(crate::types::TypeRef { id: field.ty })?);
        }
        Ok(self.context.struct_type(&fields, false))
    }

    pub(super) fn field_ptr(
        &self,
        layout: &StructLayout,
        struct_type: StructType<'ctx>,
        base: PointerValue<'ctx>,
        index: usize,
        name: &str,
    ) -> Result<PointerValue<'ctx>> {
        if !LayoutEngine::is_tagged(layout) {
            return self
                .builder
                .build_struct_gep(struct_type, base, index as u32, name)
                .map_err(anyhow::Error::new);
        }
        // The engine's offset, named as a word of the storage (always 8-aligned).
        let word = layout.fields[index].offset_bytes / 8;
        let in_array = struct_type
            .get_field_type_at_index(0)
            .is_some_and(|field| field.is_array_type());
        if !in_array {
            return self
                .builder
                .build_struct_gep(struct_type, base, word as u32, name)
                .map_err(anyhow::Error::new);
        }
        let zero = self.context.i32_type().const_zero();
        let word = self.i64_type.const_int(word as u64, false);
        unsafe {
            self.builder
                .build_in_bounds_gep(struct_type, base, &[zero, zero, word], name)
                .map_err(anyhow::Error::new)
        }
    }

    pub(super) fn resolve_struct_llvm(
        &self,
        ty: crate::types::TypeRef,
    ) -> Result<Option<inkwell::types::StructType<'ctx>>> {
        // Owned text returns through the same hidden sret buffer as structs.
        if let Some(capacity) = self.text_capacity_of(ty.id) {
            return Ok(Some(self.text_struct_type(capacity)));
        }
        match self.struct_layout(ty.id)? {
            Some(layout) => self.struct_llvm_type(&layout).map(Some),
            None => Ok(None),
        }
    }

    /// Whether a HIR type is `U8..U64`, which selects the unsigned instructions.
    pub(super) fn is_unsigned_type(&self, ty: crate::types::TypeRef) -> bool {
        matches!(
            self.types.as_ref().map(|t| t.resolve(ty.id)),
            Some(TypeKind::Primitive(p)) if p.is_unsigned_int()
        )
    }

    /// Real LLVM integer type of an integer primitive (`I8..U64`).
    pub(super) fn int_llvm_type(&self, prim: PrimitiveType) -> Result<IntType<'ctx>> {
        let bits = prim
            .int_bits()
            .ok_or_else(|| anyhow!("int_llvm_type: {:?} is not an integer primitive", prim))?;
        wrap_width_int_type(self.context, bits)
    }

    /// Integer primitive of a HIR type, when it is narrower than the i64
    /// working width (`None` for i64/u64 and every non-integer type).
    pub(super) fn narrow_int_primitive(&self, ty: crate::types::TypeRef) -> Option<PrimitiveType> {
        match self.types.as_ref()?.resolve(ty.id) {
            TypeKind::Primitive(p) if p.int_bits().is_some_and(|b| b < 64) => Some(*p),
            // `F32` is stored as its 32-bit pattern, zero-extended like a `U32`.
            TypeKind::Primitive(PrimitiveType::F32) => Some(PrimitiveType::U32),
            // `Unit` has a one-byte slot.
            TypeKind::Primitive(PrimitiveType::Unit) => Some(PrimitiveType::U8),
            _ => None,
        }
    }

    /// `F32`/`F64` primitive of a HIR type.
    pub(super) fn float_primitive(&self, ty: crate::types::TypeRef) -> Option<PrimitiveType> {
        match self.types.as_ref()?.resolve(ty.id) {
            TypeKind::Primitive(p @ (PrimitiveType::F32 | PrimitiveType::F64)) => Some(*p),
            _ => None,
        }
    }

    /// Same-width integer type for a float storage type, so a float slot loads
    /// as its bit pattern; other types are returned unchanged.
    pub(super) fn bits_storage_type(&self, ty: BasicTypeEnum<'ctx>) -> BasicTypeEnum<'ctx> {
        match ty {
            BasicTypeEnum::FloatType(f) if f == self.context.f32_type() => {
                self.context.i32_type().into()
            }
            BasicTypeEnum::FloatType(_) => self.i64_type.into(),
            other => other,
        }
    }

    /// Whether a HIR type is `Bool`, which is stored as `i1` at every ABI and
    /// storage boundary (F-BOOL-001).
    pub(super) fn is_bool_type(&self, ty: crate::types::TypeRef) -> bool {
        matches!(
            self.types.as_ref().map(|t| t.resolve(ty.id)),
            Some(TypeKind::Primitive(PrimitiveType::Bool))
        )
    }

    /// LLVM type a local is stored as. Hardware (MMIO) registers keep their
    /// i64 access width.
    pub(super) fn local_storage_type(&self, local_id: u32) -> BasicTypeEnum<'ctx> {
        if !self.hw_decl_addrs.contains_key(&local_id) {
            if self
                .hir_local_types
                .get(&local_id)
                .is_some_and(|ty| self.is_bool_type(*ty))
            {
                return self.bool_type.into();
            }
            if let Some(prim) = self
                .hir_local_types
                .get(&local_id)
                .and_then(|ty| self.narrow_int_primitive(*ty))
            {
                if let Ok(int_ty) = self.int_llvm_type(prim) {
                    return int_ty.into();
                }
            }
        }
        self.i64_type.into()
    }

    // ─── HIR Type Helpers ───
    pub(super) fn hir_type_to_llvm(
        &self,
        type_ref: crate::types::TypeRef,
    ) -> Result<BasicTypeEnum<'ctx>> {
        let types = self
            .types
            .as_ref()
            .ok_or_else(|| anyhow!("hir_type_to_llvm: TypeRegistry not attached"))?;
        // Storage and ABI positions (locals, params, returns, struct fields,
        // array elements) use the real LLVM integer width (NU-1). Expression
        // values stay a uniform i64 working value; `narrow_for_storage` and
        // `widen_from_storage` convert at those boundaries.
        match types.resolve(type_ref.id) {
            TypeKind::Primitive(PrimitiveType::Bool) => Ok(self.bool_type.into()),
            TypeKind::Primitive(prim) if prim.int_bits().is_some() => {
                Ok(self.int_llvm_type(*prim)?.into())
            }
            TypeKind::Primitive(PrimitiveType::F32) => Ok(self.context.f32_type().into()),
            TypeKind::Primitive(PrimitiveType::F64) => Ok(self.context.f64_type().into()),
            TypeKind::Array { element, len } => {
                if self.text_capacity_of(*element).is_some() {
                    return Err(anyhow!(
                        "array of owned text (STR[N]) reached LLVM lowering; the semantic gate rejects it"
                    ));
                }
                let element_ty =
                    self.aggregate_field_llvm(crate::types::TypeRef { id: *element })?;
                Ok(element_ty.array_type(*len as u32).into())
            }
            TypeKind::Primitive(PrimitiveType::Unit) => Ok(self.context.i8_type().into()),
            TypeKind::Unknown => Err(anyhow!(
                "hir_type_to_llvm: TypeKind::Unknown reached LLVM lowering; the semantic gate rejects it"
            )),
            // Non-integer aggregates and handles keep the i64 working model.
            _ => Ok(self.i64_type.into()),
        }
    }

    /// LLVM type of one aggregate field or array element. Owned text (`STR[N]`)
    /// is stored inline as `{ i32 len, [N x i8] }` (A12-2.2) and a struct or enum
    /// instance as the struct itself (OD-LEX-HF7-01), matching `LayoutEngine`;
    /// every other type keeps its `hir_type_to_llvm` storage type. Plain locals,
    /// parameters and returns keep the "value = storage address" model.
    pub(super) fn aggregate_field_llvm(
        &self,
        type_ref: crate::types::TypeRef,
    ) -> Result<BasicTypeEnum<'ctx>> {
        match self.text_capacity_of(type_ref.id) {
            Some(capacity) => Ok(self.text_struct_type(capacity).into()),
            None => match self.resolve_struct_llvm(type_ref)? {
                Some(struct_ty) => Ok(struct_ty.into()),
                None => self.hir_type_to_llvm(type_ref),
            },
        }
    }

    /// LLVM type of a value that is held as bytes and copied: a struct, an enum
    /// instance or a fixed array. `None` for scalars and owned text.
    pub(super) fn aggregate_llvm_type(
        &self,
        ty: crate::types::TypeRef,
    ) -> Result<Option<BasicTypeEnum<'ctx>>> {
        if self.text_capacity_of(ty.id).is_some() {
            return Ok(None);
        }
        if let Some(struct_ty) = self.resolve_struct_llvm(ty)? {
            return Ok(Some(struct_ty.into()));
        }
        Ok(self.array_llvm_type(ty)?.map(Into::into))
    }

    pub(super) fn unit_type_id(&self) -> TypeId {
        // Unit is represented as i8 (void)
        self.types
            .as_ref()
            .map(|t| t.primitive(PrimitiveType::Unit))
            .unwrap_or_else(|| TypeId(6)) // fallback
    }
}

/// Build an LLVM function type for a basic return type.
///
/// Public only so LLVM API compatibility regressions can exercise it; it
/// declares no function and adds no Logicodex type semantics.
pub fn basic_type_fn_type<'ctx>(
    ret_type: BasicTypeEnum<'ctx>,
    param_types: &[BasicTypeEnum<'ctx>],
    is_variadic: bool,
) -> Result<inkwell::types::FunctionType<'ctx>> {
    let meta_params: Vec<inkwell::types::BasicMetadataTypeEnum<'ctx>> =
        param_types.iter().map(|t| (*t).into()).collect();
    match ret_type {
        BasicTypeEnum::IntType(t) => Ok(t.fn_type(&meta_params, is_variadic)),
        BasicTypeEnum::FloatType(t) => Ok(t.fn_type(&meta_params, is_variadic)),
        BasicTypeEnum::PointerType(t) => Ok(t.fn_type(&meta_params, is_variadic)),
        BasicTypeEnum::StructType(t) => Ok(t.fn_type(&meta_params, is_variadic)),
        BasicTypeEnum::ArrayType(t) => Ok(t.fn_type(&meta_params, is_variadic)),
        BasicTypeEnum::VectorType(t) => Ok(t.fn_type(&meta_params, is_variadic)),
        // Logicodex has no scalable-vector type semantics; this arm exists
        // only because Inkwell 0.11 made the enum match exhaustive. Fail
        // closed so no function (and no object) is emitted for it.
        BasicTypeEnum::ScalableVectorType(_) => Err(anyhow!(
            "unsupported codegen path: scalable vector types are not supported"
        )),
    }
}

/// Resolve the narrow LLVM integer type used by fixed-width wrapping.
///
/// Public only so LLVM API compatibility regressions can exercise it. A zero
/// or over-limit width fails closed with a deterministic diagnostic.
pub fn wrap_width_int_type(context: &Context, bits: u32) -> Result<IntType<'_>> {
    std::num::NonZeroU32::new(bits)
        .ok_or_else(|| anyhow!("wrap_to_width: invalid integer bit width 0"))
        .and_then(|nz| {
            context
                .custom_width_int_type(nz)
                .map_err(|e| anyhow!("wrap_to_width: invalid integer bit width {}: {}", bits, e))
        })
}
