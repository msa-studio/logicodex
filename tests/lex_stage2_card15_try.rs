//! LEX-BC Stage 2 Card 15 (RFC `rfc-lex-bc.md` P0-3): the `?` operator.
//! Every accepted case is run beside the same program with the `match`
//! written by hand; both must print the same output. Every case runs in the
//! root file and in an imported module, in English and in Malay.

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
    let dir = std::env::temp_dir().join(format!("ldx_card15_{name}_{}_{seq}", std::process::id()));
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
            "if" => "JIKA",
            "else" => "MELAINKAN",
            "while" => "SELAGI",
            "for" => "UNTUK",
            "in" => "DALAM",
            "as" => "SEBAGAI",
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

/// The root and imported forms of one program, in both languages. In the
/// imported form the driver `body` runs inside `run() -> I64`.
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

type Report = Vec<(String, String, String)>;

/// Every form fails with exactly the listed codes, in order, in both
/// languages: `root` for the root file, `module` for the imported module
/// (the driver `body` is inside a function there). Returns the English and
/// Malay diagnostics of the root form.
fn rejects_with(
    name: &str,
    decls: &str,
    body: &str,
    root: &[&str],
    module: &[&str],
) -> [Report; 2] {
    let mut shown = Vec::new();
    for (form, main, module_source) in forms(decls, body) {
        let codes = if module_source.is_some() {
            module
        } else {
            root
        };
        let dir = project(&format!("{name}_{form}"), &main, module_source.as_deref());
        for lang in ["en", "ms"] {
            let (ok, text) = compile(&dir, &["--lang", lang, "check", "main.ldx"]);
            assert!(!ok, "{form} {lang}: accepted\n{main}\n{module_source:?}");
            let found = diagnostics(&text);
            let got: Vec<&str> = found.iter().map(|d| d.0.as_str()).collect();
            assert_eq!(got, codes, "{form} {lang}: {text}");
            assert!(!text.contains("__ldx_"), "{form} {lang}: {text}");
            assert!(!text.contains("0:0"), "{form} {lang}: {text}");
            for (_, span, _) in &found {
                assert!(span.starts_with("span: "), "{form} {lang}: {text}");
            }
            if form == "en_root" {
                shown.push(found);
            }
        }
    }
    let ms = shown.pop().expect("ms");
    let en = shown.pop().expect("en");
    [en, ms]
}

fn rejects(name: &str, decls: &str, body: &str, codes: &[&str]) -> [Report; 2] {
    rejects_with(name, decls, body, codes, codes)
}

fn runs_source(id: &str, main: &str, module: Option<&str>, expected: &str) {
    let dir = project(id, main, module);
    let (ok, text) = compile(&dir, &["compile", "main.ldx"]);
    assert!(ok, "{id}\n{main}\n{module:?}\n{text}");
    let run = Command::new(dir.join("main")).output().expect("run");
    assert_eq!(run.status.code(), Some(0), "{id}");
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected, "{id}");
}

fn runs(name: &str, decls: &str, body: &str, expected: &str) {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    for (form, main, module) in forms(decls, body) {
        runs_source(
            &format!("{name}_{form}"),
            &main,
            module.as_deref(),
            expected,
        );
    }
}

/// The hand-written `match` program runs first (the model), then the same
/// program written with `?` must print the same output.
fn equivalent(name: &str, with_try: &str, with_match: &str, body: &str, expected: &str) {
    runs(
        &format!("{name}_match"),
        &format!("{BASE}{with_match}"),
        body,
        expected,
    );
    runs(
        &format!("{name}_try"),
        &format!("{BASE}{with_try}"),
        body,
        expected,
    );
}

const BASE: &str = "\
function showr(r: Result<I64, I64>) begin match r begin Ok(v) => begin print v; end, Err(e) => begin print 100 + e; end end end\n\
function showo(o: Option<I64>) begin match o begin Some(v) => begin print v; end, None => begin print 99; end end end\n\
function half(x: I64) -> Result<I64, I64> begin if x > 1 begin return Ok(x / 2); end return Err(x + 50); end\n\
function opt(x: I64) -> Option<I64> begin if x > 1 begin return Some(x / 2); end return None; end\n\
function loud(x: I64) -> Result<I64, I64> begin print 70 + x; return half(x); end\n\
function inc(x: I64) -> I64 begin return x + 1; end\n\
function add(a: I64, b: I64) -> I64 begin return a + b; end\n\
function mark() -> I64 begin print 5; return 1; end\n";

// ---- accepted: success, early return, evaluation order --------------------

