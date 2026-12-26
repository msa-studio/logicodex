//! Stage B PR-26b-2b (A26b2-1 Q26B2-16, A26b2-3 Q26B2B-1): P0 type-checking
//! evidence pack.
//!
//! One `p0_<row>` test per row of the table in
//! `docs/architecture/stage-b-p0-type-checking.md`; the meta-test at the end
//! enforces the 1:1 mapping. Sources are inline. Diagnostics are read through the
//! library API (`Diagnostic::code`, `Diagnostic::template`), never from prose;
//! CLI rows assert the exit status and the `code:` identity line only.
//!
//! `P0-NUM-D1..D3` were DEFECT pins (SR-3) asserting acceptance of programs
//! NU-2/NU-3 say must be rejected. PR-26b-3 (A26b3-1) inverted them to rejection
//! rows; they keep the original fixtures and a `DEFECT-PIN-INVERTED NU-3-D1`
//! marker. `P0-NUM-D4..D6` are the PR-26b-3 additions.

#[path = "support/ldx_categories.inc"]
mod ldx;

use logicodex::ffi::{CallableRegistry, CapabilityPolicy};
use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::messages::render_pair;
use logicodex::parser::{CompilerPipeline, ParseError, Parser};
use logicodex::semantic_gate::{self, IoGate, IoGrants, TargetClass};
use logicodex::span::{Diagnostic, DiagnosticCode, Span};
use logicodex::types::TypeRegistry;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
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
        "logicodex_p0_{name}_{}_{unique}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&ldx::categories(&String::from_utf8_lossy(&output.stderr)));
    text
}

/// Lower and gate `source` for `target`; the diagnostics, empty when accepted.
fn analyze_on(source: &str, target: TargetClass) -> Vec<Diagnostic> {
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
        target,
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

fn accept(source: &str) {
    let diagnostics = analyze_on(source, TargetClass::Unspecified);
    assert!(
        diagnostics.is_empty(),
        "expected ACCEPT, got {:?}\n{source}",
        identities(&diagnostics)
    );
}

fn reject_on(source: &str, target: TargetClass, code: &str, key: &str) {
    let diagnostics = analyze_on(source, target);
    assert!(
        !diagnostics.is_empty(),
        "expected REJECT {code} {key}, got no diagnostics\n{source}"
    );
    let first = diagnostics
        .first()
        .unwrap_or_else(|| panic!("expected REJECT {code} {key}, got no diagnostics\n{source}"));
    assert_eq!(
        (format!("{:?}", first.code), first.template()),
        (code.to_string(), key),
        "expected REJECT {code} {key}, got {:?}\n{source}",
        identities(&diagnostics)
    );
}

fn reject(source: &str, code: &str, key: &str) {
    reject_on(source, TargetClass::Unspecified, code, key);
}

fn cli(args: &[&str], source: &str) -> Output {
    let dir = scratch("cli");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .args(args)
        .arg(&path)
        .output()
        .expect("run logicodex");
    let _ = fs::remove_dir_all(&dir);
    output
}

/// The CLI rejects `source` and reports `code` on its `code:` identity line.
fn cli_reject(args: &[&str], source: &str, code: &str) {
    let output = cli(args, source);
    assert!(
        !output.status.success(),
        "{args:?}: expected rejection\n{source}"
    );
    let text = render(&output);
    let want = format!("code: {code}");
    assert!(
        text.lines()
            .any(|line| line.trim_start_matches("Error: ").trim() == want),
        "{args:?}: want `{want}`\n{text}"
    );
}

/// Native compile + run through the production CLI: (exit code, stdout, stderr).
fn run_native(name: &str, source: &str) -> (i32, String, String) {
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
        "{name}: compile failed\n{}\n{source}",
        render(&output)
    );
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    (
        run.status.code().expect("exit code"),
        String::from_utf8_lossy(&run.stdout).into_owned(),
        ldx::categories(&String::from_utf8_lossy(&run.stderr)),
    )
}

fn tokens(stdout: &str) -> Vec<&str> {
    stdout.split_whitespace().collect()
}

