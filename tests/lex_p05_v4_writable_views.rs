//! LEX-BC P0-5 card V4 (`OD-LEX-BC-P05-01`): writable `UBAH []T` views, parts,
//! `replace`, `swap` and overlap, in English and Malay. RED checkpoint: these
//! tests describe the V4 contract and fail until the card is implemented.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const LANGS: [bool; 2] = [false, true];

/// The Malay twin of an English program. Text literals are left alone.
fn malay(source: &str) -> String {
    fn word(word: &str) -> &str {
        match word {
            "function" | "fn" => "FUNGSI",
            "begin" => "MULA",
            "end" => "TAMAT",
            "return" => "PULANG",
            "let" => "BINA",
            "print" => "PAPAR",
            "if" => "JIKA",
            "else" => "MELAINKAN",
            "for" => "UNTUK",
            "in" => "DALAM",
            "struct" => "BENTUK",
            "enum" => "PILIHAN",
            "match" => "PADAN",
            "import" => "GUNA",
            "public" => "AWAM",
            "const" => "TETAP",
            "extern" => "LUAR",
            "INOUT" => "UBAH",
            "replace" => "ganti",
            "swap" => "tukar",
            "SINK" => "AMBIL",
            "STR" => "TEKS",
            other => other,
        }
    }
    let mut out = String::new();
    let mut ident = String::new();
    let mut quoted = false;
    for c in source.chars().chain(std::iter::once('\0')) {
        if !quoted && (c.is_ascii_alphanumeric() || c == '_') {
            ident.push(c);
            continue;
        }
        out.push_str(word(&ident));
        ident.clear();
        quoted ^= c == '"';
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

#[derive(Debug, PartialEq)]
enum Outcome {
    /// (code, message) pairs of a rejected program.
    Rejected(Vec<(String, String)>),
    Ran {
        stdout: String,
        stderr: String,
        exit: Option<i32>,
    },
}

/// Compile `main` (and `lib.ldx` when given) and run it if it was accepted.
/// `@DIR@` in a program is the scratch folder of this run.
fn outcome(case: &str, lib: Option<&str>, main: &str, ms: bool) -> Outcome {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "ldx_p05v4_{case}_{ms}_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    let write = |name: &str, source: &str| {
        let source = if ms {
            malay(source)
        } else {
            source.to_string()
        };
        let source = source.replace("@DIR@", dir.to_str().expect("utf-8 path"));
        std::fs::write(dir.join(name), source).expect("write program");
    };
    if let Some(lib) = lib {
        write("lib.ldx", lib);
    }
    write("main.ldx", main);
    let out = dir.join("main");
    let compiled = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", if ms { "ms" } else { "en" })
        .args(["compile", "--grant", "storage.read,storage.write"])
        .arg(dir.join("main.ldx"))
        .arg("-o")
        .arg(&out)
        .output()
        .expect("run compiler");
    let result = if compiled.status.success() {
        let ran = Command::new(&out).output().expect("run program");
        Outcome::Ran {
            stdout: String::from_utf8_lossy(&ran.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&ran.stderr).trim().to_string(),
            exit: ran.status.code(),
        }
    } else {
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        let mut found = Vec::new();
        let mut lines = stderr.lines();
        while let Some(line) = lines.next() {
            if let Some(code) = line.strip_prefix("code: ") {
                let message = lines
                    .by_ref()
                    .find(|l| l.starts_with("Error: ") || l.starts_with("Ralat: "))
                    .unwrap_or("");
                found.push((code.to_string(), message.to_string()));
            }
        }
        Outcome::Rejected(found)
    };
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn ran(stdout: &str) -> Outcome {
    Outcome::Ran {
        stdout: stdout.to_string(),
        stderr: String::new(),
        exit: Some(0),
    }
}

fn failed(stdout: &str, id: u32) -> Outcome {
    Outcome::Ran {
        stdout: stdout.to_string(),
        stderr: format!("logicodex-rt:{id}"),
        exit: Some(70),
    }
}

fn codes(found: &Outcome) -> Vec<&str> {
    match found {
        Outcome::Rejected(list) => list.iter().map(|(code, _)| code.as_str()).collect(),
        Outcome::Ran { .. } => Vec::new(),
    }
}

type Case<'a> = (&'a str, Option<&'a str>, String, Outcome);

/// Run every case in both languages and report all failures together.
fn check(cases: &[Case]) {
    let mut wrong = Vec::new();
    for (case, lib, main, want) in cases {
        for ms in LANGS {
            let found = outcome(case, *lib, main, ms);
            if found != *want {
                wrong.push(format!(
                    "{case}, Malay {ms}:\n  want {want:?}\n  got  {found:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Every program must be rejected with exactly these codes.
fn rejects(cases: &[(&str, Option<&str>, String)], want: &[&str]) {
    let mut wrong = Vec::new();
    for (case, lib, main) in cases {
        for ms in LANGS {
            let found = outcome(case, *lib, main, ms);
            if codes(&found) != want {
                wrong.push(format!("{case}, Malay {ms}: want {want:?}, got {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Every program must be rejected, each diagnostic being exactly this code.
fn rejects_code(cases: &[(&str, Option<&str>, String)], want: &str) {
    let mut wrong = Vec::new();
    for (case, lib, main) in cases {
        for ms in LANGS {
            let found = outcome(case, *lib, main, ms);
            let list = codes(&found);
            if list.is_empty() || list.iter().any(|c| *c != want) {
                wrong.push(format!("{case}, Malay {ms}: want {want}, got {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

fn lines(values: &[i64]) -> String {
    values.iter().map(|v| format!("{v}\n")).collect()
}

const LIB: &str = "\
function fill(INOUT xs: []I64, v: I64) -> I64 begin
    for i in 0..<array_len(xs) begin xs[i] = v; end
    return 0;
end
function show(v: []I64) -> I64 begin
    for i in 0..<array_len(v) begin print v[i]; end
    return 0;
end
";

fn lib_program(body: &str) -> String {
    format!("{LIB}{body}\n")
}

// Writing through a view ------------------------------------------------------

#[test]
fn a_whole_local_is_writable() {
    let body = "let a: [I64; 4] = [1, 2, 3, 4]; let z = fill(a, 9); let y = show(a);";
    check(&[("whole", None, lib_program(body), ran(&lines(&[9, 9, 9, 9])))]);
}

#[test]
fn a_part_of_a_local_changes_only_the_part() {
    let body = "let a: [I64; 4] = [1, 2, 3, 4]; let z = fill(a[1..<3], 9); let y = show(a);";
    check(&[("part", None, lib_program(body), ran(&lines(&[1, 9, 9, 4])))]);
}

#[test]
fn a_field_is_writable_whole_and_as_a_part() {
    let body = "\
struct R begin xs: [I64; 4]; ys: [I64; 2]; end
let a: [I64; 4] = [1, 2, 3, 4];
let b: [I64; 2] = [10, 20];
let r: R = R(a, b);
let z = fill(r.xs[1..<3], 7);
let y = fill(r.ys, 5);
let w = show(r.xs);
let v = show(r.ys);";
    check(&[(
        "field",
        None,
        lib_program(body),
        ran(&lines(&[1, 7, 7, 4, 5, 5])),
    )]);
}

#[test]
fn a_nested_array_element_is_writable_whole_and_as_a_part() {
    let body = "\
struct R begin xs: [I64; 4]; end
let a: [I64; 4] = [1, 2, 3, 4];
let g: [[I64; 4]; 2] = [[1, 2, 3, 4], [5, 6, 7, 8]];
let rs: [R; 2] = [R(a), R(a)];
let z = fill(g[1], 8);
let y = fill(g[0][1..<3], 6);
let x = fill(rs[1].xs[0..<2], 4);
let w = show(g[0]); let v = show(g[1]); let u = show(rs[0].xs); let t = show(rs[1].xs);";
    check(&[(
        "nested",
        None,
        lib_program(body),
        ran(&lines(&[1, 6, 6, 4, 8, 8, 8, 8, 1, 2, 3, 4, 4, 4, 3, 4])),
    )]);
}

#[test]
fn a_writable_view_is_passed_on_whole_and_as_a_part() {
    let body = "\
function inner(INOUT xs: []I64) -> I64 begin let z = fill(xs[1..<3], 2); return 0; end
function outer(INOUT xs: []I64) -> I64 begin
    let z = fill(xs, 1); let y = inner(xs); let w = show(xs);
    return 0;
end
let a: [I64; 5] = [0; 5];
let p = outer(a);
let q = outer(a[1..<4]);
let r = show(a);";
    check(&[(
        "forward",
        None,
        lib_program(body),
        ran(&lines(&[1, 2, 2, 1, 1, 1, 2, 2, 1, 1, 2, 2, 1])),
    )]);
}

#[test]
fn an_imported_module_takes_writable_views() {
    const LIB: &str = "\
public function fill(INOUT xs: []I64, v: I64) -> I64 begin
    for i in 0..<array_len(xs) begin xs[i] = v; end
    return 0;
end
public function put<T>(INOUT xs: []T, v: T) -> I64 begin xs[0] = v; return 0; end
";
    let main = "\
import lib;
let a: [I64; 4] = [1, 2, 3, 4];
let z = lib.fill(a[1..<3], 9);
let y = lib.put(a[2..<4], 5);
for i in 0..<4 begin print a[i]; end
";
    check(&[(
        "imported",
        Some(LIB),
        main.to_string(),
        ran(&lines(&[1, 9, 5, 4])),
    )]);
}

#[test]
fn generic_functions_take_writable_views() {
    let main = "\
function put<T>(INOUT xs: []T, v: T) -> I64 begin xs[array_len(xs) - 1] = v; return 0; end
let a: [I64; 3] = [1, 2, 3];
let b: [Bool; 2] = [false, false];
let z = put(a[0..<2], 7);
let y = put(b, true);
print a[0]; print a[1]; print a[2]; print b[0]; print b[1];
";
    check(&[("generic", None, main.to_string(), ran("1\n7\n3\n0\n1\n"))]);
}

// Elements inside a view ------------------------------------------------------

const NAMES: &str = "\
struct Name begin k: I64; text: STR[8]; end
function work(INOUT xs: []Name) -> I64 begin
    xs[0].k = 7;
    xs[1].k += 5;
    let old: Name = replace(xs[0], Name(9, \"zz\"));
    print old.text;
    swap(xs[0], xs[2]);
    return 0;
end
function dump(xs: []Name) -> I64 begin
    for i in 0..<array_len(xs) begin print xs[i].text; print xs[i].k; end
    return 0;
end
";

#[test]
fn writes_replace_and_swap_work_through_a_view() {
    let whole = format!(
        "{NAMES}let a: [Name; 3] = [Name(1, \"aa\"), Name(2, \"bb\"), Name(3, \"cc\")];\n\
         let z = work(a);\nlet y = dump(a);\n"
    );
    let part = format!(
        "{NAMES}let a: [Name; 4] = [Name(1, \"aa\"), Name(2, \"bb\"), Name(3, \"cc\"), Name(4, \"dd\")];\n\
         let z = work(a[1..<4]);\nlet y = dump(a);\n"
    );
    check(&[
        ("names_whole", None, whole, ran("aa\ncc\n3\nbb\n7\nzz\n9\n")),
        (
            "names_part",
            None,
            part,
            ran("bb\naa\n1\ndd\n4\ncc\n8\nzz\n9\n"),
        ),
    ]);
}

#[test]
fn compound_assignment_and_element_writes_work_through_a_view() {
    let main = "\
function f(INOUT xs: []I64) -> I64 begin
    xs[0] += 10; xs[1] -= 1; xs[2] *= 3; xs[array_len(xs) - 1] = xs[0] + xs[1];
    return 0;
end
let a: [I64; 5] = [1, 2, 3, 4, 5];
let z = f(a[1..<5]);
let y = show(a);
";
    check(&[(
        "compound",
        None,
        lib_program(main),
        ran(&lines(&[1, 12, 2, 12, 14])),
    )]);
}

#[test]
fn a_view_cannot_be_changed_when_it_is_only_read() {
    let mut cases = Vec::new();
    for (case, body) in [
        ("assign", "xs[0] = 1;"),
        ("compound", "xs[0] += 1;"),
        ("swap", "swap(xs[0], xs[1]);"),
        ("replace", "let o: I64 = replace(xs[0], 5);"),
    ] {
        cases.push((
            case,
            None,
            format!(
                "function w(xs: []I64) -> I64 begin {body} return 0; end\n\
                 let a: [I64; 4] = [1, 2, 3, 4];\nlet z = w(a);\n"
            ),
        ));
    }
    cases.push((
        "field",
        None,
        "struct Name begin k: I64; end\n\
         function w(xs: []Name) -> I64 begin xs[0].k = 1; return 0; end\n\
         let a: [Name; 1] = [Name(1)];\nlet z = w(a);\n"
            .to_string(),
    ));
    rejects_code(&cases, "LDX-0235");
}

#[test]
fn a_read_view_cannot_be_passed_where_a_writable_view_is_needed() {
    let cases = [
        (
            "whole",
            None,
            lib_program("function w(xs: []I64) -> I64 begin return fill(xs, 1); end\nlet a: [I64; 2] = [1, 2];\nlet z = w(a);"),
        ),
        (
            "part",
            None,
            lib_program("function w(xs: []I64) -> I64 begin return fill(xs[0..<1], 1); end\nlet a: [I64; 2] = [1, 2];\nlet z = w(a);"),
        ),
    ];
    rejects_code(&cases, "LDX-0235");
}

#[test]
fn a_read_only_parameter_cannot_become_a_writable_view() {
    let cases = [
        (
            "whole",
            None,
            lib_program("function w(p: [I64; 4]) -> I64 begin return fill(p, 1); end\nlet a: [I64; 4] = [1, 2, 3, 4];\nlet z = w(a);"),
        ),
        (
            "part",
            None,
            lib_program("function w(p: [I64; 4]) -> I64 begin return fill(p[1..<3], 1); end\nlet a: [I64; 4] = [1, 2, 3, 4];\nlet z = w(a);"),
        ),
        (
            "field",
            None,
            lib_program("struct R begin xs: [I64; 4]; end\nfunction w(p: R) -> I64 begin return fill(p.xs, 1); end\nlet a: [I64; 4] = [1, 2, 3, 4];\nlet r: R = R(a);\nlet z = w(r);"),
        ),
    ];
    rejects_code(&cases, "LDX-0199");
}

#[test]
fn a_call_result_cannot_be_a_writable_view() {
    let cases = [(
        "result",
        None,
        lib_program(
            "function mk() -> [I64; 4] begin let a: [I64; 4] = [1, 2, 3, 4]; return a; end\n\
             let z = fill(mk(), 1);",
        ),
    )];
    rejects_code(&cases, "LDX-0234");
}

#[test]
fn a_fixed_inout_array_still_needs_a_whole_local() {
    let pre = "\
struct R begin xs: [I64; 4]; end
function g(INOUT a: [I64; 4]) -> I64 begin a[0] = 1; return 0; end
let a: [I64; 4] = [1, 2, 3, 4];
let r: R = R(a);
let gg: [[I64; 4]; 2] = [a, a];
";
    let cases = [
        ("field", None, format!("{pre}let z = g(r.xs);\n")),
        ("element", None, format!("{pre}let z = g(gg[1]);\n")),
    ];
    rejects_code(&cases, "LDX-0075");
}

#[test]
fn an_owned_element_cannot_be_taken_out_of_a_writable_view() {
    let pre = "struct Name begin k: I64; text: STR[8]; end\n";
    let cases = [
        (
            "let",
            None,
            format!(
                "{pre}function w(INOUT xs: []Name) -> I64 begin let n = xs[0]; return n.k; end\n\
                 let a: [Name; 2] = [Name(1, \"a\"), Name(2, \"b\")];\nlet z = w(a);\n"
            ),
        ),
        (
            "replace_with_element",
            None,
            format!(
                "{pre}function w(INOUT xs: []Name) -> I64 begin let o: Name = replace(xs[0], xs[1]); return 0; end\n\
                 let a: [Name; 2] = [Name(1, \"a\"), Name(2, \"b\")];\nlet z = w(a);\n"
            ),
        ),
    ];
    rejects_code(&cases, "LDX-0085");
}

#[test]
fn text_views_are_writable_and_sink_views_stay_forbidden() {
    check(&[(
        "inout_text",
        None,
        "function f(INOUT t: STR[]) -> I64 begin text_clear(t); return 0; end\n\
         let s: STR[8] = \"ab\";\nlet z = f(s);\nprint text_len(s);\n"
            .to_string(),
        ran("0\n"),
    )]);
    let cases = [
        (
            "sink_array",
            None,
            "function f(SINK xs: []I64) -> I64 begin return 0; end\n\
             let a: [I64; 2] = [1, 2];\nlet z = f(a);\n"
                .to_string(),
        ),
        (
            "sink_text",
            None,
            "function f(SINK t: STR[]) -> I64 begin return 0; end\n\
             let s: STR[8] = \"ab\";\nlet z = f(s);\n"
                .to_string(),
        ),
    ];
    // A `SINK` view has no form.
    rejects_code(&cases, "LDX-0115");
}

/// `xs = ys` would let `xs` write where the caller gave `ys` only for reading.
#[test]
fn a_writable_view_cannot_be_replaced_as_a_whole() {
    const PRE: &str = "\
struct K begin t: STR[8]; end
";
    let mut wrong = Vec::new();
    for (case, body) in [
        ("read", "function f(INOUT xs: []I64, ys: []I64) -> I64 begin xs = ys; xs[0] = 9; return 1; end"),
        ("write", "function f(INOUT xs: []I64, INOUT ys: []I64) -> I64 begin xs = ys; return 1; end"),
        ("swap", "function f(INOUT xs: []I64, INOUT ys: []I64) -> I64 begin swap(xs, ys); return 1; end"),
        ("swap_read", "function f(INOUT xs: []I64, ys: []I64) -> I64 begin swap(xs, ys); return 1; end"),
        ("owned", "function f(INOUT xs: []K, ys: []K) -> I64 begin replace(xs, ys); return 1; end"),
        ("generic", "function f<T>(INOUT xs: []T, ys: []T) -> I64 begin xs = ys; return 1; end\nlet a: [I64; 1] = [1]; let b: [I64; 1] = [2]; print f(a, b);"),
    ] {
        for ms in LANGS {
            let text = if ms {
                "Parameter `xs` tidak boleh diganti seluruhnya; tulis elemennya, contohnya `xs[i]`"
            } else {
                "Parameter `xs` cannot be replaced as a whole; write its elements, for example `xs[i]`"
            };
            let found = outcome(case, None, &format!("{PRE}{body}\n"), ms);
            let ok = matches!(&found, Outcome::Rejected(list)
                if codes(&found) == ["LDX-0239"] && list[0].1.ends_with(text));
            if !ok {
                wrong.push(format!("{case}, Malay {ms}: {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

// Order and failed ranges -----------------------------------------------------

#[test]
fn bounds_run_left_to_right_before_the_writing_call() {
    let main = "\
function pick() -> I64 begin print \"pick\"; return 1; end
function lo() -> I64 begin print \"lo\"; return 1; end
function hi() -> I64 begin print \"hi\"; return 3; end
function next() -> I64 begin print \"next\"; return 100; end
function put(INOUT v: []I64, n: I64) -> I64 begin v[0] = n; v[1] = n; return 0; end
let g: [[I64; 4]; 2] = [[1, 2, 3, 4], [5, 6, 7, 8]];
let z = put(g[pick()][lo()..<hi()], next());
let w = show(g[0]); let y = show(g[1]);
";
    let want = format!(
        "pick\nlo\nhi\nnext\n{}",
        lines(&[1, 2, 3, 4, 5, 100, 100, 8])
    );
    check(&[("order", None, lib_program(main), ran(&want))]);
}

#[test]
fn a_failed_range_runs_no_body_but_earlier_arguments_ran() {
    let main = "\
function pre() -> I64 begin print \"pre\"; return 1; end
function noisy(INOUT xs: []I64, n: I64) -> I64 begin print \"body\"; xs[0] = n; return 0; end
let a: [I64; 4] = [1, 2, 3, 4];
let n = 9;
let z = noisy(a[0..<n], pre());
";
    check(&[(
        "failed_range",
        None,
        main.to_string(),
        failed("pre\n", 1001),
    )]);
}

#[test]
fn a_write_past_the_part_fails_and_the_part_before_it_is_written() {
    let main = "\
function oob(INOUT xs: []I64) -> I64 begin
    xs[1] = 50; print array_len(xs); xs[2] = 9; print \"after\";
    return 0;
end
let a: [I64; 4] = [1, 2, 3, 4];
let z = oob(a[1..<3]);
";
    check(&[("oob", None, main.to_string(), failed("2\n", 1001))]);
}

// Overlap (rule 3.4) ------------------------------------------------------------

const OVERLAP: &str = "\
struct R begin xs: [I64; 4]; ys: [I64; 4]; name: STR[8]; end
function ww(INOUT x: []I64, INOUT y: []I64) -> I64 begin x[0] = 1; y[0] = 2; return 0; end
function wr(INOUT x: []I64, y: []I64) -> I64 begin x[0] = 1; return y[0]; end
function rw(x: []I64, INOUT y: []I64) -> I64 begin y[0] = 1; return x[0]; end
function rr(x: []I64, y: []I64) -> I64 begin return x[0] + y[0]; end
function wt(INOUT x: []I64, t: STR[]) -> I64 begin x[0] = 1; return text_len(t); end
function tw(t: STR[], INOUT x: []I64) -> I64 begin x[0] = 1; return text_len(t); end
function wi(INOUT x: []I64, INOUT y: [I64; 4]) -> I64 begin x[0] = 1; y[1] = 2; return 0; end
function iw(INOUT y: [I64; 4], INOUT x: []I64) -> I64 begin x[0] = 1; y[1] = 2; return 0; end
function fx(INOUT x: []I64, n: I64) -> I64 begin x[0] = n; x[1] = n + 1; return 0; end
let a: [I64; 4] = [1, 2, 3, 4];
let b: [I64; 4] = [5, 6, 7, 8];
let g: [[I64; 4]; 2] = [a, b];
let r: R = R(a, b, \"abcd\");
let s: STR[8] = \"abcd\";
";

#[test]
fn every_overlap_pair_is_rejected_in_both_orders() {
    // Each pair is a call whose arguments share the root local named in the case.
    let calls = [
        // Whole, whole.
        ("ww_whole", "ww(a, a)"),
        ("wr_whole", "wr(a, a)"),
        ("rw_whole", "rw(a, a)"),
        // Parts that do not touch.
        ("ww_apart", "ww(a[0..<1], a[2..<3])"),
        ("wr_apart", "wr(a[0..<1], a[2..<3])"),
        ("rw_apart", "rw(a[0..<1], a[2..<3])"),
        // Parts that touch.
        ("ww_touch", "ww(a[0..<2], a[1..<3])"),
        ("wr_touch", "wr(a[0..<2], a[1..<3])"),
        ("rw_touch", "rw(a[0..<2], a[1..<3])"),
        // Whole and part, both orders.
        ("wr_whole_part", "wr(a, a[0..<1])"),
        ("wr_part_whole", "wr(a[0..<1], a)"),
        ("rw_whole_part", "rw(a, a[0..<1])"),
        ("rw_part_whole", "rw(a[0..<1], a)"),
        // Two fields of one struct.
        ("ww_fields", "ww(r.xs, r.ys)"),
        ("wr_fields", "wr(r.xs[0..<1], r.ys[0..<1])"),
        ("rw_fields", "rw(r.xs, r.ys)"),
        // Two rows of one array.
        ("ww_rows", "ww(g[0], g[1])"),
        ("wr_rows", "wr(g[0][0..<1], g[1][0..<1])"),
        // A writable view and a text of one root, both orders.
        ("wt_field", "wt(r.xs, r.name[0..<2])"),
        ("tw_field", "tw(r.name[0..<2], r.xs)"),
        ("wt_field_whole", "wt(r.xs, r.name)"),
        ("tw_field_whole", "tw(r.name, r.xs)"),
        // A writable view and an `INOUT` array, both orders (same-root address).
        ("wi_whole", "wi(a[0..<2], a)"),
        ("iw_whole", "iw(a, a[2..<4])"),
        ("wi_all", "wi(a, a)"),
        ("iw_all", "iw(a, a)"),
    ];
    let cases: Vec<_> = calls
        .iter()
        .map(|(case, call)| (*case, None, format!("{OVERLAP}let z = {call};\n")))
        .collect();
    rejects(&cases, &["LDX-0074"]);
}

#[test]
fn a_writable_view_parameter_is_a_root_for_overlap() {
    let calls = [
        ("ww_whole", "ww(xs, xs)"),
        ("ww_parts", "ww(xs[0..<1], xs[2..<3])"),
        ("wr_whole_part", "wr(xs, xs[0..<1])"),
        ("rw_part_whole", "rw(xs[0..<1], xs)"),
        ("wr_touch", "wr(xs[0..<2], xs[1..<3])"),
    ];
    let cases: Vec<_> = calls
        .iter()
        .map(|(case, call)| {
            (
                *case,
                None,
                format!(
                    "{OVERLAP}function u(INOUT xs: []I64, INOUT other: []I64) -> I64 begin return {call}; end\n\
                     let z = u(a, b);\n"
                ),
            )
        })
        .collect();
    rejects(&cases, &["LDX-0074"]);
}

#[test]
fn views_that_do_not_share_a_root_or_only_copy_out_are_valid() {
    let body = |code: &str| format!("{OVERLAP}{code}\n");
    check(&[
        // Several read views of one root.
        (
            "read_read",
            None,
            body("print rr(a[0..<2], a[2..<4]); print rr(a, a);"),
            ran("4\n2\n"),
        ),
        ("read_fields", None, body("print rr(r.xs, r.ys);"), ran("6\n")),
        // Different roots.
        (
            "two_roots",
            None,
            body("let z = ww(a, b); print a[0]; print b[0];"),
            ran("1\n2\n"),
        ),
        (
            "write_and_text_of_other_root",
            None,
            body("print wt(a, s[0..<2]); print a[0];"),
            ran("2\n1\n"),
        ),
        // A value copied out first is not a conflict.
        (
            "copied_element",
            None,
            body("let z = fx(a[1..<3], a[0]); print a[0]; print a[1]; print a[2]; print a[3];"),
            ran(&lines(&[1, 1, 2, 4])),
        ),
        (
            "copied_length",
            None,
            body("let z = fx(a[1..<3], array_len(a)); print a[0]; print a[1]; print a[2]; print a[3];"),
            ran(&lines(&[1, 4, 5, 4])),
        ),
        (
            "copied_text_length",
            None,
            body("let z = fx(r.xs[0..<2], text_len(r.name)); print r.xs[0]; print r.xs[1]; print r.xs[2]; print r.xs[3];"),
            ran(&lines(&[4, 5, 3, 4])),
        ),
        // A parameter view next to another root.
        (
            "view_parameter_and_other_root",
            None,
            body(
                "function u(INOUT xs: []I64, INOUT other: []I64) -> I64 begin return ww(xs, other); end\n\
                 let z = u(a[0..<2], b[1..<3]); print a[0]; print b[1];",
            ),
            ran("1\n2\n"),
        ),
    ]);
}

// Ownership --------------------------------------------------------------------

const OWNED: &str = "\
struct H begin tag: STR[8]; xs: [I64; 4]; end
function eat(SINK h: H) -> I64 begin return 1; end
function two(INOUT xs: []I64, n: I64) -> I64 begin xs[0] = n; return xs[0]; end
function add(a: I64, b: I64) -> I64 begin return a + b; end
function gfill<T>(INOUT xs: []T, v: T) -> I64 begin xs[0] = v; return 0; end
let g: [I64; 4] = [1, 2, 3, 4];
let h: H = H(\"h\", g);
let c = true;
";

fn owned_rejects(cases: &[(&str, &str)], code: &str) {
    let cases: Vec<_> = cases
        .iter()
        .map(|(case, body)| (*case, None, format!("{OWNED}{body}\n")))
        .collect();
    rejects_code(&cases, code);
}

#[test]
fn a_writing_call_before_a_move_of_its_root_is_valid() {
    check(&[
        (
            "write_then_eat",
            None,
            format!("{OWNED}print add(two(h.xs[0..<2], 5), eat(h));\n"),
            ran("6\n"),
        ),
        (
            "sum_then_eat",
            None,
            format!("{OWNED}print two(h.xs[0..<2], 5) + eat(h);\n"),
            ran("6\n"),
        ),
    ]);
}

#[test]
fn a_move_before_or_inside_the_same_call_is_rejected() {
    owned_rejects(
        &[
            ("eat_then_write", "print eat(h) + two(h.xs[0..<2], 1);"),
            ("later_argument", "print two(h.xs[0..<2], eat(h));"),
            (
                "later_nested",
                "print two(h.xs[0..<2], two(h.xs[2..<4], 1) + eat(h));",
            ),
            (
                "moved_then_part",
                "print eat(h); print two(h.xs[0..<2], 1);",
            ),
            ("moved_then_whole", "print eat(h); print two(h.xs, 1);"),
        ],
        "LDX-0021",
    );
}

#[test]
fn a_move_on_some_paths_or_in_a_loop_is_rejected() {
    owned_rejects(
        &[
            ("branch", "if c begin print eat(h); end print two(h.xs, 1);"),
            (
                "branch_else",
                "if c begin print eat(h); end else begin print two(h.xs, 1); end print two(h.xs[0..<1], 1);",
            ),
            (
                "loop",
                "for i in 0..<2 begin print two(h.xs[0..<2], 1); print eat(h); end",
            ),
        ],
        "LDX-0020",
    );
}

#[test]
fn generic_and_imported_writes_keep_the_move_rules() {
    owned_rejects(
        &[
            ("generic_later", "print gfill(h.xs[0..<2], eat(h));"),
            ("generic_after", "print eat(h); print gfill(h.xs, 1);"),
        ],
        "LDX-0021",
    );
    const LIB: &str = "\
public function bump(INOUT xs: []I64) -> I64 begin xs[0] += 1; return xs[0]; end
";
    let main = format!("import lib;\n{OWNED}print eat(h); print lib.bump(h.xs[0..<2]);\n");
    rejects_code(&[("imported", Some(LIB), main)], "LDX-0021");
    let ok = format!("import lib;\n{OWNED}print lib.bump(h.xs[1..<3]) + eat(h);\n");
    check(&[("imported_ok", Some(LIB), ok, ran("4\n"))]);
}

#[test]
fn a_writing_view_forwarded_through_a_nested_call_keeps_the_move_rules() {
    owned_rejects(
        &[(
            "nested",
            "function inner(INOUT xs: []I64) -> I64 begin return two(xs[0..<1], eat_it()); end\n\
             function eat_it() -> I64 begin return 1; end\n\
             print eat(h); print inner(h.xs);",
        )],
        "LDX-0021",
    );
    check(&[(
        "nested_ok",
        None,
        format!(
            "{OWNED}function inner(INOUT xs: []I64) -> I64 begin return two(xs[0..<2], 8); end\n\
             print add(inner(h.xs[1..<4]), eat(h));\n"
        ),
        ran("9\n"),
    )]);
}

// Algorithms against independent models -----------------------------------------

const SORT: &str = "\
function sort<T>(INOUT xs: []T) -> I64 begin
    let n = array_len(xs);
    for p in 0..<n begin
        for i in 0..<n - 1 - p begin
            if xs[i] > xs[i + 1] begin swap(xs[i], xs[i + 1]); end
        end
    end
    return 0;
end
function qs(INOUT xs: []I64) -> I64 begin
    let n = array_len(xs);
    if n < 2 begin return 0; end
    let p = xs[n - 1];
    let s = 0;
    for i in 0..<n - 1 begin
        if xs[i] < p begin swap(xs[i], xs[s]); s += 1; end
    end
    swap(xs[s], xs[n - 1]);
    let l = qs(xs[0..<s]);
    let r = qs(xs[s + 1..<n]);
    return 0;
end
";

/// A small deterministic generator, so the cases need no extra crate.
fn next(seed: &mut u64) -> i64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*seed >> 33) % 21) as i64 - 10
}

/// Each case sorts `a[x..<y]` of random data and prints the whole array.
fn sort_cases(call: &str) -> (String, String) {
    let mut seed = 7u64;
    let mut program = String::from(SORT);
    let mut want = String::new();
    for case in 0..30usize {
        let len = case % 9;
        let mut data: Vec<i64> = (0..len).map(|_| next(&mut seed)).collect();
        let x = case % (len + 1);
        let y = x + (case * 5) % (len - x + 1);
        let items: String = data
            .iter()
            .map(|v| format!("{v}"))
            .collect::<Vec<_>>()
            .join(", ");
        let decl = if len == 0 {
            "let a: [I64; 0] = [];".to_string()
        } else {
            format!("let a: [I64; {len}] = [{}];", items.replace('-', "0 - "))
        };
        program.push_str(&format!(
            "function c{case}() -> I64 begin {decl} let z = {call}(a[{x}..<{y}]); for i in 0..<{len} begin print a[i]; end return 0; end\nlet r{case} = c{case}();\n"
        ));
        data[x..y].sort_unstable();
        want.push_str(&lines(&data));
    }
    (program, want)
}

#[test]
fn generic_sort_and_recursive_quicksort_agree_with_the_model() {
    let (generic, want) = sort_cases("sort");
    let (quick, _) = sort_cases("qs");
    check(&[
        ("sort_generic", None, generic, ran(&want)),
        ("sort_quick", None, quick, ran(&want)),
    ]);
}

#[test]
fn generic_sort_and_reverse_work_on_owned_structs() {
    let main = "\
struct Name begin k: I64; text: STR[8]; end
function by_key(INOUT xs: []Name) -> I64 begin
    let n = array_len(xs);
    for p in 0..<n begin
        for i in 0..<n - 1 - p begin
            if xs[i].k > xs[i + 1].k begin swap(xs[i], xs[i + 1]); end
        end
    end
    return 0;
end
function reverse<T>(INOUT xs: []T) -> I64 begin
    let n = array_len(xs);
    for i in 0..<n / 2 begin swap(xs[i], xs[n - 1 - i]); end
    return 0;
end
function dump(xs: []Name) -> I64 begin
    for i in 0..<array_len(xs) begin print xs[i].text; end
    return 0;
end
let a: [Name; 5] = [Name(5, \"e\"), Name(3, \"c\"), Name(4, \"d\"), Name(1, \"a\"), Name(2, \"b\")];
let z = by_key(a[0..<4]);
let y = dump(a);
let x = reverse(a[1..<5]);
let w = dump(a);
";
    check(&[(
        "owned_sort",
        None,
        main.to_string(),
        ran("a\nc\nd\ne\nb\na\nb\ne\nd\nc\n"),
    )]);
}

const SHAPES: &str = "\
function fill7(INOUT xs: []I64) -> I64 begin
    for i in 0..<array_len(xs) begin xs[i] = 77; end
    return 0;
end
function reverse(INOUT xs: []I64) -> I64 begin
    let n = array_len(xs);
    for i in 0..<n / 2 begin swap(xs[i], xs[n - 1 - i]); end
    return 0;
end
function rotate(INOUT xs: []I64) -> I64 begin
    let n = array_len(xs);
    if n < 2 begin return 0; end
    let first = xs[0];
    for i in 0..<n - 1 begin xs[i] = xs[i + 1]; end
    xs[n - 1] = first;
    return 0;
end
";

#[test]
fn fill_reverse_and_rotate_keep_everything_outside_the_part() {
    const LEN: usize = 8;
    let data: Vec<i64> = (0..LEN as i64).map(|i| i * 3 + 1).collect();
    let mut valid = Vec::new();
    for x in 0..=LEN {
        for y in x..=LEN {
            valid.push((x, y));
        }
    }
    let ops: [(&str, fn(&mut [i64])); 3] = [
        ("fill7", |s| s.iter_mut().for_each(|v| *v = 77)),
        ("reverse", |s| s.reverse()),
        ("rotate", |s| {
            if s.len() > 1 {
                s.rotate_left(1)
            }
        }),
    ];
    let mut cases = Vec::new();
    for (op, model) in ops {
        let calls: String = valid
            .iter()
            .enumerate()
            .map(|(i, (x, y))| format!("let z{i} = cut({x}, {y});\n"))
            .collect();
        let program = format!(
            "{SHAPES}function cut(x: I64, y: I64) -> I64 begin\n\
             let a: [I64; {LEN}] = [0; {LEN}];\n\
             for i in 0..<{LEN} begin a[i] = i * 3 + 1; end\n\
             let w = {op}(a[x..<y]);\n\
             for i in 0..<{LEN} begin print a[i]; end\n\
             return 0;\nend\n{calls}"
        );
        let want: String = valid
            .iter()
            .map(|&(x, y)| {
                let mut copy = data.clone();
                model(&mut copy[x..y]);
                lines(&copy)
            })
            .collect();
        cases.push((op, None, program, ran(&want)));
    }
    check(&cases);
}
