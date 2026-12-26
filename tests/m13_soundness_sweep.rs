//! Stage B PR-06 memory soundness sweep.
//!
//! Pins the D16 partial-move rule, the uninitialized-read, aliasing and
//! double-free surface, and the F-REP-001 representation mismatch. Every case
//! runs through the production CLI (source -> HIR -> `semantic_gate`).

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use logicodex::layout::{LayoutEngine, LayoutFieldRequest, LayoutRequest, TargetLayout};
use logicodex::span::Span;
use logicodex::types::{PrimitiveType, TypeRegistry};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_pr06_{name}_{}_{unique}",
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

fn check(name: &str, source: &str) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("check")
        .arg(&path)
        .output()
        .expect("run logicodex");
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

fn assert_ok(name: &str, source: &str) {
    let (ok, out) = check(name, source);
    assert!(ok, "{name}: expected check success\n{out}");
}

/// Rejected with exactly `code` as the stable diagnostic identity.
fn assert_rejected(name: &str, source: &str, code: &str) {
    let (ok, out) = check(name, source);
    assert!(!ok, "{name}: expected check failure");
    assert!(
        out.contains(&format!("code: {code}")),
        "{name}: expected {code}\n{out}"
    );
}

const TYPES: &str = "struct Person begin\n    name: STR[8];\n    age: I64;\nend\nstruct Pair begin\n    a: STR[4];\n    b: STR[4];\nend\nstruct Outer begin\n    p: Person;\nend\n";
const FUNCS: &str = "function eat(SINK t: STR[4]) -> I64 begin\n    return text_len(t);\nend\nfunction eat2(SINK t: STR[4], SINK u: STR[4]) -> I64 begin\n    return text_len(t);\nend\nfunction pick(t: STR[4]) -> STR[4] begin\n    return \"y\";\nend\n";

fn main_fn(body: &str) -> String {
    format!("{TYPES}{FUNCS}function main() -> I64 begin\n{body}\nend\n")
}

// 1. Partial move (D16) ---------------------------------------------------

#[test]
fn partial_move_out_of_a_field_is_rejected() {
    let code = "PartialMoveNotSupported";
    assert_rejected(
        "let_field",
        &main_fn("    let p: Person = Person(\"ab\", 3);\n    let s: STR[8] = p.name;\n    return text_len(p.name) + text_len(s);"),
        code,
    );
    assert_rejected(
        "nested_field",
        &main_fn("    let p: Person = Person(\"ab\", 3);\n    let o: Outer = Outer(p);\n    let s: STR[8] = o.p.name;\n    return 0;"),
        code,
    );
    assert_rejected(
        "assign_field",
        &main_fn("    let p: Person = Person(\"ab\", 3);\n    let q: Person = Person(\"cd\", 4);\n    p.name = q.name;\n    return text_len(q.name);"),
        code,
    );
    assert_rejected(
        "ctor_arg_field",
        &main_fn("    let p: Person = Person(\"ab\", 3);\n    let o: Outer = Outer(Person(p.name, 1));\n    return text_len(p.name);"),
        code,
    );
}

#[test]
fn partial_move_through_sink_ambil_is_rejected() {
    assert_rejected(
        "sink_field",
        &main_fn("    let p: Pair = Pair(\"a\", \"b\");\n    return eat(p.a) + text_len(p.a);"),
        "PartialMoveNotSupported",
    );
    let ambil = main_fn("    let p: Pair = Pair(\"a\", \"b\");\n    return eat(p.a);")
        .replace("SINK", "AMBIL");
    assert_rejected("ambil_field", &ambil, "PartialMoveNotSupported");
}

#[test]
fn partial_move_out_of_an_array_element_is_rejected() {
    let code = "PartialMoveNotSupported";
    let arr = "    let a: STR[4] = \"a\";\n    let b: STR[4] = \"b\";\n    let arr: [STR[4]; 2] = [a, b];\n";
    assert_rejected(
        "sink_element",
        &main_fn(&format!("{arr}    return eat(arr[0]) + text_len(arr[0]);")),
        code,
    );
    assert_rejected(
        "return_element",
        &format!("{TYPES}{FUNCS}function first(arr: [STR[4]; 2]) -> STR[4] begin\n    return arr[0];\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"),
        code,
    );
}

