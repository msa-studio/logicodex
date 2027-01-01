//! M13 D7 passing modes (`let` default, `inout`, `sink`).
//!
//! Integration tests cover Copy behaviour, parsing, spelling equivalence and
//! the ABI shape of `inout`. Affine-only rules (state `Owned`, `Moved`,
//! borrowed parameters) cannot be reached through the production CLI while
//! every representable type is `Copy` (D5); they are tested in the
//! `semantic_gate` unit tests under the test-only affine override.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use logicodex::ast::{Expr, Param, ParamMode, Program, Stmt, Type};
use logicodex::hir::{HirItem, LoweringContext, SymbolTable};
use logicodex::span::Span;
use logicodex::types::{PrimitiveType, TypeKind, TypeRegistry};

struct Run {
    ok: bool,
    output: String,
}

fn scratch(name: &str) -> std::path::PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_m13_modes_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &std::process::Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&ldx::categories(&String::from_utf8_lossy(&output.stderr)));
    text
}

fn check(name: &str, source: &str) -> Run {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("check")
        .arg(&path)
        .output()
        .expect("run logicodex check");
    let run = Run {
        ok: output.status.success(),
        output: render(&output),
    };
    let _ = fs::remove_dir_all(&dir);
    run
}

/// Compile natively with `--emit-ir`; returns (IR text, program exit code).
fn compile_and_run(name: &str, source: &str) -> (String, i32) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("compile")
        .arg("--emit-ir")
        .arg(&path)
        .output()
        .expect("run logicodex compile");
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}",
        render(&output)
    );
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read emitted IR");
    let code = Command::new(dir.join("main"))
        .status()
        .expect("run compiled program")
        .code()
        .expect("exit code");
    let _ = fs::remove_dir_all(&dir);
    (ir, code)
}

fn assert_ok(name: &str, source: &str) {
    let run = check(name, source);
    assert!(run.ok, "{name}: expected check success\n{}", run.output);
}

fn assert_rejected(name: &str, source: &str, code: &str) {
    let run = check(name, source);
    assert!(!run.ok, "{name}: expected check failure");
    assert!(
        run.output.contains(&format!("code: {code}")),
        "{name}: expected {code}\n{}",
        run.output
    );
}

const POINT: &str = "struct Point begin\n    x: I64;\n    y: I64;\nend\n";

const BUMP_EN: &str = "function bump(INOUT n: I64, by: I64) begin\n    n = n + by;\nend\nfunction main() -> I64 begin\n    let x: I64 = 40;\n    bump(x, 2);\n    return x;\nend\n";
const BUMP_MS: &str = "function bump(UBAH n: I64, by: I64) begin\n    n = n + by;\nend\nfunction main() -> I64 begin\n    let x: I64 = 40;\n    bump(x, 2);\n    return x;\nend\n";

// --- Rule 1: inout argument must be a whole local -------------------------

#[test]
fn inout_mutates_the_callers_local() {
    let (_, code) = compile_and_run("inout_mutates", BUMP_EN);
    assert_eq!(code, 42, "caller local must observe the callee write");
}

#[test]
fn inout_rejects_field_index_literal_and_call_result() {
    let setup = format!(
        "{POINT}function bump(INOUT n: I64) begin\n    n = n + 1;\nend\nfunction one() -> I64 begin\n    return 1;\nend\n"
    );
    for (label, call) in [
        ("field", "let p: Point = Point(1, 2);\n    bump(p.x);"),
        ("index", "let a: [I64; 2] = [1, 2];\n    bump(a[0]);"),
        ("literal", "bump(3);"),
        ("call_result", "bump(one());"),
    ] {
        let source = format!("{setup}function main() begin\n    {call}\nend\n");
        assert_rejected(label, &source, "InoutArgumentNotLocal");
    }
}

#[test]
fn inout_accepts_whole_copy_locals_of_every_kind() {
    assert_ok(
        "inout_whole_locals",
        &format!(
            "{POINT}function touch_p(INOUT p: Point) begin\n    p.x = 7;\nend\nfunction touch_a(INOUT a: [I64; 2]) begin\n    a[0] = 9;\nend\nfunction main() -> I64 begin\n    let p: Point = Point(1, 2);\n    let a: [I64; 2] = [1, 2];\n    touch_p(p);\n    touch_a(a);\n    return p.x + a[0];\nend\n"
        ),
    );
}

// --- Rule 2: exclusivity ---------------------------------------------------

