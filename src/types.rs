// =========================================================================
// Registry-backed type identities (TypeRegistry, TypeId).
//
// Active part of the HIR pipeline: the type system the semantic gate and
// codegen resolve types through.
// =========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StructLayoutId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EnumLayoutId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CallableId(pub u32);

// ─── Struct Layout Types ───
// These live in types.rs (not layout.rs) to avoid circular dependencies.
// layout.rs provides the LayoutEngine that computes these;
// TypeRegistry caches them for O(1) lookup.

pub(crate) mod callable;
pub mod layout;

/// Cached memory layout for a struct type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructLayout {
    pub name: String,
    pub fields: Vec<StructFieldLayout>,
    pub total_size_bytes: usize,
    pub alignment_bytes: usize,
    pub is_packed: bool,
}

/// Per-field layout information within a struct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructFieldLayout {
    pub name: String,
    pub ty: TypeId,
    pub offset_bytes: usize,
    pub size_bytes: usize,
    pub alignment_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeRef {
    pub id: TypeId,
}

/// How a function-reference type passes one parameter (P0-6). The types layer
/// owns this copy of the mode; `hir::model` converts it from and to the
/// language's `ParamMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PassMode {
    Let,
    Inout,
    Sink,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TypeKind {
    Primitive(PrimitiveType),
    Pointer {
        pointee: TypeId,
        mutability: Mutability,
    },
    Struct(StructLayoutId),
    Enum(EnumLayoutId),
    /// Semantic Result identity. Initial ABI lowering is scalar i64 for
    /// Result<I64, I64>, but the type identity is preserved for diagnostics,
    /// match lowering, and future LDX-DIP debugging metadata.
    Result {
        ok: TypeId,
        err: TypeId,
    },
    /// Semantic Option identity. Initial ABI lowering is scalar i64 for
    /// Option<I64>, but the type identity is preserved for diagnostics and
    /// match lowering.
    Option {
        some: TypeId,
    },
    Array {
        element: TypeId,
        len: usize,
    },
    /// `[]T` (P0-5): the type of a parameter that reads a caller's array in
    /// place. No value of it is stored.
    Slice {
        element: TypeId,
    },
    /// `STR[]` (P0-5): the type of a parameter that reads a caller's text in
    /// place. No value of it is stored.
    TextView,
    /// The handle that `Channel::baru` gives: a scalar the size of an `I64`, but
    /// never an integer to a program, because the runtime follows it as an address.
    Channel,
    /// M13 D8: owned fixed-capacity text `{ len: U32, bytes: [U8; N] }`.
    OwnedText {
        capacity: u32,
    },
    Function(CallableId),
    /// Function reference type (P0-6): structural, so equal signatures are one type.
    FunctionRef {
        params: Vec<(PassMode, TypeId)>,
        return_type: TypeId,
    },
    Never,
    Unknown,
}

impl TypeKind {
    /// Extract the StructLayoutId from a TypeKind::Struct.
    /// Panics if this is not a Struct kind.
    pub fn unwrap_struct(&self) -> StructLayoutId {
        match self {
            TypeKind::Struct(id) => *id,
            other => panic!("unwrap_struct called on {:?}", other),
        }
    }