#[test]
fn returning_an_affine_field_is_rejected() {
    let code = "PartialMoveNotSupported";
    assert_rejected(
        "return_borrowed_field",
        &format!("{TYPES}function f(p: Person) -> STR[8] begin\n    return p.name;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"),
        code,
    );
    assert_rejected(
        "return_owned_field",
        &format!("{TYPES}function f() -> STR[8] begin\n    let p: Person = Person(\"ab\", 3);\n    return p.name;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"),
        code,
    );
}

#[test]
fn d16_allowed_forms_stay_accepted() {
    // Reading through a borrow, reading Copy fields, and writing a new value
    // into an Affine field of an owned local are all allowed by D16.
    assert_ok(
        "read_through_borrow",
        &main_fn("    let p: Person = Person(\"ab\", 3);\n    return text_len(p.name) + p.age;"),
    );
    assert_ok(
        "assign_literal_to_field",
        &main_fn("    let p: Person = Person(\"ab\", 3);\n    p.name = \"cd\";\n    p.age = 4;\n    return p.age;"),
    );
    assert_ok(
        "assign_whole_local_into_field",
        &main_fn("    let p: Person = Person(\"ab\", 3);\n    let n: STR[8] = \"zz\";\n    p.name = n;\n    return p.age;"),
    );
    assert_ok(
        "copy_field_out",
        &main_fn("    let p: Person = Person(\"ab\", 3);\n    let a: I64 = p.age;\n    return a + p.age;"),
    );
}

// 2. Uninitialized reads --------------------------------------------------

#[test]
fn locals_cannot_be_declared_without_an_initializer() {
    for (label, body) in [
        ("text", "    let s: STR[8];\n    return text_len(s);"),
        ("integer", "    let x: I64;\n    return x;"),
    ] {
        let (ok, _) = check(label, &main_fn(body));
        assert!(
            !ok,
            "{label}: declaration without initializer must not parse"
        );
    }
}

#[test]
fn reading_a_local_before_or_outside_its_binding_is_rejected() {
    assert_rejected(
        "self_init",
        &main_fn("    let x: I64 = x;\n    return x;"),
        "UnknownName",
    );
    assert_rejected(
        "use_before_let",
        &main_fn("    let y: I64 = x;\n    let x: I64 = 1;\n    return y;"),
        "UnknownName",
    );
    assert_rejected(
        "out_of_scope",
        &main_fn("    if 1 > 0 begin\n        let z: I64 = 5;\n    end\n    return z;"),
        "UnknownName",
    );
}

#[test]
fn fields_and_elements_are_always_fully_initialized() {
    assert_rejected(
        "short_constructor",
        &main_fn("    let p: Person = Person(\"ab\");\n    return p.age;"),
        "TypeMismatch",
    );
    assert_rejected(
        "short_array",
        "function main() -> I64 begin\n    let a: [I64; 3] = [1, 2];\n    return a[2];\nend\n",
        "TypeMismatch",
    );
}

// 3. Aliasing and exclusivity ---------------------------------------------

#[test]
fn two_arguments_from_one_local_are_rejected_when_inout_is_involved() {
    assert_rejected(
        "inout_inout",
        &main_fn("    let a: STR[4] = \"a\";\n    text_append(a, a);\n    return 0;"),
        "InoutAliasConflict",
    );
    assert_rejected(
        "sink_inout",
        "function two(SINK t: STR[4], INOUT u: STR[4]) begin\n    text_append(u, \"x\");\nend\nfunction main() -> I64 begin\n    let a: STR[4] = \"a\";\n    two(a, a);\n    return 0;\nend\n",
        "InoutAliasConflict",
    );
}

#[test]
fn one_local_cannot_be_moved_twice_by_one_construct() {
    for (label, body) in [
        (
            "sink_sink",
            "    let a: STR[4] = \"a\";\n    return eat2(a, a);",
        ),
        (
            "ctor",
            "    let a: STR[4] = \"a\";\n    let q: Pair = Pair(a, a);\n    return 0;",
        ),
        (
            "array",
            "    let a: STR[4] = \"a\";\n    let arr: [STR[4]; 2] = [a, a];\n    return 0;",
        ),
    ] {
        assert_rejected(label, &main_fn(body), "UseAfterMove");
    }
}

#[test]
fn array_literal_moves_its_affine_elements() {
    assert_rejected(
        "array_moves",
        &main_fn("    let a: STR[4] = \"a\";\n    let b: STR[4] = \"b\";\n    let arr: [STR[4]; 2] = [a, b];\n    return text_len(a);"),
        "UseAfterMove",
    );
}

