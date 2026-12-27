//! M13 D8 owned fixed-capacity text `STR[N]` (A8-1 / A8-2).
//!
//! Every test runs on the active source -> HIR -> `semantic_gate` -> LLVM path
//! through the production CLI. Native-run tests observe real exit codes.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use logicodex::layout::{LayoutEngine, LayoutFieldRequest, LayoutRequest, TargetLayout};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::span::Span;
use logicodex::types::{TypeKind, TypeRegistry};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_m13_text_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&ldx::categories(&String::from_utf8_lossy(&output.stderr)));
    text
}

fn logicodex(args: &[&str], path: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(args)
        .arg(path)
        .output()
        .expect("run logicodex")
}

/// `check` result: (success, rendered output).
fn check(name: &str, source: &str) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["check"], &path);
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

fn assert_ok(name: &str, source: &str) {
    let (ok, out) = check(name, source);
    assert!(ok, "{name}: expected check success\n{out}");
}

fn assert_rejected(name: &str, source: &str, code: &str) {
    let (ok, out) = check(name, source);
    assert!(!ok, "{name}: expected check failure");
    assert!(
        out.contains(&format!("code: {code}")),
        "{name}: expected {code}\n{out}"
    );
}

/// Native compile + run: (IR text, exit code, stderr).
fn run_native(name: &str, source: &str) -> (String, i32, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile", "--emit-ir"], &path);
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
    (
        ir,
        run.status.code().expect("exit code"),
        ldx::categories(&String::from_utf8_lossy(&run.stderr)),
    )
}

fn exit_code(name: &str, source: &str) -> i32 {
    run_native(name, source).1
}

/// Wrap statements into `main` returning I64.
fn main_fn(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\nend\n")
}

// 1. Capacity validation -------------------------------------------------

#[test]
fn capacity_bounds_are_validated() {
    for n in ["0", "4097"] {
        assert_rejected(
            &format!("cap_{n}"),
            &main_fn(&format!("    let s: STR[{n}] = \"\";\n    return 0;")),
            "TextCapacityInvalid",
        );
    }
    assert_rejected(
        "cap_nonliteral",
        &main_fn("    let s: STR[n] = \"\";\n    return 0;"),
        "TextCapacityInvalid",
    );
    for n in ["1", "4096"] {
        assert_ok(
            &format!("cap_ok_{n}"),
            &main_fn(&format!("    let s: STR[{n}] = \"\";\n    return 0;")),
        );
    }
}

// 2. Literal fit ------------------------------------------------------------

#[test]
fn literal_fit_is_measured_in_utf8_bytes() {
    assert_ok(
        "lit_fit",
        &main_fn("    let s: STR[8] = \"12345678\";\n    return 0;"),
    );
    assert_rejected(
        "lit_over",
        &main_fn("    let s: STR[8] = \"123456789\";\n    return 0;"),
        "TextLiteralExceedsCapacity",
    );
    // "é" is 2 bytes: 4 of them fit STR[8] exactly, 5 do not.
    assert_ok(
        "lit_utf8_fit",
        &main_fn("    let s: STR[8] = \"éééé\";\n    return 0;"),
    );
    assert_rejected(
        "lit_utf8_over",
        &main_fn("    let s: STR[8] = \"ééééé\";\n    return 0;"),
        "TextLiteralExceedsCapacity",
    );
    assert_eq!(
        exit_code(
            "lit_utf8_len",
            &main_fn("    let s: STR[8] = \"é\";\n    return text_len(s);")
        ),
        2
    );
}

// 3. Bilingual via the lexer only -----------------------------------------------

fn lexemes(source: &str) -> Vec<String> {
    let lexicon =
        Lexicon::from_path(std::path::Path::new("dict/core_map.json")).expect("dictionary loads");
    Lexer::new(source, &lexicon)
        .tokenize()
        .expect("tokenizes")
        .into_iter()
        .map(|token| token.lexeme)
        .collect()
}