#[test]
fn question_unwraps_a_result_and_returns_the_error() {
    equivalent(
        "result",
        "function r1(x: I64) -> Result<I64, I64> begin let v = half(x)?; return Ok(v + 1); end\n",
        "function r1(x: I64) -> Result<I64, I64> begin match half(x) begin Ok(v) => begin return Ok(v + 1); end, Err(e) => begin return Err(e); end end return Err(0); end\n",
        "showr(r1(8));\nshowr(r1(1));\n",
        "5\n151\n",
    );
}

#[test]
fn question_unwraps_an_option_and_returns_none() {
    equivalent(
        "option",
        "function o1(x: I64) -> Option<I64> begin let v = opt(x)?; return Some(v + 1); end\n",
        "function o1(x: I64) -> Option<I64> begin match opt(x) begin Some(v) => begin return Some(v + 1); end, None => begin return None; end end return None; end\n",
        "showo(o1(8));\nshowo(o1(1));\n",
        "5\n99\n",
    );
}

#[test]
fn the_success_type_may_differ_from_the_function_success_type() {
    equivalent(
        "success_type",
        "function rb(x: I64) -> Result<Bool, I64> begin let v = half(x)?; return Ok(v > 2); end\n",
        "function rb(x: I64) -> Result<Bool, I64> begin match half(x) begin Ok(v) => begin return Ok(v > 2); end, Err(e) => begin return Err(e); end end return Err(0); end\n",
        "match rb(8) begin\n Ok(b) => begin if b begin print 1; end end,\n Err(e) => begin print e; end\nend\n\
match rb(1) begin\n Ok(b) => begin if b begin print 1; end end,\n Err(e) => begin print e; end\nend\n",
        "1\n51\n",
    );
}

#[test]
fn the_operand_runs_exactly_once() {
    let decls = "function side() -> Result<I64, I64> begin print 7; return Ok(3); end\n\
function bad() -> Result<I64, I64> begin print 8; return Err(1); end\n";
    equivalent(
        "once",
        &format!(
            "{decls}function once() -> Result<I64, I64> begin let v = side()?; return Ok(v); end\n\
function once_err() -> Result<I64, I64> begin let v = bad()?; return Ok(v); end\n"
        ),
        &format!(
            "{decls}function once() -> Result<I64, I64> begin match side() begin Ok(v) => begin return Ok(v); end, Err(e) => begin return Err(e); end end return Err(0); end\n\
function once_err() -> Result<I64, I64> begin match bad() begin Ok(v) => begin return Ok(v); end, Err(e) => begin return Err(e); end end return Err(0); end\n"
        ),
        "showr(once());\nshowr(once_err());\n",
        "7\n3\n8\n101\n",
    );
}

#[test]
fn two_question_marks_run_left_to_right_and_the_second_is_skipped_after_a_return() {
    let decls = "function a(n: I64) -> Result<I64, I64> begin print 10 + n; if n > 1 begin return Err(n); end return Ok(n); end\n";
    equivalent(
        "two",
        &format!(
            "{decls}function two(x: I64, y: I64) -> Result<I64, I64> begin let s = a(x)? + a(y)?; return Ok(s); end\n"
        ),
        &format!(
            "{decls}function two(x: I64, y: I64) -> Result<I64, I64> begin\n match a(x) begin\n Ok(p) => begin\n match a(y) begin\n Ok(q) => begin return Ok(p + q); end,\n Err(e) => begin return Err(e); end\n end\n end,\n Err(e) => begin return Err(e); end\n end\n return Err(0);\nend\n"
        ),
        "showr(two(1, 1));\nshowr(two(2, 1));\nshowr(two(1, 3));\n",
        "11\n11\n2\n12\n102\n11\n13\n103\n",
    );
}

// ---- accepted: operand forms ----------------------------------------------

#[test]
fn the_operand_is_a_direct_call_a_function_reference_or_a_table_call() {
    equivalent(
        "operand_calls",
        "function direct(x: I64) -> Result<I64, I64> begin let v = half(x)?; return Ok(v); end\n\
function viaref(x: I64) -> Result<I64, I64> begin let f: FN(I64) -> Result<I64, I64> = half; let v = f(x)?; return Ok(v + 10); end\n\
function viatable(x: I64) -> Result<I64, I64> begin let t: [FN(I64) -> Result<I64, I64>; 1] = [half]; let v = t[0](x)?; return Ok(v + 20); end\n",
        "function direct(x: I64) -> Result<I64, I64> begin match half(x) begin Ok(v) => begin return Ok(v); end, Err(e) => begin return Err(e); end end return Err(0); end\n\
function viaref(x: I64) -> Result<I64, I64> begin let f: FN(I64) -> Result<I64, I64> = half; match f(x) begin Ok(v) => begin return Ok(v + 10); end, Err(e) => begin return Err(e); end end return Err(0); end\n\
function viatable(x: I64) -> Result<I64, I64> begin let t: [FN(I64) -> Result<I64, I64>; 1] = [half]; match t[0](x) begin Ok(v) => begin return Ok(v + 20); end, Err(e) => begin return Err(e); end end return Err(0); end\n",
        "showr(direct(8));\nshowr(direct(1));\nshowr(viaref(8));\nshowr(viaref(1));\nshowr(viatable(8));\nshowr(viatable(1));\n",
        "4\n151\n14\n151\n24\n151\n",
    );
}