#[test]
fn inout_of_a_moved_or_maybe_moved_local_is_rejected() {
    assert_rejected(
        "inout_moved",
        &main_fn("    let a: STR[4] = \"a\";\n    let n: I64 = eat(a);\n    text_append(a, \"z\");\n    return 0;"),
        "UseAfterMove",
    );
    assert_rejected(
        "inout_maybe_moved",
        &main_fn("    let a: STR[4] = \"a\";\n    if 1 > 0 begin\n        let n: I64 = eat(a);\n    end\n    text_append(a, \"z\");\n    return 0;"),
        "MoveFromMaybeMovedValue",
    );
    assert_rejected(
        "move_in_loop",
        &main_fn("    let a: STR[4] = \"a\";\n    let n: I64 = 0;\n    while n < 2 begin\n        let r: I64 = eat(a);\n        n = n + 1;\n    end\n    return 0;"),
        "MoveFromMaybeMovedValue",
    );
}

#[test]
fn nested_calls_loops_and_reinitialization_stay_accepted() {
    // The inner call borrows `a` and returns a fresh value, so the outer
    // `inout` use is exclusive.
    assert_ok(
        "nested_call",
        &main_fn("    let a: STR[4] = \"a\";\n    text_append(a, pick(a));\n    return 0;"),
    );
    assert_ok(
        "inout_in_loop",
        &main_fn("    let a: STR[4] = \"a\";\n    let n: I64 = 0;\n    while n < 3 begin\n        text_append(a, \"z\");\n        n = n + 1;\n    end\n    return text_len(a);"),
    );
    assert_ok(
        "reinitialize_after_move",
        &main_fn("    let a: STR[4] = \"a\";\n    let n: I64 = eat(a);\n    a = \"b\";\n    return text_len(a);"),
    );
}

// 4. Double free ------------------------------------------------------------

#[test]
fn no_free_or_drop_construct_exists() {
    for name in ["free", "drop", "delete", "dealloc", "BEBAS"] {
        let body = format!("    let a: STR[4] = \"a\";\n    {name}(a);\n    return 0;");
        let (ok, _) = check(&format!("no_{name}"), &main_fn(&body));
        assert!(!ok, "`{name}` must not exist as a callable");
    }
    // A moved local cannot be handed on again, so a text has one owner.
    assert_rejected(
        "moved_twice",
        &main_fn("    let a: STR[4] = \"a\";\n    let n: I64 = eat(a);\n    return eat(a);"),
        "UseAfterMove",
    );
}

// 5. F-REP-001 pin ----------------------------------------------------------

/// Pins the defect, not the target: `LayoutEngine` sizes `{ I8, U16, I64 }` at
/// 16 bytes while codegen still lowers every integer to `i64` (24 bytes).
/// PR-13 (NU-1) must invert the IR half of this test.
#[test]
fn f_rep_001_integer_widths_still_collapse_to_i64_in_codegen() {
    let mut types = TypeRegistry::new();
    let fields = [PrimitiveType::I8, PrimitiveType::U16, PrimitiveType::I64]
        .iter()
        .enumerate()
        .map(|(i, p)| LayoutFieldRequest {
            name: format!("f{i}"),
            ty: types.primitive(*p),
            span: Span::unknown(),
        })
        .collect();
    let layout = LayoutEngine::new(&types, &TargetLayout::with_pointer_size(8))
        .compute_struct_layout(LayoutRequest {
            name: "Mix".to_string(),
            fields,
            attributes: Vec::new(),
            span: Span::unknown(),
        })
        .expect("layout");
    assert_eq!(layout.total_size_bytes, 16);

    let dir = scratch("rep");
    let path = dir.join("main.ldx");
    fs::write(
        &path,
        "struct Mix begin\n    a: I8;\n    b: U16;\n    z: I64;\nend\nfunction main() -> I64 begin\n    let m: Mix = Mix(1, 2, 3);\n    return m.a as I64;\nend\n",
    )
    .expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--emit-ir"])
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(output.status.success(), "{}", render(&output));
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let _ = fs::remove_dir_all(&dir);
    assert!(
        ir.contains("alloca { i8, i16, i64 }"),
        "F-REP-001 fixed: codegen field widths match LayoutEngine\n{ir}"
    );
}
