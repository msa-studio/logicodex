//! LEX-HF-2 (`OD-LEX-BC-02` section 2.3, rules S-1 to S-5): short-circuit logic
//! and defined integer division and shift.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use logicodex::ffi::{CallableRegistry, CapabilityPolicy};
use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::semantic_gate;
use logicodex::span::{Diagnostic, DiagnosticCode};
use logicodex::types::TypeRegistry;

const SIGNED: [(&str, u32); 4] = [("I8", 8), ("I16", 16), ("I32", 32), ("I64", 64)];
const UNSIGNED: [(&str, u32); 4] = [("U8", 8), ("U16", 16), ("U32", 32), ("U64", 64)];

/// What a native run produced; `code` is `None` when killed by a signal.
#[derive(Debug, PartialEq)]
struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn run_native(name: &str, source: &str) -> Run {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_lexhf2_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("compile")
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    Run {
        code: run.status.code(),
        stdout: String::from_utf8_lossy(&run.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&run.stderr).into_owned(),
    }
}

fn runtime_failure(id: u32) -> Run {
    Run {
        code: Some(70),
        stdout: String::new(),
        stderr: format!("logicodex-rt:{id}\n"),
    }
}

// S-1: short circuit --------------------------------------------------------------

fn check_short_circuit(name: &str, condition: &str, expected_exit: i32) {
    let source = format!(
        "function pick(d: I64) -> I64 begin\n    if {condition} begin\n        return 1;\n    end\n    return 2;\nend\nfunction main() -> I64 begin\n    return pick(0);\nend\n"
    );
    let run = run_native(name, &source);
    assert_eq!(run.code, Some(expected_exit), "{name}: {run:?}");
}

#[test]
fn and_skips_the_right_operand_when_the_left_is_false() {
    check_short_circuit("and", "d != 0 && 10 / d > 0", 2);
}

#[test]
fn or_skips_the_right_operand_when_the_left_is_true() {
    check_short_circuit("or", "d == 0 || 10 / d > 0", 1);
}

// S-2: runtime zero divisor -------------------------------------------------------

fn check_zero_divisor(op: &str) {
    let mut wrong = Vec::new();
    for (ty, _) in SIGNED.iter().chain(&UNSIGNED) {
        let s = ty.to_lowercase();
        let source = format!(
            "function f(a: {ty}, b: {ty}) -> {ty} begin\n    return a {op} b;\nend\nfunction main() -> I64 begin\n    let r: {ty} = f(7{s}, 0{s});\n    return 0;\nend\n"
        );
        let run = run_native(&format!("zero_{ty}"), &source);
        if run != runtime_failure(1006) {
            wrong.push(format!("{ty}: {run:?}"));
        }
    }
    assert!(wrong.is_empty(), "`{op}` by zero:\n{}", wrong.join("\n"));
}

#[test]
fn runtime_division_by_zero_fails_with_1006() {
    check_zero_divisor("/");
}

#[test]
fn runtime_remainder_by_zero_fails_with_1006() {
    check_zero_divisor("%");
}

// S-3: signed MIN / -1 ------------------------------------------------------------

