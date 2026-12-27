//! LEX-HF-7 (`OD-LEX-HF7-01`, DF-14): a struct or enum copy is a copy.
//!
//! `Option`/`Result` cannot hold a user struct today (`UnknownType`), and a
//! plain `enum` variant takes no payload. See the LEX-HF-7 design note.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_lexhf7_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn assert_output(name: &str, source: &str, expected: &[i64]) {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_STD", concat!(env!("CARGO_MANIFEST_DIR"), "/lib"))
        .args(["compile", "--profile", "actor", "-o"])
        .arg(dir.join("main"))
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        ldx::categories(&String::from_utf8_lossy(&output.stderr))
    );
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    let stdout = String::from_utf8_lossy(&run.stdout);
    let got: Vec<&str> = stdout.split_whitespace().collect();
    let expected: Vec<String> = expected.iter().map(i64::to_string).collect();
    assert_eq!(run.status.code(), Some(0), "{name}: {:?}", run.status);
    assert_eq!(got, expected, "{name}");
}

const P: &str = "struct P begin\n    x: I64;\n    y: I64;\nend\n";
const NESTED: &str =
    "struct P begin\n    x: I64;\n    y: I64;\nend\nstruct O begin\n    p: P;\n    n: I64;\nend\n";
const MAYBE: &str = "enum Maybe<T> begin\n    Just(T);\n    Nothing;\nend\n";

fn main_of(decls: &str, body: &str) -> String {
    format!("{decls}function main() -> I64 begin\n{body}    return 0;\nend\n")
}

#[test]
fn local_struct_assignment_copies() {
    let source = main_of(
        P,
        "    let p: P = P(1, 2);\n    let q: P = p;\n    q.x = 5;\n    print p.x;\n    print q.x;\n",
    );
    assert_output("let_copy", &source, &[1, 5]);
}

#[test]
fn struct_reassignment_copies() {
    let source = main_of(
        P,
        "    let p: P = P(1, 2);\n    let q: P = P(0, 0);\n    q = p;\n    q.x = 5;\n    print p.x;\n    print q.x;\n",
    );
    assert_output("reassign", &source, &[1, 5]);
}

#[test]
fn array_element_to_local_copies() {
    let source = main_of(
        P,
        "    let xs: [P; 2] = [P(1, 1), P(2, 1)];\n    let q: P = xs[0];\n    q.x = 5;\n    print xs[0].x;\n    print q.x;\n",
    );
    assert_output("element", &source, &[1, 5]);
}

#[test]
fn struct_field_assignment_copies() {
    let source = main_of(
        NESTED,
        "    let o: O = O(P(0, 0), 3);\n    let p: P = P(1, 2);\n    o.p = p;\n    p.x = 5;\n    print o.p.x;\n    print p.x;\n",
    );
    assert_output("field", &source, &[1, 5]);
}

// Only the caller is printed.
#[test]
fn default_parameter_leaves_the_caller_unchanged() {
    let decls = format!("{P}function f(q: P) begin\n    let c: P = q;\n    c.x = 9;\nend\n");
    let source = main_of(
        &decls,
        "    let p: P = P(1, 2);\n    f(p);\n    print p.x;\n",
    );
    assert_output("default_param", &source, &[1]);
}

#[test]
fn default_parameter_write_is_rejected() {
    let decls = format!("{P}function f(q: P) begin\n    q.x = 9;\nend\n");
    assert_rejected("default_param_write", &main_of(&decls, ""), "LDX-0199");
}

#[test]
fn array_element_writes_in_a_loop_keep_their_own_values() {
    let source = main_of(
        P,
        "    let xs: [P; 3] = [P(0, 0), P(0, 0), P(0, 0)];\n    let i: I64 = 0;\n    while i < 3 begin\n        xs[i] = P(i + 10, 1);\n        i = i + 1;\n    end\n    print xs[0].x;\n    print xs[1].x;\n    print xs[2].x;\n",
    );
    assert_output("loop_elements", &source, &[10, 11, 12]);
}