#[test]
fn the_operand_is_a_local_that_stays_usable_when_the_payload_is_copy() {
    equivalent(
        "operand_local",
        "function loc(x: I64) -> Result<I64, I64> begin let r: Result<I64, I64> = half(x); let v = r?; showr(r); return Ok(v); end\n",
        "function loc(x: I64) -> Result<I64, I64> begin let r: Result<I64, I64> = half(x); match r begin Ok(v) => begin showr(r); return Ok(v); end, Err(e) => begin return Err(e); end end return Err(0); end\n",
        "showr(loc(8));\nshowr(loc(1));\n",
        "4\n4\n151\n",
    );
}

#[test]
fn the_operand_is_a_field() {
    let decl = "struct H begin r: Result<I64, I64>; o: Option<I64>; end\n";
    equivalent(
        "operand_field",
        &format!(
            "{decl}function viafield(h: H) -> Result<I64, I64> begin let v = h.r?; return Ok(v); end\n\
function viaopt(h: H) -> Option<I64> begin let v = h.o?; return Some(v); end\n"
        ),
        &format!(
            "{decl}function viafield(h: H) -> Result<I64, I64> begin match h.r begin Ok(v) => begin return Ok(v); end, Err(e) => begin return Err(e); end end return Err(0); end\n\
function viaopt(h: H) -> Option<I64> begin match h.o begin Some(v) => begin return Some(v); end, None => begin return None; end end return None; end\n"
        ),
        "showr(viafield(H(half(8), opt(8))));\nshowr(viafield(H(half(1), opt(1))));\n\
showo(viaopt(H(half(8), opt(8))));\nshowo(viaopt(H(half(1), opt(1))));\n",
        "4\n151\n4\n99\n",
    );
}

#[test]
fn the_operand_is_a_function_of_an_imported_module() {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    let module_try = "public function half(x: I64) -> Result<I64, I64> begin if x > 1 begin return Ok(x / 2); end return Err(x + 50); end\n\
public function go(x: I64) -> Result<I64, I64> begin let v = half(x)?; return Ok(v + 1); end\n";
    let module_match = "public function half(x: I64) -> Result<I64, I64> begin if x > 1 begin return Ok(x / 2); end return Err(x + 50); end\n\
public function go(x: I64) -> Result<I64, I64> begin match half(x) begin Ok(v) => begin return Ok(v + 1); end, Err(e) => begin return Err(e); end end return Err(0); end\n";
    let show = "function showr(r: Result<I64, I64>) begin match r begin Ok(v) => begin print v; end, Err(e) => begin print 100 + e; end end end\n";
    let main_try = format!(
        "import ops;\n{show}function go2(x: I64) -> Result<I64, I64> begin let v = ops.half(x)?; return Ok(v + 2); end\n\
showr(go2(8));\nshowr(go2(1));\nshowr(ops.go(8));\nshowr(ops.go(1));\n"
    );
    let main_match = format!(
        "import ops;\n{show}function go2(x: I64) -> Result<I64, I64> begin match ops.half(x) begin Ok(v) => begin return Ok(v + 2); end, Err(e) => begin return Err(e); end end return Err(0); end\n\
showr(go2(8));\nshowr(go2(1));\nshowr(ops.go(8));\nshowr(ops.go(1));\n"
    );
    for ms in [false, true] {
        let pick = |s: &str| if ms { malay(s) } else { s.to_string() };
        runs_source(
            &format!("imported_match_{ms}"),
            &pick(&main_match),
            Some(&pick(module_match)),
            "6\n151\n5\n151\n",
        );
        runs_source(
            &format!("imported_try_{ms}"),
            &pick(&main_try),
            Some(&pick(module_try)),
            "6\n151\n5\n151\n",
        );
    }
}

#[test]
fn question_works_in_a_generic_function() {
    equivalent(
        "generic",
        "function gres<T>(r: Result<T, I64>) -> Result<T, I64> begin let v = r?; return Ok(v); end\n\
function gopt<T>(o: Option<T>) -> Option<T> begin let v = o?; return Some(v); end\n",
        "function gres<T>(r: Result<T, I64>) -> Result<T, I64> begin match r begin Ok(v) => begin return Ok(v); end, Err(e) => begin return Err(e); end end return r; end\n\
function gopt<T>(o: Option<T>) -> Option<T> begin match o begin Some(v) => begin return Some(v); end, None => begin return None; end end return o; end\n",
        "showr(gres(half(8)));\nshowr(gres(half(1)));\nshowo(gopt(opt(8)));\nshowo(gopt(opt(1)));\n",
        "4\n151\n4\n99\n",
    );
}

