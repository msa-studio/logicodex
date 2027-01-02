//! LEX-BC P0-5 card V2 (`OD-LEX-BC-P05-01`): read-only `STR[]` parameters that
//! take a whole text.
//!
//! Every built-in that takes a text today (`hir/lowering/callables.rs`):
//! - reads, so it accepts `STR[]`: `print`, `text_len`, `text_scalar_count`,
//!   `text_byte_at`, `text_eq` (both), the source of `text_append`, `text_copy`
//!   and `text_slice`, the path of `file_exists`, `file_read_text`,
//!   `file_read_at` and `file_write_text`, the text of `file_write_text`,
//!   `stdout_write` and `stderr_write`. The operators `==`, `!=` and `match`
//!   read text too;
//! - writes, so it gives LDX-0235: the destination of `text_append`,
//!   `text_copy`, `text_clear`, `text_slice`, `text_push_byte` and
//!   `text_append_i64`, and the buffer of `file_read_text`, `file_read_at` and
//!   `stdin_read_line`.
//!
//! No reading built-in is known that cannot accept `STR[]`. `array_len`,
//! `replace` and `swap` are not text built-ins.
//!
//! Codes with no approved V2 text are the codes observed at `3e1281f`:
//! V3 parts (now accepted), accepted `UBAH STR[]` (V5) and LDX-0069 for a fixed text
//! passed to `STR`.
//!
//! An element of an array of `STR[N]` has no test: such an array is rejected
//! today (LDX-0097).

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
        "ldx_p05v2_{case}_{ms}_{}_{}",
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

// The independent model -------------------------------------------------------

/// What `show` must print for a text, from Rust's own view of the string.
fn model(text: &str) -> String {
    let bytes: String = text.bytes().map(|b| format!("{b}\n")).collect();
    format!("{}\n{}\n{bytes}{text}\n", text.len(), text.chars().count())
}

/// Length, scalar count, every byte and the text itself.
const SHOW: &str = "\
function show(t: STR[]) -> I64 begin
    print text_len(t);
    print text_scalar_count(t);
    for i in 0..<text_len(t) begin print text_byte_at(t, i); end
    print t;
    return text_len(t);
end
";

const TEXTS: [&str; 6] = ["", "abcd", "é", "€", "😀", "aé€😀z"];

/// Passes before V2: it checks the model and the Malay twin on `STR[16]`.
#[test]
fn a_fixed_text_parameter_agrees_with_the_model() {
    let show = SHOW.replace("STR[]", "STR[16]");
    let cases: Vec<_> = TEXTS
        .iter()
        .map(|text| {
            let main = format!("{show}let s: STR[16] = \"{text}\";\nlet z = show(s);\n");
            ("model", None, main, ran(&model(text)))
        })
        .collect();
    check(&cases);
}

// Accepted arguments ----------------------------------------------------------

