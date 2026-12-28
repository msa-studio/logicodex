//! LEX-BC Stage 2 Card 14 (RFC `rfc-lex-bc.md` P0-6): function references
//! without capture. Every case runs in the root file and in an imported
//! module, in English and in Malay.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A temporary project directory, removed when dropped (also on a panic).
struct Project(PathBuf);

impl std::ops::Deref for Project {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn project(name: &str, main: &str, module: Option<&str>) -> Project {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ldx_card14_{name}_{}_{seq}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create project");
    let dir = Project(dir);
    std::fs::write(dir.join("main.ldx"), main).expect("write source");
    if let Some(module) = module {
        std::fs::write(dir.join("ops.ldx"), module).expect("write module");
    }
    dir
}

fn compile(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .current_dir(dir)
        .env("LOGICODEX_STD", concat!(env!("CARGO_MANIFEST_DIR"), "/lib"))
        .args(args)
        .output()
        .expect("compile");
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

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
            "begin" => "MULA",
            "end" => "TAMAT",
            "let" => "BINA",
            "print" => "PAPAR",
            "return" => "PULANG",
            "struct" => "BENTUK",
            "enum" => "PILIHAN",
            "match" => "PADAN",
            "FN" => "FUNGSI",
            "INOUT" => "UBAH",
            "SINK" => "AMBIL",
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

/// The root and imported forms of one program, in both languages.
fn forms(decls: &str, body: &str) -> [(&'static str, String, Option<String>); 4] {
    let root = format!("{decls}{body}");
    let module = format!("public function run() -> I64 begin\n{body}return 0;\nend\n{decls}");
    let main = "import ops;\nlet r: I64 = ops.run();\n".to_string();
    [
        ("en_root", root.clone(), None),
        ("ms_root", malay(&root), None),
        ("en_module", main.clone(), Some(module.clone())),
        ("ms_module", main, Some(malay(&module))),
    ]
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

/// Every form fails with exactly the listed codes, in order, in both
/// languages. Returns the English and Malay diagnostics of the root form.
fn rejects(
    name: &str,
    decls: &str,
    body: &str,
    codes: &[&str],
) -> [Vec<(String, String, String)>; 2] {
    let mut root = Vec::new();
    for (form, main, module) in forms(decls, body) {
        let dir = project(&format!("{name}_{form}"), &main, module.as_deref());
        for lang in ["en", "ms"] {
            let (ok, text) = compile(&dir, &["--lang", lang, "check", "main.ldx"]);
            assert!(!ok, "{form} {lang}: accepted\n{main}\n{module:?}");
            let found = diagnostics(&text);
            let got: Vec<&str> = found.iter().map(|d| d.0.as_str()).collect();
            assert_eq!(got, codes, "{form} {lang}: {text}");
            assert!(!text.contains("__ldx_"), "{form} {lang}: {text}");
            assert!(!text.contains("0:0"), "{form} {lang}: {text}");
            for (_, span, _) in &found {
                assert!(span.starts_with("span: "), "{form} {lang}: {text}");
            }
            if form == "en_root" {
                root.push(found);
            }
        }
    }
    let ms = root.pop().expect("ms");
    let en = root.pop().expect("en");
    [en, ms]
}

fn runs(name: &str, decls: &str, body: &str, expected: &str) {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    for (form, main, module) in forms(decls, body) {
        let id = format!("{name}_{form}");
        let dir = project(&id, &main, module.as_deref());
        let (ok, text) = compile(&dir, &["compile", "main.ldx"]);
        assert!(ok, "{id}\n{main}\n{module:?}\n{text}");
        let run = Command::new(dir.join("main")).output().expect("run");
        assert_eq!(run.status.code(), Some(0), "{id}");
        assert_eq!(String::from_utf8_lossy(&run.stdout), expected, "{id}");
    }
}

const FNS: &str = "function inc(x: I64) -> I64 begin return x + 1; end\n\
function dbl(x: I64) -> I64 begin return x * 2; end\n\
function flag(b: Bool) -> I64 begin return 1; end\n\
function bump(INOUT x: I64) begin x = x + 1; end\n\
function eat(SINK x: I64) -> I64 begin return x; end\n\
function big(x: I64) -> Bool begin return x > 1; end\n";

// ---- accepted -------------------------------------------------------------

#[test]
fn a_function_is_an_argument_a_local_and_a_return_value() {
    runs(
        "arg_local_return",
        &format!(
            "{FNS}function apply(f: FN(I64) -> I64, v: I64) -> I64 begin return f(v); end\n\
function pick(w: Bool) -> FN(I64) -> I64 begin\n if w begin return dbl; end\n return inc;\nend\n"
        ),
        "print apply(inc, 3);\nlet g: FN(I64) -> I64 = dbl;\nprint g(5);\n\
let h: FN(I64) -> I64 = pick(true);\nprint h(6);\nprint apply(pick(false), 1);\n",
        "4\n10\n12\n2\n",
    );
}

#[test]
fn a_function_is_a_field_and_an_array_element() {
    runs(
        "field_element",
        &format!(
            "{FNS}struct Ops begin f: FN(I64) -> I64; end\n\
function use_ops(o: Ops) -> I64 begin let h: FN(I64) -> I64 = o.f; return h(10); end\n"
        ),
        "let o: Ops = Ops(dbl);\nprint use_ops(o);\n\
let a: [FN(I64) -> I64; 2] = [inc, dbl];\nlet p: FN(I64) -> I64 = a[0];\nlet q: FN(I64) -> I64 = a[1];\nprint p(1);\nprint q(4);\n",
        "20\n2\n8\n",
    );
}

#[test]
fn an_inout_parameter_through_a_reference_changes_the_caller_value() {
    runs(
        "inout",
        FNS,
        "let b: FN(INOUT I64) = bump;\nlet n: I64 = 1;\nb(n);\nb(n);\nprint n;\n\
let e: FN(SINK I64) -> I64 = eat;\nprint e(9);\n",
        "3\n9\n",
    );
}

#[test]
fn a_generic_function_is_fixed_by_the_expected_type() {
    runs(
        "generic",
        "function same<T>(x: T) -> T begin return x; end\n\
function wrap(f: FN(I64) -> I64, v: I64) -> I64 begin return f(v); end\n",
        "let g: FN(I64) -> I64 = same;\nprint g(7);\nprint wrap(same, 8);\n",
        "7\n8\n",
    );
}

#[test]
fn a_function_of_another_module_is_a_value() {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    for ms in [false, true] {
        let module = "public function twice(x: I64) -> I64 begin return x * 2; end\n";
        let main = "import ops;\nfunction go(f: FN(I64) -> I64) -> I64 begin return f(21); end\n\
let g: FN(I64) -> I64 = ops.twice;\nprint g(4);\nprint go(ops.twice);\n";
        let (module, main) = if ms {
            (malay(module), malay(main))
        } else {
            (module.to_string(), main.to_string())
        };
        let dir = project(&format!("other_module_{ms}"), &main, Some(&module));
        let (ok, text) = compile(&dir, &["compile", "main.ldx"]);
        assert!(ok, "{main}\n{text}");
        let run = Command::new(dir.join("main")).output().expect("run");
        assert_eq!(String::from_utf8_lossy(&run.stdout), "8\n42\n");
    }
}

#[test]
fn fn_and_function_both_name_the_type_and_existing_programs_keep_working() {
    runs(
        "spelling",
        FNS,
        "let a: fn(I64) -> I64 = inc;\nlet b: function(I64) -> I64 = dbl;\nprint a(1);\nprint b(1);\nprint inc(1);\n",
        "2\n2\n2\n",
    );
}

// ---- rejected -------------------------------------------------------------

fn text_of(found: &[Vec<(String, String, String)>; 2]) -> (String, String) {
    (found[0][0].2.clone(), found[1][0].2.clone())
}

#[test]
fn a_wrong_parameter_type_mode_or_return_type_shows_both_signatures() {
    let wrong_type = rejects(
        "wrong_type",
        FNS,
        "let g: FN(I64) -> I64 = flag;\n",
        &["LDX-0207"],
    );
    let (en, ms) = text_of(&wrong_type);
    assert!(
        en.contains("FN(I64) -> I64") && en.contains("FN(Bool) -> I64"),
        "{en}"
    );
    assert!(
        ms.contains("FN(I64) -> I64") && ms.contains("FN(Bool) -> I64"),
        "{ms}"
    );
    let wrong_mode = rejects(
        "wrong_mode",
        FNS,
        "let g: FN(INOUT I64) = inc;\nlet h: FN(I64) = bump;\n",
        &["LDX-0207", "LDX-0207"],
    );
    let (en, _) = text_of(&wrong_mode);
    assert!(en.contains("FN(INOUT I64)"), "{en}");
    rejects(
        "wrong_return",
        FNS,
        "let g: FN(I64) -> Bool = inc;\nlet h: FN(I64) -> I64 = big;\n",
        &["LDX-0207", "LDX-0207"],
    );
    rejects(
        "wrong_argument",
        FNS,
        "let g: FN(I64) -> I64 = inc;\nlet r: I64 = g(true);\n",
        &["LDX-0069"],
    );
}

#[test]
fn a_value_that_is_not_a_function_keeps_the_existing_type_error() {
    let found = rejects(
        "not_function",
        FNS,
        "let g: FN(I64) -> I64 = 3;\n",
        &["LDX-0030"],
    );
    let (en, _) = text_of(&found);
    assert!(!en.contains("cannot be used where"), "{en}");
}

#[test]
fn an_extern_function_is_not_a_value() {
    // A module cannot declare `extern` (LDX-0109), so only the root file applies.
    let decls = "extern function abs(x: I64) -> I64;\n";
    let body = "let g: FN(I64) -> I64 = abs;\n";
    let source = format!("{decls}{body}");
    for (lang, main) in [("en", source.clone()), ("ms", malay(&source))] {
        let dir = project(&format!("extern_{lang}"), &main, None);
        let (ok, text) = compile(&dir, &["--lang", lang, "check", "main.ldx"]);
        assert!(!ok, "{lang}: accepted\n{main}");
        let codes: Vec<String> = diagnostics(&text).into_iter().map(|d| d.0).collect();
        assert_eq!(codes, ["LDX-0208"], "{lang}: {text}");
        assert!(
            text.contains("abs") && !text.contains("0:0"),
            "{lang}: {text}"
        );
    }
}

#[test]
fn a_function_reference_is_not_compared_printed_or_sent() {
    rejects(
        "compare",
        FNS,
        "let a: FN(I64) -> I64 = inc;\nlet b: FN(I64) -> I64 = dbl;\nlet c: Bool = a == b;\nlet d: Bool = a != inc;\n",
        &["LDX-0209", "LDX-0209"],
    );
    rejects(
        "print",
        FNS,
        "let a: FN(I64) -> I64 = inc;\nprint a;\nprint inc;\n",
        &["LDX-0117", "LDX-0117"],
    );
    rejects(
        "send",
        FNS,
        "let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\nlet a: FN(I64) -> I64 = inc;\nch.send(a);\n",
        &["LDX-0084"],
    );
}

#[test]
fn a_function_reference_does_not_capture_a_local() {
    rejects(
        "capture",
        "function leak() -> I64 begin return n; end\n",
        "let n: I64 = 3;\nlet g: FN() -> I64 = leak;\nprint g();\n",
        &["LDX-0122"],
    );
}

// ---- calls through values, evaluation and ownership -----------------------

#[test]
fn a_call_through_a_call_or_an_element_runs_the_callee_once_before_the_arguments() {
    runs(
        "chain",
        &format!(
            "{FNS}function pick(w: Bool) -> FN(I64) -> I64 begin\n print 100;\n if w begin return dbl; end\n return inc;\nend\n\
function arg() -> I64 begin print 200; return 5; end\n"
        ),
        "print pick(true)(arg());\nlet a: [FN(I64) -> I64; 2] = [inc, dbl];\nlet i: I64 = 1;\nprint a[i](6);\nprint a[0](a[1](3));\n",
        "100\n200\n10\n12\n7\n",
    );
}

#[test]
fn a_call_through_a_reference_checks_arguments_like_a_direct_call() {
    rejects(
        "inout_not_local",
        FNS,
        "let b: FN(INOUT I64) = bump;\nb(5);\n",
        &["LDX-0075"],
    );
    rejects(
        "arity",
        FNS,
        "let g: FN(I64) -> I64 = inc;\nlet r: I64 = g(1, 2);\n",
        &["LDX-0067"],
    );
    rejects(
        "moved",
        "function take(SINK s: STR[8]) -> I64 begin return 1; end\n",
        "let t: FN(SINK STR[8]) -> I64 = take;\nlet s: STR[8] = \"ab\";\nprint t(s);\nprint t(s);\n",
        &["LDX-0021"],
    );
}

#[test]
fn an_extern_signature_with_a_function_reference_and_an_uninferable_generic_stay_rejected() {
    // A module cannot declare `extern`, so the root file only.
    let source = "extern function abs(f: FN(I64) -> I64) -> I64;\nfunction main() -> I64 begin return 0; end\n";
    for (lang, main) in [("en", source.to_string()), ("ms", malay(source))] {
        let dir = project(&format!("extern_signature_{lang}"), &main, None);
        let (ok, text) = compile(&dir, &["--lang", lang, "check", "main.ldx"]);
        assert!(!ok, "{lang}: accepted");
        let codes: Vec<String> = diagnostics(&text).into_iter().map(|d| d.0).collect();
        assert_eq!(codes, ["LDX-0063"], "{lang}: {text}");
    }
    rejects(
        "generic_without_type",
        "function same<T>(x: T) -> T begin return x; end\n",
        "let g = same;\n",
        &["LDX-0012"],
    );
}

/// The gate and monomorphization agree on the type of a call through a
/// reference: a `match`, an inferred binding and a payload can use it.
#[test]
fn the_result_of_a_call_through_a_reference_has_a_type() {
    let decls = &format!(
        "{FNS}function half(x: I64) -> Option<I64> begin\n if x > 1 begin return Some(x / 2); end\n return None;\nend\n\
function use_it(f: FN(I64) -> Option<I64>, x: I64) -> I64 begin\n match f(x) begin\n Some(v) => begin return v; end,\n None => begin return 0; end\n end\nend\n\
function same<T>(x: T) -> T begin return x; end\n"
    );
    runs(
        "typed_result",
        decls,
        "let g = dbl;\nmatch g(3) begin\n 6 => begin print 1; end,\n _ => begin print 2; end\n end\n\
let n = g(5);\nmatch n begin\n 10 => begin print 3; end,\n _ => begin print 4; end\n end\n\
let h = half;\nlet o = h(8);\nmatch o begin\n Some(v) => begin print v; end,\n None => begin print 0; end\n end\n\
print use_it(half, 1);\nprint use_it(half, 12);\n\
let t: [FN(I64) -> Option<I64>; 1] = [half];\nmatch t[0](20) begin\n Some(v) => begin print v; end,\n None => begin print 0; end\n end\n\
let s = Some(g(4));\nmatch s begin\n Some(v) => begin print v; end,\n None => begin print 0; end\n end\n\
let w = Some(dbl);\nmatch w begin\n Some(f) => begin print f(50); end,\n None => begin print 0; end\n end\n\
let u: [FN(I64) -> I64; 2] = [same, dbl];\nprint u[0](7);\nprint same(g(9));\n",
        "1\n3\n4\n0\n6\n10\n8\n100\n7\n18\n",
    );
}

#[test]
fn every_comparison_of_functions_is_the_function_error() {
    for op in ["==", "!=", "<", "<=", ">", ">="] {
        rejects(
            &format!("comparison_{}", op.len() * 100 + op.as_bytes()[0] as usize),
            FNS,
            &format!("let c: Bool = inc {op} dbl;\nlet d: Bool = inc {op} bump;\n"),
            &["LDX-0209", "LDX-0209"],
        );
    }
}

#[test]
fn an_argument_error_names_the_reference_as_written() {
    let found = rejects(
        "named",
        FNS,
        "let op: FN(I64) -> I64 = inc;\nlet a: I64 = op(1, 2);\nlet b: I64 = op(true);\nlet table: [FN(I64) -> I64; 1] = [inc];\nlet c: I64 = table[0](true);\n",
        &["LDX-0067", "LDX-0069", "LDX-0069"],
    );
    for lang in &found {
        assert!(lang[0].2.contains("`op`"), "{lang:?}");
        assert!(lang[1].2.contains("`op`"), "{lang:?}");
        assert!(lang[2].2.contains("`table`"), "{lang:?}");
    }
}