// ---- accepted: positions --------------------------------------------------

#[test]
fn question_inside_an_argument_runs_the_left_parts_and_skips_the_right_ones() {
    equivalent(
        "argument",
        "function arg(x: I64) -> Result<I64, I64> begin let v = add(mark(), half(x)?); return Ok(v); end\n\
function nested(x: I64) -> Result<I64, I64> begin return Ok(inc(half(x)?)); end\n\
function shown(x: I64) -> Result<I64, I64> begin print half(x)?; return Ok(0); end\n\
function dropped(x: I64) -> Result<I64, I64> begin half(x)?; return Ok(1); end\n",
        "function arg(x: I64) -> Result<I64, I64> begin let m = mark(); match half(x) begin Ok(p) => begin return Ok(add(m, p)); end, Err(e) => begin return Err(e); end end return Err(0); end\n\
function nested(x: I64) -> Result<I64, I64> begin match half(x) begin Ok(p) => begin return Ok(inc(p)); end, Err(e) => begin return Err(e); end end return Err(0); end\n\
function shown(x: I64) -> Result<I64, I64> begin match half(x) begin Ok(p) => begin print p; end, Err(e) => begin return Err(e); end end return Ok(0); end\n\
function dropped(x: I64) -> Result<I64, I64> begin match half(x) begin Ok(p) => begin end, Err(e) => begin return Err(e); end end return Ok(1); end\n",
        "showr(arg(8));\nshowr(arg(1));\nshowr(nested(8));\nshowr(nested(1));\n\
showr(shown(8));\nshowr(shown(1));\nshowr(dropped(8));\nshowr(dropped(1));\n",
        "5\n5\n5\n151\n5\n151\n4\n0\n151\n1\n151\n",
    );
}

#[test]
fn question_in_a_condition_runs_once_before_a_branch_is_chosen() {
    equivalent(
        "condition",
        "function cond(x: I64) -> Result<I64, I64> begin if loud(x)? > 1 begin print 1; end else begin print 2; end return Ok(9); end\n",
        "function cond(x: I64) -> Result<I64, I64> begin match loud(x) begin Ok(p) => begin if p > 1 begin print 1; end else begin print 2; end end, Err(e) => begin return Err(e); end end return Ok(9); end\n",
        "showr(cond(8));\nshowr(cond(2));\nshowr(cond(1));\n",
        "78\n1\n9\n72\n2\n9\n71\n151\n",
    );
}

#[test]
fn question_in_a_match_value_and_in_a_match_arm() {
    equivalent(
        "match_positions",
        "function value(x: I64) -> Result<I64, I64> begin match half(x)? begin\n 4 => begin print 40; end,\n _ => begin print 41; end\n end\n return Ok(0); end\n\
function arm(k: I64, x: I64) -> Result<I64, I64> begin match k begin\n 1 => begin let v = half(x)?; print v; end,\n _ => begin print 0; end\n end\n return Ok(9); end\n",
        "function value(x: I64) -> Result<I64, I64> begin match half(x) begin\n Ok(p) => begin match p begin 4 => begin print 40; end, _ => begin print 41; end end end,\n Err(e) => begin return Err(e); end\n end\n return Ok(0); end\n\
function arm(k: I64, x: I64) -> Result<I64, I64> begin match k begin\n 1 => begin match half(x) begin Ok(v) => begin print v; end, Err(e) => begin return Err(e); end end end,\n _ => begin print 0; end\n end\n return Ok(9); end\n",
        "showr(value(8));\nshowr(value(2));\nshowr(value(1));\n\
showr(arm(1, 8));\nshowr(arm(1, 1));\nshowr(arm(2, 1));\n",
        "40\n0\n41\n0\n151\n4\n9\n151\n0\n9\n",
    );
}

#[test]
fn question_in_a_loop_returns_from_the_function_not_the_loop() {
    equivalent(
        "loops",
        "function loop_w(n: I64) -> Result<I64, I64> begin let i: I64 = 0; let s: I64 = 0; while i < 3 begin let v = half(n - i)?; s = s + v; i = i + 1; end return Ok(s); end\n\
function loop_f(n: I64) -> Result<I64, I64> begin let s: I64 = 0; for i in 0..<3 begin let v = half(n - i)?; s = s + v; end return Ok(s); end\n",
        "function loop_w(n: I64) -> Result<I64, I64> begin let i: I64 = 0; let s: I64 = 0; while i < 3 begin match half(n - i) begin Ok(v) => begin s = s + v; end, Err(e) => begin return Err(e); end end i = i + 1; end return Ok(s); end\n\
function loop_f(n: I64) -> Result<I64, I64> begin let s: I64 = 0; for i in 0..<3 begin match half(n - i) begin Ok(v) => begin s = s + v; end, Err(e) => begin return Err(e); end end end return Ok(s); end\n",
        "showr(loop_w(8));\nshowr(loop_w(3));\nshowr(loop_f(8));\nshowr(loop_f(3));\n",
        "10\n151\n10\n151\n",
    );
}

