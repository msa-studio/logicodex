//! PR-26a F32/F64 arithmetic and comparison (AUD-1 NU-6, amendment A26a-1).
//!
//! `+ - * /`, unary `-` and `== != < <= > >=` run through the production CLI
//! (source -> HIR -> `semantic_gate` -> LLVM). Runtime tests use exit codes and
//! predicates only; NaN, infinities and signed zero are built at run time from
//! parameters (FUT-35: no NaN/Inf source literals). IR tests pin the lowering
//! (`fadd`/`fsub`/`fmul`/`fdiv`, `fneg`, `fcmp` predicates) and the bitcast
//! bound without asserting NaN payloads of arithmetic results.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use logicodex::ffi::{CallableRegistry, CapabilityPolicy, SafetyContext};
use logicodex::hir::{HirExprKind, HirItem, HirStmt, LoweredModule, LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::semantic_gate::{IoGate, SemanticContext};
use logicodex::span::Diagnostic;
use logicodex::types::TypeRegistry;

static NEXT: AtomicU64 = AtomicU64::new(0);

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "logicodex_floatarith_{name}_{}_{}",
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

fn logicodex(args: &[&str], path: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .args(args)
        .arg(path)
        .output()
        .expect("run logicodex")
}

/// `check` the source; returns (success, rendered diagnostics).
fn check(name: &str, source: &str) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["check"], &path);
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

/// B-Q1 spot check: `check` must accept, then `compile --emit-ir` must succeed
/// and the native program is run. Returns (IR text, exit code).
fn check_compile_run(name: &str, source: &str) -> (String, i32) {
    let (ok, text) = check(name, source);
    assert!(ok, "{name}: check must accept\n{text}");
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile", "--emit-ir"], &path);
    assert!(
        output.status.success(),
        "{name}: check accepted but compile failed\n{}",
        render(&output)
    );
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    (ir, run.status.code().expect("exit code"))
}

fn assert_rejected(name: &str, source: &str, needles: &[&str], absent: &[&str]) {
    let (ok, text) = check(name, source);
    assert!(!ok, "{name}: expected rejection\n{text}");
    assert!(text.contains("TypeMismatch"), "{name}: code\n{text}");
    for needle in needles {
        assert!(text.contains(needle), "{name}: want `{needle}`\n{text}");
    }
    for needle in absent {
        assert!(!text.contains(needle), "{name}: not `{needle}`\n{text}");
    }
}

fn main_returning(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\nend\n")
}

struct Float {
    ty: &'static str,
    suffix: &'static str,
}

const FLOATS: [Float; 2] = [
    Float {
        ty: "F32",
        suffix: "f32",
    },
    Float {
        ty: "F64",
        suffix: "",
    },
];

/// Program whose `main` returns the 1-based index of the first false
/// predicate, or 0 when all hold. Special values are built from parameters.
fn predicate_program(f: &Float, predicates: &[&str]) -> String {
    let (t, s) = (f.ty, f.suffix);
    let mut body = format!(
        "    let z: {t} = 0.0{s};\n    let nz: {t} = -0.0{s};\n    let one: {t} = 1.0{s};\n    \
         let a: {t} = 6.0{s};\n    let b: {t} = 2.0{s};\n    \
         let three: {t} = 3.0{s};\n    let four: {t} = 4.0{s};\n    let eight: {t} = 8.0{s};\n    \
         let ten: {t} = 10.0{s};\n    let twelve: {t} = 12.0{s};\n    let thirteen: {t} = 13.0{s};\n    \
         let n: {t} = quot(z, z);\n    let pinf: {t} = quot(one, z);\n    \
         let ninf: {t} = quot(one, nz);\n    let ninf2: {t} = quot(one, flip(z));\n"
    );
    for (i, predicate) in predicates.iter().enumerate() {
        body.push_str(&format!(
            "    if !({predicate}) begin\n        return {};\n    end\n",
            i + 1
        ));
    }
    body.push_str("    return 0;");
    format!(
        "function quot(a: {t}, b: {t}) -> {t} begin\n    return a / b;\nend\n\
         function flip(a: {t}) -> {t} begin\n    return -a;\nend\n{}",
        main_returning(&body)
    )
}