    /// Extract the EnumLayoutId from a TypeKind::Enum.
    /// Panics if this is not an Enum kind.
    pub fn _unwrap_enum(&self) -> EnumLayoutId {
        match self {
            TypeKind::Enum(id) => *id,
            other => panic!("unwrap_enum called on {:?}", other),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrimitiveType {
    Bool,
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
    String,
    Unit,
}

impl PrimitiveType {
    /// Bit width of an integer primitive (`None` for non-integers).
    #[allow(dead_code)]
    pub fn int_bits(self) -> Option<u32> {
        match self {
            PrimitiveType::I8 | PrimitiveType::U8 => Some(8),
            PrimitiveType::I16 | PrimitiveType::U16 => Some(16),
            PrimitiveType::I32 | PrimitiveType::U32 => Some(32),
            PrimitiveType::I64 | PrimitiveType::U64 => Some(64),
            _ => None,
        }
    }

    /// Whether this primitive is an unsigned integer.
    #[allow(dead_code)]
    pub fn is_unsigned_int(self) -> bool {
        matches!(
            self,
            PrimitiveType::U8 | PrimitiveType::U16 | PrimitiveType::U32 | PrimitiveType::U64
        )
    }
}

/// Legacy / foreign source-language scalar types, used ONLY during translation
/// from other languages (C, Pascal, ...) into Logicodex. These never appear on
/// the normal Logicodex compilation path and never reach codegen: a translation
/// front-end maps each to its canonical native `PrimitiveType` via
/// `canonical_native()` *before* HIR lowering. Kept deliberately inert so the
/// normal path carries zero overhead. Extend this enum as new source languages
/// are supported.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LegacyType {
    // ── C family ──
    CChar,
    CSignedChar,
    CUnsignedChar,
    CShort,
    CUnsignedShort,
    CInt,
    CUnsignedInt,
    CLong,
    CUnsignedLong,
    CLongLong,
    CUnsignedLongLong,
    CSizeT,
    CSsizeT,
    CIntPtr,
    CUIntPtr,
    CPtrDiffT,
    CWCharT,
    CChar16T,
    CChar32T,
    CBool,
    CFloat,
    CDouble,
    CLongDouble,
    CVoid,
    // ── Pascal family ──
    PascalShortInt,
    PascalByte,
    PascalSmallInt,
    PascalWord,
    PascalInteger,
    PascalLongWord,
    PascalInt64,
}

#[allow(dead_code)]
impl LegacyType {
    /// Canonical native Logicodex primitive this legacy type lowers to.
    /// Invoked by translation front-ends only; never on the normal path.
    pub fn canonical_native(self) -> PrimitiveType {
        use LegacyType::*;
        match self {
            CChar | CSignedChar | PascalShortInt => PrimitiveType::I8,
            CUnsignedChar | PascalByte => PrimitiveType::U8,
            CShort | PascalSmallInt => PrimitiveType::I16,
            CUnsignedShort | PascalWord => PrimitiveType::U16,
            CInt | PascalInteger => PrimitiveType::I32,
            CUnsignedInt | PascalLongWord => PrimitiveType::U32,
            CBool => PrimitiveType::Bool,
            CVoid => PrimitiveType::Unit,
            CFloat => PrimitiveType::F32,
            CDouble | CLongDouble => PrimitiveType::F64,
            CChar16T => PrimitiveType::U16,
            CChar32T => PrimitiveType::U32,
            CWCharT => PrimitiveType::I32, // wchar_t: 32-bit signed on Linux/macOS
            CPtrDiffT => PrimitiveType::I64,
            CLong | CLongLong | CSsizeT | CIntPtr | PascalInt64 => PrimitiveType::I64,
            CUnsignedLong | CUnsignedLongLong | CSizeT | CUIntPtr => PrimitiveType::U64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mutability {
    Immutable,
    Mutable,
}

/// Prefix of the generated variant-value fields of a tagged instance.
pub(crate) const MATCH_PAYLOAD_PREFIX: &str = "__ldx_match_v#";

#[derive(Debug, Clone)]
pub struct TypeRegistry {
    kinds: Vec<TypeKind>,
    primitive_cache: PrimitiveTypeIds,
    /// Cached struct layouts, indexed by StructLayoutId.0
    struct_layouts: Vec<StructLayout>,
    /// Enum name -> ordered variant names (tag = index).
    enum_variants: std::collections::HashMap<String, Vec<String>>,
    tagged_variants: std::collections::BTreeMap<String, (String, Vec<String>)>,
    /// How many values each variant of a tagged instance holds, in variant order.
    tagged_payload_counts: std::collections::BTreeMap<String, Vec<usize>>,
    /// The type arguments of a tagged instance as written in source, in order.
    tagged_type_args: std::collections::BTreeMap<String, Vec<String>>,
    /// Cached enum layouts, indexed by EnumLayoutId.0
    /// Added for enum layout computation.
    enum_layouts: Vec<crate::types::layout::EnumLayout>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrimitiveTypeIds {
    pub bool_: TypeId,
    pub i8_: TypeId,
    pub i16_: TypeId,
    pub i32_: TypeId,
    pub i64_: TypeId,
    pub u8_: TypeId,
    pub u16_: TypeId,
    pub u32_: TypeId,
    pub u64_: TypeId,
    pub f32_: TypeId,
    pub f64_: TypeId,
    pub string: TypeId,
    pub unit: TypeId,
    pub never: TypeId,
    pub unknown: TypeId,
}

impl Default for TypeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeRegistry {
    pub fn new() -> Self {
        let mut kinds = Vec::new();
        let bool_ = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::Bool));
        let i8_ = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::I8));
        let i16_ = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::I16));
        let i32_ = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::I32));
        let i64_ = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::I64));
        let u8_ = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::U8));
        let u16_ = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::U16));
        let u32_ = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::U32));
        let u64_ = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::U64));
        let f32_ = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::F32));
        let f64_ = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::F64));
        let string = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::String));
        let unit = push_kind(&mut kinds, TypeKind::Primitive(PrimitiveType::Unit));
        let never = push_kind(&mut kinds, TypeKind::Never);
        let unknown = push_kind(&mut kinds, TypeKind::Unknown);

        // Pre-intern common pointer types for FFI (accessible via &self)
        let _void_ptr = push_kind(
            &mut kinds,
            TypeKind::Pointer {
                pointee: unit,
                mutability: Mutability::Mutable,
            },
        );
        let _const_char_ptr = push_kind(
            &mut kinds,
            TypeKind::Pointer {
                pointee: i8_,
                mutability: Mutability::Immutable,
            },
        );

        Self {
            kinds,
            struct_layouts: Vec::new(),
            enum_variants: std::collections::HashMap::new(),
            tagged_variants: Default::default(),
            tagged_payload_counts: Default::default(),
            tagged_type_args: Default::default(),
            enum_layouts: Vec::new(),
            primitive_cache: PrimitiveTypeIds {
                bool_,
                i8_,
                i16_,
                i32_,
                i64_,
                u8_,
                u16_,
                u32_,
                u64_,
                f32_,
                f64_,
                string,
                unit,
                never,
                unknown,
            },
        }
    }

    pub fn intern(&mut self, kind: TypeKind) -> TypeId {
        if let Some((index, _)) = self
            .kinds
            .iter()
            .enumerate()
            .find(|(_, existing)| **existing == kind)
        {
            return TypeId(index as u32);
        }
        push_kind(&mut self.kinds, kind)
    }

    pub fn get(&self, id: TypeId) -> Option<&TypeKind> {
        self.kinds.get(id.0 as usize)
    }

    pub fn is_equivalent(&self, left: TypeId, right: TypeId) -> bool {
        left == right && self.get(left).is_some()
    }

    pub fn primitive_ids(&self) -> PrimitiveTypeIds {
        self.primitive_cache
    }

    pub fn primitive(&self, primitive: PrimitiveType) -> TypeId {
        match primitive {
            PrimitiveType::Bool => self.primitive_cache.bool_,
            PrimitiveType::I8 => self.primitive_cache.i8_,
            PrimitiveType::I16 => self.primitive_cache.i16_,
            PrimitiveType::I32 => self.primitive_cache.i32_,
            PrimitiveType::I64 => self.primitive_cache.i64_,
            PrimitiveType::U8 => self.primitive_cache.u8_,
            PrimitiveType::U16 => self.primitive_cache.u16_,
            PrimitiveType::U32 => self.primitive_cache.u32_,
            PrimitiveType::U64 => self.primitive_cache.u64_,
            PrimitiveType::F32 => self.primitive_cache.f32_,
            PrimitiveType::F64 => self.primitive_cache.f64_,
            PrimitiveType::String => self.primitive_cache.string,
            PrimitiveType::Unit => self.primitive_cache.unit,
        }
    }

    pub fn never(&self) -> TypeId {
        self.primitive_cache.never
    }

    pub fn unknown(&self) -> TypeId {
        self.primitive_cache.unknown
    }

    pub fn len(&self) -> usize {
        self.kinds.len()
    }

    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }

    /// Resolve a TypeId to its TypeKind, panicking if invalid.
    /// Use this when the TypeId is known to be valid (internal use).
    pub fn resolve(&self, id: TypeId) -> &TypeKind {
        self.get(id)
            .unwrap_or_else(|| panic!("BUG: invalid TypeId({})", id.0))
    }

    /// Byte size of a type for the target platform (64-bit).
    /// This is the Single Source of Truth for memory layout calculations.
    pub fn get_size(&self, id: TypeId) -> usize {
        match self.resolve(id) {
            TypeKind::Primitive(primitive) => match primitive {
                PrimitiveType::Bool => 1,
                PrimitiveType::I8 => 1,
                PrimitiveType::I16 => 2,
                PrimitiveType::I32 => 4,
                PrimitiveType::I64 => 8,
                PrimitiveType::U8 => 1,
                PrimitiveType::U16 => 2,
                PrimitiveType::U32 => 4,
                PrimitiveType::U64 => 8,
                PrimitiveType::F32 => 4,
                PrimitiveType::F64 => 8,
                PrimitiveType::String => 8, // pointer-sized
                PrimitiveType::Unit => 0,
            },
            TypeKind::Pointer { .. } => 8, // 64-bit pointer
            TypeKind::Struct(layout_id) => {
                self.struct_layouts
                    .get(layout_id.0 as usize)
                    .map(|l| l.total_size_bytes)
                    .unwrap_or_else(|| {
                        panic!(
                            "BUG: StructLayoutId({}) not found. Register struct with intern_struct() first.",
                            layout_id.0
                        )
                    })
            }
            // A plain enum is its tag: one `I64`.
            TypeKind::Enum(_) => 8,
            TypeKind::Slice { .. } | TypeKind::TextView => 16, // address plus length
            TypeKind::Channel => 8,
            TypeKind::Result { .. } => 8, // placeholder: monomorphized to a struct
            TypeKind::Option { .. } => 8, // placeholder: monomorphized to a struct
            TypeKind::Array { .. } => self.try_get_size(id).unwrap_or_else(|error| {
                // Infallible legacy accessor; compile paths use `try_get_size`.
                panic!("BUG: {error}; use try_get_size for fallible sizing")
            }),
            TypeKind::OwnedText { capacity } => owned_text_size(*capacity),
            TypeKind::Function(_) | TypeKind::FunctionRef { .. } => 8, // function pointer size
            TypeKind::Never => 0,
            TypeKind::Unknown => 0,
        }
    }

    /// Checked variant of [`Self::get_size`]: array size arithmetic that does
    /// not fit in `usize` yields a structured [`LayoutError`] instead of
    /// wrapping, saturating or panicking.
    pub fn try_get_size(&self, id: TypeId) -> Result<usize, LayoutError> {
        match self.resolve(id) {
            TypeKind::Array { element, len } => {
                checked_array_size(self.try_get_size(*element)?, *len)
            }
            _ => Ok(self.get_size(id)),
        }
    }

    /// Alignment of a type for the target platform (64-bit).
    /// Critical for FFI — C ABI requires correct alignment.
    pub fn get_align(&self, id: TypeId) -> usize {
        match self.resolve(id) {
            TypeKind::Primitive(primitive) => match primitive {
                PrimitiveType::Bool => 1,
                PrimitiveType::I8 => 1,
                PrimitiveType::I16 => 2,
                PrimitiveType::I32 => 4,
                PrimitiveType::I64 => 8,
                PrimitiveType::U8 => 1,
                PrimitiveType::U16 => 2,
                PrimitiveType::U32 => 4,
                PrimitiveType::U64 => 8,
                PrimitiveType::F32 => 4,
                PrimitiveType::F64 => 8,
                PrimitiveType::String => 8, // pointer-aligned
                PrimitiveType::Unit => 1,
            },
            TypeKind::Pointer { .. } => 8,
            TypeKind::Struct(layout_id) => {
                self.struct_layouts
                    .get(layout_id.0 as usize)
                    .map(|l| l.alignment_bytes)
                    .unwrap_or_else(|| {
                        panic!(
                            "BUG: StructLayoutId({}) not found. Register struct with intern_struct() first.",
                            layout_id.0
                        )
                    })
            }
            TypeKind::Enum(_) => {
                // Sprint 2.5: Enum layout not yet implemented
                panic!("TypeRegistry::get_align for Enum not yet implemented (Sprint 2.5)")
            }
            TypeKind::Slice { .. } | TypeKind::TextView | TypeKind::Channel => 8,
            TypeKind::Result { .. } => 8,
            TypeKind::Option { .. } => 8,
            TypeKind::Array { element, .. } => self.get_align(*element),
            TypeKind::OwnedText { .. } => OWNED_TEXT_ALIGN,
            TypeKind::Function(_) | TypeKind::FunctionRef { .. } => 8,
            TypeKind::Never => 1,
            TypeKind::Unknown => 1,
        }
    }

    /// C ABI size and alignment combined — used by FFI layer.
    pub fn c_abi_info(&self, id: TypeId) -> CAbiInfo {
        CAbiInfo {
            size: self.get_size(id),
            align: self.get_align(id),
        }
    }

    /// Checked variant of [`Self::c_abi_info`].
    pub fn try_c_abi_info(&self, id: TypeId) -> Result<CAbiInfo, LayoutError> {
        Ok(CAbiInfo {
            size: self.try_get_size(id)?,
            align: self.get_align(id),
        })
    }

    // ─── Struct Registration ───
    /// Register a pre-computed struct layout and return its TypeId.
    ///
    /// The layout should be computed using `LayoutEngine::compute_struct_layout`
    /// (from `layout.rs`). This method stores the layout and creates a
    /// `TypeKind::Struct` entry in the type table.
    ///
    /// # Panics
    /// Panics if a struct with the same name is already registered.
    pub fn intern_struct(&mut self, layout: StructLayout) -> TypeId {
        let layout_id = StructLayoutId(self.struct_layouts.len() as u32);
        self.struct_layouts.push(layout);
        self.intern(TypeKind::Struct(layout_id))
    }

    /// Replace a layout registered before its member types were known.
    pub(crate) fn set_struct_layout(&mut self, id: StructLayoutId, layout: StructLayout) {
        if let Some(slot) = self.struct_layouts.get_mut(id.0 as usize) {
            *slot = layout;
        }
    }

    /// Declared enum name and variant names of a tagged instance.
    pub(crate) fn register_tagged_variants(
        &mut self,
        instance: &str,
        enum_name: String,
        variants: Vec<String>,
        payload_counts: Vec<usize>,
        type_args: Vec<String>,
    ) {
        self.tagged_type_args
            .insert(instance.to_string(), type_args);
        self.tagged_variants
            .insert(instance.to_string(), (enum_name, variants));
        self.tagged_payload_counts
            .insert(instance.to_string(), payload_counts);
    }

    pub(crate) fn tagged_type_args(&self, instance: &str) -> Option<&Vec<String>> {
        self.tagged_type_args.get(instance)
    }

    pub(crate) fn tagged_payload_counts(&self, instance: &str) -> Option<&Vec<usize>> {
        self.tagged_payload_counts.get(instance)
    }

    pub(crate) fn tagged_variants(&self, instance: &str) -> Option<&(String, Vec<String>)> {
        self.tagged_variants.get(instance)
    }

    /// Lookup a cached struct layout by its ID.
    pub fn get_struct_layout(&self, id: StructLayoutId) -> Option<&StructLayout> {
        self.struct_layouts.get(id.0 as usize)
    }

    /// Find a struct layout by name (linear scan — O(n) in number of structs).
    pub fn find_struct_by_name(&self, name: &str) -> Option<(StructLayoutId, &StructLayout)> {
        self.struct_layouts
            .iter()
            .enumerate()
            .find(|(_, l)| l.name == name)
            .map(|(i, l)| (StructLayoutId(i as u32), l))
    }

    /// Register an enum's ordered variants (tag = index).
    pub fn register_enum_variants(&mut self, name: &str, variants: Vec<String>) {
        self.enum_variants.insert(name.to_string(), variants);
    }

    /// True when a named enum has been registered in the current type registry.
    ///
    /// This is intentionally weaker than full `TypeKind::Enum` identity. The
    /// current P0 enum ABI is still scalar-tag based, so HIR lowering uses this
    /// only to distinguish a known enum annotation from a truly missing type.
    pub fn has_enum(&self, name: &str) -> bool {
        self.enum_variants.contains_key(name)
    }

    /// The variants of a named enum without values, in declaration order.
    pub(crate) fn enum_variant_names(&self, name: &str) -> Option<&Vec<String>> {
        self.enum_variants.get(name)
    }

    /// Resolve a variant's tag within a named enum.
    pub fn enum_variant_tag(&self, enum_name: &str, variant: &str) -> Option<i64> {
        self.enum_variants
            .get(enum_name)
            .and_then(|vs| vs.iter().position(|v| v == variant))
            .map(|i| i as i64)
    }

    /// Resolve a variant tag by searching all enums (for match patterns where
    /// the enum type is implicit). Assumes variant names are unique.
    pub fn enum_variant_tag_any(&self, variant: &str) -> Option<i64> {
        for vs in self.enum_variants.values() {
            if let Some(i) = vs.iter().position(|v| v == variant) {
                return Some(i as i64);
            }
        }
        None
    }

    /// The type of the plain enum `name`: its own identity, stored as one `I64` tag.
    pub fn enum_type(&mut self, name: &str) -> TypeId {
        let existing = self
            .enum_layouts
            .iter()
            .position(|layout| layout.name == name);
        let layout = match existing {
            Some(index) => EnumLayoutId(index as u32),
            None => {
                let tag_type = self.primitive_cache.i64_;
                self.register_enum_layout(crate::types::layout::EnumLayout {
                    name: name.to_string(),
                    tag_type,
                    variants: Vec::new(),
                    total_size_bytes: 8,
                    alignment_bytes: 8,
                })
            }
        };
        self.intern(TypeKind::Enum(layout))
    }

    /// Register an enum layout, returning its EnumLayoutId.
    pub fn register_enum_layout(
        &mut self,
        layout: crate::types::layout::EnumLayout,
    ) -> EnumLayoutId {
        let id = EnumLayoutId(self.enum_layouts.len() as u32);
        self.enum_layouts.push(layout);
        id
    }

    /// Look up a cached enum layout by its ID.
    pub fn get_enum_layout(&self, id: EnumLayoutId) -> Option<&crate::types::layout::EnumLayout> {
        self.enum_layouts.get(id.0 as usize)
    }

    /// The type as source code writes it, for diagnostic fields.
    pub fn display_name(&self, id: TypeId) -> String {
        let Some(kind) = self.get(id) else {
            return "?".to_string();
        };
        match kind {
            // `STR` is how source writes the variant named `String`.
            TypeKind::Primitive(PrimitiveType::String) => "STR".to_string(),
            TypeKind::Primitive(primitive) => format!("{primitive:?}"),
            TypeKind::Pointer { pointee, .. } => format!("PTR<{}>", self.display_name(*pointee)),
            // Generic instances (`Option`, `Result` included) are stored as `N<A,B>`.
            TypeKind::Struct(layout) => self
                .get_struct_layout(*layout)
                .map_or_else(|| "?".to_string(), |l| l.name.replace(',', ", ")),
            TypeKind::Enum(layout) => self
                .get_enum_layout(*layout)
                .map_or_else(|| "?".to_string(), |l| l.name.replace(',', ", ")),
            TypeKind::Result { ok, err } => format!(
                "Result<{}, {}>",
                self.display_name(*ok),
                self.display_name(*err)
            ),
            TypeKind::Option { some } => format!("Option<{}>", self.display_name(*some)),
            TypeKind::Array { element, len } => {
                format!("[{}; {len}]", self.display_name(*element))
            }
            TypeKind::Slice { element } => format!("[]{}", self.display_name(*element)),
            TypeKind::OwnedText { capacity } => format!("STR[{capacity}]"),
            TypeKind::TextView => "STR[]".to_string(),
            TypeKind::Channel => "Channel".to_string(),
            TypeKind::Function(_) => "fn".to_string(),
            TypeKind::FunctionRef {
                params,
                return_type,
            } => {
                let params: Vec<String> = params
                    .iter()
                    .map(|(mode, ty)| {
                        let mode = match mode {
                            PassMode::Let => "",
                            PassMode::Inout => "INOUT ",
                            PassMode::Sink => "SINK ",
                        };
                        format!("{mode}{}", self.display_name(*ty))
                    })
                    .collect();
                let ret = if *return_type == self.primitive_cache.unit {
                    String::new()
                } else {
                    format!(" -> {}", self.display_name(*return_type))
                };
                format!("FN({}){ret}", params.join(", "))
            }
            TypeKind::Never => "Never".to_string(),
            TypeKind::Unknown => "Unknown".to_string(),
        }
    }

    /// Internal `Debug` form of a registered type. Returns `None` for an
    /// unregistered ID.
    pub fn type_name(&self, id: TypeId) -> Option<String> {
        self.get(id).map(|kind| format!("{kind:?}"))
    }

    /// Find a callable by name (placeholder)
    pub fn lookup_callable(
        &self,
        _name: &str,
    ) -> Option<(CallableId, crate::types::callable::CallableSignature)> {
        None // TODO: implement callable lookup
    }

    // ─── FFI Type Aliases ───
    // These map C types to Logicodex types for FFI calls.
    // They are convenience methods that return the corresponding TypeId.

    /// C `int` — typically 32-bit on all modern platforms.
    pub fn c_int(&self) -> TypeId {
        self.primitive_cache.i32_
    }

    /// C `unsigned int`.
    pub fn c_uint(&self) -> TypeId {
        self.primitive_cache.u32_
    }

    /// C `long` — same as i64 on LP64 (Linux/macOS 64-bit).
    pub fn c_long(&self) -> TypeId {
        self.primitive_cache.i64_
    }

    /// C `float`.
    pub fn c_float(&self) -> TypeId {
        self.primitive_cache.f32_
    }

    /// C `double`.
    pub fn c_double(&self) -> TypeId {
        self.primitive_cache.f64_
    }

    /// C `char` (signed).
    pub fn c_char(&self) -> TypeId {
        self.primitive_cache.i8_
    }

    /// C `unsigned char`.
    pub fn c_uchar(&self) -> TypeId {
        self.primitive_cache.u8_
    }

    /// C `void*` — pointer to unit (opaque pointer).
    pub fn c_void_ptr(&mut self) -> TypeId {
        let unit = self.primitive_cache.unit;
        self.intern(TypeKind::Pointer {
            pointee: unit,
            mutability: Mutability::Mutable,
        })
    }

    /// C `const char*` — pointer to i8 (for strings).
    /// Prefer `const_char_ptr()` if you only have `&self`.
    pub fn c_const_char_ptr(&mut self) -> TypeId {
        let i8_ = self.primitive_cache.i8_;
        self.intern(TypeKind::Pointer {
            pointee: i8_,
            mutability: Mutability::Immutable,
        })
    }

    // ─── &self-only pointer accessors ───
    // These do a linear scan of kinds (O(n) but n is small).
    // Use these when you don't have &mut self.

    /// Get the pre-interned `void*` type (`*mut Unit`).
    /// Scans the registry — O(n) where n = number of interned types.
    pub fn void_ptr(&self) -> TypeId {
        self.kinds
            .iter()
            .enumerate()
            .find(|(_, k)| {
                matches!(
                    k,
                    TypeKind::Pointer {
                        pointee,
                        mutability: Mutability::Mutable,
                    } if *pointee == self.primitive_cache.unit
                )
            })
            .map(|(i, _)| TypeId(i as u32))
            .unwrap_or_else(|| {
                panic!(
                    "void_ptr not pre-interned: call c_void_ptr() during TypeRegistry construction"
                )
            })
    }

    /// Get the pre-interned `const char*` type (`*const I8`).
    /// Scans the registry — O(n) where n = number of interned types.
    pub fn const_char_ptr(&self) -> TypeId {
        self.kinds
            .iter()
            .enumerate()
            .find(|(_, k)| {
                matches!(
                    k,
                    TypeKind::Pointer {
                        pointee,
                        mutability: Mutability::Immutable,
                    } if *pointee == self.primitive_cache.i8_
                )
            })
            .map(|(i, _)| TypeId(i as u32))
            .unwrap_or_else(|| {
                panic!("const_char_ptr not pre-interned: call c_const_char_ptr() during TypeRegistry construction")
            })
    }
}