#[test]
fn enum_payload_kept_from_the_first_turn_survives_the_loop() {
    let source = main_of(
        MAYBE,
        "    let keep: Maybe<I64> = Maybe::Nothing;\n    let i: I64 = 0;\n    while i < 3 begin\n        let m: Maybe<I64> = Maybe::Just(i);\n        if i == 0 begin\n            keep = m;\n        end\n        i = i + 1;\n    end\n    match keep begin\n        Maybe::Just(v) => begin print v; end,\n        Maybe::Nothing => begin print 99; end\n    end\n",
    );
    assert_output("enum_loop", &source, &[0]);
}

#[test]
fn moved_text_owning_struct_survives_source_reuse() {
    let source = main_of(
        "struct T begin\n    n: I64;\n    s: STR[8];\nend\n",
        "    let keep: T = T(99, \"zzzzz\");\n    let i: I64 = 0;\n    while i < 3 begin\n        let s: STR[8] = \"a\";\n        if i == 1 begin\n            text_append(s, \"b\");\n        end\n        if i == 2 begin\n            text_append(s, \"cc\");\n        end\n        let t: T = T(i, s);\n        if i == 0 begin\n            keep = t;\n        end\n        i = i + 1;\n    end\n    print keep.n;\n    print text_len(keep.s);\n",
    );
    assert_output("moved_text", &source, &[0, 1]);
}

#[test]
fn nested_struct_copy_is_deep() {
    let source = main_of(
        NESTED,
        "    let o: O = O(P(1, 2), 3);\n    let q: O = o;\n    q.p.x = 5;\n    print o.p.x;\n    print q.p.x;\n",
    );
    assert_output("nested", &source, &[1, 5]);
}

// A single returned value is already correct; reusing the call site is not.
#[test]
fn struct_return_kept_across_loop_turns_is_not_overwritten() {
    let decls =
        format!("{P}function mk(n: I64) -> P begin\n    let r: P = P(n, 1);\n    return r;\nend\n");
    let source = main_of(
        &decls,
        "    let keep: P = P(99, 0);\n    let i: I64 = 0;\n    while i < 3 begin\n        let t: P = mk(i);\n        if i == 0 begin\n            keep = t;\n        end\n        i = i + 1;\n    end\n    print keep.x;\n",
    );
    assert_output("struct_return", &source, &[0]);
}

#[test]
fn inout_mutates_the_argument_and_not_an_earlier_copy() {
    let decls = format!("{P}function bump(INOUT p: P) begin\n    p.x = p.x + 10;\nend\n");
    let source = main_of(
        &decls,
        "    let p: P = P(1, 2);\n    let q: P = p;\n    bump(p);\n    print p.x;\n    print q.x;\n",
    );
    assert_output("inout", &source, &[11, 1]);
}

#[test]
fn sink_parameter_owns_its_copy() {
    let decls = format!("{P}function take(SINK q: P) begin\n    q.x = 9;\n    print q.x;\nend\n");
    let source = main_of(
        &decls,
        "    let p: P = P(1, 2);\n    take(p);\n    print p.x;\n",
    );
    assert_output("sink", &source, &[9, 1]);
}

#[test]
fn option_payload_kept_from_the_first_turn_survives_the_loop() {
    let source = main_of(
        "",
        "    let keep: Option<Option<I64>> = None;\n    let i: I64 = 0;\n    while i < 3 begin\n        let o: Option<Option<I64>> = Some(Some(i));\n        if i == 0 begin\n            keep = o;\n        end\n        i = i + 1;\n    end\n    match keep begin\n        Some(v) => begin\n            match v begin\n                Some(w) => begin print w; end,\n                None => begin print 98; end\n            end\n        end,\n        None => begin print 99; end\n    end\n",
    );
    assert_output("option", &source, &[0]);
}

#[test]
fn result_payload_kept_from_the_first_turn_survives_the_loop() {
    let source = main_of(
        "",
        "    let keep: Result<Option<I64>, I64> = Err(99);\n    let i: I64 = 0;\n    while i < 3 begin\n        let r: Result<Option<I64>, I64> = Ok(Some(i));\n        if i == 0 begin\n            keep = r;\n        end\n        i = i + 1;\n    end\n    match keep begin\n        Ok(v) => begin\n            match v begin\n                Some(w) => begin print w; end,\n                None => begin print 98; end\n            end\n        end,\n        Err(e) => begin print e; end\n    end\n",
    );
    assert_output("result", &source, &[0]);
}