fn run_predicates(name: &str, predicates: &[&str]) {
    for f in &FLOATS {
        let source = predicate_program(f, predicates);
        let (_, code) = check_compile_run(&format!("{name}_{}", f.ty), &source);
        assert_eq!(
            code,
            0,
            "{name} {}: predicate #{code} is false: `{}`",
            f.ty,
            predicates
                .get((code as usize).wrapping_sub(1))
                .unwrap_or(&"?")
        );
    }
}

// 1. Runtime behaviour --------------------------------------------------------

#[test]
fn harness_reports_a_false_predicate() {
    let source = predicate_program(&FLOATS[1], &["one == one", "one == z"]);
    let (_, code) = check_compile_run("harness_false", &source);
    assert_eq!(code, 2, "second predicate is the false one");
}

#[test]
fn arithmetic_operators_compute_for_f32_and_f64() {
    run_predicates(
        "arith",
        &[
            "a + b == eight",
            "a - b == four",
            "a * b == twelve",
            "a / b == three",
            "b - a == flip(four)",
            "(a + b) * b - a / b == thirteen",
            "a + b + b == ten",
            "n + one != n + one",
        ],
    );
}

#[test]
fn unary_negation_flips_the_sign_bit_of_non_literals() {
    run_predicates(
        "fneg",
        &[
            "flip(a) + a == z",
            "flip(flip(a)) == a",
            "flip(a) < z",
            "flip(a) == z - a",
            // `0.0 - (+0.0)` is +0.0; `fneg(+0.0)` is -0.0, so 1 / -0.0 is -inf.
            "ninf2 < z",
            "ninf2 == ninf",
            "flip(nz) == z",
            "quot(one, flip(nz)) > z",
        ],
    );
}

#[test]
fn division_by_zero_gives_ieee_infinities_and_nan() {
    run_predicates(
        "div0",
        &[
            "pinf > z",
            "ninf < z",
            "pinf == pinf",
            "ninf == ninf",
            "pinf > a",
            "ninf < flip(a)",
            "pinf + one == pinf",
            "ninf - one == ninf",
            "pinf != ninf",
            "n != n",
            "pinf * z != pinf * z",
            "pinf - pinf != pinf - pinf",
            "quot(z, z) != quot(z, z)",
        ],
    );
}

#[test]
fn signed_zero_compares_equal_but_divides_to_opposite_infinities() {
    run_predicates(
        "signed_zero",
        &[
            "nz == z",
            "z == nz",
            "!(nz != z)",
            "!(nz < z)",
            "nz <= z",
            "nz >= z",
            "quot(one, nz) < z",
            "quot(one, z) > z",
            "quot(one, nz) != quot(one, z)",
        ],
    );
}

#[test]
fn nan_comparisons_are_ordered_except_not_equal() {
    run_predicates(
        "nan",
        &[
            "n != n",
            "!(n == n)",
            "n != one",
            "one != n",
            "!(n == one)",
            "!(one == n)",
            "!(n < one)",
            "!(n <= one)",
            "!(n > one)",
            "!(n >= one)",
            "!(one < n)",
            "!(one <= n)",
            "!(one > n)",
            "!(one >= n)",
            "!(n < n)",
            "!(n <= n)",
            "!(n > n)",
            "!(n >= n)",
            "n != pinf",
            "!(n < pinf)",
            "!(n > ninf)",
        ],
    );
}

