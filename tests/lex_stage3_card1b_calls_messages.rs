//! LEX-BC Stage 3 Card 1b: calls through a field or a call result, `FN` self
//! references, and diagnostic positions. Cases run from the root file and from
//! an imported module, in English and Malay, unless the case says otherwise.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

static NEXT: AtomicUsize = AtomicUsize::new(0);
const COMPILE_LIMIT: Duration = Duration::from_secs(60);

fn malay(source: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for c in source.chars().chain(std::iter::once('\0')) {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        out.push_str(match word.as_str() {
            "public" => "AWAM",
            "function" => "FUNGSI",
            "struct" => "BENTUK",
            "import" => "GUNA",
            "begin" => "MULA",
            "end" => "TAMAT",
            "let" => "BINA",
            "print" => "PAPAR",
            "return" => "PULANG",
            "if" => "JIKA",
            "INOUT" => "UBAH",
            "FN" => "FUNGSI",
            "Some" => "ADA",
            "None" => "TIADA",
            "Ok" => "JADI",
            "Err" => "RALAT",
            other => other,
        });
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

type Files = Vec<(String, String)>;

struct Project(PathBuf);

impl Project {
    fn new(files: &Files) -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("ldx_card1b_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project");
        for (file, source) in files {
            std::fs::write(dir.join(file), source).expect("write source");
        }
        Self(dir)
    }

    /// A compiler that does not end, or dies by a signal, is a failure.
    fn compiler(&self, args: &[&str]) -> (bool, String) {
        let log = self.0.join("compile.log");
        let file = std::fs::File::create(&log).expect("create log");
        let mut child = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .current_dir(&self.0)
            .env_remove("LOGICODEX_LANG")
            .args(args)
            .stdout(Stdio::from(file.try_clone().expect("clone log")))
            .stderr(Stdio::from(file))
            .spawn()
            .expect("run compiler");
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().expect("wait for compiler") {
                break status;
            }
            if start.elapsed() > COMPILE_LIMIT {
                let _ = child.kill();
                let _ = child.wait();
                panic!("compiler did not end within {COMPILE_LIMIT:?}");
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let text = String::from_utf8_lossy(&std::fs::read(&log).expect("read log")).into_owned();
        assert!(status.code().is_some(), "compiler died: {status}\n{text}");
        (status.success(), text)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn exported(decls: &str) -> String {
    decls
        .lines()
        .map(|line| {
            if ["struct ", "function "].iter().any(|i| line.starts_with(i)) {
                format!("public {line}\n")
            } else {
                format!("{line}\n")
            }
        })
        .collect()
}

struct Variant {
    label: String,
    lang: &'static str,
    /// The file that holds `decls` and `body`.
    file: &'static str,
    files: Files,
}

/// `body` is top-level code in the root variant and the body of `ops.run()` in
/// the module variant. `helpers` are further modules, the same in both.
fn variants(decls: &str, body: &str, helpers: &[(&str, &str)]) -> Vec<Variant> {
    let imports: String = helpers
        .iter()
        .map(|(name, _)| format!("import {name};\n"))
        .collect();
    let root = vec![("main.ldx".to_string(), format!("{imports}{decls}\n{body}"))];
    let module = vec![
        (
            "main.ldx".to_string(),
            "import ops;\nprint ops.run();\n".to_string(),
        ),
        (
            "ops.ldx".to_string(),
            format!(
                "{imports}{}\npublic function run() -> I64 begin\n{body}\nreturn 0;\nend\n",
                exported(decls)
            ),
        ),
    ];
    let mut all = Vec::new();
    for (place, file, mut files) in [("root", "main.ldx", root), ("module", "ops.ldx", module)] {
        for (name, source) in helpers {
            files.push((format!("{name}.ldx"), source.to_string()));
        }
        for lang in ["en", "ms"] {
            let files = files
                .iter()
                .map(|(f, s)| {
                    let s = if lang == "ms" { malay(s) } else { s.clone() };
                    (f.clone(), s)
                })
                .collect();
            all.push(Variant {
                label: format!("{place}/{lang}"),
                lang,
                file,
                files,
            });
        }
    }
    all
}

fn report(failures: Vec<String>) {
    assert!(
        failures.is_empty(),
        "{} variant(s) failed\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// `expected` is what `body` prints; the module variant also prints `run()`.
fn execute_with(decls: &str, body: &str, helpers: &[(&str, &str)], expected: &str) {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    let mut failures = Vec::new();
    for variant in variants(decls, body, helpers) {
        let project = Project::new(&variant.files);
        let (ok, text) = project.compiler(&["compile", "main.ldx"]);
        if !ok {
            failures.push(format!("[{}] {text}", variant.label));
            continue;
        }
        let out = Command::new(project.0.join("main"))
            .output()
            .expect("run binary");
        let tail = if variant.file == "ops.ldx" { "0\n" } else { "" };
        let got = String::from_utf8_lossy(&out.stdout);
        if !out.status.success() || got != format!("{expected}{tail}") {
            failures.push(format!("[{}] {} {got:?}", variant.label, out.status));
        }
    }
    report(failures);
}

fn execute(decls: &str, body: &str, expected: &str) {
    execute_with(decls, body, &[], expected);
}

/// `(code, span, message)` of each diagnostic in a compiler report.
fn diagnostics(text: &str) -> Vec<(String, String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if let Some(code) = line.strip_prefix("code: ") {
            let span = lines.get(at + 1).copied().unwrap_or_default();
            let message = lines.get(at + 2).copied().unwrap_or_default();
            found.push((code.to_string(), span.to_string(), message.to_string()));
        }
    }
    found
}

/// `:line:col-line:col` of the last `needle` in `source`; the end is exclusive.
fn span_of_last(source: &str, needle: &str) -> String {
    let at = source.rfind(needle).expect("needle in source");
    let line = source[..at].matches('\n').count() + 1;
    let column = at - source[..at].rfind('\n').map_or(0, |n| n + 1) + 1;
    format!(":{line}:{column}-{line}:{}", column + needle.len())
}

/// Every variant reports exactly one diagnostic `code`, and `check` accepts it.
fn one_error(
    decls: &str,
    body: &str,
    helpers: &[(&str, &str)],
    code: &str,
    check: impl Fn(&Variant, &str, &str) -> bool,
) {
    let mut failures = Vec::new();
    for variant in variants(decls, body, helpers) {
        let project = Project::new(&variant.files);
        let (ok, text) = project.compiler(&["--lang", variant.lang, "check", "main.ldx"]);
        let found = diagnostics(&text);
        let good = !ok
            && found.len() == 1
            && found[0].0 == code
            && check(&variant, &found[0].1, &found[0].2);
        if !good {
            failures.push(format!("[{}] {text}", variant.label));
        }
    }
    report(failures);
}

const FNS: &str = "function inc(x: I64) -> I64 begin return x + 1; end\n\
function dbl(x: I64) -> I64 begin return x * 2; end\n";

// ---- calls without a local -------------------------------------------------

#[test]
fn a_function_in_a_field_is_called() {
    execute(
        &format!(
            "{FNS}struct S begin f: FN(I64) -> I64; end\n\
struct T begin s: S; end\n\
function through(s: S) -> I64 begin return s.f(20); end"
        ),
        "let s: S = S(inc);\nprint s.f(8);\nprint through(S(dbl));\nlet t: T = T(s);\nprint t.s.f(1);\n",
        "9\n40\n2\n",
    );
}

#[test]
fn a_function_in_a_generic_struct_field_is_called() {
    execute(
        &format!("{FNS}struct B<T> begin f: FN(T) -> T; end\nfunction go<T>(b: B<T>, x: T) -> T begin return b.f(x); end"),
        "let b: B<I64> = B(inc);\nprint b.f(8);\nprint go(b, 4);\n",
        "9\n5\n",
    );
}

#[test]
fn the_result_of_a_call_is_called() {
    execute_with(
        &format!(
            "{FNS}struct M begin giv: FN() -> FN(I64) -> I64; end\n\
function give() -> FN(I64) -> I64 begin return dbl; end\n\
function gf(k: I64) -> Option<FN(I64) -> I64> begin return Some(inc); end\n\
function use_try() -> Option<I64> begin\n let k: I64 = 1;\n return Some(gf(k)?(4));\nend"
        ),
        "let m: M = M(give);\nprint m.giv()(9);\nprint lib.giv()(9);\n\
match use_try() begin\n Some(v) => begin print v; end,\n None => begin print 0; end\nend\n",
        &[(
            "lib",
            "public function triple(x: I64) -> I64 begin return x * 3; end\n\
public function giv() -> FN(I64) -> I64 begin return triple; end\n",
        )],
        "18\n27\n5\n",
    );
}

#[test]
fn the_reference_is_evaluated_once_and_before_the_arguments() {
    execute(
        &format!(
            "{FNS}struct S begin f: FN(I64) -> I64; end\n\
function change(INOUT s: S) -> I64 begin s.f = dbl; return 5; end\n\
function order(INOUT s: S) begin\n print s.f(change(s));\n print s.f(5);\nend\n\
function arg() -> I64 begin print 200; return 5; end\n\
function give() -> FN(I64) -> I64 begin print 100; return inc; end\n\
function maybe() -> Option<FN(I64) -> I64> begin print 300; return Some(inc); end\n\
function tried() -> Option<I64> begin return Some(maybe()?(arg())); end\n\
struct G begin g: FN() -> FN(I64) -> I64; end"
        ),
        "let s: S = S(inc);\norder(s);\nlet g: G = G(give);\nprint g.g()(arg());\n\
match tried() begin\n Some(v) => begin print v; end,\n None => begin print 0; end\nend\n",
        "6\n10\n100\n200\n6\n300\n200\n6\n",
    );
}

#[test]
fn a_module_call_keeps_its_meaning_when_a_local_has_the_module_name() {
    execute_with(
        &format!("{FNS}struct S begin f: FN(I64) -> I64; end"),
        "let lib: S = S(inc);\nprint lib.f(1);\n",
        &[(
            "lib",
            "public function f(x: I64) -> I64 begin return x + 100; end\n",
        )],
        "101\n",
    );
}

// ---- FN self reference ------------------------------------------------------

#[test]
fn a_struct_holds_a_function_of_itself() {
    execute(
        "struct S begin f: FN(S) -> I64; n: I64; end\n\
function read(s: S) -> I64 begin return s.n; end",
        "let s: S = S(read, 7);\nprint s.f(s);\n",
        "7\n",
    );
}

/// `STR[N]` takes a type id of its own, next to the struct's early one.
#[test]
fn a_struct_with_owned_text_holds_a_function_of_itself() {
    execute(
        "struct S begin t: STR[8]; f: FN(S) -> I64; g: FN(FN(S) -> I64) -> I64; n: I64; end\n\
function read(s: S) -> I64 begin return s.n; end\n\
function apply(f: FN(S) -> I64) -> I64 begin return 2; end",
        "let s: S = S(\"hi\", read, apply, 7);\nprint s.f(s);\nprint s.g(read);\n",
        "7\n2\n",
    );
}

#[test]
fn a_struct_with_owned_text_and_self_function_works_from_a_module() {
    execute_with(
        "struct S begin t: STR[8]; f: FN(S) -> I64; n: I64; end\n\
function read(s: S) -> I64 begin return s.n; end",
        "let s: S = S(\"hi\", read, 7);\nprint s.f(s);\n",
        &[],
        "7\n",
    );
}

#[test]
fn a_generic_struct_holds_a_function_of_itself() {
    execute(
        "struct N<T> begin f: FN(N<T>) -> T; v: T; end\n\
function read(n: N<I64>) -> I64 begin return n.v; end",
        "let n: N<I64> = N(read, 3);\nprint n.f(n);\n",
        "3\n",
    );
}

#[test]
fn a_struct_that_contains_itself_by_value_is_still_rejected() {
    for decls in [
        "struct S begin n: S; end",
        "struct S begin f: FN(S) -> I64; n: S; end",
        "struct N<T> begin n: N<T>; end\nfunction f(n: N<I64>) begin end",
    ] {
        one_error(decls, "", &[], "LDX-0096", |_, _, _| true);
    }
}

#[test]
fn a_function_of_its_own_struct_can_recurse() {
    execute(
        "struct S begin f: FN(S, I64) -> I64; end\n\
function sum(s: S, n: I64) -> I64 begin\n if n == 0 begin return 0; end\n return n + s.f(s, n - 1);\nend",
        "let s: S = S(sum);\nprint s.f(s, 4);\n",
        "10\n",
    );
}

// ---- messages ---------------------------------------------------------------

#[test]
fn a_call_through_a_field_that_holds_no_function_names_the_field() {
    for (decls, body) in [
        (
            "struct S begin count: I64; end",
            "let s: S = S(1);\nprint s.count(8);\n",
        ),
        (
            "struct S begin count: I64; end\nstruct T begin s: S; end",
            "let t: T = T(S(1));\nlet n: I64 = t.s.count(8);\n",
        ),
        (
            "struct B<T> begin count: T; end",
            "let b: B<I64> = B(1);\nb.count();\n",
        ),
    ] {
        one_error(decls, body, &[], "LDX-0215", |variant, _, message| {
            message
                == match variant.lang {
                    "en" => "Error: Field `count` of type I64 is not a function",
                    _ => "Ralat: Medan `count` berjenis I64 bukan fungsi",
                }
        });
    }
}

#[test]
fn sleep_with_a_wrong_argument_has_a_position() {
    one_error("", "sleep(true);\n", &[], "LDX-0069", |variant, span, _| {
        let source = &variant
            .files
            .iter()
            .find(|f| f.0 == variant.file)
            .unwrap()
            .1;
        let line = source[..source.find("sleep").unwrap()]
            .matches('\n')
            .count()
            + 1;
        span.contains(&format!("{}:{line}:", variant.file))
    });
}

#[test]
fn spawn_with_a_wrong_argument_shows_the_source_types() {
    // An actor cannot be declared in a module (LDX-0109): root file only.
    for lang in ["en", "ms"] {
        for (args, code, needles) in [
            ("true", "LDX-0069", ["`W`", "I64", "Bool"]),
            ("1, 2", "LDX-0067", ["`W`", "1", "2"]),
        ] {
            let source = format!("actor W(a: I64) begin end\nspawn W({args});\n");
            let project = Project::new(&vec![("main.ldx".to_string(), source)]);
            let (ok, text) = project.compiler(&["--lang", lang, "check", "main.ldx"]);
            let found = diagnostics(&text);
            assert!(!ok && found.len() == 1, "{text}");
            assert_eq!(found[0].0, code, "{text}");
            assert!(found[0].1.contains("main.ldx:2:"), "{text}");
            assert!(needles.iter().all(|n| found[0].2.contains(n)), "{text}");
            assert!(!text.contains("CallableId"), "{text}");
        }
    }
}

#[test]
fn type_arguments_on_a_plain_struct_say_it_is_not_a_generic_type() {
    one_error(
        "struct S begin n: I64; end",
        "let x: S<I64> = S(1);\n",
        &[],
        "LDX-0007",
        |variant, _, message| {
            // An imported module's types are shown with the module name.
            let name = if variant.file == "ops.ldx" {
                "ops.S"
            } else {
                "S"
            };
            message
                == match variant.lang {
                    "en" => format!("Error: `{name}` is not a generic type"),
                    _ => format!("Ralat: `{name}` bukan jenis generik"),
                }
        },
    );
}

/// `bad` is the wrong function; the diagnostic marks exactly `marked`.
fn marks(decls: &str, body: &str, helpers: &[(&str, &str)], marked: &str) {
    let decls = format!(
        "{FNS}function bad(b: Bool) -> I64 begin return 1; end\n\
function take(f: FN(I64) -> I64) -> I64 begin return 1; end\n\
struct S begin f: FN(I64) -> I64; end\n\
struct W begin f: FN(Bool) -> I64; end\n{decls}"
    );
    one_error(&decls, body, helpers, "LDX-0207", |variant, span, _| {
        let source = &variant
            .files
            .iter()
            .find(|f| f.0 == variant.file)
            .unwrap()
            .1;
        span.ends_with(&span_of_last(source, marked)) && span.contains(variant.file)
    });
}

#[test]
fn a_function_mismatch_marks_the_value_in_a_binding_or_argument() {
    marks("", "let g: FN(I64) -> I64 = bad;\n", &[], "bad");
    marks("", "let g: FN(I64) -> I64 = inc;\ng = bad;\n", &[], "bad");
    marks("", "print take(bad);\n", &[], "bad");
    marks("", "let s: S = S(bad);\n", &[], "bad");
    marks("", "let s: S = S(inc);\ns.f = bad;\n", &[], "bad");
    marks("", "let a: [FN(I64) -> I64; 2] = [inc, bad];\n", &[], "bad");
}

#[test]
fn a_function_mismatch_marks_the_value_in_a_return() {
    marks(
        "function r() -> FN(I64) -> I64 begin return bad; end",
        "",
        &[],
        "bad",
    );
    marks(
        "function r(w: W) -> FN(I64) -> I64 begin return w.f; end",
        "",
        &[],
        "w.f",
    );
    marks(
        "function r(w: [FN(Bool) -> I64; 1]) -> FN(I64) -> I64 begin return w[0]; end",
        "",
        &[],
        "w[0]",
    );
}

#[test]
fn a_function_mismatch_marks_the_value_in_some_ok_and_err() {
    marks(
        "",
        "let o: Option<FN(I64) -> I64> = Some(bad);\n",
        &[],
        "bad",
    );
    marks(
        "",
        "let o: Result<FN(I64) -> I64, I64> = Ok(bad);\n",
        &[],
        "bad",
    );
    marks(
        "",
        "let o: Result<I64, FN(I64) -> I64> = Err(bad);\n",
        &[],
        "bad",
    );
    marks(
        "function r() -> Option<FN(I64) -> I64> begin return Some(bad); end",
        "",
        &[],
        "bad",
    );
    marks(
        "function r() -> Result<FN(I64) -> I64, I64> begin return Ok(bad); end",
        "",
        &[],
        "bad",
    );
    marks(
        "function r() -> Result<I64, FN(I64) -> I64> begin return Err(bad); end",
        "",
        &[],
        "bad",
    );
    marks(
        "",
        "let w: W = W(bad);\nlet o: Option<FN(I64) -> I64> = Some(w.f);\n",
        &[],
        "w.f",
    );
}

#[test]
fn a_function_mismatch_marks_the_value_in_a_module_or_field_call() {
    let lib = [(
        "lib",
        "public function take(f: FN(I64) -> I64) -> I64 begin return 1; end\n\
public function two(a: FN(Bool) -> I64, b: FN(I64) -> I64) -> I64 begin return 1; end\n\
public function wrong(b: Bool) -> I64 begin return 1; end\n\
public function get() -> FN(Bool) -> I64 begin return wrong; end\n",
    )];
    marks("", "print lib.take(bad);\n", &lib, "bad");
    marks("", "print lib.two(bad, bad);\n", &lib, "bad");
    marks("", "print lib.take(lib.wrong);\n", &lib, "lib.wrong");
    marks(
        "",
        "let g: FN(I64) -> I64 = lib.get();\n",
        &lib,
        "lib.get()",
    );
    marks(
        "struct H begin g: FN(FN(I64) -> I64) -> I64; end",
        "let h: H = H(take);\nprint h.g(bad);\n",
        &[],
        "bad",
    );
}