#[test]
fn malay_local_struct_assignment_copies() {
    let source = "BENTUK P MULA\n    x: I64;\n    y: I64;\nTAMAT\nFUNGSI main() -> I64 MULA\n    BINA p: P = P(1, 2);\n    BINA q: P = p;\n    q.x = 5;\n    PAPAR p.x;\n    PAPAR q.x;\n    PULANG 0;\nTAMAT\n";
    assert_output("malay", source, &[1, 5]);
}

// OD-LEX-HF7-01 section 5. -----------------------------------------------------

/// An unrelated call that overwrites released stack memory with 3.
fn noise() -> String {
    let threes = vec!["3"; 64].join(", ");
    format!("function noise() -> I64 begin\n    let a: [I64; 64] = [{threes}];\n    return a[63];\nend\n")
}

fn with_noise(decls: &str, body: &str) -> String {
    main_of(&format!("{}{decls}", noise()), body)
}

// Section 1: values that outlive the frame that built them.

#[test]
fn inout_assignment_writes_the_callers_struct() {
    let decls = format!("{P}function set(INOUT q: P) begin\n    q = P(7, 7);\nend\n");
    let body = "    let p: P = P(1, 1);\n    set(p);\n    noise();\n    print p.x;\n";
    assert_output("inout_whole", &with_noise(&decls, body), &[7]);
}

#[test]
fn inout_field_assignment_writes_the_callers_struct() {
    let decls = format!("{NESTED}function set(INOUT q: O) begin\n    q.p = P(7, 7);\nend\n");
    let body = "    let o: O = O(P(1, 1), 0);\n    set(o);\n    noise();\n    print o.p.x;\n";
    assert_output("inout_field", &with_noise(&decls, body), &[7]);
}

#[test]
fn inout_element_assignment_writes_the_callers_array() {
    let decls = format!("{P}function set(INOUT q: [P; 2]) begin\n    q[0] = P(7, 7);\nend\n");
    let body = "    let xs: [P; 2] = [P(1, 1), P(2, 2)];\n    set(xs);\n    noise();\n    print xs[0].x;\n    print xs[1].x;\n";
    assert_output("inout_element", &with_noise(&decls, body), &[7, 2]);
}

#[test]
fn returned_nested_struct_survives_the_callee_frame() {
    let decls = "struct P begin\n    x: I64;\n    y: I64;\nend\nstruct Q begin\n    p: P;\n    n: I64;\nend\nfunction mk() -> Q begin\n    return Q(P(7, 7), 3);\nend\n";
    let body = "    let o: Q = mk();\n    noise();\n    print o.p.x;\n    print o.n;\n";
    assert_output("return_nested", &with_noise(decls, body), &[7, 3]);
}

const WRAP: &str = "function wrap() -> Option<Option<U64>> begin\n    let i: Option<U64> = Some(7);\n    return Some(i);\nend\n";

fn print_option_option(name: &str) -> String {
    format!("    match {name} begin\n        Some(v) => begin\n            match v begin\n                Some(w) => begin print w; end,\n                None => begin print 98; end\n            end\n        end,\n        None => begin print 99; end\n    end\n")
}

#[test]
fn returned_option_of_an_option_survives_the_callee_frame() {
    let body = format!(
        "    let o: Option<Option<U64>> = wrap();\n    noise();\n{}",
        print_option_option("o")
    );
    assert_output("return_some", &with_noise(WRAP, &body), &[7]);
}

// Section 3.2: an operand keeps its value until it is used.

const BUMP: &str = "function bump(INOUT p: P) -> I64 begin\n    p.x = 9;\n    return 0;\nend\n";

#[test]
fn struct_argument_is_read_before_a_later_argument_runs() {
    let decls = format!(
        "{P}{BUMP}function f(q: P, k: I64) -> I64 begin\n    noise();\n    return q.x;\nend\n"
    );
    let body = "    let p: P = P(1, 2);\n    print f(p, bump(p));\n    print p.x;\n";
    assert_output("arg_order", &with_noise(&decls, body), &[1, 9]);
}

#[test]
fn array_argument_is_read_before_a_later_argument_runs() {
    let decls = "function bump(INOUT p: [I64; 2]) -> I64 begin\n    p[0] = 9;\n    return 0;\nend\nfunction f(q: [I64; 2], k: I64) -> I64 begin\n    noise();\n    return q[0];\nend\n";
    let body = "    let p: [I64; 2] = [1, 2];\n    print f(p, bump(p));\n    print p[0];\n";
    assert_output("array_arg_order", &with_noise(decls, body), &[1, 9]);
}

