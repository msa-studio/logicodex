//! Extern and runtime function declarations plus ABI bit-width conversion between storage and working values. Extend here for new calling-convention rules.
use super::*;
use inkwell::attributes::{Attribute, AttributeLoc};

impl<'ctx> LlvmCompiler<'ctx> {
    /// Declare an extern function in the LLVM module (or retrieve existing declaration).
    pub(super) fn declare_extern_func(
        &mut self,
        signature: &CallableSignature,
    ) -> Result<FunctionValue<'ctx>> {
        let name = &signature.name;
        if let Some(func) = self.declared_funcs.get(name) {
            return Ok(*func);
        }
        // Convert param types
        let mut llvm_param_types: Vec<BasicTypeEnum<'ctx>> =
            Vec::with_capacity(signature.params.len());
        for param_id in &signature.params {
            llvm_param_types.push(self.type_id_to_llvm(*param_id)?);
        }
        let ret_type = self.type_id_to_llvm(signature.return_type)?;
        let fn_type =
            self.basic_type_fn_type(ret_type, &llvm_param_types, signature.is_variadic)?;
        let func =
            self.module
                .add_function(name, fn_type, Some(inkwell::module::Linkage::External));
        self.extend_narrow_arguments(func, &signature.params);
        self.declared_funcs.insert(name.clone(), func);
        Ok(func)
    }

    /// C code may read a narrow integer argument as a 32-bit register (code
    /// made by Clang does), so the caller extends it. A result gets no such
    /// attribute: not every C compiler extends it, and the working value is
    /// extended here anyway.
    fn extend_narrow_arguments(&self, func: FunctionValue<'ctx>, params: &[TypeId]) {
        let Some(types) = self.types.as_ref() else {
            return;
        };
        for (at, param) in params.iter().enumerate() {
            let TypeKind::Primitive(primitive) = types.resolve(*param) else {
                continue;
            };
            let extension = match primitive {
                PrimitiveType::Bool | PrimitiveType::U8 | PrimitiveType::U16 => "zeroext",
                PrimitiveType::I8 | PrimitiveType::I16 => "signext",
                _ => continue,
            };
            let kind = Attribute::get_named_enum_kind_id(extension);
            func.add_attribute(
                AttributeLoc::Param(at as u32),
                self.context.create_enum_attribute(kind, 0),
            );
        }
    }

    /// Declare a runtime function (for threading primitives).
    /// Caches the declaration to avoid duplicates.
    pub(super) fn declare_runtime_func(
        &mut self,
        name: &str,
        fn_type: inkwell::types::FunctionType<'ctx>,
    ) -> FunctionValue<'ctx> {
        if let Some(func) = self.declared_funcs.get(name) {
            return *func;
        }
        // The linker finds this one by its name: a function of the program that
        // has the same name gets another.
        for own in self.hir_callable_funcs.values() {
            if own.get_name().to_bytes() == name.as_bytes() {
                own.as_global_value().set_name(&format!("{name}.own"));
            }
        }
        let func =
            self.module
                .add_function(name, fn_type, Some(inkwell::module::Linkage::External));
        self.declared_funcs.insert(name.to_string(), func);
        func
    }

    /// A narrowed working value in its ABI register type: floats are bitcast
    /// from their bit pattern, everything else is unchanged.
    pub(super) fn bits_to_abi_value(
        &self,
        bits: IntValue<'ctx>,
        ty: crate::types::TypeRef,
    ) -> Result<BasicValueEnum<'ctx>> {
        match self.float_primitive(ty) {
            Some(PrimitiveType::F32) => Ok(self
                .builder
                .build_bit_cast(bits, self.context.f32_type(), "f32_abi")
                .context("f32 bitcast")?),
            Some(_) => Ok(self
                .builder
                .build_bit_cast(bits, self.context.f64_type(), "f64_abi")
                .context("f64 bitcast")?),
            None => Ok(bits.into()),
        }
    }

    /// An ABI float value as its bit pattern in the i64 working value.
    pub(super) fn float_abi_to_working(
        &self,
        value: inkwell::values::FloatValue<'ctx>,
    ) -> Result<IntValue<'ctx>> {
        if value.get_type() == self.context.f32_type() {
            let bits = self
                .builder
                .build_bit_cast(value, self.context.i32_type(), "f32_bits")
                .context("f32 bits")?
                .into_int_value();
            self.builder
                .build_int_z_extend(bits, self.i64_type, "f32_bits_zext")
                .context("f32 bits widen")
        } else {
            Ok(self
                .builder
                .build_bit_cast(value, self.i64_type, "f64_bits")
                .context("f64 bits")?
                .into_int_value())
        }
    }

    /// Truncate an i64 working value to the real width of `ty` for a store,
    /// call argument or return. A no-op for 64-bit ints, non-integers and
    /// values that already have the target width. `Bool` narrows to `i1` by
    /// compare-not-equal-zero so any non-zero working value is `true`.
    pub(super) fn narrow_for_storage(
        &self,
        value: IntValue<'ctx>,
        ty: crate::types::TypeRef,
    ) -> Result<IntValue<'ctx>> {
        if self.is_bool_type(ty) {
            if value.get_type().get_bit_width() <= 1 {
                return Ok(value);
            }
            return self
                .builder
                .build_int_compare(
                    IntPredicate::NE,
                    value,
                    value.get_type().const_zero(),
                    "bool_narrow",
                )
                .context("bool narrow");
        }
        let Some(prim) = self.narrow_int_primitive(ty) else {
            return Ok(value);
        };
        let narrow_ty = self.int_llvm_type(prim)?;
        if value.get_type().get_bit_width() <= narrow_ty.get_bit_width() {
            return Ok(value);
        }
        self.builder
            .build_int_truncate(value, narrow_ty, "narrow_trunc")
            .context("narrow truncate")
    }

    /// Extend a value loaded from narrow storage back to the i64 working width
    /// (sign-extend signed, zero-extend unsigned and `Bool`). A no-op for 64-bit
    /// values.
    pub(super) fn widen_from_storage(
        &self,
        value: IntValue<'ctx>,
        ty: crate::types::TypeRef,
    ) -> Result<IntValue<'ctx>> {
        if self.is_bool_type(ty) {
            if value.get_type().get_bit_width() >= 64 {
                return Ok(value);
            }
            return self
                .builder
                .build_int_z_extend(value, self.i64_type, "bool_widen")
                .context("bool widen");
        }
        let Some(prim) = self.narrow_int_primitive(ty) else {
            return Ok(value);
        };
        if value.get_type().get_bit_width() >= 64 {
            return Ok(value);
        }
        if prim.is_unsigned_int() {
            self.builder
                .build_int_z_extend(value, self.i64_type, "widen_zext")
                .context("widen zext")
        } else {
            self.builder
                .build_int_s_extend(value, self.i64_type, "widen_sext")
                .context("widen sext")
        }
    }
}

pub(super) trait StructFields<'ctx> {
    fn type_ref(&self, id: TypeId) -> crate::types::TypeRef;

    fn store_struct_field(
        &mut self,
        field_ptr: PointerValue<'ctx>,
        val: IntValue<'ctx>,
        field_ref: Option<crate::types::TypeRef>,
        func: FunctionValue<'ctx>,
    ) -> Result<()>;
}

impl<'ctx> StructFields<'ctx> for LlvmCompiler<'ctx> {
    fn type_ref(&self, id: TypeId) -> crate::types::TypeRef {
        crate::types::TypeRef { id }
    }

    fn store_struct_field(
        &mut self,
        field_ptr: PointerValue<'ctx>,
        val: IntValue<'ctx>,
        field_ref: Option<crate::types::TypeRef>,
        func: FunctionValue<'ctx>,
    ) -> Result<()> {
        if let Some(field_ref) = field_ref {
            if let Some(aggregate) = self.aggregate_llvm_type(field_ref)? {
                return self.emit_copy_from(field_ptr, val, aggregate, func);
            }
        }
        self.builder
            .build_store(field_ptr, val)
            .map_err(anyhow::Error::new)?;
        Ok(())
    }
}
