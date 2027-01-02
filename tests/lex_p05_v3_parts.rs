//! LEX-BC P0-5 card V3 (`OD-LEX-BC-P05-01`): parts `a[x..<y]` and `t[x..<y]` as
//! read views. The LDX-0237 and LDX-0238 texts are Owner-approved in
//! `docs/governance/reviews/lex-p05-v3-malay-review.md`.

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
        "ldx_p05v3_{case}_{ms}_{}_{}",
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

// Same-call root ownership, with a part as the view -----------------------------

const OWNED: &str = "\
struct H begin tag: STR[8]; rows: [[I64; 3]; 2]; end
function eat(SINK h: H) -> I64 begin return 1; end
function total(xs: []I64) -> I64 begin
    let t = 0;
    for i in 0..<array_len(xs) begin t += xs[i]; end
    return t;
end
function two(xs: []I64, n: I64) -> I64 begin return xs[0] + n; end
function add(a: I64, b: I64) -> I64 begin return a + b; end
let g: [[I64; 3]; 2] = [[1, 2, 3], [4, 5, 6]];
let h: H = H(\"h\", g);
";

fn owned_runs(case: &str, body: &str, out: &str) {
    check(&[(case, None, format!("{OWNED}{body}\n"), ran(out))]);
}

fn owned_is_rejected(case: &str, body: &str) {
    rejects(&[(case, None, format!("{OWNED}{body}\n"))], &["LDX-0021"]);
}

#[test]
fn a_part_call_then_a_move_of_its_root_in_the_same_expression_is_valid() {
    owned_runs("sum_eat", "print total(h.rows[0][0..<1]) + eat(h);", "2\n");
}

#[test]
fn a_part_call_as_an_earlier_argument_than_the_move_is_valid() {
    owned_runs(
        "add_eat",
        "print add(total(h.rows[0][0..<1]), eat(h));",
        "2\n",
    );
}

#[test]
fn a_move_before_a_part_of_its_root_is_rejected() {
    owned_is_rejected("eat_sum", "print eat(h) + total(h.rows[0][0..<1]);");
}

#[test]
fn a_later_argument_cannot_move_the_root_of_a_part() {
    owned_is_rejected("two_eat", "print two(h.rows[0][0..<1], eat(h));");
}

#[test]
fn a_later_nested_argument_cannot_move_the_root_of_a_part() {
    owned_is_rejected(
        "two_nested",
        "print two(h.rows[0][0..<1], total(h.rows[1][0..<1]) + eat(h));",
    );
}

#[test]
fn a_part_of_a_moved_root_is_rejected() {
    owned_is_rejected("moved", "print eat(h); print total(h.rows[0][0..<1]);");
}

#[test]
fn read_parts_share_a_root_but_not_with_inout() {
    const PRE: &str = "\
function both(x: []I64, y: []I64) -> I64 begin return x[0] * 10 + y[0]; end
function poke(x: []I64, INOUT a: [I64; 4]) -> I64 begin a[0] = 9; return x[0]; end
let a: [I64; 4] = [1, 2, 3, 4];
";
    check(&[(
        "two_reads",
        None,
        format!("{PRE}print both(a[0..<2], a[2..<4]); print both(a[0..<3], a[1..<4]);\n"),
        ran("13\n12\n"),
    )]);
    rejects(
        &[("overlap", None, format!("{PRE}print poke(a[2..<4], a);\n"))],
        &["LDX-0074"],
    );
}

// Ranges against an independent model -----------------------------------------

/// Half-open `[x..<y]`, valid only when `0 <= x <= y <= length`.
fn part<T>(data: &[T], x: i64, y: i64) -> Option<&[T]> {
    data.get(usize::try_from(x).ok()?..usize::try_from(y).ok()?)
}

/// A bound that is written so that no negative literal is needed.
fn bound(n: i64) -> String {
    match n {
        i64::MIN => "0 - 9223372036854775807 - 1".to_string(),
        n if n < 0 => format!("0 - {}", -n),
        n => n.to_string(),
    }
}

const SHOW_ARRAY: &str = "\
function show(v: []I64) -> I64 begin
    print array_len(v);
    for i in 0..<array_len(v) begin print v[i]; end
    return 0;
end
";

const SHOW_TEXT: &str = "\
function show(t: STR[]) -> I64 begin
    print text_len(t);
    print t;
    return 0;
end
";

fn shown_array(values: &[i64]) -> String {
    let items: String = values.iter().map(|v| format!("{v}\n")).collect();
    format!("{}\n{items}", values.len())
}

/// The bounds are parameters, so no range is known at compile time.
fn array_program(len: usize, pairs: &[(i64, i64)]) -> String {
    let fill = if len == 0 {
        "let a: [I64; 0] = [];".to_string()
    } else {
        format!("let a: [I64; {len}] = [0; {len}]; for i in 0..<{len} begin a[i] = i * 3 + 1; end")
    };
    let calls: String = pairs
        .iter()
        .enumerate()
        .map(|(i, (x, y))| format!("let z{i} = cut({}, {});\n", bound(*x), bound(*y)))
        .collect();
    format!(
        "{SHOW_ARRAY}function cut(x: I64, y: I64) -> I64 begin {fill} return show(a[x..<y]); end\n{calls}"
    )
}

fn text_program(text: &str, pairs: &[(i64, i64)]) -> String {
    let calls: String = pairs
        .iter()
        .enumerate()
        .map(|(i, (x, y))| format!("let z{i} = cut({}, {});\n", bound(*x), bound(*y)))
        .collect();
    format!(
        "{SHOW_TEXT}function cut(x: I64, y: I64) -> I64 begin let s: STR[16] = \"{text}\"; return show(s[x..<y]); end\n{calls}"
    )
}

/// All valid pairs run in one program; each invalid pair needs its own.
fn all_pairs(len: usize) -> (Vec<(i64, i64)>, Vec<(i64, i64)>) {
    let range = -1..=len as i64 + 1;
    range
        .clone()
        .flat_map(|x| range.clone().map(move |y| (x, y)))
        .partition(|&(x, y)| 0 <= x && x <= y && y <= len as i64)
}

#[test]
fn every_array_range_agrees_with_the_model() {
    let mut cases = Vec::new();
    for len in 0..=5usize {
        let data: Vec<i64> = (0..len as i64).map(|i| i * 3 + 1).collect();
        let (valid, mut invalid) = all_pairs(len);
        let want: String = valid
            .iter()
            .map(|&(x, y)| shown_array(part(&data, x, y).expect("valid pair")))
            .collect();
        cases.push(("array_valid", None, array_program(len, &valid), ran(&want)));
        invalid.extend([(0, i64::MAX), (i64::MIN, 0), (i64::MAX, i64::MAX)]);
        for (x, y) in invalid {
            assert!(part(&data, x, y).is_none());
            cases.push((
                "array_invalid",
                None,
                array_program(len, &[(x, y)]),
                failed("", 1001),
            ));
        }
    }
    check(&cases);
}

#[test]
fn every_text_range_agrees_with_the_model() {
    let mut cases = Vec::new();
    for len in 0..=5usize {
        let text = &"abcde"[..len];
        let (valid, mut invalid) = all_pairs(len);
        let want: String = valid
            .iter()
            .map(|&(x, y)| {
                let bytes = part(text.as_bytes(), x, y).expect("valid pair");
                format!("{}\n{}\n", bytes.len(), String::from_utf8_lossy(bytes))
            })
            .collect();
        cases.push(("text_valid", None, text_program(text, &valid), ran(&want)));
        invalid.extend([(0, i64::MAX), (i64::MIN, 0), (i64::MAX, i64::MAX)]);
        for (x, y) in invalid {
            assert!(part(text.as_bytes(), x, y).is_none());
            cases.push((
                "text_invalid",
                None,
                text_program(text, &[(x, y)]),
                failed("", 1003),
            ));
        }
    }
    check(&cases);
}

#[test]
fn a_bound_inside_a_character_is_1004() {
    let text = "é€";
    let mut cases = Vec::new();
    for x in 0..=text.len() {
        for y in x..=text.len() {
            let want = match text.get(x..y) {
                Some(s) => ran(&format!("{}\n{s}\n", s.len())),
                None => failed("", 1004),
            };
            let program = text_program(text, &[(x as i64, y as i64)]);
            cases.push(("utf8", None, program, want));
        }
    }
    check(&cases);
}

#[test]
fn an_empty_end_part_is_valid_and_has_no_elements() {
    let main = format!(
        "{SHOW_ARRAY}function at(v: []I64) -> I64 begin return v[0]; end\n\
         let a: [I64; 3] = [1, 2, 3];\nlet z = show(a[3..<3]);\nprint at(a[3..<3]);\n"
    );
    check(&[("empty_end", None, main, failed("0\n", 1001))]);
}

// Bases -----------------------------------------------------------------------

#[test]
fn every_base_of_an_array_part() {
    const PRE: &str = "\
struct R begin xs: [I64; 4]; end
let a: [I64; 4] = [1, 2, 3, 4];
let r: R = R(a);
let g: [[I64; 4]; 2] = [[5, 6, 7, 8], [9, 10, 11, 12]];
";
    let cases = [
        ("local", "let z = show(a[1..<3]);", vec![2, 3]),
        (
            "readonly_param",
            "function f(p: [I64; 4]) -> I64 begin return show(p[1..<3]); end let z = f(a);",
            vec![2, 3],
        ),
        (
            "inout_param",
            "function f(INOUT p: [I64; 4]) -> I64 begin return show(p[2..<4]); end let z = f(a);",
            vec![3, 4],
        ),
        ("field", "let z = show(r.xs[0..<2]);", vec![1, 2]),
        ("element", "let z = show(g[1][1..<4]);", vec![10, 11, 12]),
        (
            "view_param",
            "function f(v: []I64) -> I64 begin return show(v[1..<array_len(v)]); end let z = f(a);",
            vec![2, 3, 4],
        ),
        (
            "part_of_part",
            "function f(v: []I64) -> I64 begin return show(v[1..<2]); end let z = f(a[1..<4]);",
            vec![3],
        ),
    ];
    check(&cases.map(|(case, body, out)| {
        (
            case,
            None,
            format!("{SHOW_ARRAY}{PRE}{body}\n"),
            ran(&shown_array(&out)),
        )
    }));
}

#[test]
fn every_base_of_a_text_part() {
    const PRE: &str = "\
struct R begin name: STR[8]; end
let s: STR[8] = \"abcd\";
let r: R = R(\"wxyz\");
let rows: [R; 2] = [R(\"r0\"), R(\"pqrs\")];
";
    let cases = [
        ("local", "let z = show(s[1..<3]);", "bc"),
        (
            "readonly_param",
            "function f(p: STR[8]) -> I64 begin return show(p[1..<3]); end let z = f(s);",
            "bc",
        ),
        (
            "inout_param",
            "function f(INOUT p: STR[8]) -> I64 begin return show(p[2..<4]); end let z = f(s);",
            "cd",
        ),
        ("field", "let z = show(r.name[0..<2]);", "wx"),
        ("element_field", "let z = show(rows[1].name[1..<4]);", "qrs"),
        (
            "view_param",
            "function f(v: STR[]) -> I64 begin return show(v[1..<text_len(v)]); end let z = f(s);",
            "bcd",
        ),
        (
            "part_of_part",
            "function f(v: STR[]) -> I64 begin return show(v[1..<2]); end let z = f(s[1..<4]);",
            "c",
        ),
    ];
    check(&cases.map(|(case, body, out)| {
        let want = ran(&format!("{}\n{out}\n", out.len()));
        (case, None, format!("{SHOW_TEXT}{PRE}{body}\n"), want)
    }));
}

// Order -----------------------------------------------------------------------

#[test]
fn the_base_index_and_both_bounds_are_evaluated_once_left_to_right() {
    let main = "\
function pick() -> I64 begin print \"pick\"; return 1; end
function lo() -> I64 begin print \"lo\"; return 1; end
function hi() -> I64 begin print \"hi\"; return 3; end
function next() -> I64 begin print \"next\"; return 100; end
function f(v: []I64, n: I64) -> I64 begin return v[0] + v[1] + n; end
let g: [[I64; 4]; 2] = [[1, 2, 3, 4], [5, 6, 7, 8]];
print f(g[pick()][lo()..<hi()], next());
";
    check(&[(
        "once",
        None,
        main.to_string(),
        ran("pick\nlo\nhi\nnext\n113\n"),
    )]);
}

#[test]
fn a_part_is_formed_after_all_arguments() {
    const PRE: &str = "\
function clear(INOUT s: STR[16]) -> I64 begin text_clear(s); return 0; end
function renew(INOUT s: STR[16]) -> I64 begin text_copy(s, \"world!\"); return 0; end
function f(t: STR[], n: I64) -> I64 begin print t; return text_len(t); end
let s: STR[16] = \"hello\";
";
    let array = "\
function bump(INOUT a: [I64; 3]) -> I64 begin a[0] = 99; return 1; end
function first(xs: []I64, n: I64) -> I64 begin return xs[0] + n; end
let a: [I64; 3] = [1, 2, 3];
print first(a[0..<2], bump(a));
";
    check(&[
        (
            "cleared",
            None,
            format!("{PRE}print f(s[0..<text_len(s)], clear(s));\n"),
            failed("", 1003),
        ),
        (
            "new_bytes_old_bounds",
            None,
            format!("{PRE}print f(s[0..<text_len(s)], renew(s));\n"),
            ran("world\n5\n"),
        ),
        ("array_new_values", None, array.to_string(), ran("100\n")),
    ]);
}

// Generics, modules, recursion, loops -----------------------------------------

#[test]
fn generic_functions_take_parts() {
    let main = "\
function count<T>(xs: []T) -> I64 begin return array_len(xs); end
function at<T>(xs: []T, i: I64) -> T begin return xs[i]; end
function size<T>(x: T, t: STR[]) -> I64 begin return text_len(t); end
let a: [I64; 4] = [1, 2, 3, 4];
let s: STR[8] = \"abcd\";
print count(a[1..<4]); print at(a[2..<4], 1); print size(true, s[1..<3]);
";
    check(&[("generic", None, main.to_string(), ran("3\n4\n2\n"))]);
}

#[test]
fn an_imported_module_takes_parts() {
    const LIB: &str = "\
public struct H begin xs: [I64; 3]; end
public function count<T>(xs: []T) -> I64 begin return array_len(xs); end
public function head(xs: []I64) -> I64 begin return xs[0]; end
public function size(t: STR[]) -> I64 begin return text_len(t); end
";
    let main = "\
import lib;
let xs: [I64; 3] = [1, 2, 3];
let h: lib.H = lib.H(xs);
let s: STR[8] = \"abcd\";
print lib.head(xs[1..<3]); print lib.head(h.xs[2..<3]); print lib.count(h.xs[0..<2]); print lib.size(s[1..<4]);
";
    check(&[("imported", Some(LIB), main.to_string(), ran("2\n3\n2\n3\n"))]);
}

#[test]
fn recursion_over_a_shrinking_part() {
    let main = "\
function sum(xs: []I64) -> I64 begin
    if array_len(xs) == 0 begin return 0; end
    return xs[0] + sum(xs[1..<array_len(xs)]);
end
let a: [I64; 4] = [1, 2, 3, 4];
print sum(a);
";
    check(&[("recursion", None, main.to_string(), ran("10\n"))]);
}

/// Guard that already passes: `..` in a `for` header is not a part.
#[test]
fn for_ranges_are_unchanged() {
    let main = "\
let a: [I64; 2] = [1, 3];
for i in a[0]..<a[1] begin print i; end
for i in 0..<array_len(a) begin print a[i]; end
";
    check(&[("for_range", None, main.to_string(), ran("1\n2\n1\n3\n"))]);
}

// Diagnostics -----------------------------------------------------------------

/// Guard that already passes: a part needs both bounds.
#[test]
fn a_part_without_both_bounds_is_rejected() {
    let mut wrong = Vec::new();
    for range in ["..2", "1..", ".."] {
        let main = format!(
            "function f(v: []I64) -> I64 begin return 1; end\n\
             let a: [I64; 4] = [1, 2, 3, 4];\nprint f(a[{range}]);\n"
        );
        for ms in LANGS {
            let found = outcome("missing_bound", None, &main, ms);
            if codes(&found).is_empty() {
                wrong.push(format!("{range}, Malay {ms}: {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_bound_that_is_not_i64_gets_the_index_type_diagnostic() {
    const PRE: &str = "\
function f(v: []I64) -> I64 begin return 1; end
function g(t: STR[]) -> I64 begin return 1; end
let a: [I64; 4] = [1, 2, 3, 4];
let s: STR[8] = \"abcd\";
";
    let mut wrong = Vec::new();
    for ms in LANGS {
        let run = |body: &str| outcome("bound_type", None, &format!("{PRE}{body}\n"), ms);
        let index = run("print a[true];");
        assert!(!codes(&index).is_empty(), "{index:?}");
        for body in [
            "print f(a[true..<2]);",
            "print f(a[0..<true]);",
            "print g(s[true..<2]);",
            "print g(s[0..<true]);",
        ] {
            let found = run(body);
            if found != index {
                wrong.push(format!("{body}, Malay {ms}: want {index:?}, got {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_part_in_any_other_position_is_ldx_0237() {
    const PRE: &str = "\
struct R begin xs: [I64; 2]; end
enum E begin A([I64; 2]); end
function by_value(xs: [I64; 2]) -> I64 begin return 1; end
function by_inout(INOUT xs: [I64; 2]) -> I64 begin return 1; end
function by_sink(SINK xs: [I64; 2]) -> I64 begin return 1; end
function fixed_text(t: STR) -> I64 begin return 1; end
function view(v: []I64) -> I64 begin return 1; end
let a: [I64; 4] = [1, 2, 3, 4];
let s: STR[8] = \"abcd\";
";
    let mut wrong = Vec::new();
    for (case, body) in [
        ("local", "let b = a[1..<3];"),
        ("text_local", "let b = s[1..<3];"),
        ("assign", "let b: [I64; 2] = [0, 0]; b = a[1..<3];"),
        ("print", "print a[1..<3];"),
        (
            "returned",
            "function r(p: [I64; 4]) -> [I64; 2] begin return p[1..<3]; end",
        ),
        ("element", "let b = [a[1..<3]];"),
        ("constructor", "let b: R = R(a[1..<3]);"),
        ("payload", "let b: E = E::A(a[1..<3]);"),
        ("by_value", "print by_value(a[1..<3]);"),
        ("by_inout", "print by_inout(a[1..<3]);"),
        ("by_sink", "print by_sink(a[1..<3]);"),
        ("fixed_text", "print fixed_text(s[1..<3]);"),
        ("indexed", "print a[1..<3][0];"),
        ("chain", "print view(a[0..<3][0..<1]);"),
    ] {
        one_error(
            case,
            &format!("{PRE}{body}\n"),
            "LDX-0237",
            "A part `[x..<y]` can be used only as an argument for a parameter of type `[]T` or `STR[]`",
            "Bahagian `[x..<y]` hanya boleh digunakan sebagai argumen untuk parameter berjenis `[]T` atau `STR[]`",
            &mut wrong,
        );
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// LDX-0237 replaces only the errors that the part itself causes.
#[test]
fn a_misplaced_part_does_not_hide_other_errors() {
    let main = "import lib;\nlet a: [I64; 4] = [1, 2, 3, 4];\nlet b = a[1..<3]; let c: Bool = 5;\n";
    let lib = "public function g() -> I64 begin\n    let x: I64 = 1;\n    let y: Bool = 5;\n    return x;\nend\n";
    for ms in LANGS {
        let found = outcome("beside", Some(lib), main, ms);
        let mut found = codes(&found);
        found.sort_unstable();
        assert_eq!(found, ["LDX-0030", "LDX-0030", "LDX-0237"], "Malay {ms}");
    }
}

#[test]
fn a_constant_range_outside_a_fixed_array_is_ldx_0238() {
    let mut wrong = Vec::new();
    for (case, len, start, end) in [
        ("reversed", 4, "3", "1"),
        ("negative_start", 4, "-1", "2"),
        ("negative_end", 4, "0", "-1"),
        ("end_past", 4, "0", "5"),
        ("start_past", 4, "5", "5"),
        ("empty_array", 0, "0", "1"),
        ("largest", 4, "0", "9223372036854775807"),
    ] {
        let values = if len == 0 { "[]" } else { "[1, 2, 3, 4]" };
        let main = format!(
            "function f(v: []I64) -> I64 begin return 1; end\n\
             let a: [I64; {len}] = {values};\nprint f(a[{start}..<{end}]);\n"
        );
        one_error(
            case,
            &main,
            "LDX-0238",
            &format!("The part `[{start}..<{end}]` is not valid for length {len}"),
            &format!("Bahagian `[{start}..<{end}]` tidak sah untuk panjang {len}"),
            &mut wrong,
        );
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_part_of_a_call_result_must_be_stored_first() {
    const PRE: &str = "\
struct R begin xs: [I64; 2]; name: STR[8]; end
function mk() -> [I64; 2] begin let a: [I64; 2] = [1, 2]; return a; end
function rec() -> R begin return R(mk(), \"ab\"); end
function text() -> STR[8] begin return \"ab\"; end
function f(v: []I64) -> I64 begin return 1; end
function g(t: STR[]) -> I64 begin return 1; end
";
    let mut wrong = Vec::new();
    for (case, call, name) in [
        ("array_result", "print f(mk()[0..<1]);", "f"),
        ("array_field", "print f(rec().xs[0..<1]);", "f"),
        ("text_result", "print g(text()[0..<1]);", "g"),
        ("text_field", "print g(rec().name[0..<1]);", "g"),
    ] {
        one_error(
            case,
            &format!("{PRE}{call}\n"),
            "LDX-0234",
            &format!("Argument 1 of `{name}` must be stored first, because the function uses it in place; store it in a `let`"),
            &format!("Argumen 1 bagi `{name}` mesti disimpan dahulu, kerana fungsi menggunakannya terus di tempatnya; simpan dalam `BINA`"),
            &mut wrong,
        );
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// V5 accepts a writable text view; a part of a text still cannot be written.
#[test]
fn writable_text_views_are_accepted_and_their_parts_are_not() {
    const F: &str = "function f(INOUT v: STR[]) -> I64 begin return text_len(v); end\n\
                     let s: STR[8] = \"abcd\";\n";
    check(&[("ubah_text", None, format!("{F}print f(s);\n"), ran("4\n"))]);
    rejects(
        &[("ubah_text_part", None, format!("{F}print f(s[1..<3]);\n"))],
        &["LDX-0240"],
    );
}

// Built-ins ---------------------------------------------------------------------

#[test]
fn every_reading_built_in_takes_a_part() {
    let main = "\
function use_view(v: STR[]) -> I64 begin print v[0..<1]; print text_len(v[1..<2]); return 0; end
let s: STR[16] = \"abcd\";
let d: STR[16] = \"<\";
print s[1..<3];
print text_len(s[1..<3]);
print text_scalar_count(s[0..<4]);
print text_byte_at(s[1..<3], 0);
print text_eq(s[1..<3], s[1..<3]);
print text_eq(s[0..<1], s[1..<2]);
text_append(d, s[1..<3]); print d;
text_copy(d, s[2..<4]); print d;
text_slice(d, s[1..<4], 1, 3); print d;
text_copy(s, s[1..<4]); print s;
let z = use_view(s);
let a: [I64; 4] = [1, 2, 3, 4];
print array_len(a[1..<4]);
";
    let want = "bc\n2\n4\n98\n1\n0\n<bc\ncd\ncd\nbcd\nb\n1\n3\n";
    check(&[("built_ins", None, main.to_string(), ran(want))]);
}

#[test]
fn io_built_ins_take_parts() {
    let main = "\
let path: STR[4096] = \"@DIR@/f.txtZZ\";
let text: STR[16] = \"0hello1\";
let buf: STR[16] = \"\";
let n: I64 = text_len(path) - 2;
match file_write_text(path[0..<n], text[1..<6]) begin Ok(x) => begin print x; end, Err(e) => begin print 0; end end
print file_exists(path[0..<n]);
match file_read_text(path[0..<n], buf) begin Ok(x) => begin print buf; end, Err(e) => begin print 0; end end
match file_read_at(path[0..<n], 1, buf) begin Ok(x) => begin print buf; end, Err(e) => begin print 0; end end
match stdout_write(text[1..<6]) begin Ok(x) => begin print x; end, Err(e) => begin print 0; end end
";
    check(&[(
        "io",
        None,
        main.to_string(),
        ran("5\n1\nhello\nello\nhello5\n"),
    )]);
}

#[test]
fn a_built_in_forms_a_part_after_its_later_arguments() {
    let main = "\
function clear(INOUT s: STR[16]) -> I64 begin text_clear(s); return 0; end
let s: STR[16] = \"hello\";
print text_byte_at(s[0..<5], clear(s));
";
    check(&[("late", None, main.to_string(), failed("", 1003))]);
}

#[test]
fn a_built_in_cannot_write_through_a_part() {
    const PRE: &str = "let s: STR[8] = \"abcd\";\n";
    let cases = [
        ("clear", "text_clear(s[0..<1]);"),
        ("copy", "text_copy(s[0..<1], \"x\");"),
        ("append", "text_append(s[0..<1], \"x\");"),
        ("push", "text_push_byte(s[0..<1], 65);"),
        ("number", "text_append_i64(s[0..<1], 1);"),
        ("slice", "text_slice(s[0..<1], \"ab\", 0, 1);"),
    ]
    .map(|(case, body)| (case, None, format!("{PRE}{body}\n")));
    rejects(&cases, &["LDX-0235"]);
}

#[test]
fn a_part_is_not_a_target_or_an_operand() {
    const PRE: &str = "\
let a: [I64; 4] = [1, 2, 3, 4];
let b: [I64; 2] = [0, 0];
let s: STR[8] = \"abcd\";
";
    let cases = [
        ("target", "a[0..<2] = b;"),
        ("replace", "let x = replace(a[0..<2], b);"),
        ("swap", "swap(a[0..<2], b);"),
        ("equality", "print s[0..<1] == \"a\";"),
        (
            "scrutinee",
            "match s[0..<1] begin \"a\" => begin print 1; end, _ => begin print 2; end end",
        ),
        ("element_of", "a[0..<2][0] = 1;"),
    ]
    .map(|(case, body)| (case, None, format!("{PRE}{body}\n")));
    rejects(&cases, &["LDX-0237"]);
    // A compound assignment writes and reads the part: one error for each.
    let main = format!("{PRE}a[0..<2] += 1;\n");
    rejects(&[("compound", None, main)], &["LDX-0237", "LDX-0237"]);
}

#[test]
fn global_constants_are_bounds() {
    let main = format!(
        "{SHOW_ARRAY}const LO: I64 = 1; const HI: I64 = 3;\n\
         let a: [I64; 4] = [1, 2, 3, 4];\nlet z = show(a[LO..<HI]);\n"
    );
    check(&[("constants", None, main, ran(&shown_array(&[2, 3])))]);
}

#[test]
fn text_append_reads_its_destination_after_the_bounds_ran() {
    let main = "\
function clear(INOUT d: STR[16]) -> I64 begin text_clear(d); return 2; end
let d: STR[16] = \"old\";
let s: STR[8] = \"abcd\";
text_append(d, s[0..<clear(d)]);
print d;
";
    check(&[("append_order", None, main.to_string(), ran("ab\n"))]);
}

#[test]
fn a_later_argument_cannot_move_the_root_of_a_part_in_a_built_in() {
    owned_is_rejected("built_in_eat", "print text_byte_at(h.tag[0..<1], eat(h));");
}