#[test]
fn constructor_argument_is_read_before_a_later_argument_runs() {
    let decls = format!("{P}struct Q begin\n    p: P;\n    n: I64;\nend\n{BUMP}");
    let body =
        "    let p: P = P(1, 2);\n    let o: Q = Q(p, bump(p));\n    noise();\n    print o.p.x;\n";
    assert_output("ctor_order", &with_noise(&decls, body), &[1]);
}

#[test]
fn array_literal_element_is_read_before_a_later_element_runs() {
    let decls =
        format!("{P}function mk(INOUT p: P) -> P begin\n    p.x = 9;\n    return P(0, 0);\nend\n");
    let body = "    let p: P = P(1, 2);\n    let xs: [P; 2] = [p, mk(p)];\n    noise();\n    print xs[0].x;\n    print xs[1].x;\n";
    assert_output("literal_order", &with_noise(&decls, body), &[1, 0]);
}

#[test]
fn stored_value_is_read_before_the_index_runs() {
    let decls = format!("{P}{BUMP}");
    let body = "    let p: P = P(1, 2);\n    let xs: [P; 2] = [P(0, 0), P(0, 0)];\n    xs[bump(p)] = p;\n    noise();\n    print xs[0].x;\n    print p.x;\n";
    assert_output("store_order", &with_noise(&decls, body), &[1, 9]);
}

#[test]
fn stored_array_is_read_before_the_index_runs() {
    let decls =
        "function bump(INOUT p: [I64; 2]) -> I64 begin\n    p[0] = 9;\n    return 0;\nend\n";
    let body = "    let p: [I64; 2] = [1, 2];\n    let g: [[I64; 2]; 1] = [[0, 0]];\n    g[bump(p)] = p;\n    let r: [I64; 2] = g[0];\n    noise();\n    print r[0];\n";
    assert_output("store_array_order", &with_noise(decls, body), &[1]);
}

#[test]
fn struct_argument_survives_a_later_reassignment() {
    let decls = format!("{P}function setp(INOUT p: P) -> I64 begin\n    p = P(9, 9);\n    return 0;\nend\nfunction f(q: P, k: I64) -> I64 begin\n    noise();\n    return q.x;\nend\n");
    let body = "    let p: P = P(1, 2);\n    print f(p, setp(p));\n    noise();\n    print p.x;\n";
    assert_output("arg_reassign", &with_noise(&decls, body), &[1, 9]);
}

#[test]
fn option_argument_survives_a_later_reassignment() {
    let decls = "function setp(INOUT o: Option<U64>) -> I64 begin\n    o = Some(9);\n    return 0;\nend\nfunction f(o: Option<U64>, k: I64) begin\n    noise();\n    match o begin\n        Some(v) => begin print v; end,\n        None => begin print 99; end\n    end\nend\n";
    let body = "    let o: Option<U64> = Some(1);\n    f(o, setp(o));\n    noise();\n    match o begin\n        Some(v) => begin print v; end,\n        None => begin print 99; end\n    end\n";
    assert_output("option_reassign", &with_noise(decls, body), &[1, 9]);
}

// The two array cases of the design note.

#[test]
fn array_parameter_of_structs_cannot_reach_the_caller() {
    let decls = format!("{P}function f(a: [P; 2]) begin\n    let q: P = a[0];\n    q.x = 9;\n    let c: [P; 2] = a;\n    c[1] = P(9, 9);\nend\n");
    let body = "    let xs: [P; 2] = [P(1, 1), P(2, 2)];\n    f(xs);\n    print xs[0].x;\n    print xs[1].x;\n";
    assert_output("array_param", &main_of(&decls, body), &[1, 2]);
}

#[test]
fn array_parameter_element_write_is_rejected() {
    let decls = format!("{P}function f(a: [P; 2]) begin\n    a[1] = P(9, 9);\nend\n");
    assert_rejected("array_param_write", &main_of(&decls, ""), "LDX-0199");
}

