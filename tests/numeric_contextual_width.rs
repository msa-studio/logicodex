//! Stage B PR-26b-3 (A26b3-1): NU-2/NU-3 enforcement evidence.
//!
//! * Native tests (Linux x86_64 only) prove that programs accepted under Rule A
//!   compute in the contextual integer type (zero vs sign extension, wrap).
//!   A failure here is a pre-existing codegen defect: stop and report it, do not
//!   fix it in PR-26b-3.
//! * Library tests pin the Rule A table (Q26B3-5) and the Q26B3-2 value-flow
//!   sites. Diagnostics are read through the library API, never from prose.

use logicodex::ffi::{CallableRegistry, CapabilityPolicy};
use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::semantic_gate::{self, IoGate, IoGrants, TargetClass};
use logicodex::span::{Diagnostic, Span};
use logicodex::types::TypeRegistry;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

fn linux_x86_64() -> bool {
    cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_ctxw_{name}_{}_{unique}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// Native compile + run through the production CLI: (exit code, stdout).
fn run_native(name: &str, source: &str) -> (i32, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile"])
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}{}\n{source}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    (
        run.status.code().expect("exit code"),
        String::from_utf8_lossy(&run.stdout).into_owned(),
    )
}

fn main_fn(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\nend\n")
}

fn analyze(source: &str) -> Vec<Diagnostic> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("load dictionary");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut lowering = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let lowered = match lowering.lower_program_with_metadata(program) {
        Ok(lowered) => lowered,
        Err(diagnostics) => return diagnostics,
    };
    let gate = IoGate {
        target: TargetClass::Unspecified,
        grants: IoGrants {
            storage_read: true,
            storage_write: true,
            console: true,
        },
    };
    match semantic_gate::validate_lowered_module_with_gate(
        &lowered,
        types,
        CallableRegistry::default(),
        CapabilityPolicy::with_runtime_builtins(),
        gate,
    ) {
        Ok(()) => Vec::new(),
        Err(diagnostics) => diagnostics,
    }
}

fn identities(diagnostics: &[Diagnostic]) -> Vec<(String, &'static str)> {
    diagnostics
        .iter()
        .map(|d| (format!("{:?}", d.code), d.template()))
        .collect()
}

fn accept(body: &str) {
    let source = main_fn(body);
    let diagnostics = analyze(&source);
    assert!(
        diagnostics.is_empty(),
        "expected ACCEPT, got {:?}\n{source}",
        identities(&diagnostics)
    );
}

const CONVERSION: (&str, &str) = ("TypeMismatch", "semantic_gate.implicit_integer_conversion");
const RANGE: (&str, &str) = ("LiteralOutOfRange", "semantic_gate.literal_out_of_range");
const MATCHING: (&str, &str) = ("TypeMismatch", "semantic_gate.binary_operand_types");

/// Reject a whole source; the first diagnostic must carry `want` and every
/// diagnostic must have a real (known) span.
fn reject_source(source: &str, want: (&str, &str)) {
    let diagnostics = analyze(source);
    let first = diagnostics
        .first()
        .unwrap_or_else(|| panic!("expected REJECT {want:?}, got ACCEPT\n{source}"));
    assert_eq!(
        (format!("{:?}", first.code), first.template()),
        (want.0.to_string(), want.1),
        "{:?}\n{source}",
        identities(&diagnostics)
    );
    assert!(
        diagnostics
            .iter()
            .all(|d| d.primary_span != Span::unknown()),
        "every PR-26b-3 diagnostic needs a real span\n{source}"
    );
}

fn reject(body: &str, want: (&str, &str)) {
    reject_source(&main_fn(body), want);
}

// ---- Native evidence (A26b3-1 "Required evidence beyond the corpus") ---------

#[test]
fn unsigned_contextual_literals_zero_extend_on_compare() {
    if !linux_x86_64() {
        return;
    }
    let taken = |ty: &str, lit: &str, other: &str| {
        main_fn(&format!(
            "    let v: {ty} = {lit};\n    if v > {other} begin\n        return 1;\n    end\n    return 2;"
        ))
    };
    // U8 200 > 100, U16 60000 > 1000, and a U32 with its high bit set.
    for (name, ty, lit, other) in [
        ("u8", "U8", "200", "100"),
        ("u16", "U16", "60000", "1000"),
        ("u32", "U32", "4000000000", "100"),
    ] {
        let (code, _) = run_native(name, &taken(ty, lit, other));
        assert_eq!(code, 1, "{ty}: zero extension expected, got branch {code}");
    }
}

