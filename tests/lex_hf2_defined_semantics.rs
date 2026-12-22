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