#[test]
fn p0_num_01() {
    reject(
        &"function main() -> I64 begin\n    let a: I64 = 5u8;\n    return 0;\nend\n",
        "TypeMismatch",
        "semantic_gate.implicit_integer_conversion",
    );
}

#[test]
fn p0_num_02() {
    reject(
        &"function main() -> I64 begin\n    let a: U8 = 256u8;\n    return 0;\nend\n",
        "LiteralOutOfRange",
        "semantic_gate.literal_out_of_range",
    );
}

#[test]
fn p0_num_03() {
    let src = "function main() -> I64 begin\n    let a: Bool = true + false;\n    return 0;\nend\n";
    reject(src, "TypeMismatch", "semantic_gate.binary_operand_types");
    cli_reject(&["check"], src, "TypeMismatch");
}

#[test]
fn p0_num_04() {
    reject(&"function main() -> I64 begin\n    let a: I64 = 1;\n    let b: F64 = 2.5;\n    let r: F64 = a + b;\n    return 0;\nend\n", "TypeMismatch", "semantic_gate.binary_operand_types");
}

#[test]
fn p0_num_d1() {
    // DEFECT-PIN-INVERTED NU-3-D1 (SR-3): this fixture was an acceptance pin; PR-26b-3 rejects it.
    reject(
        &"function main() -> I64 begin\n    let a: I32 = 1i32;\n    let b: I64 = a;\n    return 0;\nend\n",
        "TypeMismatch",
        "semantic_gate.implicit_integer_conversion",
    );
    reject(
        &"function take(v: I64) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    let a: I32 = 1i32;\n    return take(a);\nend\n",
        "TypeMismatch",
        "semantic_gate.implicit_integer_conversion",
    );
}

#[test]
fn p0_num_d2() {
    // DEFECT-PIN-INVERTED NU-3-D1 (SR-3): this fixture was an acceptance pin; PR-26b-3 rejects it.
    reject(
        &"function main() -> I64 begin\n    let a: I64 = 1;\n    let b: I32 = a;\n    return 0;\nend\n",
        "TypeMismatch",
        "semantic_gate.implicit_integer_conversion",
    );
    reject(
        &"function take(v: I32) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    let a: I64 = 1;\n    return take(a);\nend\n",
        "TypeMismatch",
        "semantic_gate.implicit_integer_conversion",
    );
}

#[test]
fn p0_num_d3() {
    // DEFECT-PIN-INVERTED NU-3-D1 (SR-3): this fixture was an acceptance pin; PR-26b-3 rejects it.
    reject(
        &"function main() -> I64 begin\n    let a: I8 = 300;\n    return 0;\nend\n",
        "LiteralOutOfRange",
        "semantic_gate.literal_out_of_range",
    );
    reject(
        &"function main() -> I64 begin\n    let a: U8 = 256;\n    return 0;\nend\n",
        "LiteralOutOfRange",
        "semantic_gate.literal_out_of_range",
    );
}

#[test]
fn p0_num_d4() {
    reject(
        &"function main() -> I64 begin\n    let x8: I8 = 1i8;\n    let x32: I32 = 2i32;\n    let r: I32 = x8 + x32;\n    return 0;\nend\n",
        "TypeMismatch",
        "semantic_gate.binary_operand_types",
    );
    reject(
        &"function main() -> I64 begin\n    let x8: I8 = 1i8;\n    let x64: I64 = 2;\n    let r: I64 = x8 << x64;\n    return 0;\nend\n",
        "TypeMismatch",
        "semantic_gate.binary_operand_types",
    );
}

#[test]
fn p0_num_d5() {
    accept(&"function main() -> I64 begin\n    let a: I8 = -128;\n    return 0;\nend\n");
    reject(
        &"function main() -> I64 begin\n    let a: I8 = -129;\n    return 0;\nend\n",
        "LiteralOutOfRange",
        "semantic_gate.literal_out_of_range",
    );
    reject(
        &"function main() -> I64 begin\n    let a: U8 = -1;\n    return 0;\nend\n",
        "LiteralOutOfRange",
        "semantic_gate.literal_out_of_range",
    );
}