#[test]
fn contextual_division_keeps_signedness() {
    if !linux_x86_64() {
        return;
    }
    let signed = main_fn(
        "    let v: I8 = -128;\n    if v / 2 == -64 begin\n        return 1;\n    end\n    return 2;",
    );
    assert_eq!(run_native("i8_div", &signed).0, 1);
    let unsigned = main_fn(
        "    let v: U8 = 200;\n    if v / 2 == 100 begin\n        return 1;\n    end\n    return 2;",
    );
    assert_eq!(run_native("u8_div", &unsigned).0, 1);
}

#[test]
fn contextual_arithmetic_wraps_in_the_contextual_type() {
    if !linux_x86_64() {
        return;
    }
    let stored = main_fn("    let v: U8 = 250;\n    let w: U8 = v + 10;\n    return w as I64;");
    assert_eq!(run_native("u8_wrap_store", &stored).0, 4);
    // The contextual U8 result is observed before any narrowing assignment.
    let compared = main_fn(
        "    let v: U8 = 250;\n    if v + 10 == 4 begin\n        return 1;\n    end\n    return 2;",
    );
    assert_eq!(run_native("u8_wrap_cmp", &compared).0, 1);
    let widened = main_fn("    let v: U8 = 250;\n    return (v + 10) as I64;");
    assert_eq!(run_native("u8_wrap_cast", &widened).0, 4);
}

/// A26b3-2 §5: direct comparison of the contextual result before any
/// narrowing. `body` returns 1 when the comparison holds, 2 otherwise.
fn cmp_case(name: &str, decl: &str, cond: &str) {
    let source = main_fn(&format!(
        "{decl}\n    if {cond} begin\n        return 1;\n    end\n    return 2;"
    ));
    assert_eq!(run_native(name, &source).0, 1, "{name}: `{cond}`\n{source}");
}

#[test]
fn a26b3_2_direct_comparisons_use_the_contextual_type() {
    if !linux_x86_64() {
        return;
    }
    cmp_case("d_u8_rhs", "    let v: U8 = 250;", "v + 10 == 4");
    // Symmetry: the literal on the left must give the same answer.
    cmp_case("d_u8_lhs", "    let v: U8 = 250;", "10 + v == 4");
    cmp_case("d_i8", "    let v: I8 = 127;", "v + 1 == -128");
    cmp_case("d_u8_div", "    let v: U8 = 200;", "(v + 100) / 2 == 22");
    cmp_case("d_u8_shift", "    let v: U8 = 16;", "v << 4 == 0");
    cmp_case("d_u16", "    let v: U16 = 65535;", "v + 1 == 0");
    cmp_case("d_u32", "    let v: U32 = 4294967295;", "v + 1 == 0");
}

#[test]
fn a26b3_2_contextual_lpe_trees_evaluate_in_the_expected_type() {
    if !linux_x86_64() {
        return;
    }
    cmp_case("c_i8_tree", "    let a: I8 = (100 + 100) / 2;", "a == -28");
    cmp_case("c_u8_fold", "    let a: U8 = 200 + 100;", "a == 44");
    // Store-then-cast keeps working.
    let stored = main_fn("    let a: I8 = (100 + 100) / 2;\n    return (a + 28) as I64;");
    assert_eq!(run_native("c_i8_store", &stored).0, 0);
    let stored = main_fn("    let a: U8 = 200 + 100;\n    return a as I64;");
    assert_eq!(run_native("c_u8_store", &stored).0, 44);
}