#[test]
fn not_equal_is_the_exact_negation_of_equal() {
    run_predicates(
        "ne_negates_eq",
        &[
            "(a != b) == !(a == b)",
            "(a != a) == !(a == a)",
            "(n != n) == !(n == n)",
            "(n != a) == !(n == a)",
            "(nz != z) == !(nz == z)",
            "(pinf != pinf) == !(pinf == pinf)",
        ],
    );
}

#[test]
fn ordinary_comparisons_cover_all_six_operators() {
    run_predicates(
        "compare",
        &[
            "a > b",
            "a >= b",
            "b < a",
            "b <= a",
            "a != b",
            "!(a == b)",
            "!(a < b)",
            "!(a <= b)",
            "!(b > a)",
            "!(b >= a)",
            "a == a",
            "a <= a",
            "a >= a",
            "!(a < a)",
            "!(a > a)",
            "!(a != a)",
            "flip(a) < b",
            "ninf < flip(a)",
            "flip(a) < pinf",
        ],
    );
}

#[test]
fn float_values_flow_through_params_returns_and_struct_fields() {
    let src = "struct Pair begin\n    lo: F32;\n    hi: F64;\nend\n\
function pass64(v: F64) -> F64 begin\n    return v;\nend\n\
function sum(p: Pair) -> F64 begin\n    return p.hi + p.hi;\nend\n\
function main() -> I64 begin\n    let p: Pair = Pair(1.5f32, 20.5);\n    \
let t: F64 = pass64(sum(p)) - 1.0;\n    \
if t == 40.0 begin\n        if p.lo * 2.0f32 == 3.0f32 begin\n            return 0;\n        end\n    end\n    return 1;\nend\n";
    let (_, code) = check_compile_run("flow", src);
    assert_eq!(code, 0);
}

#[test]
fn english_and_malay_keyword_spellings_agree() {
    let en = "function quot(a: F64, b: F64) -> F64 begin\n    return a / b;\nend\n\
function main() -> I64 begin\n    let z: F64 = 0.0;\n    let n: F64 = quot(z, z);\n    \
if n != n begin\n        if -2.5 < 1.0 begin\n            return 7;\n        end\n    end\n    return 1;\nend\n";
    let ms = "FUNGSI quot(a: F64, b: F64) -> F64 MULA\n    PULANG a / b;\nTAMAT\n\
FUNGSI main() -> I64 MULA\n    BINA z: F64 = 0.0;\n    BINA n: F64 = quot(z, z);\n    \
JIKA n != n MULA\n        JIKA -2.5 < 1.0 MULA\n            PULANG 7;\n        TAMAT\n    TAMAT\n    PULANG 1;\nTAMAT\n";
    let (_, en_code) = check_compile_run("spelling_en", en);
    let (_, ms_code) = check_compile_run("spelling_ms", ms);
    assert_eq!(en_code, 7);
    assert_eq!(ms_code, en_code);
}

// 2. Rejections ----------------------------------------------------------------

const MATCHING_F32_F64: &str =
    "operand types: expected matching, got Primitive(F32) and Primitive(F64)";
const UNSUPPORTED: &str = "Floating-point operation";
const MALAY_UNSUPPORTED: &str = "Operasi nombor titik terapung";

fn binary(left: &str, op: &str, right: &str, result: &str) -> String {
    main_returning(&format!(
        "    let x: {left_ty} = {left_lit};\n    let y: {right_ty} = {right_lit};\n    let r: {result} = x {op} y;\n    return 0;",
        left_ty = left.split('=').next().unwrap(),
        left_lit = left.split('=').nth(1).unwrap(),
        right_ty = right.split('=').next().unwrap(),
        right_lit = right.split('=').nth(1).unwrap(),
    ))
}

