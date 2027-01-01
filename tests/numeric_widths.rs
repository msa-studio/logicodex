//! PR-13 integer width fidelity (NU-1, F-REP-001).
//!
//! Integer types lower to their real LLVM widths in storage and ABI positions
//! (locals, parameters, returns, struct fields, array elements) and agree with
//! `LayoutEngine`. Every test runs through the production CLI
//! (source -> HIR -> `semantic_gate` -> LLVM); native-run tests observe real
//! exit codes. Casts, typed literals and F32/F64 are PR-14/PR-15.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use logicodex::layout::{LayoutEngine, LayoutFieldRequest, LayoutRequest};
use logicodex::span::Span;
use logicodex::types::{LegacyType, PrimitiveType, TypeRegistry};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_numwidths_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    text
}

/// Native compile + run: (IR text, exit code).
fn run_native(name: &str, source: &str) -> (String, i32) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--emit-ir"])
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}",
        render(&output)
    );
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    (ir, run.status.code().expect("exit code"))
}

fn exit_code(name: &str, source: &str) -> i32 {
    run_native(name, source).1
}

/// The representation table pinned by this PR: (source type, LLVM bits, unsigned).
const WIDTHS: [(&str, u32, bool); 8] = [
    ("I8", 8, false),
    ("U8", 8, true),
    ("I16", 16, false),
    ("U16", 16, true),
    ("I32", 32, false),
    ("U32", 32, true),
    ("I64", 64, false),
    ("U64", 64, true),
];

fn extract_function<'a>(ir: &'a str, name: &str) -> &'a str {
    let start = ir
        .find(&format!("@{name}("))
        .unwrap_or_else(|| panic!("function {name} missing in IR\n{ir}"));
    let line_start = ir[..start].rfind('\n').map_or(0, |i| i + 1);
    let end = ir[start..].find("\n}\n").map_or(ir.len(), |i| start + i);
    &ir[line_start..end]
}

// 0. Pins: behavior that must not change while widths are fixed ------------------

#[test]
fn pin_i64_signature_and_local_stay_i64() {
    let source = "function id(a: I64) -> I64 begin\n    let x: I64 = a;\n    return x;\nend\nfunction main() -> I64 begin\n    return id(9);\nend\n";
    let (ir, code) = run_native("pin_i64", source);
    assert_eq!(code, 9);
    let id = extract_function(&ir, "id");
    assert!(id.contains("define internal i64 @id(i64 %0)"), "{id}");
    assert!(id.contains("alloca i64"), "{id}");
}

#[test]
fn pin_unsuffixed_arithmetic_is_i64() {
    let source = "function main() -> I64 begin\n    let a: I64 = 40;\n    let b: I64 = 2;\n    return a + b;\nend\n";
    assert_eq!(exit_code("pin_arith", source), 42);
}

#[test]
fn pin_narrow_arithmetic_wraps_two_complement() {
    // NU-4: wraps in safe code. 250 + 10 = 260 -> 4 in U8; 100 + 100 in I8 = -56.
    let u8_src = "function main() -> I64 begin\n    let a: U8 = 250;\n    let b: U8 = 10;\n    let sum: U8 = a + b;\n    return sum as I64;\nend\n";
    assert_eq!(exit_code("pin_u8_wrap", u8_src), 4);
    let i8_src = "function main() -> I64 begin\n    let a: I8 = 100;\n    let b: I8 = 100;\n    let sum: I8 = a + b;\n    if sum < 0 begin\n        return 1;\n    end\n    return 2;\nend\n";
    assert_eq!(exit_code("pin_i8_wrap", i8_src), 1);
}

#[test]
fn pin_text_len_slot_is_u32_and_len_is_widened_result() {
    let source = "function main() -> I64 begin\n    let s: STR[16] = \"hello\";\n    return text_len(s);\nend\n";
    let (ir, code) = run_native("pin_text_len", source);
    assert_eq!(code, 5);
    assert!(ir.contains("{ i32, [16 x i8] }"), "{ir}");
    assert!(ir.contains("load i32"), "{ir}");
}

// 1. Real LLVM widths in ABI and storage -----------------------------------------