#[test]
fn signed_min_by_minus_one_wraps_and_remainder_is_zero() {
    let mut wrong = Vec::new();
    for (ty, width) in SIGNED {
        let s = ty.to_lowercase();
        let below_max = (1u64 << (width - 1)) - 1;
        let source = format!(
            "function div(a: {ty}, b: {ty}) -> {ty} begin\n    return a / b;\nend\nfunction rem(a: {ty}, b: {ty}) -> {ty} begin\n    return a % b;\nend\nfunction main() -> I64 begin\n    let min: {ty} = (0{s} - {below_max}{s}) - 1{s};\n    let neg: {ty} = 0{s} - 1{s};\n    if div(min, neg) != min begin\n        return 1;\n    end\n    if rem(min, neg) != 0{s} begin\n        return 2;\n    end\n    return 0;\nend\n"
        );
        let run = run_native(&format!("min_{ty}"), &source);
        if run.code != Some(0) {
            wrong.push(format!("{ty}: {run:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// S-4: runtime shift counts -------------------------------------------------------

const SHIFT_FNS: &str = "function shl(a: T, n: T) -> T begin\n    return a << n;\nend\nfunction shr(a: T, n: T) -> T begin\n    return a >> n;\nend\n";

#[test]
fn runtime_negative_shift_count_fails_with_1007() {
    let mut wrong = Vec::new();
    for (ty, _) in SIGNED {
        let s = ty.to_lowercase();
        for function in ["shl", "shr"] {
            let source = format!(
                "{}function main() -> I64 begin\n    let r: {ty} = {function}(1{s}, 0{s} - 1{s});\n    return 0;\nend\n",
                SHIFT_FNS.replace('T', ty)
            );
            let run = run_native(&format!("neg_{function}_{ty}"), &source);
            if run != runtime_failure(1007) {
                wrong.push(format!("{ty} {function}: {run:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn runtime_over_width_shift_gives_the_mathematical_result() {
    let mut wrong = Vec::new();
    for (ty, width, signed) in SIGNED
        .iter()
        .map(|&(ty, width)| (ty, width, true))
        .chain(UNSIGNED.iter().map(|&(ty, width)| (ty, width, false)))
    {
        let s = ty.to_lowercase();
        let zero = format!("0{s}");
        let minus_one = format!("(0{s} - 1{s})");
        // (value, `>>` result); `<<` is always zero once the count reaches the width.
        let values = if signed {
            vec![
                (format!("5{s}"), zero.clone()),
                (format!("(0{s} - 8{s})"), minus_one),
            ]
        } else {
            let max = u64::MAX >> (64 - width);
            vec![
                (format!("5{s}"), zero.clone()),
                (format!("{max}{s}"), zero.clone()),
            ]
        };
        let mut body = String::new();
        let mut case = 0;
        for count in [width, width + 1, 64, 65, 100] {
            for (value, shifted_right) in &values {
                for (function, expected) in [("shl", &zero), ("shr", shifted_right)] {
                    case += 1;
                    body.push_str(&format!(
                        "    if {function}({value}, {count}{s}) != {expected} begin\n        print {case};\n    end\n"
                    ));
                }
            }
        }
        let source = format!(
            "{}function main() -> I64 begin\n{body}    return 0;\nend\n",
            SHIFT_FNS.replace('T', ty)
        );
        let run = run_native(&format!("wide_{ty}"), &source);
        if run.code != Some(0) || !run.stdout.is_empty() {
            let failed: Vec<&str> = run.stdout.split_whitespace().collect();
            wrong.push(format!(
                "{ty}: exit {:?}, failed cases {failed:?}",
                run.code
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// S-4: literal shift counts -------------------------------------------------------

const SHIFT_COUNT_KEY: &str = "semantic_gate.shift_count_out_of_range";

fn gate_diagnostics(source: &str) -> Vec<Diagnostic> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("load dictionary");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let lowered = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    }
    .lower_program_with_metadata(program)
    .expect("lower");
    semantic_gate::validate_lowered_module(
        &lowered,
        types,
        CallableRegistry::default(),
        CapabilityPolicy::with_runtime_builtins(),
    )
    .err()
    .unwrap_or_default()
}

#[test]
fn invalid_literal_shift_count_is_rejected_with_its_own_key() {
    let mut wrong = Vec::new();
    for (ty, width, signed) in SIGNED
        .iter()
        .map(|&(ty, width)| (ty, width, true))
        .chain(UNSIGNED.iter().map(|&(ty, width)| (ty, width, false)))
    {
        let s = ty.to_lowercase();
        let mut counts = vec![format!("{width}{s}")];
        if signed {
            counts.push("-1".to_string());
        }
        for count in counts {
            for op in ["<<", ">>"] {
                let source = format!(
                    "function main() -> I64 begin\n    let a: {ty} = 1{s};\n    let r: {ty} = a {op} {count};\n    return 0;\nend\n"
                );
                let found = gate_diagnostics(&source);
                let ok = matches!(
                    found.as_slice(),
                    [d] if d.code == DiagnosticCode::LiteralOutOfRange
                        && d.template() == SHIFT_COUNT_KEY
                );
                if !ok {
                    let keys: Vec<&str> = found.iter().map(|d| d.template()).collect();
                    wrong.push(format!("{ty} {op} {count}: {keys:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn literal_shift_diagnostic_carries_count_type_max_and_a_real_span() {
    let source = "function main() -> I64 begin\n    let a: I8 = 1i8;\n    let r: I8 = a << -1;\n    return 0;\nend\n";
    let found = gate_diagnostics(source);
    let [d] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert_eq!(d.field("count"), Some("-1"));
    assert_eq!(d.field("max"), Some("7"));
    assert!(d.field("type").is_some());
    assert_eq!(d.primary_span.start_line, 3, "{:?}", d.primary_span);
    assert_eq!(
        d.message_en(),
        format!(
            "Error: Shift count -1 is out of range for type {}; the allowed range is 0 to 7",
            d.field("type").unwrap()
        )
    );
    assert!(d
        .message_ms()
        .starts_with("Ralat: Bilangan anjakan -1 di luar julat jenis "));
}

#[test]
fn literal_count_outside_the_type_is_reported_once() {
    for source in [
        "function main() -> I64 begin\n    let a: I8 = 1i8;\n    let r: I8 = a << 300;\n    return 0;\nend\n",
        "function main() -> I64 begin\n    let a: U8 = 1u8;\n    let r: U8 = a >> -1;\n    return 0;\nend\n",
    ] {
        let found = gate_diagnostics(source);
        let keys: Vec<&str> = found.iter().map(|d| d.template()).collect();
        assert_eq!(keys, ["semantic_gate.literal_out_of_range"], "{source}");
    }
    let mistyped =
        "function main() -> I64 begin\n    let a: I8 = 1i8;\n    let r: I8 = a << 9u8;\n    return 0;\nend\n";
    let found = gate_diagnostics(mistyped);
    assert!(
        matches!(found.as_slice(), [d] if d.code == DiagnosticCode::TypeMismatch),
        "{found:?}"
    );
}

#[test]
fn literal_shift_count_uses_the_concrete_type() {
    let rejected = |source: &str| {
        let found = gate_diagnostics(source);
        let keys: Vec<&str> = found.iter().map(|d| d.template()).collect();
        assert_eq!(keys, [SHIFT_COUNT_KEY], "{source}");
    };
    rejected("function main() -> I64 begin\n    return 1 << 64;\nend\n");
    rejected("function main() -> I64 begin\n    let r: U8 = 1 << 8;\n    return 0;\nend\n");
    let generic = |ty: &str| {
        format!(
            "function f<T>(a: T) -> T begin\n    return a << 8;\nend\nfunction main() -> I64 begin\n    let r: {ty} = f(1{});\n    return 0;\nend\n",
            ty.to_lowercase()
        )
    };
    rejected(&generic("I8"));
    let found = gate_diagnostics(&generic("I32"));
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_move_in_the_right_operand_still_counts_as_moved() {
    const EAT: &str = "function eat(SINK s: STR[8]) -> Bool begin\n    return true;\nend\n";
    for body in [
        "    let k: Bool = false && eat(s);\n",
        "    if false || eat(s) begin\n    end\n",
        "    let n: I64 = 0;\n    while n > 0 && eat(s) begin\n    end\n",
        "    let k: Bool = true || (false && eat(s));\n",
    ] {
        let source = format!(
            "{EAT}function main() -> I64 begin\n    let s: STR[8] = \"ab\";\n{body}    return text_len(s);\nend\n"
        );
        let found = gate_diagnostics(&source);
        assert!(
            found.iter().any(|d| matches!(
                d.code,
                DiagnosticCode::UseAfterMove | DiagnosticCode::MoveFromMaybeMovedValue
            )),
            "{source}: {found:?}"
        );
    }
}

#[test]
fn a_ubah_write_in_the_right_operand_happens_only_when_evaluated() {
    let source = "function bump(UBAH n: I64) -> Bool begin\n    n = n + 1;\n    return true;\nend\nfunction main() -> I64 begin\n    let x: I64 = 0;\n    let a: Bool = false && bump(x);\n    let b: Bool = true || bump(x);\n    if false && bump(x) begin\n    end\n    while x > 100 && bump(x) begin\n    end\n    let k: Bool = true && (false || (false && bump(x)));\n    let d: Bool = true && bump(x);\n    let e: Bool = false || bump(x);\n    if true && (true && bump(x)) begin\n    end\n    while x < 5 && bump(x) begin\n    end\n    return x;\nend\n";
    let run = run_native("ubah", source);
    assert_eq!(run.code, Some(5), "{run:?}");
}

/// Compile `source` with `--emit-ir`; returns (IR, undefined symbols of the object).
fn compile_object(name: &str, target: &str, source: &str) -> (String, String) {
    let dir = std::env::temp_dir().join(format!("logicodex_lexhf2_{name}_{}", std::process::id()));
    fs::create_dir_all(&dir).expect("create scratch dir");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let object = dir.join("main.o");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args([
            "compile",
            "--emit-ir",
            "--object-only",
            "--target",
            target,
            "-o",
        ])
        .arg(&object)
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(
        output.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(object.exists(), "{name}: no object");
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let undefined = if target == "wasm" {
        String::new()
    } else {
        let nm = Command::new("nm")
            .arg("-u")
            .arg(&object)
            .output()
            .expect("run nm");
        assert!(nm.status.success(), "{name}: nm");
        String::from_utf8_lossy(&nm.stdout).trim().to_string()
    };
    let _ = fs::remove_dir_all(&dir);
    (ir, undefined)
}

const RUNTIME_GUARDED: &str = "function d(a: I64, b: I64) -> I64 begin\n    return a / b + a % b;\nend\nfunction u(a: U32, b: U32) -> U32 begin\n    return a / b + a % b;\nend\nfunction s(a: I64, n: I64) -> I64 begin\n    return (a << n) + (a >> n);\nend\nfunction main() -> I64 begin\n    return d(7, 2) + s(1, 2);\nend\n";

#[test]
fn freestanding_and_wasm_trap_and_add_no_undefined_symbol() {
    for target in ["freestanding", "wasm"] {
        let (ir, undefined) = compile_object(&format!("trap_{target}"), target, RUNTIME_GUARDED);
        assert!(ir.contains("llvm.trap"), "{target}: {ir}");
        assert!(!ir.contains("syscall"), "{target}: {ir}");
        assert_eq!(undefined, "", "{target}");
    }
}

#[test]
fn literal_divisors_and_shift_counts_have_no_guard() {
    let source = "function f(a: I64, b: U8) -> I64 begin\n    let q: I64 = a / 3 + a % 3 + a / -1 + a % -1;\n    let s: I64 = (a << 0) + (a >> 63);\n    let t: U8 = (b / 2u8) + (b << 7) + (b >> 1);\n    return q + s;\nend\nfunction main() -> I64 begin\n    return f(1, 1u8);\nend\n";
    let (ir, _) = compile_object("noguard", "freestanding", source);
    assert!(!ir.contains("br i1") && !ir.contains("select "), "{ir}");
    assert!(!ir.contains("llvm.trap"), "{ir}");
    let min_by_literal = "function f(a: I64) -> I64 begin\n    if a % -1 != 0 begin\n        return 1;\n    end\n    if a / -1 != a begin\n        return 2;\n    end\n    return 0;\nend\nfunction main() -> I64 begin\n    return f((0 - 9223372036854775807) - 1);\nend\n";
    let run = run_native("min_literal", min_by_literal);
    assert_eq!(run.code, Some(0), "{run:?}");
}