#[test]
fn inout_alias_conflicts_are_rejected() {
    let both_inout = "function two(INOUT a: I64, INOUT b: I64) begin\n    a = 1;\nend\nfunction main() begin\n    let x: I64 = 0;\n    two(x, x);\nend\n";
    assert_rejected("alias_inout_inout", both_inout, "InoutAliasConflict");
    let mixed = "function two(INOUT a: I64, b: I64) begin\n    a = b;\nend\nfunction main() begin\n    let x: I64 = 0;\n    two(x, x);\nend\n";
    assert_rejected("alias_inout_let", mixed, "InoutAliasConflict");
}

#[test]
fn aliasing_without_inout_and_distinct_locals_are_accepted() {
    assert_ok(
        "alias_ok",
        "function two(INOUT a: I64, INOUT b: I64) begin\n    a = 1;\n    b = 2;\nend\nfunction rd(a: I64, b: I64) -> I64 begin\n    return a + b;\nend\nfunction main() -> I64 begin\n    let x: I64 = 0;\n    let y: I64 = 0;\n    two(x, y);\n    return rd(x, x);\nend\n",
    );
}

// --- Rule 3 (Copy side) and rule 4 (Copy side) ------------------------------

#[test]
fn let_and_inout_parameters_of_copy_type_are_not_move_restricted() {
    assert_ok(
        "copy_params_free",
        &format!(
            "{POINT}function take(SINK p: Point) -> I64 begin\n    return p.x;\nend\nfunction f(p: Point) -> Point begin\n    let q: Point = p;\n    return p;\nend\nfunction g(INOUT p: Point) -> I64 begin\n    let q: Point = p;\n    return take(p);\nend\nfunction main() -> I64 begin\n    let a: Point = Point(1, 2);\n    let b: Point = f(a);\n    return g(b) + a.x;\nend\n"
        ),
    );
}

#[test]
fn sink_of_copy_local_leaves_it_usable() {
    assert_ok(
        "sink_copy_usable",
        &format!(
            "{POINT}function eat(SINK p: Point) -> I64 begin\n    return p.y;\nend\nfunction main() -> I64 begin\n    let a: Point = Point(1, 2);\n    let r: I64 = eat(a);\n    return r + a.x + eat(a);\nend\n"
        ),
    );
}

// --- Spelling equivalence and lexical safety --------------------------------

#[test]
fn malay_and_english_spellings_are_equivalent() {
    let (en_ir, en_code) = compile_and_run("spell_inout_en", BUMP_EN);
    let (ms_ir, ms_code) = compile_and_run("spell_inout_ms", BUMP_MS);
    assert_eq!((en_code, ms_code), (42, 42));
    assert_eq!(en_ir, ms_ir, "UBAH and INOUT must lower identically");

    let sink = |kw: &str| {
        format!(
            "{POINT}function eat({kw} p: Point) -> I64 begin\n    return p.y;\nend\nfunction main() -> I64 begin\n    let a: Point = Point(1, 2);\n    return eat(a);\nend\n"
        )
    };
    let (sink_ir, sink_code) = compile_and_run("spell_sink_en", &sink("SINK"));
    assert_eq!(sink_code, 2);
    for kw in ["AMBIL", "CONSUME"] {
        let (ir, code) = compile_and_run(&format!("spell_sink_{kw}"), &sink(kw));
        assert_eq!(code, 2);
        assert_eq!(ir, sink_ir, "{kw} must lower like SINK");
    }
}

#[test]
fn lowercase_spellings_stay_ordinary_identifiers() {
    assert_ok(
        "lowercase_identifiers",
        "function main() -> I64 begin\n    let inout: I64 = 1;\n    let sink: I64 = 2;\n    let ubah: I64 = 3;\n    let ambil: I64 = 4;\n    let consume: I64 = 5;\n    return inout + sink + ubah + ambil + consume;\nend\n",
    );
}

// --- Parser placement ----------------------------------------------------------

#[test]
fn mode_is_rejected_on_struct_fields_and_extern_parameters() {
    let field = check(
        "mode_on_field",
        "struct Bad begin\n    INOUT x: I64;\nend\nfunction main() begin\nend\n",
    );
    assert!(
        !field.ok,
        "mode must not parse on struct fields\n{}",
        field.output
    );

    let ext = check(
        "mode_on_extern",
        "extern \"C\" fn puts(INOUT s: I64) -> I32;\nfunction main() begin\nend\n",
    );
    assert!(
        !ext.ok,
        "mode must not parse on extern parameters\n{}",
        ext.output
    );
}

