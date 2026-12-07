use logicodex::layout::{LayoutEngine, LayoutFieldRequest, LayoutRequest, TargetLayout};
use logicodex::span::Span;
use logicodex::types::{PrimitiveType, TypeKind, TypeRegistry};

fn layout_size(
    reg: &TypeRegistry,
    target: &TargetLayout,
    name: &str,
    tys: &[logicodex::types::TypeId],
    span: Span,
) -> Option<usize> {
    let eng = LayoutEngine::new(reg, target);
    let req = LayoutRequest {
        name: name.to_string(),
        fields: tys
            .iter()
            .enumerate()
            .map(|(i, t)| LayoutFieldRequest {
                name: format!("f{i}"),
                ty: *t,
                span,
            })
            .collect(),
        attributes: vec![],
        span,
    };
    eng.compute_struct_layout(req)
        .ok()
        .map(|l| l.total_size_bytes)
}

fn main() {
    let caps = [1u32, 4, 8, 16, 64, 255];
    let mut rows = Vec::new();
    for ptr in [4usize, 8] {
        for &n in &caps {
            let mut reg = TypeRegistry::new();
            let span = Span::unknown();
            let i64t = reg.intern(TypeKind::Primitive(PrimitiveType::I64));
            let text = reg.intern(TypeKind::OwnedText { capacity: n });
            let opt = reg.intern(TypeKind::Option { some: text });
            let target = TargetLayout::with_pointer_size(ptr);
            let mk = |name: &str, tys: &[logicodex::types::TypeId], reg: &TypeRegistry| {
                let eng = LayoutEngine::new(reg, &target);
                let req = LayoutRequest {
                    name: name.to_string(),
                    fields: tys
                        .iter()
                        .enumerate()
                        .map(|(i, t)| LayoutFieldRequest {
                            name: format!("f{i}"),
                            ty: *t,
                            span,
                        })
                        .collect(),
                    attributes: vec![],
                    span,
                };
                match eng.compute_struct_layout(req) {
                    Ok(l) => format!(
                        "{{\"size\":{},\"align\":{}}}",
                        l.total_size_bytes, l.alignment_bytes
                    ),
                    Err(_) => "{\"error\":\"layout-diagnostic\"}".to_string(),
                }
            };
            let s_text = mk("S1", &[text], &reg);
            let text_size = layout_size(&reg, &target, "S1", &[text], span);
            let s_text_i64 = mk("S2", &[text, i64t], &reg);
            let s_opt = mk("S3", &[opt], &reg);
            let s_opt_i64 = mk("S4", &[i64t, opt], &reg);
            rows.push(format!(
                "{{\"pointer_bits\":{},\"capacity\":{},\"str_n_size\":{},\"str_n_header_bytes\":null,\"header_bytes_status\":\"NOT_YET_VERIFIED\",\"struct_text\":{},\"struct_text_i64\":{},\"struct_option_text\":{},\"struct_i64_option_text\":{}}}",
                ptr * 8, n, text_size.map_or_else(|| "null".to_string(), |v| v.to_string()), s_text, s_text_i64, s_opt, s_opt_i64
            ));
        }
    }
    println!("[{}]", rows.join(","));
}