#[test]
fn array_of_structs_copy_is_deep() {
    let body = "    let xs: [P; 2] = [P(1, 1), P(2, 2)];\n    let ys: [P; 2] = xs;\n    let q: P = ys[0];\n    q.x = 5;\n    ys[1] = P(5, 5);\n    print xs[0].x;\n    print xs[1].x;\n    print ys[0].x;\n    print ys[1].x;\n";
    assert_output("array_copy", &main_of(P, body), &[1, 2, 1, 5]);
}

// Self copies, reorder, calls on the destination, element copies and swaps.

#[test]
fn self_and_overlapping_copies() {
    let decls = format!("{P}function g(q: P) -> P begin\n    return P(q.x + 10, q.y + 10);\nend\n");
    let body = "    let p: P = P(1, 2);\n    p = p;\n    print p.x;\n    print p.y;\n    p = P(p.y, p.x);\n    print p.x;\n    print p.y;\n    p = g(p);\n    noise();\n    print p.x;\n    print p.y;\n    let xs: [P; 2] = [P(3, 3), P(4, 4)];\n    xs[0] = xs[1];\n    xs[1] = P(8, 8);\n    print xs[0].x;\n    print xs[1].x;\n";
    assert_output(
        "self_copy",
        &with_noise(&decls, body),
        &[1, 2, 2, 1, 12, 11, 4, 8],
    );
}

#[test]
fn swaps_of_structs_and_of_elements() {
    let body = "    let a: P = P(1, 1);\n    let b: P = P(2, 2);\n    let t: P = a;\n    a = b;\n    b = t;\n    print a.x;\n    print b.x;\n    let xs: [P; 2] = [P(3, 3), P(4, 4)];\n    let u: P = xs[0];\n    xs[0] = xs[1];\n    xs[1] = u;\n    print xs[0].x;\n    print xs[1].x;\n";
    assert_output("swap", &main_of(P, body), &[2, 1, 4, 3]);
}

#[test]
fn unannotated_let_copies() {
    let body =
        "    let p = P(1, 2);\n    let q = p;\n    q.x = 5;\n    print p.x;\n    print q.x;\n";
    assert_output("untyped", &main_of(P, body), &[1, 5]);
}

// Every shape through let, assignment, parameter, return and INOUT.

struct Shape {
    name: &'static str,
    decls: &'static str,
    ty: &'static str,
    a: &'static str,
    b: &'static str,
    mutate: &'static str,
    /// Writes the source of a `let` or assignment; empty means `mutate`.
    after_move: &'static str,
    /// Makes the local `c` from parameter `v`; empty means a plain copy.
    copy: &'static str,
    /// False for affine arrays, which the gate rejects by value.
    by_value: bool,
    /// Prints the value held by `VAR`.
    read: &'static str,
    a_out: &'static [i64],
    b_out: &'static [i64],
}

fn assert_shape(shape: &Shape) {
    let Shape { ty, a, b, .. } = shape;
    let read = |var: &str| shape.read.replace("VAR", var);
    let mutate = shape.mutate.replace("VAR", "v");
    let after_move = match shape.after_move {
        "" => mutate.clone(),
        text => text.replace("VAR", "v"),
    };
    let cases = [
        (
            "let",
            String::new(),
            format!("    let v: {ty} = {a};\n    let w: {ty} = v;\n    {after_move}\n    noise();\n{}", read("w")),
            shape.a_out,
        ),
        (
            "assign",
            String::new(),
            format!("    let v: {ty} = {a};\n    let w: {ty} = {b};\n    w = v;\n    {after_move}\n    noise();\n{}", read("w")),
            shape.a_out,
        ),
        (
            "parameter",
            format!("function take(v: {ty}) begin\n    {mutate}\nend\n"),
            format!("    let v: {ty} = {a};\n    take(v);\n    noise();\n{}", read("v")),
            shape.a_out,
        ),
        (
            "return",
            format!("function make() -> {ty} begin\n    let r: {ty} = {a};\n    return r;\nend\n"),
            format!("    let w: {ty} = make();\n    noise();\n{}", read("w")),
            shape.a_out,
        ),
        (
            "inout",
            format!("function set(INOUT q: {ty}) begin\n    let n: {ty} = {b};\n    q = n;\nend\n"),
            format!("    let v: {ty} = {a};\n    set(v);\n    noise();\n{}", read("v")),
            shape.b_out,
        ),
    ];
    let copy = match shape.copy {
        "" => format!("let c: {ty} = v;"),
        text => text.to_string(),
    };
    let write_copy = shape.mutate.replace("VAR", "c");
    let mut failed = Vec::new();
    for (path, function, body, expected) in cases {
        if !shape.by_value && matches!(path, "parameter" | "return") {
            let source = with_noise(&format!("{}{function}", shape.decls), &body);
            assert_rejected(
                &format!("{}_{path}", shape.name),
                &source,
                "UnsupportedConstruct",
            );
            continue;
        }
        let name = format!("{}_{path}", shape.name);
        let mut source = with_noise(&format!("{}{function}", shape.decls), &body);
        if path == "parameter" {
            assert_rejected(&format!("{name}_write"), &source, "LDX-0199");
            source = source.replace(
                &format!("begin\n    {mutate}\nend\n"),
                &format!("begin\n    {copy}\n    {write_copy}\nend\n"),
            );
        }
        if std::panic::catch_unwind(|| assert_output(&name, &source, expected)).is_err() {
            failed.push(path);
        }
    }
    assert!(failed.is_empty(), "{}: failed paths {failed:?}", shape.name);
}