#[test]
fn a26b3_2_other_value_flow_sites_are_contextual() {
    if !linux_x86_64() {
        return;
    }
    // return, call argument and assignment.
    let ret = "function give() -> I8 begin\n    return (100 + 100) / 2;\nend\n\
               function main() -> I64 begin\n    if give() == -28 begin\n        return 1;\n    end\n    return 2;\nend\n";
    assert_eq!(run_native("s_ret", ret).0, 1);
    let arg = "function id8(v: I8) -> I8 begin\n    return v;\nend\n\
               function main() -> I64 begin\n    if id8((100 + 100) / 2) == -28 begin\n        return 1;\n    end\n    return 2;\nend\n";
    assert_eq!(run_native("s_arg", arg).0, 1);
    cmp_case(
        "s_assign",
        "    let a: I8 = 0i8;\n    a = (100 + 100) / 2;",
        "a == -28",
    );
}

// ---- Rule A table (Q26B3-5) ---------------------------------------------------

#[test]
fn rule_a_table_accepts() {
    for body in [
        "    let x8: I8 = 1i8;\n    let a: I8 = x8 + 1;\n    return 0;",
        "    let a: U8 = 100 + 50;\n    return 0;",
        // No constant folding (Rule A item 6): each literal fits.
        "    let a: U8 = 200 + 100;\n    return 0;",
        "    let x8: I8 = 1i8;\n    let b: I32 = x8 as I32 + 1;\n    return 0;",
        "    let u8v: U8 = 5u8;\n    if u8v > 100 begin\n        return 1;\n    end\n    return 0;",
        "    let x64: I64 = 1;\n    let r: I64 = x64 << 3;\n    return 0;",
        "    let a: I8 = -128;\n    return 0;",
        "    let n = 5;\n    let a: I64 = n;\n    return 0;",
    ] {
        accept(body);
    }
}

#[test]
fn rule_a_table_rejects() {
    reject(
        "    let x8: I8 = 1i8;\n    let a: I8 = x8 + 300;\n    return 0;",
        RANGE,
    );
    reject(
        "    let x8: I8 = 1i8;\n    let x32: I32 = 1i32;\n    let r: I32 = x8 + x32;\n    return 0;",
        MATCHING,
    );
    reject(
        "    let x8: I8 = 1i8;\n    let x64: I64 = 1;\n    let r: I64 = x8 << x64;\n    return 0;",
        MATCHING,
    );
    reject(
        "    let n = 5;\n    let a: I8 = n;\n    return 0;",
        CONVERSION,
    );
    reject("    let a: I8 = -129;\n    return 0;", RANGE);
    reject("    let a: U8 = -1;\n    return 0;", RANGE);
}

#[test]
fn float_context_is_not_converted() {
    // Rule A item 5: an unsuffixed integer in a float context is not converted; it stays
    // rejected today as a plain binding mismatch (not an integer-conversion diagnostic).
    let source = main_fn("    let f: F64 = 1;\n    return 0;");
    let diagnostics = analyze(&source);
    assert_eq!(diagnostics.len(), 1, "{:?}", identities(&diagnostics));
    assert_eq!(
        (
            format!("{:?}", diagnostics[0].code),
            diagnostics[0].template()
        ),
        (
            "TypeMismatch".to_string(),
            "semantic_gate.binding_type_mismatch"
        ),
    );
    assert!(diagnostics[0].primary_span != Span::unknown());
}

#[test]
fn every_binary_operator_requires_one_integer_type() {
    for op in [
        "+", "-", "*", "/", "%", "&", "|", "xor", "<<", ">>", "==", "!=", "<", "<=", ">", ">=",
    ] {
        reject(
            &format!(
                "    let a: I8 = 1i8;\n    let b: I32 = 2i32;\n    let r = a {op} b;\n    return 0;"
            ),
            MATCHING,
        );
        accept(&format!(
            "    let a: I8 = 1i8;\n    let b: I8 = 2i8;\n    let r = a {op} b;\n    return 0;"
        ));
        // A literal operand takes the other operand's type and is range-checked.
        reject(
            &format!("    let a: I8 = 1i8;\n    let r = a {op} 300;\n    return 0;"),
            RANGE,
        );
    }
}

// ---- Value-flow sites (Q26B3-2 items 1-6) --------------------------------------