#[test]
fn a_while_condition_runs_for_each_test_and_a_for_bound_runs_once() {
    equivalent(
        "loop_conditions",
        "function w(n: I64) -> Result<I64, I64> begin let i: I64 = 0; while loud(n - i)? > 0 begin i = i + 1; end return Ok(i); end\n\
function f(n: I64) -> Result<I64, I64> begin for i in 0..<loud(n)? begin print i; end return Ok(0); end\n",
        "function w(n: I64) -> Result<I64, I64> begin let i: I64 = 0; let go: Bool = true; while go begin match loud(n - i) begin Ok(p) => begin if p > 0 begin i = i + 1; end else begin go = false; end end, Err(e) => begin return Err(e); end end end return Ok(i); end\n\
function f(n: I64) -> Result<I64, I64> begin match loud(n) begin Ok(b) => begin for i in 0..<b begin print i; end end, Err(e) => begin return Err(e); end end return Ok(0); end\n",
        "showr(w(3));\nshowr(f(4));\nshowr(f(1));\n",
        "73\n72\n71\n151\n74\n0\n1\n0\n71\n151\n",
    );
}

#[test]
fn question_on_the_right_of_and_or_runs_only_when_the_right_side_runs() {
    equivalent(
        "short_circuit",
        "function andf(f: Bool, x: I64) -> Result<I64, I64> begin if f && loud(x)? > 0 begin print 1; end return Ok(5); end\n\
function orf(f: Bool, x: I64) -> Result<I64, I64> begin if f || loud(x)? > 0 begin print 2; end return Ok(6); end\n",
        "function andf(f: Bool, x: I64) -> Result<I64, I64> begin if f begin match loud(x) begin Ok(p) => begin if p > 0 begin print 1; end end, Err(e) => begin return Err(e); end end end return Ok(5); end\n\
function orf(f: Bool, x: I64) -> Result<I64, I64> begin if f begin print 2; end else begin match loud(x) begin Ok(p) => begin if p > 0 begin print 2; end end, Err(e) => begin return Err(e); end end end return Ok(6); end\n",
        "showr(andf(false, 8));\nshowr(andf(true, 8));\nshowr(andf(true, 1));\n\
showr(orf(true, 8));\nshowr(orf(false, 8));\nshowr(orf(false, 1));\n",
        "5\n78\n1\n5\n71\n151\n2\n6\n78\n2\n6\n71\n151\n",
    );
}

#[test]
fn an_assignment_is_not_written_on_an_early_return() {
    equivalent(
        "assignment",
        "function asg(INOUT x: I64, n: I64) -> Result<I64, I64> begin x = half(n)?; return Ok(0); end\n\
function acc(INOUT x: I64, n: I64) -> Result<I64, I64> begin x += half(n)?; return Ok(0); end\n",
        "function asg(INOUT x: I64, n: I64) -> Result<I64, I64> begin match half(n) begin Ok(p) => begin x = p; end, Err(e) => begin return Err(e); end end return Ok(0); end\n\
function acc(INOUT x: I64, n: I64) -> Result<I64, I64> begin match half(n) begin Ok(p) => begin x += p; end, Err(e) => begin return Err(e); end end return Ok(0); end\n",
        "let g: I64 = 5;\nshowr(asg(g, 1));\nprint g;\nshowr(asg(g, 8));\nprint g;\n\
let h: I64 = 5;\nshowr(acc(h, 1));\nprint h;\nshowr(acc(h, 8));\nprint h;\n",
        "151\n5\n0\n4\n151\n5\n0\n9\n",
    );
}

#[test]
fn question_is_postfix_and_binds_tighter_than_unary_minus_and_as() {
    equivalent(
        "postfix",
        "function neg(n: I64) -> Result<I64, I64> begin let v = -half(n)?; return Ok(v); end\n\
function cast(n: I64) -> Result<I64, I64> begin let v: U8 = half(n)? as U8; return Ok(v as I64); end\n",
        "function neg(n: I64) -> Result<I64, I64> begin match half(n) begin Ok(p) => begin return Ok(-p); end, Err(e) => begin return Err(e); end end return Err(0); end\n\
function cast(n: I64) -> Result<I64, I64> begin match half(n) begin Ok(p) => begin let v: U8 = p as U8; return Ok(v as I64); end, Err(e) => begin return Err(e); end end return Err(0); end\n",
        "showr(neg(8));\nshowr(neg(1));\nshowr(cast(8));\nshowr(cast(1));\n",
        "-4\n151\n4\n151\n",
    );
}