#[test]
fn mixed_f32_f64_is_rejected_for_every_supported_operator() {
    for (op, result) in [
        ("+", "F64"),
        ("-", "F64"),
        ("*", "F64"),
        ("/", "F64"),
        ("<", "Bool"),
        ("<=", "Bool"),
        (">", "Bool"),
        (">=", "Bool"),
        ("==", "Bool"),
        ("!=", "Bool"),
    ] {
        let source = binary("F32=1.0f32", op, "F64=1.0", result);
        assert_rejected(
            &format!("mixed_{op}").replace(['<', '>', '=', '!', '+', '*', '/', '-'], "o"),
            &source,
            &[MATCHING_F32_F64],
            &[UNSUPPORTED],
        );
    }
}

#[test]
fn integer_float_mixes_are_rejected_as_not_matching() {
    for (op, result) in [
        ("+", "F64"),
        ("*", "F64"),
        ("<", "Bool"),
        ("==", "Bool"),
        ("!=", "Bool"),
    ] {
        for (left, right, text) in [
            ("F64=1.0", "I64=1", "got Primitive(F64) and Primitive(I64)"),
            ("I64=1", "F64=1.0", "got Primitive(I64) and Primitive(F64)"),
            (
                "F32=1.0f32",
                "I32=1",
                "got Primitive(F32) and Primitive(I32)",
            ),
        ] {
            let source = binary(left, op, right, result);
            assert_rejected(
                "int_float",
                &source,
                &[&format!("expected matching, {text}")],
                &[UNSUPPORTED],
            );
        }
    }
}

#[test]
fn float_with_a_non_numeric_operand_is_rejected_as_not_numeric() {
    for op in ["+", "<", "=="] {
        let result = if op == "+" { "F64" } else { "Bool" };
        let source = binary("F64=1.0", op, "Bool=true", result);
        assert_rejected(
            "float_bool",
            &source,
            &["expected numeric, got Primitive(F64) and Primitive(Bool)"],
            &[UNSUPPORTED],
        );
        let source = binary("Bool=true", op, "F32=1.0f32", result);
        assert_rejected(
            "bool_float",
            &source,
            &["expected numeric, got Primitive(Bool) and Primitive(F32)"],
            &[UNSUPPORTED],
        );
    }
}

#[test]
fn unary_negation_of_a_non_numeric_operand_names_numeric() {
    assert_rejected(
        "neg_bool",
        &main_returning("    let b: Bool = true;\n    let r: Bool = -b;\n    return 0;"),
        &["expected numeric, got Primitive(Bool)"],
        &[],
    );
}

#[test]
fn float_remainder_bitwise_and_shifts_use_the_unsupported_operation_key() {
    for f in &FLOATS {
        for op in ["%", "&", "|", "^", "<<", ">>"] {
            let source = binary(
                &format!("{}=1.0{}", f.ty, f.suffix),
                op,
                &format!("{}=2.0{}", f.ty, f.suffix),
                f.ty,
            );
            assert_rejected(
                "unsupported",
                &source,
                &[UNSUPPORTED, MALAY_UNSUPPORTED],
                &["operand types"],
            );
        }
    }
    // Either operand being a float is enough, including int/float mixes.
    for (left, right) in [("F64=1.0", "I64=2"), ("I64=2", "F64=1.0")] {
        for op in ["%", "&", "<<"] {
            assert_rejected(
                "unsupported_mixed",
                &binary(left, op, right, "I64"),
                &[UNSUPPORTED],
                &["operand types"],
            );
        }
    }
}

#[test]
fn division_by_float_zero_literals_is_accepted_without_diagnostic() {
    for f in &FLOATS {
        for zero in ["0.0", "-0.0"] {
            let source = main_returning(&format!(
                "    let x: {t} = 1.0{s};\n    let r: {t} = x / {zero}{s};\n    return 0;",
                t = f.ty,
                s = f.suffix
            ));
            let (_, code) = check_compile_run("div_literal_zero", &source);
            assert_eq!(code, 0);
        }
    }
}

// Unknown-typed operand: the parser cannot represent one (unresolved callees
// fail in HIR lowering), so the lowered artifact is stamped directly.