#[test]
fn every_value_flow_site_rejects_a_mismatched_integer() {
    const DEFS: &str = "struct P begin\n    a: I32;\nend\nfunction take(v: I32) -> I64 begin\n    return 0;\nend\n";
    // Each case is one isolated mismatch: an I64 value flowing into an I32 place.
    for (site, source) in [
        (
            "let",
            format!("{DEFS}{}", main_fn("    let w: I64 = 1;\n    let a: I32 = w;\n    return 0;")),
        ),
        (
            "assign local",
            format!("{DEFS}{}", main_fn("    let w: I64 = 1;\n    let a: I32 = 0i32;\n    a = w;\n    return 0;")),
        ),
        (
            "assign field",
            format!("{DEFS}{}", main_fn("    let w: I64 = 1;\n    let p: P = P(1i32);\n    p.a = w;\n    return 0;")),
        ),
        (
            "assign element",
            format!("{DEFS}{}", main_fn("    let w: I64 = 1;\n    let xs: [I32; 2] = [1i32, 2i32];\n    xs[0] = w;\n    return 0;")),
        ),
        (
            "argument",
            format!("{DEFS}{}", main_fn("    let w: I64 = 1;\n    return take(w);")),
        ),
        (
            "constructor",
            format!("{DEFS}{}", main_fn("    let w: I64 = 1;\n    let p: P = P(w);\n    return 0;")),
        ),
        (
            "array literal",
            format!("{DEFS}{}", main_fn("    let w: I64 = 1;\n    let xs: [I32; 2] = [1i32, w];\n    return 0;")),
        ),
        (
            "return",
            "function give() -> I32 begin\n    let w: I64 = 1;\n    return w;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n".to_string(),
        ),
        (
            "ubah place",
            "function tweak(UBAH n: I32) begin\n    let w: I64 = 1;\n    n = w;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n".to_string(),
        ),
    ] {
        let diagnostics = analyze(&source);
        assert_eq!(
            identities(&diagnostics),
            [(CONVERSION.0.to_string(), CONVERSION.1)],
            "{site}\n{source}"
        );
        assert!(diagnostics[0].primary_span != Span::unknown(), "{site}");
    }
}

#[test]
fn some_payload_is_checked_against_the_option_payload_type() {
    let source =
        main_fn("    let w: I32 = 1i32;\n    let o: Option<I64> = Some(w);\n    return 0;");
    reject_source(&source, CONVERSION);
    accept("    let w: I64 = 1;\n    let o: Option<I64> = Some(w);\n    return 0;");
}

#[test]
fn explicit_casts_keep_wrap_and_truncate() {
    accept("    let big: I64 = 513;\n    let a: U8 = big as U8;\n    let b: I32 = 300 as I32;\n    return a as I64;");
}

// ---- Inferred array literals (external review 20261206-095938) ----------------

#[test]
fn inferred_array_literals_accept_in_both_orders() {
    accept("    let a = [1, 2u8];\n    return 0;");
    accept("    let a = [1u8, 2];\n    return 0;");
    accept("    let a = [255, 0u8];\n    return 0;");
    accept("    let a = [-128, 1i8];\n    return 0;");
}

#[test]
fn inferred_array_literals_range_check_in_the_selected_type() {
    reject("    let a = [1, 300, 2u8];\n    return 0;", RANGE);
    reject("    let a = [300, 2u8];\n    return 0;", RANGE);
    reject("    let a = [2u8, 300];\n    return 0;", RANGE);
    reject("    let a = [1, -2, 3u8];\n    return 0;", RANGE);
    reject("    let a = [128, 1i8];\n    return 0;", RANGE);
    // Two distinct typed elements still do not convert implicitly.
    reject("    let a = [1, 2u8, 3i8];\n    return 0;", CONVERSION);
}

#[test]
fn inferred_array_literals_execute_in_the_selected_element_width() {
    if !linux_x86_64() {
        return;
    }
    // U8 wrap proves the literal was stored and read as U8, not I64.
    for (name, init) in [
        ("arr_lpe_first", "[250, 6u8]"),
        ("arr_lpe_last", "[6u8, 250]"),
    ] {
        let idx = if name == "arr_lpe_first" { 0 } else { 1 };
        let source = main_fn(&format!(
            "    let a = {init};\n    return (a[{idx}] + 10) as I64;"
        ));
        assert_eq!(run_native(name, &source).0, 4, "{name}");
    }
}