#[test]
fn every_accepted_source_of_a_whole_text() {
    const PRE: &str = "\
struct R begin name: STR[16]; end
struct D begin rows: [R; 2]; end
let s: STR[16] = \"loc\";
let r: R = R(\"fié\");
let rows: [R; 2] = [R(\"r0\"), R(\"r€\")];
let d: D = D(rows);
let more: [R; 2] = [R(\"m0\"), R(\"m1\")];
";
    let cases: Vec<_> = [
        (
            "local",
            "let a = show(s); let b = show(s);",
            vec!["loc", "loc"],
        ),
        (
            "readonly_param",
            "function outer(p: STR[16]) -> I64 begin return show(p); end let a = outer(s);",
            vec!["loc"],
        ),
        (
            "inout_param",
            "function outer(INOUT p: STR[16]) -> I64 begin return show(p); end let a = outer(s);",
            vec!["loc"],
        ),
        ("field", "let a = show(r.name);", vec!["fié"]),
        (
            "field_of_element",
            "let a = show(more[1].name); let b = show(d.rows[1].name);",
            vec!["m1", "r€"],
        ),
        (
            "field_of_params",
            "function ro(p: R) -> I64 begin return show(p.name); end
             function rw(INOUT p: R) -> I64 begin return show(p.name); end
             function view(p: []R) -> I64 begin return show(p[0].name); end
             let a = ro(r); let b = rw(r); let c = view(more);",
            vec!["fié", "fié", "m0"],
        ),
        (
            "view_param",
            "function mid(v: STR[]) -> I64 begin return show(v); end
             function top(v: STR[]) -> I64 begin return mid(v) + text_len(v); end
             print top(s);",
            vec!["loc"],
        ),
        (
            "literal",
            "let a = show(\"lit😀\"); let b = show(\"\");",
            vec!["lit😀", ""],
        ),
    ]
    .into_iter()
    .map(|(case, body, texts)| {
        let mut want: String = texts.iter().map(|t| model(t)).collect();
        if case == "view_param" {
            want.push_str("6\n");
        }
        (case, None, format!("{SHOW}{PRE}{body}\n"), ran(&want))
    })
    .collect();
    check(&cases);
}

#[test]
fn several_read_views_of_one_root_are_accepted() {
    let main = "\
struct R begin name: STR[8]; tag: STR[8]; end
function two(a: STR[], b: STR[]) -> I64 begin print a; print b; return text_len(a) + text_len(b); end
let r: R = R(\"ab\", \"cde\");
print two(r.name, r.name);
print two(r.name, r.tag);
";
    check(&[(
        "same_root",
        None,
        main.to_string(),
        ran("ab\nab\n4\nab\ncde\n5\n"),
    )]);
}

#[test]
fn one_function_takes_empty_full_and_many_capacities() {
    let long = "x".repeat(4096);
    let texts: [(usize, &str); 8] = [
        (1, ""),
        (1, "z"),
        (4, "abcd"),
        (2, "é"),
        (3, "€"),
        (4, "😀"),
        (9, "é€😀"),
        (16, ""),
    ];
    let mut body = String::new();
    let mut want = String::new();
    for (i, (capacity, text)) in texts.iter().enumerate() {
        body.push_str(&format!(
            "let s{i}: STR[{capacity}] = \"{text}\";\nlet z{i} = show(s{i});\n"
        ));
        want.push_str(&model(text));
    }
    let full = format!(
        "function size(t: STR[]) -> I64 begin print t; return text_len(t); end\n\
         let s: STR[4096] = \"{long}\";\nprint size(s);\n"
    );
    check(&[
        ("capacities", None, format!("{SHOW}{body}"), ran(&want)),
        ("full_4096", None, full, ran(&format!("{long}\n4096\n"))),
    ]);
}

// Order -----------------------------------------------------------------------

/// The text is read when the call starts: new length together with new bytes.
#[test]
fn length_and_bytes_are_read_after_all_arguments() {
    const PRE: &str = "\
struct R begin name: STR[16]; end
function change(INOUT s: STR[16], how: I64) -> I64 begin
    if how == 0 begin text_clear(s); end
    if how == 1 begin text_copy(s, \"é\"); end
    if how == 2 begin text_append(s, \"€😀\"); end
    return how;
end
function change_field(INOUT r: R, how: I64) -> I64 begin
    let s: STR[16] = \"hello\";
    let z = change(s, how);
    r.name = s;
    return how;
end
function look(t: STR[], n: I64) -> I64 begin
    let z = show(t);
    print n;
    return 0;
end
";
    let mut cases = Vec::new();
    for (how, after, names) in [
        (0, "", ["clear_local", "clear_field", "clear_param"]),
        (1, "é", ["short_local", "short_field", "short_param"]),
        (2, "hello€😀", ["long_local", "long_field", "long_param"]),
    ] {
        let bodies = [
            format!("let s: STR[16] = \"hello\";\nlet a = look(s, change(s, {how}));\n"),
            format!("let r: R = R(\"hello\");\nlet a = look(r.name, change_field(r, {how}));\n"),
            format!(
                "function outer(INOUT s: STR[16]) -> I64 begin return look(s, change(s, {how})); end\n\
                 let s: STR[16] = \"hello\";\nlet a = outer(s);\n"
            ),
        ];
        let want = format!("{}{how}\n", model(after));
        for (case, body) in names.into_iter().zip(bodies) {
            cases.push((case, None, format!("{SHOW}{PRE}{body}"), ran(&want)));
        }
    }
    check(&cases);
}

// Reading built-ins -----------------------------------------------------------

#[test]
fn equality_and_match_read_a_view() {
    const PRE: &str = "\
function compare(a: STR[], b: STR[]) -> I64 begin
    print text_eq(a, b);
    print a == b;
    print a != b;
    print a == \"abé\";
    print \"abé\" != b;
    return 0;
end
function kind(t: STR[]) -> I64 begin
    match t begin
        \"abé\" => begin return 1; end,
        \"\" => begin return 2; end,
        _ => begin return 3; end
    end
    return 0;
end
";
    let texts = ["", "abé", "abe", "ab", "abéz"];
    let mut body = String::new();
    let mut want = String::new();
    for (i, text) in texts.iter().enumerate() {
        body.push_str(&format!(
            "let s{i}: STR[8] = \"{text}\";\nprint kind(s{i});\n"
        ));
        want.push_str(match *text {
            "abé" => "1\n",
            "" => "2\n",
            _ => "3\n",
        });
    }
    for (i, a) in texts.iter().enumerate() {
        for (j, b) in texts.iter().enumerate() {
            body.push_str(&format!("let z{i}_{j} = compare(s{i}, s{j});\n"));
            for value in [a == b, a == b, a != b, *a == "abé", "abé" != *b] {
                want.push_str(&format!("{}\n", u8::from(value)));
            }
        }
    }
    check(&[("equality", None, format!("{PRE}{body}"), ran(&want))]);
}

#[test]
fn a_view_is_the_source_of_append_copy_and_slice() {
    let main = "\
function use_it(t: STR[]) -> I64 begin
    let d: STR[32] = \"<\";
    text_append(d, t);
    print d;
    text_copy(d, t);
    print d;
    text_slice(d, t, 1, text_len(t));
    print d;
    return 0;
end
let s: STR[16] = \"aé€😀\";
let z = use_it(s);
";
    let s = "aé€😀";
    let want = format!("<{s}\n{s}\n{}\n", &s[1..]);
    check(&[("sources", None, main.to_string(), ran(&want))]);
}

#[test]
fn run_time_failures_use_the_length_of_the_view() {
    const PRE: &str = "\
function at(t: STR[], i: I64) -> I64 begin return text_byte_at(t, i); end
function cut(t: STR[], a: I64, b: I64) -> I64 begin
    let d: STR[16] = \"\";
    text_slice(d, t, a, b);
    print d;
    return 0;
end
function narrow(t: STR[]) -> I64 begin
    let d: STR[2] = \"\";
    text_copy(d, t);
    return 0;
end
let s: STR[16] = \"é!\";
let n: I64 = 0 - 1;
";
    let cases = [
        ("byte_last", "print at(s, 2);", ran("33\n")),
        ("byte_at_length", "print at(s, 3);", failed("", 1003)),
        ("byte_negative", "print at(s, n);", failed("", 1003)),
        ("slice_past_length", "print cut(s, 0, 4);", failed("", 1003)),
        (
            "slice_inside_scalar",
            "print cut(s, 0, 1);",
            failed("", 1004),
        ),
        ("copy_overflow", "print narrow(s);", failed("", 1002)),
    ];
    check(&cases.map(|(case, body, want)| (case, None, format!("{PRE}{body}\n"), want)));
}

#[test]
fn every_reading_io_built_in_accepts_a_view() {
    let main = "\
function code(r: Result<I64, IoError>) -> I64 begin
    match r begin
        Ok(n) => begin return n; end,
        Err(e) => begin return 0 - 1; end
    end
    return 0;
end
function use_it(path: STR[], text: STR[]) -> I64 begin
    print file_exists(path);
    let w = code(file_write_text(path, text));
    print file_exists(path);
    let buf: STR[32] = \"\";
    let a = code(file_read_text(path, buf));
    print buf;
    let b = code(file_read_at(path, 3, buf));
    print buf;
    let o = code(stdout_write(text));
    let e = code(stderr_write(text));
    return 0;
end
let p: STR[512] = \"@DIR@/data.txt\";
let s: STR[16] = \"héllo\";
let z = use_it(p, s);
";
    let want = Outcome::Ran {
        stdout: "0\n1\nhéllo\nllo\nhéllo".to_string(),
        stderr: "héllo".to_string(),
        exit: Some(0),
    };
    check(&[("io", None, main.to_string(), want)]);
}

// Generics, modules, control flow ---------------------------------------------

#[test]
fn generic_functions_and_generic_structs() {
    let main = format!(
        "{SHOW}struct Name<const N: I64> begin text: STR[N]; end
         function tagged<T>(x: T, t: STR[]) -> I64 begin return show(t); end
         function named<const N: I64>(v: Name<N>) -> I64 begin return show(v.text); end
         let a: Name<4> = Name(\"ab\");
         let b: Name<16> = Name(\"é€\");
         let p = tagged(1, a.text);
         let q = tagged(true, b.text);
         let r = tagged(b, \"lit\");
         let s = named(a);
         let t = named(b);\n"
    );
    let want: String = ["ab", "é€", "lit", "ab", "é€"]
        .iter()
        .map(|t| model(t))
        .collect();
    check(&[("generic", None, main, ran(&want))]);
}

const LIB: &str = "\
public struct H begin name: STR[16]; end
public function eat(SINK h: H) -> I64 begin return 1; end
public function size(t: STR[]) -> I64 begin print t; return text_len(t); end
public function pair(t: STR[], n: I64) -> I64 begin return text_len(t) + n; end
public function tagged<T>(x: T, t: STR[]) -> I64 begin print t; return text_len(t); end
";

#[test]
fn an_imported_module_takes_text_views() {
    let main = "\
import lib;
function mine(t: STR[]) -> I64 begin return lib.size(t); end
let s: STR[8] = \"loc\";
let h: lib.H = lib.H(\"fié\");
print lib.size(s);
print lib.size(h.name);
print lib.size(\"lit\");
print mine(h.name);
print lib.tagged(1, s);
";
    let want: String = ["loc", "fié", "lit", "fié", "loc"]
        .iter()
        .map(|t| format!("{t}\n{}\n", t.len()))
        .collect();
    check(&[("imported", Some(LIB), main.to_string(), ran(&want))]);
}

#[test]
fn views_in_branches_and_loops() {
    let main = format!(
        "{SHOW}function pick(a: STR[], b: STR[], first: Bool) -> I64 begin
             if first begin return show(a); end else begin return show(b); end
             return 0;
         end
         let s: STR[32] = \"\";
         let o: STR[4] = \"no\";
         for i in 0..<4 begin
             text_append(s, \"é\");
             if i == 2 begin let x = show(o); end else begin let y = show(s); end
             let z = pick(s, o, i == 1);
         end\n"
    );
    let mut s = String::new();
    let mut want = String::new();
    for i in 0..4 {
        s.push('é');
        want.push_str(&model(if i == 2 { "no" } else { &s }));
        want.push_str(&model(if i == 1 { &s } else { "no" }));
    }
    check(&[("flow", None, main, ran(&want))]);
}

// Ownership of the root -------------------------------------------------------

const OWNED: &str = "\
struct H begin name: STR[8]; end
struct W begin rows: [H; 1]; end
function eat(SINK h: H) -> I64 begin return 1; end
function eat_text(SINK s: STR[8]) -> I64 begin return 1; end
function eat_rows(SINK w: W) -> I64 begin return 1; end
function look(t: STR[], n: I64) -> I64 begin return text_len(t) + n; end
function any<T>(t: STR[], x: T) -> I64 begin return text_len(t); end
let h: H = H(\"h\");
let s: STR[8] = \"s\";
let rows: [H; 1] = [H(\"r\")];
let w: W = W(rows);
";

#[test]
fn a_later_argument_cannot_move_the_root_of_a_view() {
    let owned = |body: &str| format!("{OWNED}{body}\n");
    rejects(
        &[
            ("field", None, owned("print look(h.name, eat(h));")),
            ("local", None, owned("print look(s, eat_text(s));")),
            (
                "element",
                None,
                owned("print look(w.rows[0].name, eat_rows(w));"),
            ),
            (
                "moved_before",
                None,
                owned("print eat(h); print look(h.name, 1);"),
            ),
            ("generic", None, owned("print any(h.name, eat(h));")),
            (
                "imported",
                Some(LIB),
                "import lib;\nlet h: lib.H = lib.H(\"h\");\nprint lib.pair(h.name, lib.eat(h));\n"
                    .to_string(),
            ),
            (
                "branch",
                None,
                owned("if true begin print look(h.name, eat(h)); end"),
            ),
        ],
        &["LDX-0021"],
    );
    // A loop also reports LDX-0020 for the next iteration.
    let main = owned("for i in 0..<2 begin print look(h.name, eat(h)); end");
    for ms in LANGS {
        let found = outcome("loop", None, &main, ms);
        let got = codes(&found);
        assert!(
            got.contains(&"LDX-0021") && got.iter().all(|c| ["LDX-0020", "LDX-0021"].contains(c)),
            "Malay {ms}: {found:?}"
        );
    }
}

#[test]
fn a_view_and_an_inout_argument_cannot_share_a_root() {
    const TYPES: &str = "\
struct R begin name: STR[8]; n: I64; end
function whole(t: STR[], INOUT u: STR[8]) -> I64 begin text_clear(u); return text_len(t); end
function field(t: STR[], INOUT r: R) -> I64 begin r.n = 9; return text_len(t); end
function first(INOUT r: R, t: STR[]) -> I64 begin r.n = 9; return text_len(t); end
function element(t: STR[], INOUT g: [R; 2]) -> I64 begin g[0].n = 9; return text_len(t); end
function any<T>(t: STR[], INOUT x: T) -> I64 begin return text_len(t); end
let s: STR[8] = \"ab\";
let d: STR[8] = \"cde\";
let r: R = R(\"wxyz\", 1);
let o: R = R(\"q\", 2);
let g: [R; 2] = [R(\"g0\", 0), R(\"g1\", 1)];
";
    rejects(
        &[
            "whole(s, s)",
            "field(r.name, r)",
            "first(r, r.name)",
            "element(g[1].name, g)",
            "any(r.name, r)",
        ]
        .map(|call| ("overlap", None, format!("{TYPES}print {call};\n"))),
        &["LDX-0074"],
    );
    check(&[(
        "no_overlap",
        None,
        format!(
            "{TYPES}print whole(s, d); print field(o.name, r); print element(r.name, g); print any(o.name, r);\n"
        ),
        ran("2\n1\n4\n1\n"),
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

fn texts(code: &str) -> (&'static str, &'static str) {
    match code {
        "LDX-0224" => (
            "A local variable cannot have the type `STR[]`; it is allowed only for a function parameter",
            "Pemboleh ubah tempatan tidak boleh berjenis `STR[]`; jenis ini hanya untuk parameter fungsi",
        ),
        "LDX-0225" => (
            "A struct field cannot have the type `STR[]`; it is allowed only for a function parameter",
            "Medan struct tidak boleh berjenis `STR[]`; jenis ini hanya untuk parameter fungsi",
        ),
        "LDX-0226" => (
            "An array element cannot have the type `STR[]`; it is allowed only for a function parameter",
            "Elemen tatasusunan tidak boleh berjenis `STR[]`; jenis ini hanya untuk parameter fungsi",
        ),
        "LDX-0227" => (
            "An enum value cannot carry the type `STR[]`; it is allowed only for a function parameter",
            "Nilai enum tidak boleh membawa jenis `STR[]`; jenis ini hanya untuk parameter fungsi",
        ),
        "LDX-0228" => (
            "A constant cannot have the type `STR[]`; it is allowed only for a function parameter",
            "Pemalar tidak boleh berjenis `STR[]`; jenis ini hanya untuk parameter fungsi",
        ),
        "LDX-0229" => (
            "A function cannot return the type `STR[]`; return a value, or write it into an `INOUT` parameter",
            "Fungsi tidak boleh memulangkan jenis `STR[]`; pulangkan nilai, atau tulis ke dalam parameter `UBAH`",
        ),
        "LDX-0230" => (
            "The type `STR[]` cannot be a type argument; it is allowed only for a function parameter",
            "Jenis `STR[]` tidak boleh menjadi argumen jenis; jenis ini hanya untuk parameter fungsi",
        ),
        "LDX-0231" => (
            "An `extern` function cannot use the type `STR[]`",
            "Fungsi `extern` tidak boleh menggunakan jenis `STR[]`",
        ),
        "LDX-0232" => (
            "A function with a parameter of type `STR[]` cannot be used as a value; call it directly",
            "Fungsi yang mempunyai parameter berjenis `STR[]` tidak boleh digunakan sebagai nilai; panggil fungsi itu terus",
        ),
        "LDX-0233" => (
            "An actor parameter cannot have the type `STR[]`; send the values instead",
            "Parameter actor tidak boleh berjenis `STR[]`; hantar nilainya",
        ),
        other => panic!("no text for {other}"),
    }
}

#[test]
fn every_forbidden_position_has_its_own_message() {
    let positions = [
        ("local", "let s: STR[] = \"a\";\n", "LDX-0224"),
        (
            "inferred_local",
            "function f(t: STR[]) -> I64 begin let s = t; return 1; end\n",
            "LDX-0224",
        ),
        (
            "inferred_element",
            "function f(t: STR[]) -> I64 begin let s = [t, t]; return 1; end\n",
            "LDX-0226",
        ),
        (
            "inferred_nested_fill",
            "function f(t: STR[]) -> I64 begin let s = [[t; 2]]; return 1; end\n",
            "LDX-0226",
        ),
        ("field", "struct S begin a: STR[]; end\n", "LDX-0225"),
        (
            "element_param",
            "function f(a: [STR[]; 2]) -> I64 begin return 1; end\n",
            "LDX-0226",
        ),
        (
            "element_in_field",
            "struct S begin a: [STR[]; 2]; end\n",
            "LDX-0226",
        ),
        ("payload", "enum E begin A(STR[]); end\n", "LDX-0227"),
        ("constant", "const C: STR[] = \"a\";\n", "LDX-0228"),
        (
            "returned",
            "function f(t: STR[]) -> STR[] begin return t; end\n",
            "LDX-0229",
        ),
        (
            "option_argument",
            "function f(a: Option<STR[]>) -> I64 begin return 1; end\n",
            "LDX-0230",
        ),
        (
            "generic_struct_argument",
            "struct B<T> begin v: T; end\nfunction f(a: B<STR[]>) -> I64 begin return 1; end\n",
            "LDX-0230",
        ),
        (
            "inferred_argument",
            "function id<T>(a: T) -> I64 begin return 1; end\n\
             function f(t: STR[]) -> I64 begin return id(t); end\n",
            "LDX-0230",
        ),
        (
            "extern_parameter",
            "extern \"C\" fn f(a: STR[]) -> I64;\n",
            "LDX-0231",
        ),
        (
            "function_value",
            "function f(t: STR[]) -> I64 begin return 1; end\nlet g = f;\n",
            "LDX-0232",
        ),
        (
            "written_function_type",
            "function f(g: FN(STR[]) -> I64) -> I64 begin return 1; end\n",
            "LDX-0232",
        ),
        (
            "actor_parameter",
            "ACTOR w(n: STR[]) begin\nend\n",
            "LDX-0233",
        ),
    ];
    let mut wrong = Vec::new();
    for (case, source, code) in positions {
        let (en, ms) = texts(code);
        one_error(case, source, code, en, ms, &mut wrong);
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_call_result_must_be_stored_first() {
    const PRE: &str = "\
struct R begin name: STR[8]; end
function mk() -> STR[8] begin return \"ab\"; end
function rec() -> R begin return R(\"ab\"); end
function size(t: STR[]) -> I64 begin return text_len(t); end
function pick(n: I64, t: STR[]) -> I64 begin return n; end
";
    let mut wrong = Vec::new();
    for (case, call, position, name) in [
        ("call_result", "print size(mk());", 1, "size"),
        ("field_of_result", "print size(rec().name);", 1, "size"),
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
fn every_writing_built_in_rejects_a_read_view() {
    let mut wrong = Vec::new();
    for (case, body) in [
        ("append", "text_append(t, \"a\");"),
        ("copy", "text_copy(t, \"a\");"),
        ("clear", "text_clear(t);"),
        ("slice", "let d: STR[8] = \"ab\"; text_slice(t, d, 0, 1);"),
        ("push_byte", "text_push_byte(t, 65);"),
        ("append_i64", "text_append_i64(t, 1);"),
        ("read_text", "let r = file_read_text(\"p\", t);"),
        ("read_at", "let r = file_read_at(\"p\", 0, t);"),
        ("read_line", "let r = stdin_read_line(t);"),
    ] {
        one_error(
            case,
            &format!("function f(t: STR[]) -> I64 begin {body} return 1; end\n"),
            "LDX-0235",
            "Parameter `t` only reads the caller's data and cannot be changed here",
            "Parameter `t` hanya membaca data pemanggil dan tidak boleh diubah di sini",
            &mut wrong,
        );
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_fixed_text_passed_to_str_suggests_a_view() {
    const PRE: &str = "\
struct R begin name: STR[8]; end
function f(t: STR) -> I64 begin return 1; end
";
    let mut wrong = Vec::new();
    for (case, actual, body) in [
        ("local", "STR[8]", "let s: STR[8] = \"a\"; print f(s);"),
        ("field", "STR[8]", "let r: R = R(\"a\"); print f(r.name);"),
        (
            "param",
            "STR[8]",
            "function g(s: STR[8]) -> I64 begin return f(s); end",
        ),
        (
            "view",
            "STR[]",
            "function g(s: STR[]) -> I64 begin return f(s); end",
        ),
    ] {
        for ms in LANGS {
            let found = outcome(case, None, &format!("{PRE}{body}\n"), ms);
            let want = Outcome::Rejected(vec![(
                "LDX-0236".to_string(),
                if ms {
                    format!("Ralat: Argumen 1 bagi `f` ialah teks {actual}, tetapi parameternya `STR`; isytiharkan parameter itu sebagai `STR[]`")
                } else {
                    format!("Error: Argument 1 of `f` is a text of type {actual}, but its parameter is `STR`; declare the parameter as `STR[]`")
                },
            )]);
            if found != want {
                wrong.push(format!("{case}, Malay {ms}: want {want:?}, got {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// A text view is not an array: it keeps the errors of `STR[N]`.
#[test]
fn a_text_view_is_not_an_array() {
    let mut wrong = Vec::new();
    for body in [
        "return array_len(t);",
        "let b = t[0]; return 1;",
        "t[0] = 1; return 1;",
    ] {
        for ms in LANGS {
            let run = |ty: &str| {
                let main = format!("function f(t: {ty}) -> I64 begin {body} end\nlet z = 1;\n");
                outcome("not_array", None, &main, ms)
            };
            let (fixed, view) = (run("STR[8]"), run("STR[]"));
            if codes(&view).is_empty() || codes(&view) != codes(&fixed) {
                wrong.push(format!(
                    "{body}, Malay {ms}: STR[8] {fixed:?}, STR[] {view:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// V3 parts and, from V5, writable text views are accepted.
#[test]
fn writable_text_views_and_parts_are_accepted() {
    const SIZE: &str = "function size(t: STR[]) -> I64 begin return text_len(t); end\n";
    check(&[
        (
            "writable",
            None,
            "function f(INOUT t: STR[]) -> I64 begin text_append(t, \"!\"); return text_len(t); end\n\
             let s: STR[8] = \"ab\";\nprint f(s);\nprint s;\n"
                .to_string(),
            ran("3\nab!\n"),
        ),
        (
            "part_of_local",
            None,
            format!("{SIZE}let s: STR[8] = \"abcd\";\nprint size(s[1..<3]);\n"),
            ran("2\n"),
        ),
        (
            "part_of_view",
            None,
            format!("{SIZE}function f(t: STR[]) -> I64 begin return size(t[0..<1]); end\nprint f(\"ab\");\n"),
            ran("1\n"),
        ),
    ]);
}