#[test]
fn p0_num_d6() {
    reject(
        &"function main() -> I64 begin\n    let n = 5;\n    let a: I8 = n;\n    return 0;\nend\n",
        "TypeMismatch",
        "semantic_gate.implicit_integer_conversion",
    );
}

#[test]
fn p0_flt_01() {
    let (code, stdout, _) = run_native("flt_arith_f32", "function main() -> I64 begin\n    let a: F32 = 7.5f32;\n    let b: F32 = 2.5f32;\n    let s: I64 = (a + b) as I64;\n    let d: I64 = (a - b) as I64;\n    let p: I64 = (a * b) as I64;\n    let q: I64 = (a / b) as I64;\n    PAPAR s;\n    PAPAR d;\n    PAPAR p;\n    PAPAR q;\n    return 0;\nend\n");
    assert_eq!(code, 0);
    assert_eq!(tokens(&stdout), ["10", "5", "18", "3"]);
}

#[test]
fn p0_flt_02() {
    let (code, stdout, _) = run_native("flt_arith_f64", "function main() -> I64 begin\n    let a: F64 = 7.5;\n    let b: F64 = 2.5;\n    let s: I64 = (a + b) as I64;\n    let d: I64 = (a - b) as I64;\n    let p: I64 = (a * b) as I64;\n    let q: I64 = (a / b) as I64;\n    PAPAR s;\n    PAPAR d;\n    PAPAR p;\n    PAPAR q;\n    return 0;\nend\n");
    assert_eq!(code, 0);
    assert_eq!(tokens(&stdout), ["10", "5", "18", "3"]);
}

#[test]
fn p0_flt_03() {
    let (code, stdout, _) = run_native("flt_cmp_f32", "function main() -> I64 begin\n    let a: F32 = 2.5f32;\n    let b: F32 = 7.5f32;\n    let e: F32 = 2.5f32;\n    let n: I64 = 0;\n    let m: I64 = 0;\n    if a < b begin n = n + 1; end\n    if a < e begin m = m + 1; end\n    if a <= b begin n = n + 2; end\n    if a <= e begin m = m + 2; end\n    if a > b begin n = n + 4; end\n    if a > e begin m = m + 4; end\n    if a >= b begin n = n + 8; end\n    if a >= e begin m = m + 8; end\n    if a == b begin n = n + 16; end\n    if a == e begin m = m + 16; end\n    if a != b begin n = n + 32; end\n    if a != e begin m = m + 32; end\n    PAPAR n;\n    PAPAR m;\n    return 0;\nend\n");
    assert_eq!(code, 0);
    assert_eq!(tokens(&stdout), ["35", "26"]);
}

#[test]
fn p0_flt_04() {
    let (code, stdout, _) = run_native("flt_cmp_f64", "function main() -> I64 begin\n    let a: F64 = 2.5;\n    let b: F64 = 7.5;\n    let e: F64 = 2.5;\n    let n: I64 = 0;\n    let m: I64 = 0;\n    if a < b begin n = n + 1; end\n    if a < e begin m = m + 1; end\n    if a <= b begin n = n + 2; end\n    if a <= e begin m = m + 2; end\n    if a > b begin n = n + 4; end\n    if a > e begin m = m + 4; end\n    if a >= b begin n = n + 8; end\n    if a >= e begin m = m + 8; end\n    if a == b begin n = n + 16; end\n    if a == e begin m = m + 16; end\n    if a != b begin n = n + 32; end\n    if a != e begin m = m + 32; end\n    PAPAR n;\n    PAPAR m;\n    return 0;\nend\n");
    assert_eq!(code, 0);
    assert_eq!(tokens(&stdout), ["35", "26"]);
}

#[test]
fn p0_flt_05() {
    reject(&"function main() -> I64 begin\n    let a: F32 = 1.5f32;\n    let b: F64 = 2.5;\n    let r: F64 = a + b;\n    return 0;\nend\n", "TypeMismatch", "semantic_gate.binary_operand_types");
}