#[test]
fn every_width_lowers_to_its_llvm_integer_type_in_signature_and_local() {
    for (ty, bits, _) in WIDTHS {
        let source = format!(
            "function id(a: {ty}) -> {ty} begin\n    let x: {ty} = a;\n    return x;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"
        );
        let (ir, _) = run_native(&format!("sig_{ty}"), &source);
        let id = extract_function(&ir, "id");
        assert!(
            id.contains(&format!("define internal i{bits} @id(i{bits} %0)")),
            "{ty}: signature not i{bits}\n{id}"
        );
        assert!(
            id.contains(&format!("alloca i{bits}")),
            "{ty}: local not i{bits}\n{id}"
        );
        if bits < 64 {
            assert!(
                !id.contains("alloca i64") && !id.contains("define internal i64"),
                "{ty}: i64 leaked into narrow function\n{id}"
            );
        }
    }
}

#[test]
fn narrow_values_round_trip_through_calls_with_correct_extension() {
    // Sign-extension for signed, zero-extension for unsigned, observed natively.
    let src_i8 = "function id(a: I8) -> I8 begin\n    return a;\nend\nfunction main() -> I64 begin\n    let n: I8 = 100;\n    let m: I8 = id(n);\n    let d: I8 = m + m;\n    if d < 0 begin\n        return 7;\n    end\n    return 8;\nend\n";
    assert_eq!(exit_code("rt_i8", src_i8), 7);
    let src_u16 = "function id(a: U16) -> U16 begin\n    return a;\nend\nfunction main() -> I64 begin\n    let n: U16 = 200;\n    let m: U16 = id(n);\n    return (m + 1) as I64;\nend\n";
    assert_eq!(exit_code("rt_u16", src_u16), 201);
    let src_u32 = "function id(a: U32) -> U32 begin\n    return a;\nend\nfunction main() -> I64 begin\n    let n: U32 = 41;\n    let m: U32 = id(n);\n    return (m + 1) as I64;\nend\n";
    assert_eq!(exit_code("rt_u32", src_u32), 42);
}

#[test]
fn mixed_width_parameters_keep_their_own_widths() {
    let source = "function mix(a: I8, b: U16, w: I32, d: U64) -> I32 begin\n    return w;\nend\nfunction main() -> I64 begin\n    let r: I32 = mix(1, 2, 3, 4);\n    return r as I64;\nend\n";
    let (ir, code) = run_native("mixed_params", source);
    assert_eq!(code, 3);
    let mix = extract_function(&ir, "mix");
    assert!(
        mix.contains("define internal i32 @mix(i8 %0, i16 %1, i32 %2, i64 %3)"),
        "{mix}"
    );
}

// 2. Struct layout agrees with LayoutEngine --------------------------------------

#[test]
fn struct_fields_use_real_widths_and_agree_with_layout_engine() {
    let source = "struct Mixed begin\n    a: I8;\n    b: I16;\n    w: I32;\n    d: U64;\nend\nfunction main() -> I64 begin\n    let m: Mixed = Mixed(1, 2, 3, 4);\n    return m.a as I64 + m.b as I64 + m.w as I64 + m.d as I64;\nend\n";
    let (ir, code) = run_native("struct_mixed", source);
    assert_eq!(code, 10);
    assert!(ir.contains("{ i8, i16, i32, i64 }"), "{ir}");

    let mut types = TypeRegistry::new();
    let fields: Vec<LayoutFieldRequest> = [
        ("a", PrimitiveType::I8),
        ("b", PrimitiveType::I16),
        ("w", PrimitiveType::I32),
        ("d", PrimitiveType::U64),
    ]
    .into_iter()
    .map(|(name, prim)| LayoutFieldRequest {
        name: name.to_string(),
        ty: types.primitive(prim),
        span: Span::unknown(),
    })
    .collect();
    let layout = LayoutEngine::native(&types)
        .compute_struct_layout(LayoutRequest {
            name: "Mixed".to_string(),
            fields,
            attributes: Vec::new(),
            span: Span::unknown(),
        })
        .expect("layout");
    // LLVM `{ i8, i16, i32, i64 }` (natural alignment) == LayoutEngine offsets.
    let offsets: Vec<usize> = layout.fields.iter().map(|f| f.offset_bytes).collect();
    assert_eq!(offsets, vec![0, 2, 4, 8]);
    assert_eq!(layout.total_size_bytes, 16);
}