/// Structured failure of checked layout arithmetic. Reported to users as a
/// `DiagnosticCode::LayoutError` compile-time diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutError {
    /// A size, offset or padding computation does not fit in `usize`.
    SizeOverflow { operation: &'static str },
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SizeOverflow { operation } => {
                write!(f, "size overflow in {operation}")
            }
        }
    }
}

impl std::error::Error for LayoutError {}

/// `element_size * len`, failing instead of wrapping or saturating.
pub fn checked_array_size(element_size: usize, len: usize) -> Result<usize, LayoutError> {
    element_size
        .checked_mul(len)
        .ok_or(LayoutError::SizeOverflow {
            operation: "array size multiplication",
        })
}

/// Round `value` up to a multiple of `alignment`, failing on overflow.
/// Alignment of owned text (`len: U32` header), identical on every target.
pub const OWNED_TEXT_ALIGN: usize = 4;

/// Size of owned text `{ U32 len, [U8; N] }`: `align_to(4 + N, 4)`.
pub fn owned_text_size(capacity: u32) -> usize {
    (4 + capacity as usize).div_ceil(OWNED_TEXT_ALIGN) * OWNED_TEXT_ALIGN
}

pub fn checked_align_to(value: usize, alignment: usize) -> Result<usize, LayoutError> {
    if alignment <= 1 {
        return Ok(value);
    }
    let remainder = value % alignment;
    if remainder == 0 {
        return Ok(value);
    }
    value
        .checked_add(alignment - remainder)
        .ok_or(LayoutError::SizeOverflow {
            operation: "alignment padding",
        })
}