#[test]
fn nested_struct_through_every_path() {
    assert_shape(&Shape {
        name: "nested",
        decls: NESTED,
        ty: "O",
        a: "O(P(1, 2), 3)",
        b: "O(P(4, 5), 6)",
        mutate: "VAR.p.x = 50;",
        after_move: "",
        copy: "",
        by_value: true,
        read: "    print VAR.p.x;\n    print VAR.n;\n",
        a_out: &[1, 3],
        b_out: &[4, 6],
    });
}

#[test]
fn struct_with_text_through_every_path() {
    assert_shape(&Shape {
        name: "text",
        decls: "struct T begin\n    n: I64;\n    s: STR[8];\nend\n",
        ty: "T",
        a: "T(1, \"a\")",
        b: "T(2, \"bb\")",
        mutate: "VAR.n = 50;\n    VAR.s = \"qqqq\";",
        after_move: "VAR = T(50, \"qqqqqq\");",
        copy: "let s: STR[8] = \"\";\n    text_copy(s, v.s);\n    let c: T = T(v.n, s);",
        by_value: true,
        read: "    print VAR.n;\n    print text_len(VAR.s);\n",
        a_out: &[1, 1],
        b_out: &[2, 2],
    });
}

#[test]
fn struct_with_an_array_through_every_path() {
    assert_shape(&Shape {
        name: "with_array",
        decls: "struct H begin\n    n: I64;\n    a: [I64; 2];\nend\nfunction pair(x: I64) -> [I64; 2] begin\n    let r: [I64; 2] = [x, x];\n    return r;\nend\n",
        ty: "H",
        a: "H(1, pair(2))",
        b: "H(3, pair(4))",
        mutate: "VAR.n = 50;",
        after_move: "",
        copy: "",
        by_value: true,
        read: "    print VAR.n;\n    let e: [I64; 2] = VAR.a;\n    print e[1];\n",
        a_out: &[1, 2],
        b_out: &[3, 4],
    });
}

#[test]
fn array_of_structs_with_text_through_every_path() {
    assert_shape(&Shape {
        name: "text_array",
        decls: "struct T begin\n    n: I64;\n    s: STR[8];\nend\n",
        ty: "[T; 2]",
        a: "[T(1, \"a\"), T(2, \"bb\")]",
        b: "[T(3, \"ccc\"), T(4, \"dddd\")]",
        mutate: "let m: T = T(50, \"qqqqqq\");\n    VAR[0] = m;",
        after_move: "let n: [T; 2] = [T(50, \"qqqqqq\"), T(60, \"rrrrrr\")];\n    VAR = n;",
        copy: "",
        by_value: false,
        read: "    print VAR[0].n;\n    print text_len(VAR[1].s);\n",
        a_out: &[1, 2],
        b_out: &[3, 4],
    });
}

