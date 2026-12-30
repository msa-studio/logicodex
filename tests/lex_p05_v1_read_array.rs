//! LEX-BC P0-5 card V1 (`OD-LEX-BC-P05-01`): read-only `[]T` parameters that
//! take a whole array. Codes and texts: `lex-p05-v1-diagnostics.md`.
//!
//! Positions with no V1 test because no program reaches them:
//! - explicit call type arguments (`id<[]I64>(x)`): a grammar error today;
//! - a function started with `spawn`: `SPAWN` names only actors, so LDX-0233
//!   on the actor parameter is the reachable form;
//! - an element of an array of owned `STR[N]`: rejected today (LDX-0097);
//! - a later argument that consumes a whole array of owned elements: it cannot
//!   be passed by value or `SINK` (LDX-0019), so the moved root is a struct.
//!
//! The call cost against by value and `INOUT` (decision section 5) is measured
//! later. Only the program shape is checked here.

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
            "for" => "UNTUK",
            "in" => "DALAM",
            "struct" => "BENTUK",
            "enum" => "PILIHAN",
            "match" => "PADAN",
            "import" => "GUNA",
            "public" => "AWAM",
            "const" => "TETAP",
            "extern" => "LUAR",
            "replace" => "ganti",
            "swap" => "tukar",
            "INOUT" => "UBAH",
            "SINK" => "AMBIL",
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
fn outcome(case: &str, lib: Option<&str>, main: &str, ms: bool) -> Outcome {
    // Two tests may use one case name, so the folder is unique per call.
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "ldx_p05v1_{case}_{ms}_{}_{}",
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
        std::fs::write(dir.join(name), source).expect("write program");
    };
    if let Some(lib) = lib {
        write("lib.ldx", lib);
    }
    write("main.ldx", main);
    let out = dir.join("main");
    let compiled = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", if ms { "ms" } else { "en" })
        .arg("compile")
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

fn codes(found: &Outcome) -> Vec<&str> {
    match found {
        Outcome::Rejected(list) => list.iter().map(|(code, _)| code.as_str()).collect(),
        Outcome::Ran { .. } => Vec::new(),
    }
}