fn lower(source: &str) -> (LoweredModule, TypeRegistry) {
    let lexicon =
        Lexicon::from_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("dict/core_map.json"))
            .expect("load dictionary");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let lowered = {
        let mut lowering = LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        };
        lowering
            .lower_program_with_metadata(program)
            .expect("lower with metadata")
    };
    (lowered, types)
}

fn gate(lowered: &LoweredModule, types: &TypeRegistry) -> Result<(), Vec<Diagnostic>> {
    let mut ctx = SemanticContext {
        types: types.clone(),
        symbols: SymbolTable::default(),
        callables: CallableRegistry::default(),
        diagnostics: Vec::new(),
        loop_depth: 0,
        safety_context: SafetyContext::Safe,
        current_return_type: None,
        policy: CapabilityPolicy::with_runtime_builtins(),
        extern_symbols: HashSet::new(),
        affine_states: Default::default(),
        io_gate: IoGate::deny_all(),
    };
    ctx.check_lowered_module(lowered)
}

/// Gate result for `return x <op> y;` with the chosen operand stamped Unknown.
fn gate_with_unknown(ty: &str, op: &str, unknown_left: bool) -> Result<(), Vec<Diagnostic>> {
    let result = if matches!(op, "+" | "-" | "*" | "/") {
        ty
    } else {
        "Bool"
    };
    let (mut lowered, types) = lower(&format!(
        "function f(x: {ty}, y: {ty}) -> {result} begin\n    return x {op} y;\nend\n\
         function main() -> I64 begin\n    return 0;\nend\n"
    ));
    let function = lowered
        .module
        .items
        .iter_mut()
        .find_map(|item| match &mut item.node {
            HirItem::Function(function) if function.name == "f" => Some(function),
            _ => None,
        })
        .expect("function f");
    let HirStmt::Return(Some(expr)) = &mut function.body.statements[0].node else {
        panic!("expected return of a binary expression");
    };
    let HirExprKind::Binary { left, right, .. } = &mut expr.kind else {
        panic!("expected binary expression");
    };
    let target = if unknown_left { left } else { right };
    target.ty.id = types.unknown();
    gate(&lowered, &types)
}

fn rendered(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|d| format!("{d:?}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn float_with_unknown_operand_is_rejected_as_not_matching() {
    for ty in ["F32", "F64"] {
        for op in ["+", "-", "*", "/", "<", "<=", ">", ">=", "==", "!="] {
            for unknown_left in [true, false] {
                let diagnostics = gate_with_unknown(ty, op, unknown_left)
                    .expect_err(&format!("{ty} {op} Unknown must be rejected"));
                let text = rendered(&diagnostics);
                assert!(
                    text.contains("operand types: expected matching"),
                    "{ty} {op} left_unknown={unknown_left}\n{text}"
                );
                assert!(!text.contains(UNSUPPORTED), "{text}");
            }
        }
    }
}

#[test]
fn integer_with_unknown_operand_keeps_its_lenient_behaviour() {
    for op in ["+", "<", "=="] {
        for unknown_left in [true, false] {
            gate_with_unknown("I64", op, unknown_left).unwrap_or_else(|d| {
                panic!("I64 {op} Unknown must stay accepted\n{}", rendered(&d))
            });
        }
    }
}

// 3. IR evidence ----------------------------------------------------------------

fn emit_ir(name: &str, source: &str) -> String {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile", "--emit-ir"], &path);
    assert!(output.status.success(), "{name}\n{}", render(&output));
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let _ = fs::remove_dir_all(&dir);
    ir
}

/// The text of `define ... @name(...) { ... }`.
fn function_ir<'a>(ir: &'a str, name: &str) -> &'a str {
    let marker = format!("@{name}(");
    let start = ir
        .lines()
        .position(|l| l.starts_with("define") && l.contains(&marker))
        .unwrap_or_else(|| panic!("no `{name}` in IR"));
    let body_start: usize = ir.lines().take(start).map(|l| l.len() + 1).sum();
    let rest = &ir[body_start..];
    let end = rest.find("\n}").expect("function end") + 2;
    &rest[..end]
}