#[test]
fn p0_flt_06() {
    for t in ["F32", "F64"] {
        let lit = if t == "F32" { "f32" } else { "" };
        let src = format!("function main() -> I64 begin\n    let a: {t} = 7.5{lit};\n    let b: {t} = 2.5{lit};\n    let r: {t} = a % b;\n    return 0;\nend\n");
        reject(
            &src,
            "TypeMismatch",
            "semantic_gate.float_operation_unsupported",
        );
        cli_reject(&["check"], &src, "TypeMismatch");
    }
}

#[test]
fn p0_flt_07() {
    let src = format!(
        "function main() -> I64 begin\n    let a: F32 = 1{}.0f32;\n    return 0;\nend\n",
        "0".repeat(39)
    );
    reject(
        &src,
        "LiteralOutOfRange",
        "semantic_gate.float_literal_out_of_range",
    );
    cli_reject(&["check"], &src, "LiteralOutOfRange");
}

#[test]
fn p0_str_01() {
    let src = "function main() -> I64 begin\n    let s: STR[2] = \"abc\";\n    return 0;\nend\n";
    reject(
        src,
        "TextLiteralExceedsCapacity",
        "semantic_gate.text_literal_exceeds_capacity",
    );
    cli_reject(&["check"], src, "TextLiteralExceedsCapacity");
}

#[test]
fn p0_str_02() {
    reject(
        &"function main() -> I64 begin\n    let s: STR[0] = \"\";\n    return 0;\nend\n",
        "TextCapacityInvalid",
        "semantic_gate.text_capacity_out_of_range",
    );
}

#[test]
fn p0_str_03() {
    reject(
        &"function main() -> I64 begin\n    let s: STR[4097] = \"\";\n    return 0;\nend\n",
        "TextCapacityInvalid",
        "semantic_gate.text_capacity_out_of_range",
    );
}

#[test]
fn p0_str_04() {
    reject(
        &"function main() -> I64 begin\n    let n: I64 = text_len(5);\n    return 0;\nend\n",
        "TypeMismatch",
        "semantic_gate.text_intrinsic_argument_not_owned_text",
    );
}

#[test]
fn p0_str_05() {
    reject(&"function take(s: STR[4]) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    let a: STR[8] = \"ab\";\n    return take(a);\nend\n", "TypeMismatch", "semantic_gate.function_argument_type_mismatch");
}

#[test]
fn p0_str_06() {
    reject(&"function main() -> I64 begin\n    return 0;\nend\nextern \"C\" fn take(s: STR[8]) -> I32;\n", "FfiBoundaryViolation", "semantic_gate.extern_owned_text_type");
}

#[test]
fn p0_arr_01() {
    let src = "function main() -> I64 begin\n    let xs: [I64; 3] = [1, 2, 3];\n    return xs[1.5];\nend\n";
    reject(src, "TypeMismatch", "semantic_gate.array_index_not_integer");
    cli_reject(&["check"], src, "TypeMismatch");
}

#[test]
fn p0_arr_02() {
    reject(&"function main() -> I64 begin\n    let xs: [I64; 3] = [1, 2, 3];\n    return xs[5];\nend\n", "IndexOutOfBounds", "semantic_gate.array_index_out_of_bounds");
}

#[test]
fn p0_arr_03() {
    reject(
        &"function main() -> I64 begin\n    let xs: [I64; 3] = [1, true, 3];\n    return 0;\nend\n",
        "TypeMismatch",
        "semantic_gate.array_literal_element_mismatch",
    );
}

#[test]
fn p0_arr_04() {
    reject(
        &"function main() -> I64 begin\n    let x: I64 = 1;\n    return x[0];\nend\n",
        "TypeMismatch",
        "semantic_gate.index_base_not_local_array",
    );
}

#[test]
fn p0_arr_05() {
    reject(&"function f(a: [I64; 4]) -> I64 begin\n    return a[0];\nend\nfunction main() -> I64 begin\n    let xs: [I64; 3] = [1, 2, 3];\n    return f(xs);\nend\n", "TypeMismatch", "semantic_gate.function_argument_type_mismatch");
}

#[test]
fn p0_arr_06() {
    reject(&"function f(a: [STR[8]; 2]) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n", "UnsupportedConstruct", "semantic_gate.text_array_element_unsupported");
}