/// Run every case in both languages and report all failures together.
fn check(cases: &[(&str, Option<&str>, String, Outcome)]) {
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

// Accepted arguments ----------------------------------------------------------

const TOTAL: &str = "\
function total(xs: []I64) -> I64 begin
    let t = 0;
    for i in 0..array_len(xs) begin t += xs[i]; end
    return t;
end
";

const HOLDERS: &str = "\
struct R begin xs: [I64; 2]; end
struct D begin rows: [R; 2]; end
let a: [I64; 2] = [1, 2];
let b: [I64; 2] = [30, 40];
let rows: [R; 2] = [R(a), R(b)];
let d: D = D(rows);
";

#[test]
fn whole_local_field_element_and_parameters_are_accepted() {
    let cases = [
        ("local", "print total(a); print total(a);", "3\n3\n"),
        ("field", "print total(rows[0].xs);", "3\n"),
        ("deep_field", "print total(d.rows[1].xs);", "70\n"),
        (
            "element",
            "let g: [[I64; 2]; 2] = [[5, 6], [7, 8]]; print total(g[1]);",
            "15\n",
        ),
        (
            "deep_element",
            "let g: [[[I64; 2]; 2]; 2] = [[[1, 1], [2, 2]], [[3, 3], [4, 5]]]; print total(g[1][1]);",
            "9\n",
        ),
        (
            "readonly_param",
            "function outer(p: [I64; 2]) -> I64 begin return total(p); end print outer(b);",
            "70\n",
        ),
        (
            "view_param",
            "function mid(v: []I64) -> I64 begin return total(v); end
             function top(v: []I64) -> I64 begin return mid(v) + array_len(v); end
             print top(b);",
            "72\n",
        ),
        (
            "same_root_twice",
            "function two(x: []I64, y: []I64) -> I64 begin return total(x) + total(y); end
             print two(a, a); print two(d.rows[0].xs, d.rows[1].xs);",
            "6\n73\n",
        ),
    ];
    check(
        &cases.map(|(case, body, out)| (case, None, format!("{TOTAL}{HOLDERS}{body}\n"), ran(out))),
    );
}

#[test]
fn a_view_is_formed_after_all_arguments_are_evaluated() {
    let main = "\
function bump(INOUT a: [I64; 3]) -> I64 begin a[0] = 99; return 1; end
function first(xs: []I64, n: I64) -> I64 begin return xs[0] + n; end
let a: [I64; 3] = [1, 2, 3];
print first(a, bump(a));
";
    check(&[("order", None, main.to_string(), ran("100\n"))]);
}

// Lengths and indexes ---------------------------------------------------------

/// The independent model of the array the program builds.
fn model(len: usize) -> Vec<i64> {
    (0..len as i64).map(|i| i * 3 + 1).collect()
}

fn filled(len: usize) -> String {
    if len == 0 {
        "let a: [I64; 0] = [];\n".to_string()
    } else {
        format!(
            "let a: [I64; {len}] = [0; {len}];\nfor i in 0..{len} begin a[i] = i * 3 + 1; end\n"
        )
    }
}

#[test]
fn lengths_0_1_and_4096_report_their_run_time_length_and_sum() {
    let cases: Vec<_> = [(0, "len0"), (1, "len1"), (4096, "len4096")]
        .into_iter()
        .map(|(len, case)| {
            let values = model(len);
            let main = format!(
                "{TOTAL}{}function size(xs: []I64) -> I64 begin return array_len(xs); end\n\
                 print size(a);\nprint total(a);\n",
                filled(len)
            );
            let want = format!("{}\n{}\n", values.len(), values.iter().sum::<i64>());
            (case, None, main, ran(&want))
        })
        .collect();
    check(&cases);
}

#[test]
fn every_index_is_checked_against_the_run_time_length() {
    let mut cases = Vec::new();
    for (len, names) in [
        (0, ["i0_below", "i0_at", "i0_above"]),
        (1, ["i1_below", "i1_at", "i1_above"]),
        (4096, ["i4096_below", "i4096_at", "i4096_above"]),
    ] {
        let values = model(len);
        let indexes = [len as i64 - 1, len as i64, len as i64 + 1];
        for (case, index) in names.into_iter().zip(indexes) {
            let main = format!(
                "function at(xs: []I64, i: I64) -> I64 begin return xs[i]; end\n\
                 {}let i: I64 = 0 + {index};\nprint at(a, i);\n",
                filled(len)
            )
            .replace("0 + -1", "0 - 1");
            let want = match usize::try_from(index).ok().and_then(|i| values.get(i)) {
                Some(value) => ran(&format!("{value}\n")),
                None => Outcome::Ran {
                    stdout: String::new(),
                    stderr: "logicodex-rt:1001".to_string(),
                    exit: Some(70),
                },
            };
            cases.push((case, None, main, want));
        }
    }
    check(&cases);
}

// Element types ---------------------------------------------------------------

#[test]
fn every_fixed_array_element_type_is_readable_through_a_view() {
    let mut cases = Vec::new();
    for (case, ty, values) in [
        ("e_i8", "i8", "[-128, 127]"),
        ("e_i16", "i16", "[-32768, 32767]"),
        ("e_i32", "I32", "[-7, 2000000000]"),
        ("e_i64", "I64", "[-7, 9000000000]"),
        ("e_u8", "u8", "[0, 255]"),
        ("e_u16", "u16", "[0, 65535]"),
        ("e_u32", "u32", "[0, 4294967295]"),
        ("e_u64", "u64", "[0, 9000000000]"),
        ("e_bool", "Bool", "[false, true]"),
    ] {
        let second = values
            .trim_matches(['[', ']'])
            .split(", ")
            .nth(1)
            .expect("two values");
        let shown = if ty == "Bool" { "1" } else { second };
        let main = format!(
            "function f(xs: []{ty}) -> I64 begin print array_len(xs); print xs[1]; return 0; end\n\
             let a: [{ty}; 2] = {values};\nlet z = f(a);\n"
        );
        cases.push((case, None, main, ran(&format!("2\n{shown}\n"))));
    }
    for (case, ty, values, second) in [
        ("e_f32", "F32", "[1.5f32, 2.5f32]", "2.5f32"),
        ("e_f64", "F64", "[1.5, 2.5]", "2.5"),
    ] {
        let main = format!(
            "function f(xs: []{ty}) -> I64 begin if xs[1] == {second} begin return array_len(xs); end return 0; end\n\
             let a: [{ty}; 2] = {values};\nprint f(a);\n"
        );
        cases.push((case, None, main, ran("2\n")));
    }
    for (case, main, out) in [
        (
            "e_enum",
            "enum E begin A; B; end
             function f(xs: []E) -> I64 begin
                 match xs[1] begin E::A => begin return 1; end, E::B => begin return 2; end end
                 return 0;
             end
             let a: [E; 2] = [E::A, E::B];
             print f(a);",
            "2\n",
        ),
        (
            "e_option",
            "function f(xs: []Option<I64>) -> I64 begin
                 match xs[0] begin Some(v) => begin return v; end, None => begin return 0; end end
                 return 0;
             end
             let a: [Option<I64>; 2] = [Some(5), None];
             print f(a);",
            "5\n",
        ),
        (
            "e_result",
            "function f(xs: []Result<I64, I64>) -> I64 begin
                 match xs[1] begin Ok(v) => begin return v; end, Err(w) => begin return w + 10; end end
                 return 0;
             end
             let a: [Result<I64, I64>; 2] = [Ok(1), Err(2)];
             print f(a);",
            "12\n",
        ),
        (
            "e_array",
            "function f(xs: [][I64; 2]) -> I64 begin print array_len(xs); return xs[1][0]; end
             let a: [[I64; 2]; 3] = [[1, 2], [3, 4], [5, 6]];
             print f(a);",
            "3\n3\n",
        ),
        (
            "e_owned_struct",
            "struct K begin t: STR[8]; n: I64; end
             function f(xs: []K) -> I64 begin print xs[1].t; print text_len(xs[1].t); return xs[1].n; end
             let a: [K; 2] = [K(\"x\", 1), K(\"yy\", 2)];
             print f(a);
             print f(a);",
            "yy\n2\n2\nyy\n2\n2\n",
        ),
    ] {
        cases.push((case, None, format!("{main}\n"), ran(out)));
    }
    check(&cases);
}

// Generics and modules --------------------------------------------------------

const GENERICS: &str = "\
public function count<T>(xs: []T) -> I64 begin return array_len(xs); end
public function at<T>(xs: []T, i: I64) -> T begin return xs[i]; end
";

#[test]
fn a_generic_function_takes_t_from_the_array() {
    let main = format!(
        "{}struct K begin t: STR[8]; end
         let a: [I64; 3] = [4, 5, 6];
         let b: [Bool; 1] = [true];
         let k: [K; 2] = [K(\"a\"), K(\"b\")];
         print count(a); print count(b); print count(k); print at(a, 2); print at(b, 0);\n",
        GENERICS.replace("public ", "")
    );
    check(&[("generic", None, main, ran("3\n1\n2\n6\n1\n"))]);
}

const LIB: &str = "\
public struct H begin tag: STR[8]; xs: [I64; 3]; end
public function eat(SINK h: H) -> I64 begin return 1; end
public function total(xs: []I64) -> I64 begin
    let t = 0;
    for i in 0..array_len(xs) begin t += xs[i]; end
    return t;
end
public function count<T>(xs: []T) -> I64 begin return array_len(xs); end
public function pair<T>(xs: []T, n: I64) -> I64 begin return array_len(xs) + n; end
";

const LIB_MAIN: &str = "\
import lib;
let xs: [I64; 3] = [1, 2, 3];
let h: lib.H = lib.H(\"h\", xs);
";

#[test]
fn an_imported_module_takes_views() {
    let main =
        format!("{LIB_MAIN}print lib.total(xs); print lib.total(h.xs); print lib.count(xs);\n");
    check(&[("imported", Some(LIB), main, ran("6\n6\n3\n"))]);
}

// Ownership of the root -------------------------------------------------------

const OWNED: &str = "\
struct H begin tag: STR[8]; xs: [I64; 3]; end
function eat(SINK h: H) -> I64 begin return 1; end
function total(xs: []I64, n: I64) -> I64 begin return xs[0] + n; end
function any<T>(xs: []T, n: I64) -> I64 begin return n; end
let xs: [I64; 3] = [1, 2, 3];
let h: H = H(\"h\", xs);
";

#[test]
fn a_later_argument_cannot_move_the_root_of_a_view() {
    let mut wrong = Vec::new();
    let owned = |body: &str| format!("{OWNED}{body}\n");
    let cases = [
        ("direct", None, owned("print total(h.xs, eat(h));")),
        (
            "element_root",
            None,
            owned("struct W begin tag: STR[8]; g: [[I64; 3]; 1]; end function eatw(SINK w: W) -> I64 begin return 1; end let g: [[I64; 3]; 1] = [[1, 2, 3]]; let w: W = W(\"w\", g); print total(w.g[0], eatw(w));"),
        ),
        ("moved_before", None, owned("print eat(h); print total(h.xs, 1);")),
        ("generic", None, owned("print any(h.xs, eat(h));")),
        (
            "imported",
            Some(LIB),
            format!("{LIB_MAIN}print lib.pair(h.xs, lib.eat(h));\n"),
        ),
        ("branch", None, owned("if true begin print total(h.xs, eat(h)); end")),
        ("loop", None, owned("for i in 0..2 begin print total(h.xs, eat(h)); end")),
    ];
    for (case, lib, main) in cases {
        for ms in LANGS {
            let found = outcome(case, lib, &main, ms);
            let got = codes(&found);
            // A loop also reports LDX-0020 for the next iteration.
            let ok = if case == "loop" {
                got.contains(&"LDX-0021")
                    && got.iter().all(|c| ["LDX-0020", "LDX-0021"].contains(c))
            } else {
                got == ["LDX-0021"]
            };
            if !ok {
                wrong.push(format!("{case}, Malay {ms}: {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// A read view stays unchanged during the call: `inout` of its root is rejected.
#[test]
fn a_view_and_an_inout_argument_cannot_share_a_root() {
    const TYPES: &str = "\
struct S begin xs: [I64; 3]; n: I64; end
function whole(xs: []I64, INOUT a: [I64; 3]) -> I64 begin a[0] = 9; return xs[0]; end
function field(xs: []I64, INOUT s: S) -> I64 begin s.xs[0] = 9; return xs[0]; end
function first(INOUT s: S, xs: []I64) -> I64 begin s.xs[0] = 9; return xs[0]; end
function element(xs: []I64, INOUT g: [[I64; 3]; 2]) -> I64 begin g[0][0] = 9; return xs[0]; end
function any<T>(xs: []T, INOUT s: S) -> I64 begin s.n = 9; return array_len(xs); end
let a: [I64; 3] = [1, 2, 3];
let b: [I64; 3] = [4, 5, 6];
let g: [[I64; 3]; 2] = [a, b];
let s: S = S(a, 1);
let o: S = S(b, 2);
";
    let mut wrong = Vec::new();
    for call in [
        "whole(a, a)",
        "field(s.xs, s)",
        "first(s, s.xs)",
        "element(g[1], g)",
        "any(s.xs, s)",
    ] {
        for ms in LANGS {
            let found = outcome("overlap", None, &format!("{TYPES}print {call};\n"), ms);
            if codes(&found) != ["LDX-0074"] {
                wrong.push(format!("{call}, Malay {ms}: {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    check(&[(
        "no_overlap",
        None,
        format!(
            "{TYPES}print whole(b, a); print field(o.xs, s); print field(a, s); print any(b, s);\n"
        ),
        ran("4\n4\n9\n3\n"),
    )]);
}

// Diagnostics -----------------------------------------------------------------

/// One diagnostic with the catalogue text of that language.
fn one_error(case: &str, source: &str, code: &str, en: &str, ms: &str, wrong: &mut Vec<String>) {
    for malay in LANGS {
        let message = if malay {
            format!("Ralat: {ms}")
        } else {
            format!("Error: {en}")
        };
        let want = Outcome::Rejected(vec![(code.to_string(), message)]);
        let found = outcome(case, None, source, malay);
        if found != want {
            wrong.push(format!(
                "{case}, Malay {malay}:\n  want {want:?}\n  got  {found:?}"
            ));
        }
    }
}

/// (case, source, code, `{type}` as written)
type Position = (&'static str, &'static str, &'static str, &'static str);

fn texts(code: &str, ty: &str) -> (String, String) {
    let (en, ms) = match code {
        "LDX-0224" => (
            "A local variable cannot have the type `{type}`; it is allowed only for a function parameter",
            "Pemboleh ubah tempatan tidak boleh berjenis `{type}`; jenis ini hanya untuk parameter fungsi",
        ),
        "LDX-0225" => (
            "A struct field cannot have the type `{type}`; it is allowed only for a function parameter",
            "Medan struct tidak boleh berjenis `{type}`; jenis ini hanya untuk parameter fungsi",
        ),
        "LDX-0226" => (
            "An array element cannot have the type `{type}`; it is allowed only for a function parameter",
            "Elemen tatasusunan tidak boleh berjenis `{type}`; jenis ini hanya untuk parameter fungsi",
        ),
        "LDX-0227" => (
            "An enum value cannot carry the type `{type}`; it is allowed only for a function parameter",
            "Nilai enum tidak boleh membawa jenis `{type}`; jenis ini hanya untuk parameter fungsi",
        ),
        "LDX-0228" => (
            "A constant cannot have the type `{type}`; it is allowed only for a function parameter",
            "Pemalar tidak boleh berjenis `{type}`; jenis ini hanya untuk parameter fungsi",
        ),
        "LDX-0229" => (
            "A function cannot return the type `{type}`; return a value, or write it into an `INOUT` parameter",
            "Fungsi tidak boleh memulangkan jenis `{type}`; pulangkan nilai, atau tulis ke dalam parameter `UBAH`",
        ),
        "LDX-0230" => (
            "The type `{type}` cannot be a type argument; it is allowed only for a function parameter",
            "Jenis `{type}` tidak boleh menjadi argumen jenis; jenis ini hanya untuk parameter fungsi",
        ),
        "LDX-0231" => (
            "An `extern` function cannot use the type `{type}`",
            "Fungsi `extern` tidak boleh menggunakan jenis `{type}`",
        ),
        "LDX-0232" => (
            "A function with a parameter of type `{type}` cannot be used as a value; call it directly",
            "Fungsi yang mempunyai parameter berjenis `{type}` tidak boleh digunakan sebagai nilai; panggil fungsi itu terus",
        ),
        "LDX-0233" => (
            "An actor parameter cannot have the type `{type}`; send the values instead",
            "Parameter actor tidak boleh berjenis `{type}`; hantar nilainya",
        ),
        other => panic!("no text for {other}"),
    };
    (en.replace("{type}", ty), ms.replace("{type}", ty))
}

#[test]
fn every_forbidden_position_has_its_own_message() {
    let positions: &[Position] = &[
        (
            "local",
            "let a: [I64; 2] = [1, 2];\nlet s: []I64 = a;\n",
            "LDX-0224",
            "[]I64",
        ),
        (
            "inferred_local",
            "function f(xs: []I64) -> I64 begin let s = xs; return 1; end\n",
            "LDX-0224",
            "[]I64",
        ),
        (
            "inferred_element",
            "function f(xs: []I64) -> I64 begin let s = [xs, xs]; return 1; end\n",
            "LDX-0226",
            "[]I64",
        ),
        (
            "inferred_nested_fill",
            "function f(xs: []I64) -> I64 begin let s = [[xs; 2]]; return 1; end\n",
            "LDX-0226",
            "[]I64",
        ),
        (
            "field",
            "struct S begin a: []I64; end\n",
            "LDX-0225",
            "[]I64",
        ),
        (
            "element_param",
            "function f(a: [[]I64; 2]) -> I64 begin return 1; end\n",
            "LDX-0226",
            "[]I64",
        ),
        (
            "element_in_field",
            "struct S begin a: [[]I64; 2]; end\n",
            "LDX-0226",
            "[]I64",
        ),
        (
            "payload",
            "enum E begin A([]I64); end\n",
            "LDX-0227",
            "[]I64",
        ),
        (
            "constant",
            "const C: []I64 = [1, 2];\n",
            "LDX-0228",
            "[]I64",
        ),
        (
            "returned",
            "function f(xs: []I64) -> []I64 begin return xs; end\n",
            "LDX-0229",
            "[]I64",
        ),
        (
            "option_argument",
            "function f(a: Option<[]I64>) -> I64 begin return 1; end\n",
            "LDX-0230",
            "[]I64",
        ),
        (
            "generic_struct_argument",
            "struct B<T> begin v: T; end\nfunction f(a: B<[]I64>) -> I64 begin return 1; end\n",
            "LDX-0230",
            "[]I64",
        ),
        (
            "inferred_argument",
            "function id<T>(a: T) -> I64 begin return 1; end\n\
             function f(s: []I64) -> I64 begin return id(s); end\n",
            "LDX-0230",
            "[]I64",
        ),
        (
            "extern_parameter",
            "extern \"C\" fn f(a: []I64) -> I64;\n",
            "LDX-0231",
            "[]I64",
        ),
        (
            "function_value",
            "function f(xs: []I64) -> I64 begin return 1; end\nlet g = f;\n",
            "LDX-0232",
            "[]I64",
        ),
        (
            "written_function_type",
            "function f(g: FN([]I64) -> I64) -> I64 begin return 1; end\n",
            "LDX-0232",
            "[]I64",
        ),
        (
            "actor_parameter",
            "ACTOR w(n: []I64) begin\nend\n",
            "LDX-0233",
            "[]I64",
        ),
    ];
    let mut wrong = Vec::new();
    for &(case, source, code, ty) in positions {
        let (en, ms) = texts(code, ty);
        one_error(case, source, code, &en, &ms, &mut wrong);
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_call_result_or_temporary_must_be_stored_first() {
    const PRE: &str = "\
struct S begin xs: [I64; 2]; end
function mk() -> [I64; 2] begin let a: [I64; 2] = [1, 2]; return a; end
function ms() -> S begin return S(mk()); end
function total(xs: []I64) -> I64 begin return array_len(xs); end
function pick(n: I64, xs: []I64) -> I64 begin return n; end
";
    let mut wrong = Vec::new();
    for (case, call, position, name) in [
        ("call_result", "print total(mk());", 1, "total"),
        ("field_of_result", "print total(ms().xs);", 1, "total"),
        ("literal", "print total([1, 2]);", 1, "total"),
        ("fill", "print total([0; 2]);", 1, "total"),
        ("second_position", "print pick(1, mk());", 2, "pick"),
    ] {
        one_error(
            case,
            &format!("{PRE}{call}\n"),
            "LDX-0234",
            &format!("Argument {position} of `{name}` must be stored first, because the function uses it in place; store it in a `let`"),
            &format!("Argumen {position} bagi `{name}` mesti disimpan dahulu, kerana fungsi menggunakannya terus di tempatnya; simpan dalam `BINA`"),
            &mut wrong,
        );
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_read_view_cannot_be_written() {
    const K: &str = "struct K begin t: STR[8]; n: I64; end\n";
    let mut wrong = Vec::new();
    for (case, ty, body) in [
        ("assign", "I64", "xs[0] = 1;"),
        ("compound", "I64", "xs[0] += 1;"),
        ("assign_field", "K", "xs[0].n = 1;"),
        (
            "replace",
            "K",
            "let n: K = K(\"n\", 1); let o: K = replace(xs[0], n);",
        ),
        ("swap", "I64", "swap(xs[0], xs[1]);"),
    ] {
        one_error(
            case,
            &format!("{K}function f(xs: []{ty}) -> I64 begin {body} return 1; end\n"),
            "LDX-0235",
            "Parameter `xs` only reads the caller's data and cannot be changed here",
            "Parameter `xs` hanya membaca data pemanggil dan tidak boleh diubah di sini",
            &mut wrong,
        );
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn an_owned_element_cannot_be_taken_out_of_a_view() {
    let main = "struct K begin t: STR[8]; end\n\
                function f(xs: []K) -> I64 begin let k: K = xs[0]; return 1; end\n";
    for ms in LANGS {
        let found = outcome("take_out", None, main, ms);
        assert_eq!(codes(&found), ["LDX-0085"], "Malay {ms}: {found:?}");
    }
}

/// V2 made this form valid.
#[test]
fn a_text_view_parameter_is_accepted() {
    let main = "function f(t: STR[]) -> I64 begin return 1; end\nprint f(\"a\");\n";
    check(&[("text", None, main.to_string(), ran("1\n"))]);
}

/// V4 forms keep the errors of today; a stored part has its V3 error.
#[test]
fn writable_views_and_parts_keep_their_errors() {
    for (case, source, code) in [
        (
            "writable",
            "function f(INOUT xs: []I64) -> I64 begin return 1; end\n",
            "LDX-0115",
        ),
        (
            "part",
            "let a: [I64; 4] = [1, 2, 3, 4];\nlet b = a[1..3];\n",
            "LDX-0237",
        ),
    ] {
        for ms in LANGS {
            let found = outcome(case, None, source, ms);
            assert_eq!(codes(&found), [code], "{case}, Malay {ms}: {found:?}");
        }
    }
}

// Measurement shape -----------------------------------------------------------

/// The three calls the later measurement compares give one result.
#[test]
fn by_value_inout_and_view_calls_agree() {
    let main = "\
function by_value(xs: [I64; 4]) -> I64 begin return xs[3]; end
function by_inout(INOUT xs: [I64; 4]) -> I64 begin return xs[3]; end
function by_view(xs: []I64) -> I64 begin return xs[3]; end
let a: [I64; 4] = [1, 2, 3, 4];
let t = 0;
for i in 0..1000 begin t += by_value(a) + by_inout(a) + by_view(a); end
print t;
";
    let want = ran(&format!("{}\n", 3 * 4 * 1000));
    check(&[("measure_shape", None, main.to_string(), want)]);
}
