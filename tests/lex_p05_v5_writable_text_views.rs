//! LEX-BC P0-5 V5 (`OD-LEX-BC-P05-01`): writable `UBAH STR[]` views.
//!
//! RED checkpoint: the five tests below cover owner points 1, 2, 4, 5 and 6
//! independently, in English and Malay. New Malay wording is provisional; no
//! approval record is created by this test file.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

const LANGS: [bool; 2] = [false, true];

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
            "import" => "GUNA",
            "public" => "AWAM",
            "const" => "TETAP",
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
    Rejected(Vec<(String, String)>),
    Ran {
        stdout: String,
        stderr: String,
        exit: Option<i32>,
    },
}

fn outcome(case: &str, source: &str, ms: bool, stdin: Option<&[u8]>) -> Outcome {
    outcome_with(case, None, source, ms, stdin)
}

/// `outcome` with an imported `lib.ldx` when given.
fn outcome_with(
    case: &str,
    lib: Option<&str>,
    source: &str,
    ms: bool,
    stdin: Option<&[u8]>,
) -> Outcome {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "ldx_p05v5_{case}_{ms}_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    if let Some(lib) = lib {
        let lib = if ms { malay(lib) } else { lib.to_string() };
        std::fs::write(dir.join("lib.ldx"), lib).expect("write library");
    }
    let source = if ms {
        malay(source)
    } else {
        source.to_string()
    };
    let source = source.replace("@DIR@", dir.to_str().expect("utf-8 path"));
    let main = dir.join("main.ldx");
    std::fs::write(&main, source).expect("write program");
    let out = dir.join("main");
    let compiled = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", if ms { "ms" } else { "en" })
        .args(["compile", "--grant", "storage.read,storage.write"])
        .arg(&main)
        .arg("-o")
        .arg(&out)
        .output()
        .expect("run compiler");
    let result = if compiled.status.success() {
        let mut child = Command::new(&out)
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run program");
        if let (Some(input), Some(mut pipe)) = (stdin, child.stdin.take()) {
            use std::io::Write;
            pipe.write_all(input).expect("write stdin");
        }
        let ran = child.wait_with_output().expect("wait program");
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
                    .find(|line| line.starts_with("Error: ") || line.starts_with("Ralat: "))
                    .unwrap_or("");
                found.push((code.to_string(), message.to_string()));
            }
        }
        Outcome::Rejected(found)
    };
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn codes(found: &Outcome) -> Vec<&str> {
    match found {
        Outcome::Rejected(list) => list.iter().map(|(code, _)| code.as_str()).collect(),
        Outcome::Ran { .. } => Vec::new(),
    }
}

fn require_code(case: &str, source: &str, want: &[&str]) {
    for ms in LANGS {
        let found = outcome(case, source, ms, None);
        assert_eq!(codes(&found), want, "{case}, Malay {ms}: {found:?}");
    }
}

fn require_exact_message(case: &str, source: &str, code: &str, en: &str, ms_text: &str) {
    for ms in LANGS {
        let found = outcome(case, source, ms, None);
        let want = if ms { ms_text } else { en };
        match found {
            Outcome::Rejected(list) => {
                assert_eq!(
                    list.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>(),
                    [code]
                );
                assert!(list[0].1.ends_with(want), "{case}, Malay {ms}: {list:?}");
            }
            other => panic!("{case}, Malay {ms}: {other:?}"),
        }
    }
}

fn require_runs(case: &str, source: &str, want: &str) {
    for ms in LANGS {
        let found = outcome(case, source, ms, None);
        assert_eq!(
            found,
            Outcome::Ran {
                stdout: want.to_string(),
                stderr: String::new(),
                exit: Some(0)
            },
            "{case}, Malay {ms}"
        );
    }
}