#[test]
fn malay_aliases_normalise_in_the_lexer_only() {
    let ms = "BINA s: TEKS[16] = \"hi\";\nteks_tambah(s, \"x\");\nBINA n: I64 = teks_panjang(s);\nBINA e: Bool = teks_sama(s, s);\n";
    let en = "LET s: STR[16] = \"hi\";\ntext_append(s, \"x\");\nLET n: I64 = text_len(s);\nLET e: Bool = text_eq(s, s);\n";
    let lexed = lexemes(ms);
    for canonical in ["text_len", "text_append", "text_eq"] {
        assert!(lexed.iter().any(|l| l == canonical), "{canonical} missing");
    }
    for malay in ["teks_panjang", "teks_tambah", "teks_sama"] {
        assert!(!lexed.iter().any(|l| l == malay), "{malay} leaked");
    }

    let program = |body: &str| main_fn(&format!("    {body}\n    return 0;"));
    let (en_ir, ..) = run_native(
        "bilingual_en",
        &program("LET s: STR[16] = \"hi\"; text_append(s, \"x\"); LET n: I64 = text_len(s); LET e: Bool = text_eq(s, s);"),
    );
    let (ms_ir, ..) = run_native(
        "bilingual_ms",
        &program("BINA s: TEKS[16] = \"hi\"; teks_tambah(s, \"x\"); BINA n: I64 = teks_panjang(s); BINA e: Bool = teks_sama(s, s);"),
    );
    assert_eq!(
        en_ir, ms_ir,
        "Malay and English spellings must lower identically"
    );
    let _ = en;
}

#[test]
fn malay_names_never_reach_hir_semantic_gate_or_codegen() {
    for file in [
        "src/hir.rs",
        "src/hir/builtins.rs",
        "src/hir/context.rs",
        "src/hir/model.rs",
        "src/hir/symbols.rs",
        "src/semantic_gate.rs",
        "src/semantic_gate/arrays.rs",
        "src/semantic_gate/callables.rs",
        "src/semantic_gate/context.rs",
        "src/semantic_gate/control_flow.rs",
        "src/semantic_gate/ffi.rs",
        "src/semantic_gate/generics.rs",
        "src/semantic_gate/io.rs",
        "src/semantic_gate/metadata.rs",
        "src/semantic_gate/numerics.rs",
        "src/semantic_gate/ownership.rs",
        "src/semantic_gate/tests.rs",
        "src/semantic_gate/text.rs",
        "src/semantic_gate/types.rs",
        "src/semantic_gate/validated.rs",
        "src/codegen.rs",
    ] {
        let text = fs::read_to_string(file).expect("read source");
        for malay in ["teks_panjang", "teks_tambah", "teks_sama"] {
            assert!(!text.contains(malay), "{malay} found in {file}");
        }
    }
}