fn count(ir: &str, needle: &str) -> usize {
    ir.lines().filter(|l| l.contains(needle)).count()
}

/// Parameters-only fixture so nothing can be constant-folded (Q26A-4).
const IR_FIXTURE: &str = "\
function add64(a: F64, b: F64) -> F64 begin\n    return a + b;\nend\n\
function sub64(a: F64, b: F64) -> F64 begin\n    return a - b;\nend\n\
function mul64(a: F64, b: F64) -> F64 begin\n    return a * b;\nend\n\
function div64(a: F64, b: F64) -> F64 begin\n    return a / b;\nend\n\
function neg64(a: F64) -> F64 begin\n    return -a;\nend\n\
function add32(a: F32, b: F32) -> F32 begin\n    return a + b;\nend\n\
function div32(a: F32, b: F32) -> F32 begin\n    return a / b;\nend\n\
function neg32(a: F32) -> F32 begin\n    return -a;\nend\n\
function eq64(a: F64, b: F64) -> Bool begin\n    return a == b;\nend\n\
function ne64(a: F64, b: F64) -> Bool begin\n    return a != b;\nend\n\
function lt64(a: F64, b: F64) -> Bool begin\n    return a < b;\nend\n\
function le64(a: F64, b: F64) -> Bool begin\n    return a <= b;\nend\n\
function gt64(a: F64, b: F64) -> Bool begin\n    return a > b;\nend\n\
function ge64(a: F64, b: F64) -> Bool begin\n    return a >= b;\nend\n\
function ne32(a: F32, b: F32) -> Bool begin\n    return a != b;\nend\n\
function chain64(a: F64, b: F64, k: F64) -> F64 begin\n    return a + b * k;\nend\n\
function base64(a: F64, b: F64) -> F64 begin\n    return a;\nend\n\
function base32(a: F32, b: F32) -> F32 begin\n    return a;\nend\n\
function pass64(a: F64) -> F64 begin\n    let t: F64 = a;\n    return t;\nend\n\
function main() -> I64 begin\n    return 0;\nend\n";

#[test]
fn ir_uses_the_exact_float_instructions_and_predicates() {
    let ir = emit_ir("ir_ops", IR_FIXTURE);
    for (function, needle) in [
        ("add64", "fadd double"),
        ("sub64", "fsub double"),
        ("mul64", "fmul double"),
        ("div64", "fdiv double"),
        ("neg64", "fneg double"),
        ("add32", "fadd float"),
        ("div32", "fdiv float"),
        ("neg32", "fneg float"),
        ("eq64", "fcmp oeq double"),
        ("ne64", "fcmp une double"),
        ("lt64", "fcmp olt double"),
        ("le64", "fcmp ole double"),
        ("gt64", "fcmp ogt double"),
        ("ge64", "fcmp oge double"),
        ("ne32", "fcmp une float"),
    ] {
        let body = function_ir(&ir, function);
        assert_eq!(
            count(body, needle),
            1,
            "{function}: want one `{needle}`\n{body}"
        );
    }
    // `!=` is the unordered predicate; `one` would make NaN != NaN false.
    assert_eq!(count(&ir, "fcmp one"), 0, "no `one` predicate");
    assert_eq!(count(&ir, "fcmp ueq"), 0);
    // fneg, never `0.0 - x` (which maps +0.0 to +0.0).
    assert_eq!(count(function_ir(&ir, "neg64"), "fsub"), 0);
    assert_eq!(count(function_ir(&ir, "neg32"), "fsub"), 0);
}

