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
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "ldx_p05v5_{case}_{ms}_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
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

    require_code(
        "point1_forbidden",
        "\
function mutate(UBAH t: STR[]) -> I64 begin text_clear(t); return 0; end
function make() -> STR[8] begin return \"abc\"; end
function ro(p: STR[8]) -> I64 begin return mutate(p); end
struct R begin t: STR[8]; end
function ro_field(p: R) -> I64 begin return mutate(p.t); end
function read(t: STR[]) -> I64 begin return mutate(t); end
let s: STR[8] = \"abc\";
let r: R = R(\"abc\");
let a = mutate(\"abc\");
let b = mutate(make());
let c = ro(s);
let d = ro_field(r);
let e = read(s);
let f = mutate(s[0..2]);
",
        &["LDX-0234"],
    );
    require_exact_message(
        "point1_text_part",
        "function mutate(UBAH t: STR[]) -> I64 begin return 0; end\nlet s: STR[8] = \"abc\";\nlet z = mutate(s[0..2]);\n",
        "LDX-0240",
        "Error: A part of a text cannot be written; pass the whole text",
        "Ralat: Bahagian teks tidak boleh ditulis; hantar seluruh teks itu",
    );
    require_code(
        "point1_unsized",
        "function mutate(UBAH t: STR) -> I64 begin return 0; end\nlet s: STR[8] = \"abc\";\nlet z = mutate(s);\n",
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
            "Error: Parameter `t` cannot be assigned as a whole; use text_copy(t, ...)",
            "Ralat: Parameter `t` tidak boleh diberi nilai seluruhnya; guna teks_salin(t, ...)",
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
    let c = stdin_read_line(t);
    return a + b + c + w;
end
let s: STR[16] = \"\"; let z = f(s); print s;
";
    // These paths are intentionally end-to-end and are expected to be RED on V4.
    for ms in LANGS {
        let found = outcome("point4_io", io, ms, Some(b"line\n"));
        assert!(
            matches!(found, Outcome::Ran { .. }),
            "Malay {ms}: {found:?}"
        );
    }
}

#[test]
fn v5_point_5_writable_views_pass_on_to_reads_print_and_text_len() {
    let source = "\
function read(t: STR[]) -> I64 begin print t; return text_len(t); end
function sink(UBAH t: STR[]) -> I64 begin text_append(t, \"!\"); return read(t); end
function use_part(t: STR[]) -> I64 begin return read(t[1..text_len(t)]); end
function compare(t: STR[]) -> I64 begin if t == \"abc\" begin return 1; end return 0; end
function choose(t: STR[]) -> I64 begin match t begin \"abc\" => begin return 1; end, _ => begin return 0; end end return 0; end
let s: STR[8] = \"abc\";
let a = sink(s); print a; print compare(s); print choose(s); print text_len(s); print use_part(s);
";
    require_runs("point5_forwarding", source, "abc!\n4\n0\n0\n4\nbc\n2\n");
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
