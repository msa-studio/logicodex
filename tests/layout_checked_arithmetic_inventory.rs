//! NQ-04 focused additions to the active checked-layout-arithmetic inventory.
//!
//! `src/types/layout.rs` unit tests already cover array multiplication, field offset accumulation and
//! field/trailing alignment padding. These cases add the nested-aggregate, array-stride and owned
//! text boundary paths the inventory found without a direct test. Active layouts only: no packed or
//! other inactive layout is qualified here.

use logicodex::layout::{LayoutEngine, LayoutFieldRequest, LayoutRequest};
use logicodex::span::{DiagnosticCode, Span};
use logicodex::types::{TypeId, TypeKind, TypeRegistry};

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

fn is_overflow(d: &logicodex::span::Diagnostic) -> bool {
    d.code == DiagnosticCode::LayoutError && d.message_en().contains("overflow")
}

#[test]
fn nested_array_outer_multiplication_overflows_and_boundary_fits() {
    let mut types = TypeRegistry::new();
    let ids = types.primitive_ids();
    let inner = types.intern(TypeKind::Array {
        element: ids.u8_,
        len: 1usize << (usize::BITS - 1),
    });
    let overflow = types.intern(TypeKind::Array {
        element: inner,
        len: 2,
    });
    let fits = types.intern(TypeKind::Array {
        element: inner,
        len: 1,
    });
    let engine = LayoutEngine::native(&types);
    let err = engine
        .compute_struct_layout(request("A", vec![("a", overflow)]))
        .expect_err("outer multiplication must overflow");
    assert!(is_overflow(&err));
    let ok = engine
        .compute_struct_layout(request("B", vec![("a", fits)]))
        .expect("boundary fits");
    assert_eq!(ok.fields[0].size_bytes, 1usize << (usize::BITS - 1));
}

#[test]
fn array_of_padded_struct_uses_aligned_stride_and_overflows_at_the_boundary() {
    let mut types = TypeRegistry::new();
    let ids = types.primitive_ids();
    let padded = LayoutEngine::native(&types)
        .compute_struct_layout(request("P", vec![("a", ids.i64_), ("b", ids.u8_)]))
        .expect("padded struct");
    assert_eq!((padded.total_size_bytes, padded.alignment_bytes), (16, 8));
    let struct_ty = types.intern_struct(padded);
    let fits = types.intern(TypeKind::Array {
        element: struct_ty,
        len: usize::MAX / 16,
    });
    let overflow = types.intern(TypeKind::Array {
        element: struct_ty,
        len: usize::MAX / 16 + 1,
    });
    let engine = LayoutEngine::native(&types);
    let ok = engine
        .compute_struct_layout(request("F", vec![("a", fits)]))
        .expect("stride boundary fits");
    assert_eq!(ok.fields[0].size_bytes, usize::MAX / 16 * 16);
    let err = engine
        .compute_struct_layout(request("O", vec![("a", overflow)]))
        .expect_err("stride multiplication must overflow");
    assert!(is_overflow(&err));
}

#[test]
fn nested_struct_offset_accumulation_overflows() {
    let mut types = TypeRegistry::new();
    let ids = types.primitive_ids();
    let big = types.intern(TypeKind::Array {
        element: ids.u8_,
        len: usize::MAX,
    });
    let inner = LayoutEngine::native(&types)
        .compute_struct_layout(request("Inner", vec![("a", big)]))
        .expect("inner fits exactly");
    assert_eq!(inner.total_size_bytes, usize::MAX);
    let inner_ty = types.intern_struct(inner);
    let engine = LayoutEngine::native(&types);
    let err = engine
        .compute_struct_layout(request("Outer", vec![("i", inner_ty), ("b", ids.u8_)]))
        .expect_err("nested accumulation must overflow");
    assert!(is_overflow(&err));
}

#[test]
fn owned_text_maximum_capacity_is_exact_on_the_host() {
    let mut types = TypeRegistry::new();
    let text = types.intern(TypeKind::OwnedText { capacity: u32::MAX });
    let engine = LayoutEngine::native(&types);
    let layout = engine
        .compute_struct_layout(request("T", vec![("t", text)]))
        .expect("u32::MAX capacity fits a 64-bit host");
    // header(4) + capacity, rounded up to the owned-text alignment (4).
    assert_eq!(
        layout.fields[0].size_bytes,
        (4 + u32::MAX as usize + 3) / 4 * 4
    );
    assert_eq!(layout.fields[0].alignment_bytes, 4);
}
