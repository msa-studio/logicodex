#![allow(dead_code)]

// =========================================================================
// Struct and enum layout contracts.
//
// Active module: computes struct/enum memory layout for the HIR backend.
// =========================================================================

use crate::span::{Diagnostic, DiagnosticCode, Severity, Span};
use crate::types::{
    LayoutError, PrimitiveType, StructFieldLayout, StructLayout, TypeId, TypeKind, TypeRegistry,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutRequest {
    pub name: String,
    pub fields: Vec<LayoutFieldRequest>,
    pub attributes: Vec<LayoutAttribute>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutFieldRequest {
    pub name: String,
    pub ty: TypeId,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutAttribute {
    Packed,
    ReprC,
}

pub struct LayoutEngine<'a> {
    pub types: &'a TypeRegistry,
    pub target: TargetLayout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endian {
    Little,
    Big,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetLayout {
    pub pointer_size_bytes: usize,
    pub pointer_alignment_bytes: usize,
    pub integer_alignment_bytes: usize,
}

impl Default for TargetLayout {
    fn default() -> Self {
        Self {
            pointer_size_bytes: 8,
            pointer_alignment_bytes: 8,
            integer_alignment_bytes: 8,
        }
    }
}

impl TargetLayout {
    /// Native target layout (64-bit little-endian)
    pub fn native() -> Self {
        Self {
            pointer_size_bytes: 8,
            pointer_alignment_bytes: 8,
            integer_alignment_bytes: 8,
        }
    }

    /// Create with custom pointer size
    pub fn with_pointer_size(size: usize) -> Self {
        Self {
            pointer_size_bytes: size,
            pointer_alignment_bytes: size,
            integer_alignment_bytes: size,
        }
    }
}

impl<'a> LayoutEngine<'a> {
    /// Create a new LayoutEngine that lays out types for the supplied target.
    pub fn new(types: &'a crate::types::TypeRegistry, target: &TargetLayout) -> Self {
        Self {
            types,
            target: target.clone(),
        }
    }

    /// Create with native target (placeholder)
    pub fn native(types: &'a crate::types::TypeRegistry) -> Self {
        Self {
            types,
            target: TargetLayout::native(),
        }
    }

    pub fn compute_struct_layout(
        &self,
        request: LayoutRequest,
    ) -> Result<StructLayout, Diagnostic> {
        let is_packed = request.attributes.contains(&LayoutAttribute::Packed);
        let mut offset = 0usize;
        let mut max_alignment = 1usize;
        let mut fields = Vec::with_capacity(request.fields.len());

        for field in request.fields {
            let (size_bytes, natural_alignment) = self.size_and_align(field.ty, field.span)?;
            let field_alignment = if is_packed { 1 } else { natural_alignment };
            offset = Self::align_to(offset, field_alignment)
                .map_err(|error| layout_overflow_diagnostic(field.span, &error))?;
            fields.push(StructFieldLayout {
                name: field.name,
                ty: field.ty,
                offset_bytes: offset,
                size_bytes,
                alignment_bytes: field_alignment,
            });
            offset = offset.checked_add(size_bytes).ok_or_else(|| {
                layout_overflow_diagnostic(
                    field.span,
                    &LayoutError::SizeOverflow {
                        operation: "field offset accumulation",
                    },
                )
            })?;
            max_alignment = max_alignment.max(field_alignment);
        }

        let total_size_bytes = Self::align_to(offset, max_alignment)
            .map_err(|error| layout_overflow_diagnostic(request.span, &error))?;

        Ok(StructLayout {
            name: request.name,
            fields,
            total_size_bytes,
            alignment_bytes: max_alignment,
            is_packed,
        })
    }

    fn size_and_align(&self, ty: TypeId, span: Span) -> Result<(usize, usize), Diagnostic> {
        match self.types.get(ty) {
            Some(TypeKind::Primitive(primitive)) => Ok(self.primitive_size_and_align(*primitive)),
            Some(TypeKind::Pointer { .. }) | Some(TypeKind::Function(_)) => Ok((
                self.target.pointer_size_bytes,
                self.target.pointer_alignment_bytes,
            )),
            Some(TypeKind::Result { .. }) => Ok((
                self.target.pointer_size_bytes,
                self.target.pointer_alignment_bytes,
            )),
            Some(TypeKind::Option { .. }) => Ok((
                self.target.pointer_size_bytes,
                self.target.pointer_alignment_bytes,
            )),
            Some(TypeKind::Array { element, len }) => {
                let (element_size, element_align) = self.size_and_align(*element, span)?;
                let size = crate::types::checked_array_size(element_size, *len)
                    .map_err(|error| layout_overflow_diagnostic(span, &error))?;
                Ok((size, element_align))
            }
            Some(TypeKind::OwnedText { capacity }) => {
                let payload = crate::types::checked_array_size(1, *capacity as usize)
                    .and_then(|bytes| {
                        crate::types::checked_array_size(1, 4)
                            .map(|header| header.checked_add(bytes))
                    })
                    .map_err(|error| layout_overflow_diagnostic(span, &error))?;
                let payload = payload.ok_or_else(|| {
                    layout_overflow_diagnostic(
                        span,
                        &crate::types::LayoutError::SizeOverflow {
                            operation: "owned text size",
                        },
                    )
                })?;
                let size = Self::align_to(payload, crate::types::OWNED_TEXT_ALIGN)
                    .map_err(|error| layout_overflow_diagnostic(span, &error))?;
                Ok((size, crate::types::OWNED_TEXT_ALIGN))
            }
            Some(TypeKind::Struct(layout_id)) => {
                // Lookup cached layout from TypeRegistry
                match self.types.get_struct_layout(*layout_id) {
                    Some(layout) => Ok((layout.total_size_bytes, layout.alignment_bytes)),
                    None => Err(layout_error(
                        span,
                        format!(
                            "Ralat: StructLayoutId({}) tidak ditemui dalam cache",
                            layout_id.0
                        ),
                        format!(
                            "Error: StructLayoutId({}) not found in layout cache. \
                             Register struct with intern_struct() first.",
                            layout_id.0
                        ),
                    )),
                }
            }
            Some(TypeKind::Enum(_layout_id)) => {
                // Enum: tag-only (u32) layout for now.
                Ok((4, self.target.integer_alignment_bytes.min(4)))
            }
            Some(TypeKind::Never) | Some(TypeKind::Unknown) | None => Err(layout_error(
                span,
                format!("Ralat: Jenis '{ty:?}' belum mempunyai layout memori yang sah"),
                format!("Error: Type '{ty:?}' does not have a valid memory layout yet"),
            )),
        }
    }

    fn primitive_size_and_align(&self, primitive: PrimitiveType) -> (usize, usize) {
        match primitive {
            PrimitiveType::Bool | PrimitiveType::I8 | PrimitiveType::U8 => (1, 1),
            PrimitiveType::I16 | PrimitiveType::U16 => (2, 2),
            PrimitiveType::I32 | PrimitiveType::U32 | PrimitiveType::F32 => (4, 4),
            PrimitiveType::I64 | PrimitiveType::U64 | PrimitiveType::F64 => {
                (8, self.target.integer_alignment_bytes.min(8))
            }
            PrimitiveType::String => (
                self.target.pointer_size_bytes,
                self.target.pointer_alignment_bytes,
            ),
            PrimitiveType::Unit => (0, 1),
        }
    }

    /// Round `value` up to a multiple of `alignment`, failing on overflow.
    fn align_to(value: usize, alignment: usize) -> Result<usize, LayoutError> {
        crate::types::checked_align_to(value, alignment)
    }
}

fn layout_overflow_diagnostic(span: Span, error: &LayoutError) -> Diagnostic {
    layout_error(
        span,
        format!("Ralat: Limpahan pengiraan layout memori: {error}"),
        format!("Error: Memory layout arithmetic overflow: {error}"),
    )
}

fn layout_error(span: Span, message_ms: String, message_en: String) -> Diagnostic {
    Diagnostic {
        code: DiagnosticCode::LayoutError,
        severity: Severity::Error,
        message_ms,
        message_en,
        primary_span: span,
        notes: Vec::new(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumLayout {
    pub name: String,
    pub tag_type: TypeId,
    pub variants: Vec<EnumVariantLayout>,
    pub total_size_bytes: usize,
    pub alignment_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumVariantLayout {
    pub name: String,
    pub tag_value: u64,
    pub payload: EnumPayloadLayout,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnumPayloadLayout {
    Unit,
    Tuple(Vec<TypeId>),
    Struct(Vec<StructFieldLayout>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnumReprAst {
    Default,
    U8,
    U16,
    U32,
    U64,
    I32,
    I64,
}

#[derive(Debug, Default)]
pub struct LayoutRegistry {
    pub structs: Vec<StructLayout>,
    pub enums: Vec<EnumLayout>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::span::Span;

    #[test]
    fn computes_natural_struct_layout() {
        let types = TypeRegistry::new();
        let ids = types.primitive_ids();
        let engine = LayoutEngine {
            types: &types,
            target: TargetLayout::default(),
        };

        let layout = engine
            .compute_struct_layout(LayoutRequest {
                name: "Pair".to_string(),
                fields: vec![
                    LayoutFieldRequest {
                        name: "x".to_string(),
                        ty: ids.i64_,
                        span: Span::unknown(),
                    },
                    LayoutFieldRequest {
                        name: "y".to_string(),
                        ty: ids.i64_,
                        span: Span::unknown(),
                    },
                ],
                attributes: Vec::new(),
                span: Span::unknown(),
            })
            .expect("layout should be valid");

        assert_eq!(layout.total_size_bytes, 16);
        assert_eq!(layout.alignment_bytes, 8);
        assert_eq!(layout.fields[0].offset_bytes, 0);
        assert_eq!(layout.fields[1].offset_bytes, 8);
    }

    #[test]
    fn computes_packed_struct_layout() {
        let types = TypeRegistry::new();
        let ids = types.primitive_ids();
        let engine = LayoutEngine {
            types: &types,
            target: TargetLayout::default(),
        };

        let layout = engine
            .compute_struct_layout(LayoutRequest {
                name: "Packed".to_string(),
                fields: vec![
                    LayoutFieldRequest {
                        name: "a".to_string(),
                        ty: ids.u8_,
                        span: Span::unknown(),
                    },
                    LayoutFieldRequest {
                        name: "b".to_string(),
                        ty: ids.i64_,
                        span: Span::unknown(),
                    },
                ],
                attributes: vec![LayoutAttribute::Packed],
                span: Span::unknown(),
            })
            .expect("packed layout should be valid");

        assert_eq!(layout.total_size_bytes, 9);
        assert_eq!(layout.alignment_bytes, 1);
        assert_eq!(layout.fields[1].offset_bytes, 1);
    }

    #[test]
    fn rejects_unknown_field_type() {
        let types = TypeRegistry::new();
        let engine = LayoutEngine {
            types: &types,
            target: TargetLayout::default(),
        };
        let diagnostic = engine
            .compute_struct_layout(LayoutRequest {
                name: "Bad".to_string(),
                fields: vec![LayoutFieldRequest {
                    name: "x".to_string(),
                    ty: types.unknown(),
                    span: Span::unknown(),
                }],
                attributes: Vec::new(),
                span: Span::unknown(),
            })
            .expect_err("unknown layout must fail");

        assert_eq!(diagnostic.code, DiagnosticCode::LayoutError);
        assert!(diagnostic.message_ms.contains("Ralat:"));
        assert!(diagnostic.message_en.contains("Error:"));
    }

    fn request(name: &str, fields: Vec<(&str, TypeId)>) -> LayoutRequest {
        LayoutRequest {
            name: name.to_string(),
            fields: fields
                .into_iter()
                .map(|(field, ty)| LayoutFieldRequest {
                    name: field.to_string(),
                    ty,
                    span: Span::unknown(),
                })
                .collect(),
            attributes: Vec::new(),
            span: Span::unknown(),
        }
    }

    // Explicit 32-bit oracle: pointers are 4 bytes / 4-aligned and 64-bit
    // integers are 4-aligned (i386 System V style). This is the oracle defined
    // by `TargetLayout::with_pointer_size(4)`; it makes no claim of parity with
    // any LLVM DataLayout string (wasm32 uses i64:64, for example).
    fn explicit_32bit_oracle() -> TargetLayout {
        TargetLayout {
            pointer_size_bytes: 4,
            pointer_alignment_bytes: 4,
            integer_alignment_bytes: 4,
        }
    }

    #[test]
    fn new_retains_supplied_target() {
        let types = TypeRegistry::new();
        let custom = TargetLayout::with_pointer_size(4);
        assert_eq!(LayoutEngine::new(&types, &custom).target, custom);
        assert_eq!(
            LayoutEngine::new(&types, &TargetLayout::native()).target,
            TargetLayout::native()
        );
        assert_eq!(LayoutEngine::native(&types).target, TargetLayout::native());
        assert_eq!(custom, explicit_32bit_oracle());
    }

    #[test]
    fn supplied_target_changes_struct_layout() {
        let types = TypeRegistry::new();
        let ids = types.primitive_ids();
        let fields = || vec![("tag", ids.u8_), ("wide", ids.i64_), ("name", ids.string)];

        let native = LayoutEngine::new(&types, &TargetLayout::native())
            .compute_struct_layout(request("S", fields()))
            .expect("native layout");
        assert_eq!(native.fields[1].offset_bytes, 8);
        assert_eq!(native.fields[2].offset_bytes, 16);
        assert_eq!(native.total_size_bytes, 24);
        assert_eq!(native.alignment_bytes, 8);

        for target in [TargetLayout::with_pointer_size(4), explicit_32bit_oracle()] {
            let narrow = LayoutEngine::new(&types, &target)
                .compute_struct_layout(request("S", fields()))
                .expect("32-bit layout");
            assert_eq!(narrow.fields[1].offset_bytes, 4);
            assert_eq!(narrow.fields[2].offset_bytes, 12);
            assert_eq!(narrow.total_size_bytes, 16);
            assert_eq!(narrow.alignment_bytes, 4);
        }
    }

    fn assert_overflow(diagnostic: Diagnostic) {
        assert_eq!(diagnostic.code, DiagnosticCode::LayoutError);
        assert!(diagnostic.message_ms.contains("Limpahan"));
        assert!(diagnostic.message_en.contains("overflow"));
    }

    #[test]
    fn array_size_overflow_is_a_layout_error() {
        let mut types = TypeRegistry::new();
        let ids = types.primitive_ids();
        let huge = types.intern(TypeKind::Array {
            element: ids.i64_,
            len: usize::MAX / 8 + 1,
        });
        let fits = types.intern(TypeKind::Array {
            element: ids.i64_,
            len: usize::MAX / 8,
        });
        let engine = LayoutEngine::native(&types);
        assert_overflow(
            engine
                .compute_struct_layout(request("A", vec![("a", huge)]))
                .expect_err("array overflow"),
        );
        let ok = engine
            .compute_struct_layout(request("B", vec![("a", fits)]))
            .expect("boundary fits");
        assert_eq!(ok.fields[0].size_bytes, usize::MAX / 8 * 8);
    }

    #[test]
    fn field_offset_accumulation_overflow_is_a_layout_error() {
        let mut types = TypeRegistry::new();
        let ids = types.primitive_ids();
        let big = types.intern(TypeKind::Array {
            element: ids.u8_,
            len: usize::MAX,
        });
        let engine = LayoutEngine::native(&types);
        assert_overflow(
            engine
                .compute_struct_layout(request("A", vec![("a", big), ("b", ids.u8_)]))
                .expect_err("offset overflow"),
        );
    }

    #[test]
    fn alignment_padding_overflow_is_a_layout_error() {
        let mut types = TypeRegistry::new();
        let ids = types.primitive_ids();
        let nearly = types.intern(TypeKind::Array {
            element: ids.u8_,
            len: usize::MAX - 3,
        });
        let zero_i64s = types.intern(TypeKind::Array {
            element: ids.i64_,
            len: 0,
        });
        let engine = LayoutEngine::native(&types);
        // Field offset padding: offset MAX-3 cannot be rounded up to 8.
        assert_overflow(
            engine
                .compute_struct_layout(request("A", vec![("a", nearly), ("b", ids.i64_)]))
                .expect_err("field padding overflow"),
        );
        // Trailing padding: 8-aligned zero-size field, then MAX-3 bytes.
        assert_overflow(
            engine
                .compute_struct_layout(request("B", vec![("a", zero_i64s), ("b", nearly)]))
                .expect_err("trailing padding overflow"),
        );
    }

    #[test]
    fn checked_align_to_boundaries() {
        use crate::types::checked_align_to;
        assert_eq!(checked_align_to(usize::MAX - 7, 8), Ok(usize::MAX - 7));
        assert!(checked_align_to(usize::MAX, 8).is_err());
        assert_eq!(checked_align_to(usize::MAX, 1), Ok(usize::MAX));
        assert_eq!(checked_align_to(5, 4), Ok(8));
    }
}