#[test]
fn ir_emits_nothing_that_needs_a_runtime_library() {
    let ir = emit_ir("ir_nolib", IR_FIXTURE);
    for forbidden in [
        "frem",
        "llvm.pow",
        "llvm.sqrt",
        "llvm.fma",
        "llvm.fmuladd",
        "llvm.sin",
        "llvm.cos",
        "llvm.exp",
        "llvm.log",
        "llvm.fabs",
        "llvm.floor",
        "fptosi",
        "fptoui",
        "fpto",
    ] {
        assert_eq!(
            count(&ir, forbidden),
            0,
            "`{forbidden}` must not appear\n{ir}"
        );
    }
}

#[test]
fn moving_floats_emits_no_float_instruction() {
    let ir = emit_ir("ir_move", IR_FIXTURE);
    for function in ["base64", "base32", "pass64"] {
        let body = function_ir(&ir, function);
        for op in ["fadd", "fsub", "fmul", "fdiv", "fneg", "fcmp", "frem"] {
            assert_eq!(
                count(body, op),
                0,
                "{function}: `{op}` in a pure move\n{body}"
            );
        }
    }
}

/// Bitcast bound (Q26A-6): per float binary operation, at most one `bitcast`
/// per operand plus one for the result. Parameter/return ABI casts are measured
/// on a same-signature baseline that only returns its first parameter.
/// `trunc`/`zext` (F32 narrowing/widening) are not bitcasts and are reported
/// separately.
#[test]
fn bitcasts_per_float_operation_stay_within_the_bound() {
    let ir = emit_ir("ir_bitcast", IR_FIXTURE);
    let bitcasts = |f: &str| count(function_ir(&ir, f), " = bitcast ");
    let narrowing = |f: &str| {
        let body = function_ir(&ir, f);
        (count(body, " = trunc "), count(body, " = zext "))
    };

    // (function, baseline, binary ops, result is a float, parameters beyond the baseline's two)
    for (function, baseline, ops, float_result, extra_params) in [
        ("add64", "base64", 1, true, 0),
        ("sub64", "base64", 1, true, 0),
        ("mul64", "base64", 1, true, 0),
        ("div64", "base64", 1, true, 0),
        ("add32", "base32", 1, true, 0),
        ("div32", "base32", 1, true, 0),
        ("chain64", "base64", 2, true, 1),
    ] {
        let extra = bitcasts(function) - bitcasts(baseline) - extra_params;
        let bound = ops * (2 + usize::from(float_result));
        println!(
            "{function}: bitcast={} baseline={} delta={extra} bound={bound} trunc/zext={:?}",
            bitcasts(function),
            bitcasts(baseline),
            narrowing(function)
        );
        assert!(
            extra <= bound,
            "{function}: {extra} operation bitcasts exceed bound {bound}\n{}",
            function_ir(&ir, function)
        );
    }

    // Comparisons produce a Bool: operands only, no result bitcast. The baseline
    // `base64` has one return bitcast that a Bool-returning function lacks.
    for function in ["eq64", "ne64", "lt64", "le64", "gt64", "ge64", "ne32"] {
        let params = 2;
        let extra = bitcasts(function) - params;
        println!(
            "{function}: bitcast={} delta={extra} bound=2 trunc/zext={:?}",
            bitcasts(function),
            narrowing(function)
        );
        assert!(
            extra <= 2,
            "{function}: {extra} operation bitcasts exceed bound 2\n{}",
            function_ir(&ir, function)
        );
    }

    // Unary negation: one operand plus one result.
    for (function, baseline) in [("neg64", "base64"), ("neg32", "base32")] {
        // `neg*` take one parameter; `base*` take two, so remove one param cast.
        let extra = bitcasts(function) - (bitcasts(baseline) - 1);
        println!(
            "{function}: bitcast={} delta={extra} bound=2 trunc/zext={:?}",
            bitcasts(function),
            narrowing(function)
        );
        assert!(
            extra <= 2,
            "{function}: {extra} > 2\n{}",
            function_ir(&ir, function)
        );
    }
}