#[test]
fn alias_colliding_with_a_keyword_fails_lexicon_load() {
    let raw = fs::read_to_string("dict/core_map.json").expect("read dictionary");
    let mut json: serde_json::Value = serde_json::from_str(&raw).expect("parse dictionary");
    json["identifiers"]["text_len"]["aliases"] = serde_json::json!(["START"]);
    let dir = scratch("collision");
    let path = dir.join("core_map.json");
    fs::write(&path, json.to_string()).expect("write dictionary");
    let err = Lexicon::from_path(&path).expect_err("collision must fail");
    assert!(
        err.to_string().contains("lexer.identifier_alias_collision"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&dir);
}

// 4-5. Length and append ----------------------------------------------------------

#[test]
fn text_len_reports_byte_length() {
    assert_eq!(
        exit_code(
            "len",
            &main_fn("    let s: STR[16] = \"hello\";\n    return text_len(s);")
        ),
        5
    );
}

#[test]
fn append_within_capacity_updates_length() {
    assert_eq!(
        exit_code(
            "append_ok",
            &main_fn(
                "    let s: STR[4] = \"ab\";\n    text_append(s, \"cd\");\n    return text_len(s);"
            )
        ),
        4
    );
    assert_eq!(
        exit_code(
            "append_text_src",
            &main_fn("    let s: STR[8] = \"ab\";\n    let t: STR[4] = \"cde\";\n    text_append(s, t);\n    return text_len(s);")
        ),
        5
    );
}

// 6. Append overflow at compile time ----------------------------------------------

#[test]
fn literal_append_longer_than_capacity_is_rejected() {
    assert_rejected(
        "append_literal_over",
        &main_fn("    let s: STR[4] = \"\";\n    text_append(s, \"abcde\");\n    return 0;"),
        "TextLiteralExceedsCapacity",
    );
}

// 7. Append overflow at runtime ------------------------------------------------------

const OVERFLOW: &str =
    "function main() -> I64 begin\n    let s: STR[4] = \"abc\";\n    text_append(s, \"de\");\n    return text_len(s);\nend\n";

#[test]
fn runtime_overflow_exits_70_with_record_1002() {
    if cfg!(not(all(target_os = "linux", target_arch = "x86_64"))) {
        return;
    }
    let (_, code, stderr) = run_native("overflow", OVERFLOW);
    assert_eq!(code, 70);
    assert_eq!(stderr, "logicodex-rt:1002\n");

    // stderr closed still exits 70 (no SIGPIPE termination).
    let dir = scratch("overflow_closed");
    let path = dir.join("main.ldx");
    fs::write(&path, OVERFLOW).expect("write source");
    assert!(logicodex(&["compile"], &path).status.success());
    let status = Command::new("sh")
        .arg("-c")
        .arg("exec \"$0\" 2>&-")
        .arg(dir.join("main"))
        .status()
        .expect("run with closed stderr");
    assert_eq!(status.code(), Some(70));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn freestanding_guard_traps_and_object_has_no_undefined_symbols() {
    let dir = scratch("freestanding");
    let path = dir.join("main.ldx");
    let source = "function build() -> STR[16] begin\n    let s: STR[16] = \"ab\";\n    text_append(s, \"cde\");\n    return s;\nend\nfunction add(INOUT t: STR[16]) begin\n    text_append(t, \"x\");\nend\nfunction main() -> I64 begin\n    let a: STR[16] = build();\n    let b: STR[8] = \"abc\";\n    add(a);\n    text_append(a, b);\n    if text_eq(a, b) begin return 1; end\n    return text_len(a);\nend\n";
    fs::write(&path, source).expect("write source");
    let object = dir.join("main.o");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--emit-ir", "--target", "freestanding", "-o"])
        .arg(&object)
        .arg(&path)
        .output()
        .expect("compile freestanding");
    assert!(output.status.success(), "{}", render(&output));
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    assert!(ir.contains("__logicodex_text_capacity"), "guard missing");
    assert!(ir.contains("llvm.trap"), "trap missing");
    assert!(!ir.contains("memcpy") && !ir.contains("malloc"), "{ir}");
    if let Ok(nm) = Command::new("nm").arg("-u").arg(&object).output() {
        assert!(nm.status.success());
        assert_eq!(
            String::from_utf8_lossy(&nm.stdout).trim(),
            "",
            "freestanding object must have no undefined symbols"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

// 8. Equality --------------------------------------------------------------------------

#[test]
fn text_eq_compares_length_and_bytes_across_capacities() {
    let eq = |name: &str, a: &str, b: &str| {
        exit_code(
            name,
            &format!(
                "function main() -> I64 begin\n    let a: STR[8] = \"{a}\";\n    let b: STR[16] = \"{b}\";\n    if text_eq(a, b) begin return 1; end\n    return 0;\nend\n"
            ),
        )
    };
    assert_eq!(eq("eq_same", "abc", "abc"), 1);
    assert_eq!(eq("eq_len", "abc", "abcd"), 0);
    assert_eq!(eq("eq_byte", "abc", "abd"), 0);
    assert_eq!(eq("eq_empty", "", ""), 1);
}

// 9. Move ---------------------------------------------------------------------------------

#[test]
fn move_then_read_is_use_after_move() {
    assert_rejected(
        "move_use",
        &main_fn("    let a: STR[8] = \"ab\";\n    let b: STR[8] = a;\n    return text_len(a);"),
        "UseAfterMove",
    );
    assert_eq!(
        exit_code(
            "move_ok",
            &main_fn(
                "    let a: STR[8] = \"abc\";\n    let b: STR[8] = a;\n    return text_len(b);"
            )
        ),
        3
    );
    assert_rejected(
        "move_branch",
        &main_fn("    let a: STR[8] = \"ab\";\n    let one: I64 = 1;\n    if one > 0 begin\n        let b: STR[8] = a;\n    end\n    return text_len(a);"),
        "MoveFromMaybeMovedValue",
    );
}

// 10. Return by value -------------------------------------------------------------------------

#[test]
fn function_can_build_and_return_text() {
    let source = "function build() -> STR[16] begin\n    let s: STR[16] = \"ab\";\n    text_append(s, \"cde\");\n    return s;\nend\nfunction lit() -> STR[4] begin\n    return \"xy\";\nend\nfunction main() -> I64 begin\n    let t: STR[16] = build();\n    let u: STR[4] = lit();\n    return text_len(t) * 10 + text_len(u);\nend\n";
    assert_eq!(exit_code("return_value", source), 52);
}

// 11. Passing modes --------------------------------------------------------------------------------

#[test]
fn passing_modes_follow_d7() {
    let inout = "function add(INOUT t: STR[8]) begin\n    text_append(t, \"xyz\");\nend\nfunction main() -> I64 begin\n    let s: STR[8] = \"ab\";\n    add(s);\n    return text_len(s);\nend\n";
    assert_eq!(exit_code("mode_inout", inout), 5);

    let sink = "function eat(SINK t: STR[8]) -> I64 begin\n    return text_len(t);\nend\n";
    assert_eq!(
        exit_code(
            "mode_sink",
            &format!("{sink}function main() -> I64 begin\n    let s: STR[8] = \"abcd\";\n    return eat(s);\nend\n")
        ),
        4
    );
    assert_rejected(
        "mode_sink_reuse",
        &format!("{sink}function main() -> I64 begin\n    let s: STR[8] = \"abcd\";\n    let r: I64 = eat(s);\n    return text_len(s);\nend\n"),
        "UseAfterMove",
    );

    let by_let = "function n(t: STR[8]) -> I64 begin\n    return text_len(t);\nend\nfunction main() -> I64 begin\n    let s: STR[8] = \"abcd\";\n    let r: I64 = n(s);\n    return r + text_len(s);\nend\n";
    assert_eq!(exit_code("mode_let", by_let), 8);
    assert_rejected(
        "mode_let_move_out",
        "function f(t: STR[8]) begin\n    let u: STR[8] = t;\nend\nfunction main() begin\nend\n",
        "MoveOutOfBorrowedParam",
    );
    assert_rejected(
        "alias_conflict",
        &main_fn("    let t: STR[8] = \"ab\";\n    text_append(t, t);\n    return 0;"),
        "InoutAliasConflict",
    );
    assert_rejected(
        "field_dst",
        &format!("struct Box begin\n    name: STR[8];\nend\nfunction main() -> I64 begin\n    let b: Box = Box(\"ab\");\n    text_append(b.name, \"x\");\n    return 0;\nend\n"),
        "InoutArgumentNotLocal",
    );
}

// 12. Propagation -------------------------------------------------------------------------------------

#[test]
fn affinity_propagates_to_aggregates_but_copy_structs_stay_copy() {
    let affine = "struct Person begin\n    name: STR[8];\n    age: I64;\nend\nfunction main() -> I64 begin\n    let p: Person = Person(\"ab\", 3);\n    let q: Person = p;\n    return p.age;\nend\n";
    assert_rejected("propagate_struct", affine, "UseAfterMove");
    let copy = "struct Pair begin\n    x: I64;\n    y: I64;\nend\nfunction main() -> I64 begin\n    let p: Pair = Pair(1, 2);\n    let q: Pair = p;\n    return p.x + q.y;\nend\n";
    assert_ok("propagate_copy", copy);
}

#[test]
fn storing_affine_text_in_an_aggregate_moves_it() {
    let boxed = "struct Box begin\n    name: STR[8];\nend\n";
    assert_rejected(
        "ctor_moves_local",
        &format!("{boxed}function main() -> I64 begin\n    let t: STR[8] = \"ab\";\n    let b: Box = Box(t);\n    return text_len(t);\nend\n"),
        "UseAfterMove",
    );
    assert_rejected(
        "ctor_borrowed_param",
        &format!("{boxed}function wrap(UBAH t: STR[8]) -> Box begin\n    let b: Box = Box(t);\n    return b;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"),
        "MoveOutOfBorrowedParam",
    );
    assert_rejected(
        "field_store_borrowed_param",
        &format!("{boxed}function wrap(UBAH t: STR[8], UBAH b: Box) begin\n    b.name = t;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"),
        "MoveOutOfBorrowedParam",
    );
}

// 13. Layout ----------------------------------------------------------------------------------------------

fn align4(value: usize) -> usize {
    value.div_ceil(4) * 4
}

#[test]
fn layout_matches_formula_and_llvm_datalayout() {
    use inkwell::context::Context;
    use inkwell::targets::{InitializationConfig, Target, TargetMachine};
    use inkwell::OptimizationLevel;

    Target::initialize_native(&InitializationConfig::default()).expect("native target");
    let triple = TargetMachine::get_default_triple();
    let machine = Target::from_triple(&triple)
        .expect("target")
        .create_target_machine(
            &triple,
            "generic",
            "",
            OptimizationLevel::None,
            inkwell::targets::RelocMode::Default,
            inkwell::targets::CodeModel::Default,
        )
        .expect("machine");
    let data = machine.get_target_data();
    let context = Context::create();

    for n in [1u32, 3, 4, 8] {
        let mut types = TypeRegistry::new();
        let text = types.intern(TypeKind::OwnedText { capacity: n });
        let expected = align4(4 + n as usize);
        assert_eq!(types.get_size(text), expected, "registry size N={n}");
        assert_eq!(types.get_align(text), 4, "registry align N={n}");
        for pointer_size in [4usize, 8] {
            let target = TargetLayout::with_pointer_size(pointer_size);
            let layout = LayoutEngine::new(&types, &target)
                .compute_struct_layout(LayoutRequest {
                    name: "Holder".to_string(),
                    fields: vec![LayoutFieldRequest {
                        name: "t".to_string(),
                        ty: text,
                        span: Span::unknown(),
                    }],
                    attributes: Vec::new(),
                    span: Span::unknown(),
                })
                .expect("layout");
            assert_eq!(
                layout.total_size_bytes, expected,
                "N={n} ptr={pointer_size}"
            );
            assert_eq!(layout.alignment_bytes, 4, "N={n} ptr={pointer_size}");
        }
        let llvm = context.struct_type(
            &[
                context.i32_type().into(),
                context.i8_type().array_type(n).into(),
            ],
            false,
        );
        assert_eq!(data.get_abi_size(&llvm) as usize, expected, "LLVM N={n}");
        assert_eq!(data.get_abi_alignment(&llvm), 4, "LLVM align N={n}");
    }
}

// 14. Fail closed ---------------------------------------------------------------------------------------------------

#[test]
fn print_of_owned_text_is_accepted_since_pr08() {
    // Superseded by PR-08 (`tests/papar_text.rs` covers the output bytes).
    assert_ok(
        "print_text",
        &main_fn("    let s: STR[8] = \"ab\";\n    print(s);\n    return 0;"),
    );
}

#[test]
fn wasm_append_is_rejected_with_an_explicit_message() {
    let dir = scratch("wasm");
    let path = dir.join("main.ldx");
    fs::write(
        &path,
        main_fn("    let s: STR[8] = \"ab\";\n    text_append(s, \"c\");\n    return 0;"),
    )
    .expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--target", "wasm"])
        .arg(&path)
        .output()
        .expect("compile wasm");
    assert!(!output.status.success());
    assert!(
        render(&output).contains("Text intrinsic `text_append` needs a runtime failure action"),
        "{}",
        render(&output)
    );
    let _ = fs::remove_dir_all(&dir);
}

// A8-2: FFI rejection and PTR<T> unchanged ----------------------------------------------------------------------------------

#[test]
fn extern_declarations_with_owned_text_are_rejected() {
    assert_rejected(
        "ffi_param",
        "function main() begin\nend\nextern \"C\" fn take(s: STR[8]) -> I32;\n",
        "FfiBoundaryViolation",
    );
    assert_rejected(
        "ffi_return",
        "function main() begin\nend\nextern \"C\" fn give() -> STR[8];\n",
        "FfiBoundaryViolation",
    );
}

#[test]
fn ptr_ffi_declarations_are_unchanged() {
    assert_ok(
        "ptr_ffi",
        "function pass(p: PTR<U8>) -> PTR<U8> begin\n    return p;\nend\nfunction main() begin\nend\nextern \"C\" fn puts(s: PTR<U8>) -> I32;\n",
    );
}

// 15. Regression ----------------------------------------------------------------------------------------------------------------

#[test]
fn unsized_str_and_index_failure_are_unchanged() {
    assert_ok(
        "unsized_str",
        &main_fn("    let s: STR = \"hello\";\n    return 0;"),
    );
    // Unsized STR is not owned text: it is Copy and may be reused after a bind.
    assert_ok(
        "unsized_copy",
        &main_fn(
            "    let a: STR = \"hi\";\n    let b: STR = a;\n    let d: STR = a;\n    return 0;",
        ),
    );
    assert_rejected(
        "capacity_mismatch",
        &main_fn("    let a: STR[8] = \"hi\";\n    let b: STR[16] = a;\n    return 0;"),
        "TypeMismatch",
    );
    assert_eq!(
        logicodex::codegen::index_oob_emergency_record(),
        "logicodex-rt:1001\n"
    );
    assert_eq!(
        logicodex::codegen::runtime_emergency_record(
            logicodex::span::DiagnosticCode::TextCapacityExceeded
        ),
        "logicodex-rt:1002\n"
    );
    assert_eq!(
        logicodex::span::DiagnosticCode::IndexOutOfBounds.runtime_id(),
        Some(1001)
    );
    assert_eq!(
        logicodex::span::DiagnosticCode::TextCapacityExceeded.runtime_id(),
        Some(1002)
    );
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        let oob = "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 5;\n    return a[i];\nend\n";
        let (_, code, stderr) = run_native("regress_oob", oob);
        assert_eq!((code, stderr.as_str()), (70, "logicodex-rt:1001\n"));
    }
}