#[test]
fn layout_engine_sizes_match_llvm_bit_widths_for_every_integer() {
    let mut types = TypeRegistry::new();
    for (ty, bits, _) in WIDTHS {
        let prim = match ty {
            "I8" => PrimitiveType::I8,
            "U8" => PrimitiveType::U8,
            "I16" => PrimitiveType::I16,
            "U16" => PrimitiveType::U16,
            "I32" => PrimitiveType::I32,
            "U32" => PrimitiveType::U32,
            "I64" => PrimitiveType::I64,
            _ => PrimitiveType::U64,
        };
        assert_eq!(prim.int_bits(), Some(bits), "{ty}");
        let layout = LayoutEngine::native(&types)
            .compute_struct_layout(LayoutRequest {
                name: "One".to_string(),
                fields: vec![LayoutFieldRequest {
                    name: "v".to_string(),
                    ty: types.primitive(prim),
                    span: Span::unknown(),
                }],
                attributes: Vec::new(),
                span: Span::unknown(),
            })
            .expect("layout");
        assert_eq!(layout.total_size_bytes * 8, bits as usize, "{ty}");
    }
}

#[test]
fn c_interop_aliases_resolve_to_the_expected_widths() {
    // LP64 (Linux/macOS 64-bit): CLong/CULong are 64-bit. Source-level C* names
    // are not accepted by the frontend yet; the canonical mapping is the contract.
    let table = [
        (LegacyType::CShort, 16, false),
        (LegacyType::CUnsignedShort, 16, true),
        (LegacyType::CInt, 32, false),
        (LegacyType::CUnsignedInt, 32, true),
        (LegacyType::CLong, 64, false),
        (LegacyType::CUnsignedLong, 64, true),
    ];
    for (alias, bits, unsigned) in table {
        let prim = alias.canonical_native();
        assert_eq!(prim.int_bits(), Some(bits), "{alias:?}");
        assert_eq!(prim.is_unsigned_int(), unsigned, "{alias:?}");
    }
}

// 3. Arrays of U8 and STR[N] len -------------------------------------------------

#[test]
fn u8_array_uses_i8_elements_and_runs() {
    let source = "function main() -> I64 begin\n    let a: U8 = 10;\n    let b: U8 = 20;\n    let d: U8 = 30;\n    let e: U8 = 250;\n    let xs: [U8; 4] = [a, b, d, e];\n    xs[0] = 255;\n    return (xs[1] + xs[2]) as I64;\nend\n";
    let (ir, code) = run_native("u8_array", source);
    assert_eq!(code, 50);
    assert!(ir.contains("[4 x i8]"), "{ir}");
    assert!(!ir.contains("[4 x i64]"), "{ir}");
}

#[test]
fn u8_array_element_zero_extends_on_read() {
    let source = "function main() -> I64 begin\n    let a: U8 = 200;\n    let b: U8 = 100;\n    let xs: [U8; 2] = [a, b];\n    return (xs[0] - xs[1]) as I64;\nend\n";
    assert_eq!(exit_code("u8_array_zext", source), 100);
}

#[test]
fn text_len_returns_i64_and_text_slot_stays_u32() {
    // text_len returns I64 semantically (gate signature); the U32 is the slot storage,
    // observed in the IR. Bound to I64 with no cast so a changed return type fails to compile.
    let source = "function main() -> I64 begin\n    let s: STR[8] = \"abc\";\n    let n: I64 = text_len(s);\n    return n;\nend\n";
    let (ir, code) = run_native("text_len_u32", source);
    assert_eq!(code, 3);
    assert!(ir.contains("{ i32, [8 x i8] }"), "{ir}");
}

// 4. Narrow storage reached through inout and field assignment --------------------

#[test]
fn inout_narrow_local_is_updated_through_its_real_width_storage() {
    let source = "function bump(UBAH n: U8, by: U8) begin\n    n = n + by;\nend\nfunction main() -> I64 begin\n    let x: U8 = 250;\n    let by: U8 = 10;\n    bump(x, by);\n    return x as I64;\nend\n";
    let (ir, code) = run_native("inout_u8", source);
    assert_eq!(code, 4);
    assert!(ir.contains("alloca i8"), "{ir}");
}

#[test]
fn struct_field_assignment_stores_at_field_width() {
    let source = "struct Pair begin\n    lo: U8;\n    hi: I16;\nend\nfunction main() -> I64 begin\n    let p: Pair = Pair(1, 2);\n    p.lo = 255;\n    p.hi = 300;\n    return p.lo as I64 + p.hi as I64 - 500;\nend\n";
    assert_eq!(exit_code("field_assign", source), 55);
}