#[test]
fn p0_arr_07() {
    let src = "function pass(a: [I64; 3]) -> [I64; 3] begin\n    return a;\nend\nfunction main() -> I64 begin\n    let xs: [I64; 3] = [1, 2, 3];\n    let ys: [I64; 3] = pass(xs);\n    return ys[2];\nend\n";
    accept(src);
    let (code, _, _) = run_native("arr_by_value", src);
    assert_eq!(code, 3);
}

#[test]
fn p0_cast_01() {
    let src = "function main() -> I64 begin\n    let s: STR[4] = \"ab\";\n    let n: I64 = s as I64;\n    return 0;\nend\n";
    reject(src, "InvalidCast", "semantic_gate.invalid_cast");
    cli_reject(&["check"], src, "InvalidCast");
}

#[test]
fn p0_cast_02() {
    let src = "function main() -> I64 begin\n    let a: I32 = 7i32;\n    let b: I64 = a as I64;\n    return b;\nend\n";
    accept(src);
    let (code, _, _) = run_native("cast_i32_i64", src);
    assert_eq!(code, 7);
}

const CHAN_HEAD: &str = "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\n";

// A26b4-1 (F-CHAN-TYPE-001): Stage B channels carry I64 messages only.
#[test]
fn p0_chan_01() {
    // I32 / F64 / Bool annotations are rejected in HIR with the new key.
    for msg in ["I32", "F64", "Bool"] {
        let src = format!(
            "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, {msg}> = Channel::baru(2);\n    return 0;\nend\n"
        );
        reject(
            &src,
            "UnsupportedConstruct",
            "hir.channel_message_type_unsupported",
        );
    }
    cli_reject(
        &["check"],
        "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, F64> = Channel::baru(2);\n    return 0;\nend\n",
        "UnsupportedConstruct",
    );
    // A26b4-3 §2 / A26b4-4: `STR[8]` is rejected earlier, by the parser, with a
    // real span. Structural assertion through the public lexer/parser API.
    let src = "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, STR[8]> = Channel::baru(2);\n    return 0;\nend\n";
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("load dictionary");
    let tokens = Lexer::new(src, &lexicon).tokenize().expect("tokenize");
    let err = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect_err("STR[8] message type must fail to parse");
    match &err {
        ParseError::Expected {
            expected,
            found,
            line,
            column,
        } => {
            assert_eq!(expected, "expected_greater_after_message_type");
            assert_eq!(found, "[");
            assert_eq!((*line, *column), (2, 42));
            assert_eq!(
                err.to_string(),
                render_pair(
                    "parser.expected_token",
                    &[
                        ("expected", expected.clone()),
                        ("found", found.clone()),
                        ("line", line.to_string()),
                        ("column", column.to_string()),
                    ],
                )
            );
        }
        other => panic!("expected ParseError::Expected, got {other:?}"),
    }
}

#[test]
fn p0_chan_02() {
    let src = format!("{CHAN_HEAD}    let v: I32 = 7i32;\n    ch.send(v);\n    return 0;\nend\n");
    reject(
        &src,
        "TypeMismatch",
        "semantic_gate.implicit_integer_conversion",
    );
}

#[test]
fn p0_chan_03() {
    let src = format!("{CHAN_HEAD}    let v: F64 = 1.5;\n    ch.send(v);\n    return 0;\nend\n");
    reject(&src, "TypeMismatch", "semantic_gate.binding_type_mismatch");
}

// A26b4-3 §1 / A26b4-4 §3: `timeout_recv` keeps the pre-existing HIR rejection
// (F-CHAN-TIMEOUT-001); no new gate diagnostic. Library HIR-lowering API.
#[test]
fn p0_chan_04() {
    let src = format!("{CHAN_HEAD}    let r = ch.timeout_recv(10);\n    return 0;\nend\n");
    let diagnostics = analyze_on(&src, TargetClass::Unspecified);
    let first = diagnostics.first().expect("timeout_recv must be rejected");
    assert_eq!(first.code, DiagnosticCode::UnknownFunction);
    assert_eq!(first.template(), "hir.function_not_found");
    assert_eq!(first.primary_span, Span::unknown());
    assert!(
        diagnostics
            .iter()
            .all(|d| d.template() != "semantic_gate.channel_operation_unavailable"),
        "{:?}",
        identities(&diagnostics)
    );
}

