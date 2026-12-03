//! F-TXT-001: owned text inside aggregates (Amendment A12-2, decision A12-2.1/A12-2.2).
//!
//! Suspected defect: a `STR[N]` struct field holds the address of the producing
//! function's entry-block storage instead of the bytes, so a struct returned
//! from a call carries a dangling address. These tests assert the CORRECT
//! behaviour on the production CLI and run the programs natively.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_f_txt_001_{name}_{}_{unique}",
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

const PERSON: &str = "struct Person begin\n    name: STR[8];\n    age: I64;\nend\n";

/// `make` builds `Person("ab", 3)` and returns it; `clobber` writes different
/// text into its own local so a dangling callee address would be overwritten.
fn case_return(read_expr: &str) -> String {
    format!(
        "{PERSON}function make() -> Person begin\n    let p: Person = Person(\"ab\", 3);\n    return p;\nend\nfunction clobber() -> I64 begin\n    let t: STR[8] = \"zzzzzz\";\n    return text_len(t);\nend\nfunction main() -> I64 begin\n    let p: Person = make();\n    let junk: I64 = clobber();\n    return {read_expr};\nend\n"
    )
}

#[test]
fn returned_struct_keeps_text_length_after_callee_frame_is_reused() {
    assert_eq!(run_native("ret_len", &case_return("text_len(p.name)")).1, 2);
}

#[test]
fn returned_struct_keeps_text_bytes_after_callee_frame_is_reused() {
    assert_eq!(
        run_native("ret_b0", &case_return("text_byte_at(p.name, 0)")).1,
        97
    );
    assert_eq!(
        run_native("ret_b1", &case_return("text_byte_at(p.name, 1)")).1,
        98
    );
    assert_eq!(run_native("ret_age", &case_return("p.age")).1, 3);
}

fn case_let_pass(read_expr: &str) -> String {
    format!(
        "{PERSON}function make() -> Person begin\n    let p: Person = Person(\"ab\", 3);\n    return p;\nend\nfunction show(p: Person) -> I64 begin\n    let t: STR[8] = \"zzzzzz\";\n    return {read_expr};\nend\nfunction main() -> I64 begin\n    let q: Person = make();\n    let r: I64 = show(q);\n    return r;\nend\n"
    )
}

#[test]
fn assigned_struct_passed_by_let_reads_original_text() {
    assert_eq!(
        run_native("let_len", &case_let_pass("text_len(p.name)")).1,
        2
    );
    assert_eq!(
        run_native("let_b0", &case_let_pass("text_byte_at(p.name, 0)")).1,
        97
    );
    assert_eq!(
        run_native("let_b1", &case_let_pass("text_byte_at(p.name, 1)")).1,
        98
    );
}

#[test]
fn field_write_rewrites_inline_text_in_place() {
    let source = format!(
        "{PERSON}function main() -> I64 begin\n    let p: Person = Person(\"ab\", 3);\n    p.name = \"wxyz\";\n    return text_len(p.name) * 10 + text_byte_at(p.name, 3) - 120;\nend\n"
    );
    // len 4 -> 40, 'z' = 122 -> 40 + 122 - 120 = 42.
    assert_eq!(run_native("field_write", &source).1, 42);
}

#[test]
fn layout_engine_size_of_person_equals_llvm_allocation_size() {
    use inkwell::context::Context;
    use inkwell::targets::{InitializationConfig, Target, TargetMachine};
    use inkwell::OptimizationLevel;
    use logicodex::layout::{LayoutEngine, LayoutFieldRequest, LayoutRequest, TargetLayout};
    use logicodex::span::Span;
    use logicodex::types::{PrimitiveType, TypeKind, TypeRegistry};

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

    let mut types = TypeRegistry::new();
    let text = types.intern(TypeKind::OwnedText { capacity: 8 });
    let age = types.primitive(PrimitiveType::I64);
    let field = |name: &str, ty| LayoutFieldRequest {
        name: name.to_string(),
        ty,
        span: Span::unknown(),
    };
    let layout = LayoutEngine::new(&types, &TargetLayout::with_pointer_size(8))
        .compute_struct_layout(LayoutRequest {
            name: "Person".to_string(),
            fields: vec![field("name", text), field("age", age)],
            attributes: Vec::new(),
            span: Span::unknown(),
        })
        .expect("layout");

    let llvm_text = context.struct_type(
        &[
            context.i32_type().into(),
            context.i8_type().array_type(8).into(),
        ],
        false,
    );
    let llvm_person = context.struct_type(&[llvm_text.into(), context.i64_type().into()], false);
    assert_eq!(
        data.get_abi_size(&llvm_person) as usize,
        layout.total_size_bytes,
        "LLVM allocation size must equal LayoutEngine size"
    );

    // The generated program lowers `Person` to exactly that LLVM aggregate.
    let (ir, _) = run_native("layout_ir", &case_return("p.age"));
    assert!(
        ir.contains("{ { i32, [8 x i8] }, i64 }"),
        "inline text field missing from IR\n{ir}"
    );
}

#[test]
fn freestanding_object_has_no_undefined_symbols_and_no_memcpy() {
    let dir = scratch("freestanding");
    let path = dir.join("main.ldx");
    fs::write(&path, case_return("text_len(p.name)")).expect("write source");
    let object = dir.join("main.o");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--emit-ir", "--target", "freestanding", "-o"])
        .arg(&object)
        .arg(&path)
        .output()
        .expect("compile freestanding");
    assert!(output.status.success(), "{}", render(&output));
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    assert!(!ir.contains("memcpy") && !ir.contains("malloc"), "{ir}");
    let nm = Command::new("nm")
        .arg("-u")
        .arg(&object)
        .output()
        .expect("run nm");
    assert!(nm.status.success());
    assert_eq!(
        String::from_utf8_lossy(&nm.stdout).trim(),
        "",
        "freestanding object must have no undefined symbols"
    );
    let _ = fs::remove_dir_all(&dir);
}