// ---- accepted: ownership is the ownership of a match ----------------------

#[test]
fn a_copy_payload_leaves_the_operand_usable_after_question() {
    equivalent(
        "copy_after",
        "function again(x: I64) -> Option<I64> begin let o: Option<I64> = opt(x); let v = o?; let w = o?; return Some(v + w); end\n",
        "function again(x: I64) -> Option<I64> begin let o: Option<I64> = opt(x); match o begin Some(v) => begin match o begin Some(w) => begin return Some(v + w); end, None => begin return None; end end end, None => begin return None; end end return None; end\n",
        "showo(again(8));\nshowo(again(1));\n",
        "8\n99\n",
    );
}

// ---- rejected: ownership --------------------------------------------------

#[test]
fn an_owned_payload_is_consumed_and_a_later_use_is_the_moved_value_error() {
    let model = "function take() -> Option<STR[8]> begin let o: Option<STR[8]> = Some(\"ab\"); match o begin Some(v) => begin print v; end, None => begin print 0; end end match o begin _ => begin print 3; end end return None; end\n";
    rejects("owned_match_model", model, "", &["LDX-0021"]);
    rejects(
        "owned_consumed",
        "function take() -> Option<STR[8]> begin let o: Option<STR[8]> = Some(\"ab\"); let v = o?; print v; match o begin _ => begin print 3; end end return None; end\n",
        "",
        &["LDX-0021"],
    );
    rejects(
        "owned_consumed_by_second_question",
        "function take() -> Option<STR[8]> begin let o: Option<STR[8]> = Some(\"ab\"); let v = o?; let w = o?; return None; end\n",
        "",
        &["LDX-0021"],
    );
}

#[test]
fn an_owned_local_moved_earlier_in_the_statement_stays_moved() {
    rejects(
        "moved_in_statement",
        "function eat(SINK s: Option<STR[8]>) -> I64 begin return 1; end\n\
function eats(SINK s: STR[8]) -> I64 begin return 2; end\n\
function bad() -> Option<I64> begin let o: Option<STR[8]> = Some(\"ab\"); let n: I64 = eat(o) + eats(o?); return Some(n); end\n",
        "",
        &["LDX-0021"],
    );
}

#[test]
fn an_owned_field_or_element_cannot_be_taken_out_by_question() {
    let model = rejects(
        "field_match_model",
        "struct H begin o: Option<STR[8]>; end\n\
function f(h: H) -> Option<I64> begin match h.o begin Some(v) => begin print v; end, None => begin print 0; end end return None; end\n",
        "",
        &["LDX-0085"],
    );
    rejects(
        "field",
        "struct H begin o: Option<STR[8]>; end\n\
function f(h: H) -> Option<I64> begin let v = h.o?; print v; return None; end\n",
        "",
        &["LDX-0085"],
    );
    rejects(
        "element",
        "function f() -> Option<I64> begin let x: Option<STR[8]> = Some(\"ab\"); let a: [Option<STR[8]>; 1] = [x]; let v = a[0]?; print v; return None; end\n",
        "",
        &["LDX-0085"],
    );
    assert_eq!(model[0].len(), 1);
}

// ---- rejected: diagnostics ------------------------------------------------

const EN_OPERAND: &str =
    "Error: `?` needs a `Result` or `Option` value, but this value has type {type}";
const MS_OPERAND: &str =
    "Ralat: `?` memerlukan nilai `Result` atau `Option`, tetapi nilai ini berjenis {type}";
const EN_RETURN: &str = "Error: `?` can only be used in a function that returns `Result` or `Option`, but this function returns {type}";
const MS_RETURN: &str = "Ralat: `?` hanya boleh digunakan dalam fungsi yang memulangkan `Result` atau `Option`, tetapi fungsi ini memulangkan {type}";
const EN_KIND: &str =
    "Error: `?` on a value of type {operand} cannot be used in a function that returns {type}";
const MS_KIND: &str = "Ralat: `?` pada nilai berjenis {operand} tidak boleh digunakan dalam fungsi yang memulangkan {type}";
const EN_ERROR: &str = "Error: `?` cannot convert an error type: this value has error type {actual}, but this function returns error type {expected}";
const MS_ERROR: &str = "Ralat: `?` tidak boleh menukar jenis ralat: nilai ini berjenis ralat {actual}, tetapi fungsi ini memulangkan jenis ralat {expected}";
const EN_TOP: &str = "Error: `?` cannot be used at the top level; use it in a function that returns `Result` or `Option`";
const MS_TOP: &str = "Ralat: `?` tidak boleh digunakan pada peringkat atas; gunakan ia dalam fungsi yang memulangkan `Result` atau `Option`";