#[test]
fn p0_chan_05() {
    let src = format!("{CHAN_HEAD}    let r = ch.try_send(1);\n    return 0;\nend\n");
    reject(
        &src,
        "UnsupportedConstruct",
        "semantic_gate.channel_operation_unavailable",
    );
}

#[test]
fn p0_chan_06() {
    let src = format!("{CHAN_HEAD}    let r = ch.try_recv();\n    return 0;\nend\n");
    reject(
        &src,
        "UnsupportedConstruct",
        "semantic_gate.channel_operation_unavailable",
    );
}

#[test]
fn p0_chan_07() {
    if !linux_x86_64() {
        return;
    }
    let src = format!("{CHAN_HEAD}    ch.send(-9223372036854775807 - 1);\n    let got: I64 = ch.recv();\n    PAPAR got;\n    return 0;\nend\n");
    accept(&src);
    let dir = scratch("chan_roundtrip");
    let path = dir.join("main.ldx");
    fs::write(&path, &src).expect("write source");
    let exe = dir.join("prog");
    let built = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .args(["compile", "--profile", "actor", "-o"])
        .arg(&exe)
        .arg(&path)
        .output()
        .expect("compile");
    assert!(built.status.success(), "{}", render(&built));
    let run = Command::new(&exe).output().expect("run");
    assert_eq!(
        String::from_utf8_lossy(&run.stdout).trim(),
        "-9223372036854775808"
    );
}

#[test]
fn p0_bnd_01() {
    if !linux_x86_64() {
        return;
    }
    let src = "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 5;\n    return a[i];\nend\n";
    accept(src);
    let (code, _, stderr) = run_native("bnd_oob", src);
    assert_eq!(code, 70);
    assert_eq!(stderr, "logicodex-rt:1001\n");
}

#[test]
fn p0_bnd_02() {
    let src = "function main() -> I64 begin\n    let xs: [I64; 3] = [1, 2, 3];\n    let i: I64 = 1;\n    return xs[i];\nend\n";
    accept(src);
    reject_on(
        src,
        TargetClass::Wasm,
        "RuntimeFailureUnavailableOnTarget",
        "semantic_gate.dynamic_index_unavailable_on_target",
    );
    cli_reject(
        &["check", "--target", "wasm"],
        src,
        "RuntimeFailureUnavailableOnTarget",
    );
    cli_reject(
        &["compile", "--emit-ir", "--target", "wasm"],
        src,
        "RuntimeFailureUnavailableOnTarget",
    );
}

#[test]
fn p0_bnd_03() {
    let src = "function main() -> I64 begin\n    let s: STR[8] = \"a\";\n    PAPAR s;\n    return 0;\nend\n";
    accept(src);
    reject_on(
        src,
        TargetClass::Wasm,
        "IoUnavailableOnTarget",
        "semantic_gate.print_owned_text_unavailable_on_target",
    );
    cli_reject(&["check", "--target", "wasm"], src, "IoUnavailableOnTarget");
    cli_reject(
        &["compile", "--emit-ir", "--target", "wasm"],
        src,
        "IoUnavailableOnTarget",
    );
}

// Meta-test --------------------------------------------------------------------

const DOC: &str = "docs/architecture/stage-b-p0-type-checking.md";
const CATEGORIES: [&str; 7] = ["NUM", "FLT", "STR", "ARR", "CAST", "BND", "CHAN"];

struct DocRow {
    id: String,
    status: String,
    path: String,
    expected: String,
    test: String,
}

fn doc_rows() -> Vec<DocRow> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = fs::read_to_string(root.join(DOC)).expect("read P0 doc");
    text.lines()
        .filter(|line| line.starts_with("| P0-"))
        .map(|line| {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            assert_eq!(cells.len(), 6, "row needs 6 cells: {line}");
            DocRow {
                id: cells[0].to_string(),
                status: cells[1].to_string(),
                path: cells[3].to_string(),
                expected: cells[4].to_string(),
                test: cells[5].trim_matches('`').to_string(),
            }
        })
        .collect()
}