#[test]
fn default_mode_is_let_in_ast_and_hir() {
    let program = program_with_param(ParamMode::Let);
    let artifact = lower(program);
    for item in &artifact.module.items {
        if let HirItem::Function(function) = &item.node {
            if function.name == "take" {
                assert_eq!(function.params[0].mode, ParamMode::Let);
            }
        }
    }
    assert_eq!(ParamMode::default(), ParamMode::Let);
}

// --- PTR<T> / FFI unchanged -----------------------------------------------------

#[test]
fn ptr_and_ffi_declarations_are_unchanged() {
    assert_ok(
        "ptr_ffi_unchanged",
        "function pass(p: PTR<U8>) -> PTR<U8> begin\n    return p;\nend\nfunction main() begin\nend\nextern \"C\" fn puts(s: PTR<U8>) -> I32;\n",
    );
}

// --- ABI / provenance: inout is a pointer parameter only ---------------------------

fn program_with_param(mode: ParamMode) -> Program {
    Program::new(vec![Stmt::Function {
        name: "take".to_string(),
        params: vec![Param {
            name: "n".to_string(),
            ty: Type::I64,
            mode,
            span: Span::unknown(),
        }],
        return_type: Some(Type::I64),
        body: vec![Stmt::Return {
            value: Expr::Variable("n".to_string()),
            span: Span::unknown(),
        }],
        span: Span::unknown(),
        is_public: false,
    }])
}

fn lower(program: Program) -> logicodex::hir::LoweredModule {
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut context = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    context
        .lower_program_with_metadata(program)
        .expect("lowering")
}

#[test]
fn mode_flows_ast_to_hir_and_callable_metadata_without_a_pointer_type() {
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut context = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let artifact = context
        .lower_program_with_metadata(program_with_param(ParamMode::Inout))
        .expect("lowering");
    let function = artifact
        .module
        .items
        .iter()
        .find_map(|item| match &item.node {
            HirItem::Function(function) if function.name == "take" => Some(function),
            _ => None,
        })
        .expect("take lowered");
    assert_eq!(function.params[0].mode, ParamMode::Inout);
    assert_eq!(
        types.resolve(function.params[0].ty.id),
        &TypeKind::Primitive(PrimitiveType::I64),
        "an inout parameter keeps its declared value type in HIR"
    );
    let signature = &artifact.callable_signatures[&function.callable];
    assert_eq!(signature.param_modes, vec![ParamMode::Inout]);
    assert_eq!(signature.params, vec![function.params[0].ty.id]);
}

#[test]
fn inout_is_an_abi_pointer_only() {
    let (ir, _) = compile_and_run("abi_inout", BUMP_EN);
    assert!(
        ir.contains("define internal void @bump(ptr %0, i64 %1)"),
        "inout parameter must be a pointer, by-value parameter an i64:\n{ir}"
    );
    let (let_ir, _) = compile_and_run(
        "abi_let",
        "function bump(n: I64, by: I64) begin\nend\nfunction main() -> I64 begin\n    let x: I64 = 40;\n    bump(x, 2);\n    return x;\nend\n",
    );
    assert!(
        let_ir.contains("define internal void @bump(i64 %0, i64 %1)"),
        "default mode must stay by value:\n{let_ir}"
    );
    // The caller passes the address of its own alloca, not a copy of the value.
    let alloca = ir
        .lines()
        .find(|line| line.contains("alloca i64") && line.contains("%local_"))
        .and_then(|line| line.trim().split(' ').next())
        .expect("caller alloca");
    assert!(
        ir.contains(&format!("call void @bump(ptr {alloca}, i64 2)")),
        "call must pass the caller alloca {alloca}:\n{ir}"
    );
}

#[test]
fn inout_with_struct_return_keeps_hidden_sret_offset() {
    let source = format!(
        "{POINT}function make(INOUT n: I64) -> Point begin\n    n = n + 1;\n    return Point(n, 2);\nend\nfunction main() -> I64 begin\n    let k: I64 = 4;\n    let p: Point = make(k);\n    return p.x + k;\nend\n"
    );
    let (ir, code) = compile_and_run("sret_inout", &source);
    assert_eq!(code, 10, "p.x == 5 and k == 5\n{ir}");
}