/// C ABI metadata for a type.
/// Used by the FFI layer to ensure correct calling conventions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CAbiInfo {
    pub size: usize,
    pub align: usize,
}

fn push_kind(kinds: &mut Vec<TypeKind>, kind: TypeKind) -> TypeId {
    let id = TypeId(kinds.len() as u32);
    kinds.push(kind);
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitive_ids_are_deterministic() {
        let registry = TypeRegistry::new();
        let ids = registry.primitive_ids();

        assert_eq!(ids.bool_, TypeId(0));
        assert_eq!(ids.i8_, TypeId(1));
        assert_eq!(ids.i16_, TypeId(2));
        assert_eq!(ids.i32_, TypeId(3));
        assert_eq!(ids.i64_, TypeId(4));
        assert_eq!(ids.u8_, TypeId(5));
        assert_eq!(ids.u16_, TypeId(6));
        assert_eq!(ids.u32_, TypeId(7));
        assert_eq!(ids.u64_, TypeId(8));
        assert_eq!(ids.f32_, TypeId(9));
        assert_eq!(ids.f64_, TypeId(10));
        assert_eq!(ids.string, TypeId(11));
        assert_eq!(ids.unit, TypeId(12));
        assert_eq!(ids.never, TypeId(13));
        assert_eq!(ids.unknown, TypeId(14));
    }

    #[test]
    fn intern_deduplicates_equivalent_type_kinds() {
        let mut registry = TypeRegistry::new();
        let ids = registry.primitive_ids();
        let pointer = TypeKind::Pointer {
            pointee: ids.i64_,
            mutability: Mutability::Mutable,
        };

        let first = registry.intern(pointer.clone());
        let second = registry.intern(pointer);

        assert_eq!(first, second);
        assert!(registry.is_equivalent(first, second));
    }

    #[test]
    fn compound_type_interning_is_stable() {
        let mut registry = TypeRegistry::new();
        let ids = registry.primitive_ids();
        let array = registry.intern(TypeKind::Array {
            element: ids.u8_,
            len: 16,
        });
        let function = registry.intern(TypeKind::Function(CallableId(7)));

        assert_eq!(
            registry.get(array),
            Some(&TypeKind::Array {
                element: ids.u8_,
                len: 16
            })
        );
        assert_eq!(
            registry.get(function),
            Some(&TypeKind::Function(CallableId(7)))
        );
        assert_ne!(array, function);
    }

    #[test]
    fn invalid_type_ids_are_not_equivalent() {
        let registry = TypeRegistry::new();
        assert_eq!(registry.get(TypeId(999)), None);
        assert!(!registry.is_equivalent(TypeId(999), TypeId(999)));
    }

    #[test]
    fn type_name_renders_registered_ids_only() {
        let registry = TypeRegistry::new();
        let ids = registry.primitive_ids();
        assert_eq!(
            registry.type_name(ids.i64_).as_deref(),
            Some("Primitive(I64)")
        );
        assert_eq!(registry.type_name(TypeId(999)), None);
    }

    #[test]
    fn try_get_size_checks_array_multiplication() {
        let mut registry = TypeRegistry::new();
        let ids = registry.primitive_ids();
        let fits = registry.intern(TypeKind::Array {
            element: ids.i64_,
            len: usize::MAX / 8,
        });
        let overflows = registry.intern(TypeKind::Array {
            element: ids.i64_,
            len: usize::MAX / 8 + 1,
        });
        let nested = registry.intern(TypeKind::Array {
            element: fits,
            len: 2,
        });
        assert_eq!(registry.try_get_size(fits), Ok(usize::MAX / 8 * 8));
        assert_eq!(registry.get_size(fits), usize::MAX / 8 * 8);
        for ty in [overflows, nested] {
            assert_eq!(
                registry.try_get_size(ty),
                Err(LayoutError::SizeOverflow {
                    operation: "array size multiplication"
                })
            );
            assert!(registry.try_c_abi_info(ty).is_err());
        }
        assert_eq!(registry.try_get_size(ids.i32_), Ok(4));
    }
}