#[test]
fn v5_point_1_writable_text_sources_and_rejections() {
    let accepted = "\
struct R begin t: STR[16]; end
struct D begin rows: [R; 2]; end
function mutate(UBAH t: STR[]) -> I64 begin text_append(t, \"!\"); return text_len(t); end
function from_inout(INOUT t: STR[16]) -> I64 begin return mutate(t); end
function from_view(UBAH t: STR[]) -> I64 begin return mutate(t); end
let local: STR[16] = \"a\";
let r: R = R(\"b\");
let rows: [R; 2] = [R(\"c\"), R(\"d\")];
let d: D = D(rows);
let a = mutate(local);
let b = mutate(r.t);
let c = mutate(d.rows[1].t);
let e = from_inout(local);
let f = from_view(local);
print local; print r.t; print d.rows[1].t;
";
    require_runs("point1_accept", accepted, "a!!!\nb!\nd!\n");

    // One program per rejected source, so each keeps its own code.
    let prelude = "\
function mutate(UBAH t: STR[]) -> I64 begin text_clear(t); return 0; end
function make() -> STR[8] begin return \"abc\"; end
struct R begin t: STR[8]; end
";
    for (case, rest, code) in [
        ("literal", "let a = mutate(\"abc\");", "LDX-0234"),
        ("call_result", "let a = mutate(make());", "LDX-0234"),
        (
            "readonly_param",
            "function ro(p: STR[8]) -> I64 begin return mutate(p); end",
            "LDX-0032",
        ),
        (
            "readonly_field",
            "function ro(p: R) -> I64 begin return mutate(p.t); end",
            "LDX-0032",
        ),
        (
            "read_view",
            "function read(t: STR[]) -> I64 begin return mutate(t); end",
            "LDX-0235",
        ),
    ] {
        require_code(
            &format!("point1_{case}"),
            &format!("{prelude}{rest}\n"),
            &[code],
        );
    }
    require_exact_message(
        "point1_text_part",
        "function mutate(UBAH t: STR[]) -> I64 begin return 0; end\nlet s: STR[8] = \"abc\";\nlet z = mutate(s[0..<2]);\n",
        "LDX-0240",
        "Error: A part of a text cannot be written; pass the whole text",
        "Ralat: Bahagian teks tidak boleh ditulis; hantar seluruh teks itu",
    );
    require_code(
        "point1_unsized",
        "function mutate(UBAH t: STR[]) -> I64 begin return 0; end\nfunction pass(s: STR) -> I64 begin return mutate(s); end\n",
        &["LDX-0069"],
    );
    require_code(
        "point1_direct_field_builtin",
        "struct R begin t: STR[8]; end\nlet r: R = R(\"abc\");\ntext_append(r.t, \"x\");\n",
        &["LDX-0075"],
    );
}

#[test]
fn v5_point_2_writable_text_view_cannot_be_replaced() {
    for (case, body) in [
        ("assign_literal", "t = \"abc\";"),
        ("assign_value", "t = u;"),
        ("swap", "swap(t, u);"),
        ("replace", "let old: STR[8] = replace(t, u);"),
    ] {
        let source = format!(
            "function f(UBAH t: STR[], u: STR[8]) -> I64 begin {body} return 0; end\nlet a: STR[8] = \"a\";\nlet b: STR[8] = \"b\";\nlet z = f(a, b);\n"
        );
        require_exact_message(
            case,
            &source,
            "LDX-0241",
            "Error: Parameter `t` cannot be assigned as a whole; use `text_copy(t, ...)`",
            "Ralat: Parameter `t` tidak boleh diberi nilai seluruhnya; guna `teks_salin(t, ...)`",
        );
    }
    require_runs(
        "fixed_inout_control",
        "function f(INOUT t: STR[8]) -> I64 begin t = \"abc\"; return text_len(t); end\nlet a: STR[8] = \"x\";\nprint f(a); print a;\n",
        "3\nabc\n",
    );
}

#[test]
fn v5_point_4_writing_builtins_use_runtime_view_capacity_and_utf8_boundaries() {
    let full = "\
function f(UBAH t: STR[]) -> I64 begin
    text_clear(t); text_append(t, \"é€\"); text_push_byte(t, 65); text_append_i64(t, 7);
    return text_len(t);
end
let s: STR[8] = \"xxxxxxxx\";
let z = f(s); print s;
";
    require_runs("point4_exact_and_multibyte", full, "é€A7\n");

    let overflow = "function f(UBAH t: STR[]) -> I64 begin text_copy(t, \"é€\"); return 0; end\nlet s: STR[4] = \"\"; let z = f(s);\n";
    for ms in LANGS {
        let found = outcome("point4_overflow", overflow, ms, None);
        assert_eq!(
            found,
            Outcome::Ran {
                stdout: String::new(),
                stderr: "logicodex-rt:1002".to_string(),
                exit: Some(70)
            },
            "Malay {ms}: {found:?}"
        );
    }

    let io = "\
function code(r: Result<I64, IoError>) -> I64 begin match r begin Ok(n) => begin return n; end, Err(e) => begin return 0 - 1; end end return 0; end
function f(UBAH t: STR[]) -> I64 begin
    let p: STR[512] = \"@DIR@/v5.txt\";
    let seed: STR[8] = \"é€\";
    let w = code(file_write_text(p, seed));
    let a = code(file_read_text(p, t));
    text_clear(t);
    let b = code(file_read_at(p, 0, t));
    let c = code(stdin_read_line(t));
    return a + b + c + w;
end
let s: STR[16] = \"\"; let z = f(s); print z; print s;
";
    // Write 5 bytes, read them twice (5 + 5), then read the line `line` (4).
    for ms in LANGS {
        let found = outcome("point4_io", io, ms, Some(b"line\n"));
        assert_eq!(
            found,
            Outcome::Ran {
                stdout: "19\nline\n".to_string(),
                stderr: String::new(),
                exit: Some(0)
            },
            "Malay {ms}"
        );
    }
}

#[test]
fn v5_point_5_writable_views_pass_on_to_reads_print_and_text_len() {
    let source = "\
function read(t: STR[]) -> I64 begin print t; return text_len(t); end
function sink(UBAH t: STR[]) -> I64 begin text_append(t, \"!\"); return read(t); end
function use_part(t: STR[]) -> I64 begin return read(t[1..<text_len(t)]); end
function compare(t: STR[]) -> I64 begin if t == \"abc\" begin return 1; end return 0; end
function choose(t: STR[]) -> I64 begin match t begin \"abc\" => begin return 1; end, _ => begin return 0; end end return 0; end
let s: STR[8] = \"abc\";
let a = sink(s); print a; print compare(s); print choose(s); print text_len(s); print use_part(s);
";
    require_runs("point5_forwarding", source, "abc!\n4\n0\n0\n4\nbc!\n3\n");
}

#[test]
fn v5_point_6_overlap_is_by_root_and_by_value_field_copy_is_valid() {
    let overlap = "\
struct R begin t: STR[8]; u: STR[8]; n: I64; end
function ww(UBAH a: STR[], UBAH b: STR[]) -> I64 begin return 0; end
function wr(UBAH a: STR[], b: STR[]) -> I64 begin return 0; end
function rw(a: STR[], UBAH b: STR[]) -> I64 begin return 0; end
function wa(UBAH a: STR[], b: []I64) -> I64 begin return 0; end
function aw(a: []I64, UBAH b: STR[]) -> I64 begin return 0; end
function same(UBAH t: STR[]) -> I64 begin return ww(t, t); end
let r: R = R(\"a\", \"b\", 9);
let s: STR[8] = \"s\";
let a = ww(r.t, r.t);
let b = wr(r.t, r.u);
let c = rw(r.t, r.u);
let d = same(s);
let e = wa(r.t, [1, 2]);
let f = aw([1, 2], r.t);
";
    for order in [overlap, overlap] {
        for ms in LANGS {
            let found = outcome("point6_overlap", order, ms, None);
            assert!(
                codes(&found).contains(&"LDX-0074") || codes(&found).contains(&"LDX-0021"),
                "Malay {ms}: {found:?}"
            );
        }
    }

    let copied = "\
struct R begin before: I64; t: STR[8]; after: I64; end
function f(UBAH t: STR[], copy: STR[8]) -> I64 begin text_append(t, copy); return 0; end
let r: R = R(1, \"ab\", 2);
let z = f(r.t, r.t);
print r.before; print r.t; print r.after;
";
    require_runs("point6_by_value_copy", copied, "1\nabab\n2\n");
}

#[test]
fn v5_point_3_the_length_stays_in_the_callers_storage() {
    // Every read after a write, also through a passed-on view, sees the new length.
    let source = "\
function grow(UBAH t: STR[]) -> I64 begin text_push_byte(t, 66); return 0; end
function f(UBAH t: STR[]) -> I64 begin
    print text_len(t); let a = grow(t); print text_len(t); print t;
    text_clear(t); print text_len(t); return 0;
end
let s: STR[8] = \"a\";
let z = f(s); print text_len(s);
";
    require_runs("point3_length", source, "1\n2\naB\n0\n0\n");
}

#[test]
fn v5_point_6_every_overlap_pair_in_both_orders() {
    const PRE: &str = "\
struct R begin t: STR[8]; u: STR[8]; xs: [I64; 2]; end
function ww(UBAH a: STR[], UBAH b: STR[]) -> I64 begin return 0; end
function wr(UBAH a: STR[], b: STR[]) -> I64 begin return 0; end
function rw(a: STR[], UBAH b: STR[]) -> I64 begin return 0; end
function wa(UBAH a: STR[], b: []I64) -> I64 begin return 0; end
function aw(a: []I64, UBAH b: STR[]) -> I64 begin return 0; end
function wm(UBAH a: STR[], UBAH b: []I64) -> I64 begin return 0; end
function mw(UBAH a: []I64, UBAH b: STR[]) -> I64 begin return 0; end
function wi(UBAH a: STR[], INOUT b: STR[8]) -> I64 begin return 0; end
function iw(INOUT a: STR[8], UBAH b: STR[]) -> I64 begin return 0; end
function wl(UBAH a: STR[], b: R) -> I64 begin return 0; end
function lw(a: R, UBAH b: STR[]) -> I64 begin return 0; end
let xs: [I64; 2] = [1, 2];
let r: R = R(\"a\", \"b\", xs);
let s: STR[8] = \"s\";
";
    for (case, call) in [
        ("ww_fields", "ww(r.t, r.u)"),
        ("wr", "wr(r.t, r.u)"),
        ("rw", "rw(r.t, r.u)"),
        ("wa", "wa(r.t, r.xs)"),
        ("aw", "aw(r.xs, r.t)"),
        ("wm", "wm(r.t, r.xs)"),
        ("mw", "mw(r.xs, r.t)"),
        ("wi", "wi(s, s)"),
        ("iw", "iw(s, s)"),
        ("wl", "wl(r.t, r)"),
        ("lw", "lw(r, r.t)"),
    ] {
        require_code(
            &format!("overlap_{case}"),
            &format!("{PRE}let z = {call};\n"),
            &["LDX-0074"],
        );
    }
    require_code(
        "overlap_in_view_parameter",
        &format!("{PRE}function f(UBAH t: STR[]) -> I64 begin return ww(t, t); end\n"),
        &["LDX-0074"],
    );
    require_code(
        "later_argument_moves_root",
        "\
function eat(SINK s: STR[8]) -> I64 begin return 0; end
function f(UBAH t: STR[], n: I64) -> I64 begin return n; end
let s: STR[8] = \"s\";
let z = f(s, eat(s));
",
        &["LDX-0021"],
    );
}

#[test]
fn v5_point_7_sink_text_view_is_unsupported() {
    require_code(
        "point7_sink",
        "function f(SINK t: STR[]) -> I64 begin return 0; end\n",
        &["LDX-0115"],
    );
}

#[test]
fn v5_point_9_model_programs() {
    let source = "\
struct R begin name: STR[8]; end
struct N begin before: STR[4]; t: STR[4]; after: STR[4]; end
function glue(UBAH out: STR[], rows: []R, sep: STR[]) -> I64 begin
    text_clear(out);
    for i in 0..<array_len(rows) begin
        if i > 0 begin text_append(out, sep); end
        text_append(out, rows[i].name);
    end
    return text_len(out);
end
function label(UBAH out: STR[], n: I64) -> I64 begin
    text_copy(out, \"n=\"); text_append_i64(out, n); return 0;
end
function path(UBAH out: STR[], dir: STR[], name: STR[]) -> I64 begin
    text_copy(out, dir); text_push_byte(out, 47); text_append(out, name); return 0;
end
function dots(UBAH t: STR[], n: I64) -> I64 begin
    if n > 0 begin text_append(t, \".\"); return dots(t, n - 1); end
    return text_len(t);
end
let rows: [R; 3] = [R(\"a\"), R(\"é\"), R(\"c\")];
let out: STR[32] = \"\";
print glue(out, rows, \", \"); print out;
let a = label(out, 0 - 42); print out;
let b = path(out, \"usr\", \"lib\"); print out;
let small: STR[4] = \"\";
let medium: STR[33] = \"\";
let large: STR[4096] = \"\";
print dots(small, 4); print dots(medium, 33); print dots(large, 4096);
let n: N = N(\"left\", \"\", \"rite\");
print dots(n.t, 4); print n.before; print n.t; print n.after;
";
    let want = format!(
        "{}\na, é, c\nn=-42\nusr/lib\n4\n33\n4096\n4\nleft\n....\nrite\n",
        "a, é, c".len()
    );
    require_runs("point9_models", source, &want);
}

#[test]
fn v5_generic_and_imported_functions() {
    require_runs(
        "generic",
        "\
function add<T>(UBAH t: STR[], x: T) -> T begin text_append(t, \"+\"); return x; end
let s: STR[8] = \"\";
print add(s, 1); print add(s, true); print s;
",
        "1\n1\n++\n",
    );
    let lib = "public function put(UBAH t: STR[]) -> I64 begin text_copy(t, \"lib\"); return text_len(t); end\n";
    for ms in LANGS {
        let found = outcome_with(
            "imported",
            Some(lib),
            "import lib;\nlet s: STR[8] = \"\";\nprint lib.put(s); print s;\n",
            ms,
            None,
        );
        assert_eq!(
            found,
            Outcome::Ran {
                stdout: "3\nlib\n".to_string(),
                stderr: String::new(),
                exit: Some(0)
            },
            "Malay {ms}"
        );
    }
}

/// Exactly full and one byte over, for every writing built-in: a `UBAH STR[]`
/// behaves as `INOUT STR[N]`, the form that existed before.
#[test]
fn v5_point_4_every_writer_matches_fixed_capacity() {
    const PRE: &str = "\
function code(r: Result<I64, IoError>) -> I64 begin match r begin Ok(n) => begin return n; end, Err(e) => begin return 0 - 1; end end return 0; end
";
    // (case, body that writes `t`, stdin)
    let cases: [(&str, &str, &[u8]); 19] = [
        ("append_fit", "text_append(t, \"é\");", b""),
        ("append_over", "text_append(t, \"é!\");", b""),
        ("copy_fit", "text_copy(t, \"€a\");", b""),
        ("copy_over", "let v: STR[8] = \"😀a\"; text_copy(t, v);", b""),
        ("push_fit", "text_push_byte(t, 65); text_push_byte(t, 66);", b""),
        ("push_over", "text_push_byte(t, 65); text_push_byte(t, 66); text_push_byte(t, 67);", b""),
        ("i64_fit", "text_append_i64(t, 0 - 7);", b""),
        ("i64_over", "text_append_i64(t, 0 - 77);", b""),
        ("slice_fit", "let v: STR[8] = \"abcdé\"; text_slice(t, v, 2, 6);", b""),
        ("slice_over", "let v: STR[8] = \"abcdé\"; text_slice(t, v, 1, 6);", b""),
        ("clear", "text_clear(t);", b""),
        ("read_fit", "let v: STR[8] = \"é€\"; let p: STR[512] = \"@DIR@/f\"; let w = code(file_write_text(p, v[0..<2])); print code(file_read_text(p, t));", b""),
        ("read_over", "let p: STR[512] = \"@DIR@/f\"; let w = code(file_write_text(p, \"é€\")); print code(file_read_text(p, t));", b""),
        ("read_at_fit", "let p: STR[512] = \"@DIR@/f\"; let w = code(file_write_text(p, \"é€\")); print code(file_read_at(p, 2, t));", b""),
        ("read_at_cut", "let p: STR[512] = \"@DIR@/f\"; let w = code(file_write_text(p, \"abé€\")); print code(file_read_at(p, 0, t));", b""),
        ("stdin_fit", "print code(stdin_read_line(t));", "é€\n".as_bytes()),
        ("stdin_full", "print code(stdin_read_line(t));", b"abcd\n"),
        ("stdin_over", "print code(stdin_read_line(t));", "ab€\n".as_bytes()),
        ("stdin_end", "print code(stdin_read_line(t));", b""),
    ];
    let mut wrong = Vec::new();
    for (case, body, input) in cases {
        let program = |ty: &str| {
            format!(
                "{PRE}function f(INOUT t: {ty}) -> I64 begin {body} return 0; end\n\
                 let s: STR[4] = \"ab\";\nlet z = f(s); print text_len(s); print s;\n"
            )
        };
        for ms in LANGS {
            let view = outcome(case, &program("STR[]"), ms, Some(input));
            let fixed = outcome(case, &program("STR[4]"), ms, Some(input));
            assert!(matches!(fixed, Outcome::Ran { .. }), "{case}: {fixed:?}");
            if view != fixed {
                wrong.push(format!(
                    "{case}, Malay {ms}:\n fixed {fixed:?}\n view {view:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