#[test]
fn option_inside_option_through_every_path() {
    assert_shape(&Shape {
        name: "option_option",
        decls: "",
        ty: "Option<Option<U64>>",
        a: "Some(Some(1))",
        b: "Some(Some(2))",
        mutate: "VAR = None;",
        after_move: "",
        copy: "",
        by_value: true,
        read: "    match VAR begin\n        Some(i) => begin\n            match i begin\n                Some(j) => begin print j; end,\n                None => begin print 98; end\n            end\n        end,\n        None => begin print 99; end\n    end\n",
        a_out: &[1],
        b_out: &[2],
    });
}

#[test]
fn array_field_of_structs_is_copied() {
    let decls = format!("{P}struct H begin\n    ps: [P; 2];\nend\n");
    let body = "    let a: [P; 2] = [P(1, 1), P(2, 2)];\n    let h: H = H(a);\n    a[0] = P(9, 9);\n    let b: [P; 2] = h.ps;\n    b[1] = P(9, 9);\n    let d: [P; 2] = h.ps;\n    print d[0].x;\n    print d[1].x;\n";
    assert_output("array_field", &main_of(&decls, body), &[1, 2]);
}

// Size and loop bounds.

#[test]
fn large_array_of_nested_structs() {
    let decls = format!("{NESTED}function f(a: [O; 64]) -> [O; 64] begin\n    let c: [O; 64] = a;\n    c[63] = O(P(500, 0), 0);\n    return c;\nend\n");
    let elements: Vec<String> = (0..64).map(|i| format!("O(P({i}, 0), {i})")).collect();
    let body = format!(
        "    let a: [O; 64] = [{}];\n    let b: [O; 64] = f(a);\n    noise();\n    print a[63].p.x;\n    print b[63].p.x;\n    print b[62].n;\n",
        elements.join(", ")
    );
    assert_output("large", &with_noise(&decls, &body), &[63, 500, 62]);
}

#[test]
fn large_array_parameter_write_is_rejected() {
    let decls =
        format!("{NESTED}function f(a: [O; 64]) begin\n    a[63] = O(P(500, 0), 0);\nend\n");
    assert_rejected("large_write", &main_of(&decls, ""), "LDX-0199");
}

#[test]
fn struct_copies_in_a_long_loop_do_not_grow_the_stack() {
    let body = "    let n: I64 = 0;\n    let i: I64 = 0;\n    let keep: O = O(P(0, 0), 0);\n    while i < 3000000 begin\n        let o: O = O(P(i, 1), i);\n        let d: O = o;\n        keep = d;\n        n = n + keep.p.y;\n        i = i + 1;\n    end\n    print n;\n    print keep.p.x;\n";
    assert_output("long_loop", &main_of(NESTED, body), &[3_000_000, 2_999_999]);
}

// Unchanged boundaries: these pass before and after the fix.

fn logicodex(args: &[&str], path: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_STD", concat!(env!("CARGO_MANIFEST_DIR"), "/lib"))
        .args(args)
        .arg(path)
        .output()
        .expect("run logicodex")
}

fn assert_rejected(name: &str, source: &str, needle: &str) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile", "--profile", "actor"], &path);
    let _ = fs::remove_dir_all(&dir);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        ldx::categories(&String::from_utf8_lossy(&output.stderr))
    );
    assert!(!output.status.success(), "{name}: compiled");
    assert!(text.contains(needle), "{name}: no `{needle}`\n{text}");
}

#[test]
fn channels_and_spawn_reject_struct_and_array_values() {
    let values = [("struct", "P(1, 2)", "P"), ("array", "[1, 2]", "[I64; 2]")];
    for (label, value, ty) in values {
        let send = format!(
            "    let ch = Channel::baru(1);\n    let v: {ty} = {value};\n    ch.send(v);\n"
        );
        assert_rejected(&format!("send_{label}"), &main_of(P, &send), "channel send");
        let decls = format!("{P}actor W(v: {ty}) begin\nend\n");
        let spawn = format!("    let v: {ty} = {value};\n    spawn W(v);\n    join W;\n");
        assert_rejected(
            &format!("spawn_{label}"),
            &main_of(&decls, &spawn),
            "actor capture",
        );
    }
}

#[test]
fn extern_functions_reject_struct_values() {
    for (label, signature) in [("param", "f(p: P) -> I64"), ("return", "f(a: I64) -> P")] {
        let source = format!("{}extern \"C\" fn {signature};\n", main_of(P, ""));
        assert_rejected(label, &source, "FfiBoundaryViolation");
    }
}