fn test_source() -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/p0_type_checking.rs"))
        .expect("read test source")
}

fn function_body<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source
        .find(&format!("\nfn {name}() {{"))
        .unwrap_or_else(|| panic!("fn {name} missing"));
    let rest = &source[start..];
    &rest[..rest.find("\n}\n").expect("function end")]
}

#[test]
fn p0_meta_rows_map_one_to_one_to_tests() {
    let rows = doc_rows();
    let source = test_source();

    let mut ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), rows.len(), "duplicate row IDs");

    let mut listed: Vec<String> = Vec::new();
    for row in &rows {
        let category = row.id.split('-').nth(1).expect("category");
        assert!(
            CATEGORIES.contains(&category),
            "{}: unknown category",
            row.id
        );
        let expected_test = row.id.to_lowercase().replace('-', "_");
        assert_eq!(row.test, expected_test, "{}: test name", row.id);
        // Exists and is a #[test].
        let marker = format!("#[test]\nfn {}() {{", row.test);
        assert!(
            source.contains(&marker),
            "{}: no #[test] `{}`",
            row.id,
            row.test
        );
        listed.push(row.test.clone());
    }

    let mut defined: Vec<String> = source
        .lines()
        .filter_map(|line| line.strip_prefix("fn "))
        .filter(|rest| {
            CATEGORIES
                .iter()
                .any(|c| rest.starts_with(&format!("p0_{}_", c.to_lowercase())))
        })
        .map(|rest| rest.split('(').next().expect("name").to_string())
        .collect();
    defined.sort();
    listed.sort();
    assert_eq!(
        defined, listed,
        "every p0_* test needs a doc row and vice versa"
    );
}

#[test]
fn p0_meta_minimum_categories_are_present() {
    let rows = doc_rows();
    // (category, minimum non-defect rows) from the Q26B2-16 minimum list.
    for (category, minimum) in [
        ("NUM", 4),
        ("FLT", 7),
        ("STR", 6),
        ("ARR", 7),
        ("CAST", 2),
        ("BND", 3),
        ("CHAN", 5),
    ] {
        let in_category: Vec<&DocRow> = rows
            .iter()
            .filter(|r| r.id.split('-').nth(1) == Some(category) && r.status != "DEFECT")
            .collect();
        assert!(
            in_category.len() >= minimum,
            "{category}: {} rows, need {minimum}",
            in_category.len()
        );
        assert!(
            in_category.iter().any(|r| r.path.contains("CLI")),
            "{category}: needs at least one CLI row"
        );
    }
}

#[test]
fn p0_meta_defect_rows_are_pinned_to_nu_3_d1() {
    let rows = doc_rows();
    let source = test_source();
    let mut defects: Vec<&str> = rows
        .iter()
        .filter(|r| r.status == "DEFECT")
        .map(|r| r.id.as_str())
        .collect();
    defects.sort_unstable();
    assert!(
        defects.is_empty(),
        "no P0 row may stay a DEFECT: {defects:?}"
    );
    // The three inverted pins keep the historical SR-3 marker; no other row
    // carries a pin marker.
    for id in ["P0-NUM-D1", "P0-NUM-D2", "P0-NUM-D3"] {
        let row = rows.iter().find(|r| r.id == id).expect("inverted row");
        assert_eq!(row.status, "ENFORCED", "{id}");
        assert!(row.expected.contains("NU-3-D1"), "{id}: expected cell");
        assert!(
            function_body(&source, &row.test).contains("DEFECT-PIN-INVERTED NU-3-D1"),
            "{id}: missing DEFECT-PIN-INVERTED marker"
        );
    }
    for row in rows
        .iter()
        .filter(|r| !["P0-NUM-D1", "P0-NUM-D2", "P0-NUM-D3"].contains(&r.id.as_str()))
    {
        assert!(
            !function_body(&source, &row.test).contains("DEFECT-PIN"),
            "{}",
            row.id
        );
    }
}