fn fill(template: &str, params: &[(&str, &str)]) -> String {
    let mut text = template.to_string();
    for (name, value) in params {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

/// The first diagnostic of each language says exactly the approved text.
fn says(found: &[Report; 2], en: &str, ms: &str, params: &[(&str, &str)]) {
    assert_eq!(found[0][0].2, fill(en, params), "{:?}", found[0]);
    assert_eq!(found[1][0].2, fill(ms, params), "{:?}", found[1]);
}

#[test]
fn a_value_that_is_not_result_or_option_is_ldx_0210() {
    let found = rejects(
        "operand_i64",
        "function f(x: I64) -> Result<I64, I64> begin let v = x?; return Ok(v); end\n",
        "",
        &["LDX-0210"],
    );
    says(&found, EN_OPERAND, MS_OPERAND, &[("type", "I64")]);
    let found = rejects(
        "operand_bool",
        "function f(x: Bool) -> Option<I64> begin let v = x?; return Some(1); end\n",
        "",
        &["LDX-0210"],
    );
    says(&found, EN_OPERAND, MS_OPERAND, &[("type", "Bool")]);
    let found = rejects(
        "operand_enum",
        "enum E begin A; end\nfunction f(x: E) -> Option<I64> begin let v = x?; return Some(1); end\n",
        "",
        &["LDX-0210"],
    );
    says(&found, EN_OPERAND, MS_OPERAND, &[("type", "E")]);
    rejects(
        "operand_array_and_struct",
        "struct S begin a: I64; end\n\
function f(s: S, a: [I64; 2]) -> Option<I64> begin let v = s?; let w = a?; return Some(1); end\n",
        "",
        &["LDX-0210", "LDX-0210"],
    );
}

#[test]
fn the_function_must_return_result_or_option_ldx_0211() {
    let found = rejects(
        "return_i64",
        "function f() -> I64 begin let r: Result<I64, I64> = Ok(1); let v = r?; return v; end\n",
        "",
        &["LDX-0211"],
    );
    says(&found, EN_RETURN, MS_RETURN, &[("type", "I64")]);
    let found = rejects(
        "return_bool",
        "function f() -> Bool begin let o: Option<I64> = Some(1); let v = o?; return true; end\n",
        "",
        &["LDX-0211"],
    );
    says(&found, EN_RETURN, MS_RETURN, &[("type", "Bool")]);
    rejects(
        "return_none",
        "function f() begin let o: Option<I64> = Some(1); let v = o?; print v; end\n",
        "",
        &["LDX-0211"],
    );
}

#[test]
fn main_returning_i64_and_an_actor_body_are_ldx_0211() {
    let main =
        "function main() -> I64 begin let o: Option<I64> = Some(1); let v = o?; return 0; end\n";
    let actor = "actor w() begin let o: Option<I64> = Some(1); let v = o?; end\n";
    for (id, source) in [("main", main), ("actor", actor)] {
        for (lang, text) in [("en", source.to_string()), ("ms", malay(source))] {
            let dir = project(&format!("{id}_{lang}"), &text, None);
            let (ok, report) = compile(&dir, &["--lang", lang, "check", "main.ldx"]);
            assert!(!ok, "{id} {lang}: accepted");
            let codes: Vec<String> = diagnostics(&report).into_iter().map(|d| d.0).collect();
            assert_eq!(codes, ["LDX-0211"], "{id} {lang}: {report}");
        }
    }
}

#[test]
fn option_in_a_result_function_and_the_reverse_are_ldx_0212() {
    let found = rejects(
        "kind_option_in_result",
        "function f(o: Option<I64>) -> Result<I64, I64> begin let v = o?; return Ok(v); end\n",
        "",
        &["LDX-0212"],
    );
    says(
        &found,
        EN_KIND,
        MS_KIND,
        &[("operand", "Option<I64>"), ("type", "Result<I64, I64>")],
    );
    let found = rejects(
        "kind_result_in_option",
        "function f(r: Result<I64, I64>) -> Option<I64> begin let v = r?; return Some(v); end\n",
        "",
        &["LDX-0212"],
    );
    says(
        &found,
        EN_KIND,
        MS_KIND,
        &[("operand", "Result<I64, I64>"), ("type", "Option<I64>")],
    );
}

#[test]
fn differing_error_types_are_ldx_0213_also_for_plain_enums_and_i64() {
    let enums = "enum E begin A; end\nenum D begin B; end\n";
    let found = rejects(
        "error_enum_enum",
        &format!(
            "{enums}function f(r: Result<I64, E>) -> Result<I64, D> begin let v = r?; return Ok(v); end\n"
        ),
        "",
        &["LDX-0213"],
    );
    says(
        &found,
        EN_ERROR,
        MS_ERROR,
        &[("actual", "E"), ("expected", "D")],
    );
    // A plain enum is an I64 in the layout, but not in the source types.
    let found = rejects(
        "error_enum_i64",
        &format!(
            "{enums}function f(r: Result<I64, E>) -> Result<I64, I64> begin let v = r?; return Ok(v); end\n"
        ),
        "",
        &["LDX-0213"],
    );
    says(
        &found,
        EN_ERROR,
        MS_ERROR,
        &[("actual", "E"), ("expected", "I64")],
    );
    let found = rejects(
        "error_i64_enum",
        &format!(
            "{enums}function f(r: Result<I64, I64>) -> Result<I64, E> begin let v = r?; return Ok(v); end\n"
        ),
        "",
        &["LDX-0213"],
    );
    says(
        &found,
        EN_ERROR,
        MS_ERROR,
        &[("actual", "I64"), ("expected", "E")],
    );
    rejects(
        "error_bool_i64",
        "function f(r: Result<I64, Bool>) -> Result<I64, I64> begin let v = r?; return Ok(v); end\n",
        "",
        &["LDX-0213"],
    );
}

#[test]
fn equal_error_types_with_a_plain_enum_are_accepted() {
    runs(
        "error_same_enum",
        "enum E begin A; B; end\n\
function bad() -> Result<I64, E> begin return Err(E::B); end\n\
function f() -> Result<Bool, E> begin let v = bad()?; return Ok(v > 0); end\n",
        "match f() begin\n Ok(b) => begin print 1; end,\n Err(e) => begin print 2; end\nend\n",
        "2\n",
    );
}

#[test]
fn question_at_the_top_level_is_ldx_0214() {
    let found = rejects_with(
        "top_level",
        "",
        "let r: Result<I64, I64> = Ok(1);\nlet v = r?;\n",
        &["LDX-0214"],
        // The imported form runs the same lines inside `run() -> I64`.
        &["LDX-0211"],
    );
    says(&found, EN_TOP, MS_TOP, &[]);
}

#[test]
fn the_checks_run_in_the_approved_order_and_each_question_mark_has_one_error() {
    // An error in the value itself is reported alone.
    rejects(
        "order_value_error",
        "function f() -> I64 begin let v = nope()?; return v; end\n",
        "",
        &["LDX-0123"],
    );
    // 0214 before 0210: a top-level value that is not Result or Option.
    rejects_with(
        "order_top_before_operand",
        "",
        "let x: I64 = 3;\nlet v = x?;\n",
        &["LDX-0214"],
        &["LDX-0210"],
    );
    // 0210 before 0211: neither the value nor the function fits.
    rejects(
        "order_operand_before_return",
        "function f(x: I64) -> I64 begin let v = x?; return v; end\n",
        "",
        &["LDX-0210"],
    );
    // 0211 before 0212.
    rejects(
        "order_return_before_kind",
        "function f(o: Option<I64>) -> I64 begin let v = o?; return v; end\n",
        "",
        &["LDX-0211"],
    );
    // 0212 before 0213.
    rejects(
        "order_kind_before_error",
        "function f(o: Option<I64>) -> Result<I64, Bool> begin let v = o?; return Ok(v); end\n",
        "",
        &["LDX-0212"],
    );
    // One error for each `?`.
    rejects(
        "one_error_each",
        "function f(x: I64, y: Bool) -> Option<I64> begin let a = x?; let b = y?; return Some(a); end\n",
        "",
        &["LDX-0210", "LDX-0210"],
    );
}

#[test]
fn an_error_inside_the_question_operand_is_not_repeated_by_question() {
    rejects(
        "inner_error",
        "function f() -> Option<I64> begin let a: I64 = true; let v = opt(a)?; return Some(v); end\n\
function opt(x: I64) -> Option<I64> begin return Some(x); end\n",
        "",
        &["LDX-0030"],
    );
}

/// An array result can be read in place, as the result of a direct call can.
#[test]
fn an_array_from_question_or_from_a_reference_call_is_indexed_in_place() {
    runs(
        "array_in_place",
        "function three(k: I64) -> [I64; 3] begin\n let a: [I64; 3] = [k, k + 1, k + 2];\n return a;\nend\n\
function some(k: I64) -> Option<[I64; 3]> begin\n if k == 0 begin return None; end\n return Some(three(k));\nend\n\
function pick(k: I64) -> Option<I64> begin\n let f = three;\n return Some(some(k)?[2] * 100 + f(k + 10)[0]);\nend\n\
function show(o: Option<I64>) begin\n match o begin\n Some(v) => begin print v; end,\n None => begin print 0; end\n end\nend\n",
        "show(pick(1));\nshow(pick(0));\n",
        "311\n0\n",
    );
}