#[test]
fn raylib_type_names_stay_reserved() {
    for name in ["Color", "Vector2", "Rectangle"] {
        let decls = format!("struct {name} begin\n    x: I64;\nend\n");
        assert_rejected(name, &main_of(&decls, ""), "DuplicateDefinition");
        let body = format!("    let v = {name}(1, 2);\n");
        assert_rejected(name, &main_of("", &body), "UnknownFunction");
    }
}

// Q26B2-4: explicit copy loops only, on every target.

/// Every copy point, without I/O so that it builds freestanding.
const SCAN: &str = "struct P begin\n    x: I64;\n    y: I64;\nend\nstruct T begin\n    n: I64;\n    s: STR[8];\nend\nstruct H begin\n    p: P;\n    a: [I64; 4];\n    ps: [P; 4];\nend\nfunction quad() -> [P; 4] begin\n    let r: [P; 4] = [P(1, 1), P(2, 2), P(3, 3), P(4, 4)];\n    return r;\nend\nfunction bump(INOUT h: H) -> I64 begin\n    h.p = P(9, 9);\n    return 0;\nend\nfunction take(h: H, k: I64) -> H begin\n    return h;\nend\nfunction main() -> I64 begin\n    let n: [I64; 4] = [1, 2, 3, 4];\n    let ps: [P; 4] = quad();\n    let h: H = H(P(1, 2), n, ps);\n    let g: H = h;\n    g = take(h, bump(h));\n    let hs: [H; 2] = [h, g];\n    hs[1] = hs[0];\n    let back: [H; 2] = hs;\n    let inner: [P; 4] = g.ps;\n    let t: T = T(1, \"ab\");\n    let u: T = t;\n    let o: Option<Option<U64>> = Some(Some(1));\n    let d: Option<Option<U64>> = o;\n    return back[1].p.x + inner[0].x;\nend\n";

fn assert_explicit_copies(label: &str, ir: &str) {
    for needle in ["memcpy", "memmove", "memset", "malloc"] {
        assert!(!ir.contains(needle), "{label}: IR contains {needle}\n{ir}");
    }
    for line in ir.lines() {
        let aggregate = ["= load {", "= load [", "= load %", "store {", "store ["];
        assert!(
            !aggregate.iter().any(|n| line.contains(n)),
            "{label}: whole-aggregate move: {line}"
        );
    }
}

fn build(name: &str, args: &[&str], file: &str) -> PathBuf {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, SCAN).expect("write source");
    let output = logicodex(args, &path);
    assert!(
        output.status.success(),
        "{name}: {}{}",
        String::from_utf8_lossy(&output.stdout),
        ldx::categories(&String::from_utf8_lossy(&output.stderr))
    );
    dir.join(file)
}

#[test]
fn ir_uses_explicit_copies_on_every_target() {
    for target in ["native", "freestanding", "wasm"] {
        let ll = build(
            &format!("ir_{target}"),
            &["compile", "--emit-ir", "--target", target],
            "main.ll",
        );
        let ir = fs::read_to_string(&ll).expect("read IR");
        assert_explicit_copies(target, &ir);
    }
}

#[test]
fn objects_gain_no_memory_helper_symbols() {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    for target in ["native", "freestanding"] {
        let dir = scratch(&format!("nm_{target}"));
        let path = dir.join("main.ldx");
        fs::write(&path, SCAN).expect("write source");
        let object = dir.join("main.o");
        let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .args(["compile", "--object-only", "--target", target, "-o"])
            .arg(&object)
            .arg(&path)
            .output()
            .expect("run logicodex");
        assert!(
            output.status.success(),
            "{target}: {}",
            ldx::categories(&String::from_utf8_lossy(&output.stderr))
        );
        let nm = Command::new("nm")
            .arg("-u")
            .arg(&object)
            .output()
            .expect("run nm");
        assert!(nm.status.success());
        let symbols = String::from_utf8_lossy(&nm.stdout);
        if target == "freestanding" {
            assert_eq!(symbols.trim(), "", "freestanding nm -u must be empty");
        }
        for helper in ["memcpy", "memmove", "memset", "malloc"] {
            assert!(!symbols.contains(helper), "{target}: {symbols}");
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
