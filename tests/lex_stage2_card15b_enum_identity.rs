//! LEX-BC Stage 2 Card 15b (`OD-LEX-BC-STAGE2-03`): a plain enum is a type of
//! its own. Section 3 of the decision, end to end: each accepted form gives
//! the result it gives today, each rejected form is one error with an
//! existing code. Every case runs in the root file and in an imported module,
//! in English and in Malay, for user enums and for `IoError`.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A temporary project directory, removed when dropped (also on a panic).
struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str, files: &[(&str, &str)]) -> Scratch {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ldx_c15b_{name}_{}_{seq}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create project");
    let dir = Scratch(dir);
    for (file, text) in files {
        std::fs::write(dir.join(file), text).expect("write source");
    }
    dir
}

fn driver(dir: &Path, args: &[&str]) -> (bool, String) {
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

fn to_malay(source: &str) -> String {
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
            "const" => "TETAP",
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

type Form = (&'static str, String, Option<String>);

/// The root and imported forms of one program, in both languages. In the
/// imported form the driver `body` runs inside `run() -> I64`.
fn forms(decls: &str, body: &str) -> [Form; 4] {
    let root = format!("{decls}{body}");
    let module = format!("public function run() -> I64 begin\n{body}return 0;\nend\n{decls}");
    let main = "import ops;\nlet r: I64 = ops.run();\n".to_string();
    [
        ("en_root", root.clone(), None),
        ("ms_root", to_malay(&root), None),
        ("en_module", main.clone(), Some(module.clone())),
        ("ms_module", main, Some(to_malay(&module))),
    ]
}

/// `(code, span, message)` of each diagnostic in a compiler report.
fn reported(text: &str) -> Vec<(String, String, String)> {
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

/// Every form fails with exactly one diagnostic, `code`, in both languages.
/// The English message of the root form names the enums as written in source.
fn reject_with(name: &str, decls: &str, body: &str, code: &str, texts: &[&str]) {
    for (form, main, module) in forms(decls, body) {
        let files: Vec<(&str, &str)> = match &module {
            Some(m) => vec![("main.ldx", main.as_str()), ("ops.ldx", m.as_str())],
            None => vec![("main.ldx", main.as_str())],
        };
        let dir = scratch(&format!("{name}_{form}"), &files);
        for lang in ["en", "ms"] {
            let (ok, text) = driver(&dir, &["--lang", lang, "check", "main.ldx"]);
            assert!(!ok, "{form} {lang}: accepted\n{main}\n{module:?}");
            let found = reported(&text);
            let got: Vec<&str> = found.iter().map(|d| d.0.as_str()).collect();
            assert_eq!(got, [code], "{form} {lang}: {text}");
            assert!(!text.contains("__ldx_"), "{form} {lang}: {text}");
            assert!(found[0].1.starts_with("span: "), "{form} {lang}: {text}");
            if form == "en_root" && lang == "en" {
                for want in texts {
                    assert!(names(&found[0].2, want), "{form} {lang}: {text}");
                }
            }
        }
    }
}

/// Whether the message names `want`: a bare name is matched as a whole word
/// (`E` is not the `E` of `Error`), anything else as a substring.
fn names(message: &str, want: &str) -> bool {
    let message = message.strip_prefix("Error: ").unwrap_or(message);
    if want.chars().all(|c| c.is_ascii_alphanumeric()) {
        message
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| word == want)
    } else {
        message.contains(want)
    }
}

fn accept(name: &str, decls: &str, body: &str) {
    accept_forms(name, decls, body, 4);
}

/// The first `count` forms only: a module may declare neither an `ACTOR`
/// nor an `extern` function.
fn accept_forms(name: &str, decls: &str, body: &str, count: usize) {
    for (form, main, module) in forms(decls, body).into_iter().take(count) {
        let files: Vec<(&str, &str)> = match &module {
            Some(m) => vec![("main.ldx", main.as_str()), ("ops.ldx", m.as_str())],
            None => vec![("main.ldx", main.as_str())],
        };
        let dir = scratch(&format!("{name}_{form}"), &files);
        let (ok, text) = driver(&dir, &["check", "main.ldx"]);
        assert!(ok, "{form}: rejected\n{main}\n{module:?}\n{text}");
    }
}

fn run_files(id: &str, files: &[(&str, &str)], expected: &str) {
    let dir = scratch(id, files);
    let (ok, text) = driver(&dir, &["compile", "main.ldx"]);
    assert!(ok, "{id}\n{files:?}\n{text}");
    let run = Command::new(dir.join("main")).output().expect("run");
    assert_eq!(run.status.code(), Some(0), "{id}");
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected, "{id}");
}

fn runs(name: &str, decls: &str, body: &str, expected: &str) {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    for (form, main, module) in forms(decls, body) {
        let files: Vec<(&str, &str)> = match &module {
            Some(m) => vec![("main.ldx", main.as_str()), ("ops.ldx", m.as_str())],
            None => vec![("main.ldx", main.as_str())],
        };
        run_files(&format!("{name}_{form}"), &files, expected);
    }
}

const ENUMS: &str = "enum E begin A; B; C; end\nenum D begin X; Y; end\n";
/// Values of three types: `e` an `E`, `d` a `D`, `io` an `IoError`, `n` an `I64`.
const PRE: &str =
    "let e: E = E::B;\nlet d: D = D::Y;\nlet io: IoError = IoError::TooLarge;\nlet n: I64 = 3;\n";

fn with_enums(extra: &str) -> String {
    format!("{ENUMS}{extra}")
}

/// One rejected-form test: `fault` follows the prelude `PRE`.
macro_rules! rejected {
    ($name:ident, $decls:expr, $fault:expr, $code:expr, $texts:expr) => {
        #[test]
        fn $name() {
            let body = format!("{PRE}{}", $fault);
            reject_with(
                stringify!($name),
                &with_enums($decls),
                &body,
                $code,
                &$texts,
            );
        }
    };
}

// ---- accepted controls: the result is the one given today -----------------

#[test]
fn same_enum_equality_and_inequality() {
    runs(
        "eq",
        ENUMS,
        "let a: E = E::B;\nlet b: E = E::B;\nlet c: E = E::C;\n\
print a == b;\nprint a != b;\nprint a == c;\nprint a != c;\n\
let i: IoError = IoError::NotFound;\nlet j: IoError = IoError::TooLarge;\nprint i == j;\nprint i != j;\n",
        "1\n0\n0\n1\n0\n1\n",
    );
}

#[test]
fn an_enum_casts_to_any_integer_type() {
    runs(
        "cast",
        ENUMS,
        "let e: E = E::C;\nlet io: IoError = IoError::TooLarge;\n\
print e as I64;\nprint e as U8;\nlet n: I64 = e as I64;\nprint n + 1;\nprint io as I64;\nprint io as U8;\n",
        "2\n2\n3\n2\n2\n",
    );
}

#[test]
fn an_enum_prints_as_its_number() {
    runs(
        "print",
        ENUMS,
        "let e: E = E::C;\nlet io: IoError = IoError::PermissionDenied;\nprint e;\nprint io;\n",
        "2\n1\n",
    );
}

#[test]
fn a_constant_of_enum_type() {
    runs(
        "const",
        &with_enums("const K: E = E::B;\nconst L: E = K;\n"),
        "print K;\nprint L;\nmatch K begin E::A => begin print 10; end, E::B => begin print 11; end, E::C => begin print 12; end end\n",
        "1\n1\n11\n",
    );
}

#[test]
fn an_enum_as_parameter_result_and_local() {
    runs(
        "param_result_local",
        &with_enums(
            "function next(e: E) -> E begin if e == E::A begin return E::B; end return E::C; end\n\
function code(e: E) -> I64 begin match e begin E::A => begin return 10; end, E::B => begin return 11; end, E::C => begin return 12; end end return 0; end\n",
        ),
        "let x: E = next(E::A);\nprint code(x);\nlet y: E = next(x);\nprint code(y);\nprint y;\n",
        "11\n12\n2\n",
    );
}

#[test]
fn an_enum_as_field_element_and_payload() {
    runs(
        "field_element_payload",
        &with_enums("struct S begin f: E; end\nenum P begin Q(E); R; end\n"),
        "let s: S = S(E::C);\nprint s.f;\nlet a: [E; 2] = [E::A, E::B];\nprint a[1];\n\
let p: P = P::Q(E::B);\nmatch p begin P::Q(x) => begin print x; end, P::R => begin print 9; end end\n\
let r: Result<E, E> = Err(E::C);\nmatch r begin Ok(v) => begin print v; end, Err(v) => begin print 50 + v as I64; end end\n",
        "2\n1\n1\n52\n",
    );
}

#[test]
fn an_enum_as_fn_parameter_through_a_reference_and_a_table() {
    runs(
        "fn_param",
        &with_enums(
            "function ue(e: E) -> I64 begin return e as I64; end\n\
function id(e: E) -> E begin return e; end\n\
function apply(f: FN(E) -> I64, e: E) -> I64 begin return f(e); end\n",
        ),
        "let f: FN(E) -> I64 = ue;\nprint f(E::C);\nlet t: [FN(E) -> E; 1] = [id];\nprint t[0](E::B);\nprint apply(ue, E::B);\n",
        "2\n1\n1\n",
    );
}

#[test]
fn an_enum_through_the_question_operator() {
    runs(
        "question",
        &with_enums(
            "function pick(x: I64) -> Result<E, E> begin if x > 1 begin return Ok(E::B); end return Err(E::C); end\n\
function viaq(x: I64) -> Result<E, E> begin let v: E = pick(x)?; return Ok(v); end\n\
function show(r: Result<E, E>) begin match r begin Ok(v) => begin print v; end, Err(v) => begin print 50 + v as I64; end end end\n",
        ),
        "show(viaq(5));\nshow(viaq(0));\n",
        "1\n52\n",
    );
}

#[test]
fn match_on_a_user_enum_and_on_io_error() {
    runs(
        "match",
        ENUMS,
        "let e: E = E::C;\nmatch e begin E::A => begin print 1; end, E::B => begin print 2; end, E::C => begin print 3; end end\n\
let io: IoError = IoError::InvalidUtf8;\nmatch io begin IoError::NotFound => begin print 4; end, IoError::InvalidUtf8 => begin print 7; end, _ => begin print 6; end end\n",
        "3\n7\n",
    );
}

#[test]
fn an_enum_in_a_generic_function() {
    runs(
        "generic",
        &with_enums("function same<T>(v: T) -> T begin return v; end\n"),
        "let e: E = same(E::B);\nprint e;\nprint same(e) == E::B;\n",
        "1\n1\n",
    );
}

#[test]
fn an_enum_in_an_extern_signature_and_an_actor_argument() {
    accept_forms(
        "extern",
        &with_enums("extern function ext(e: E) -> I64;\n"),
        "let e: E = E::B;\n",
        2,
    );
    accept_forms(
        "actor",
        &with_enums("ACTOR worker(e: E) begin print e; end\n"),
        "let e: E = E::B;\nSPAWN worker(e);\n",
        2,
    );
}

#[test]
fn imported_enums_with_equal_variants_stay_distinct_and_usable() {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    let a = "public enum E begin A; B; end\npublic function mk() -> E begin return E::B; end\n";
    let b = "public enum E begin A; B; end\npublic function mk() -> E begin return E::A; end\n\
public function take(e: E) -> I64 begin return e as I64 + 100; end\n";
    let main = "import a;\nimport b;\nlet x: a.E = a.mk();\nlet y: b.E = b.mk();\n\
print x == a.E::B;\nprint y == b.E::A;\nprint x as I64;\nprint b.take(y);\n\
match x begin a.E::A => begin print 7; end, a.E::B => begin print 8; end end\n";
    for lang in [false, true] {
        let f = |s: &str| if lang { to_malay(s) } else { s.to_string() };
        let (a, b, main) = (f(a), f(b), f(main));
        run_files(
            &format!("imported_distinct_{lang}"),
            &[("main.ldx", &main), ("a.ldx", &a), ("b.ldx", &b)],
            "1\n1\n1\n100\n8\n",
        );
    }
}

// ---- rejected: an enum is expected ----------------------------------------

rejected!(
    let_int_for_enum,
    "",
    "let x: E = 77;\n",
    "LDX-0030",
    ["expected E, got I64"]
);
rejected!(
    let_other_enum_for_enum,
    "",
    "let x: E = d;\n",
    "LDX-0030",
    ["expected E, got D"]
);
rejected!(
    let_io_error_for_enum,
    "",
    "let x: E = io;\n",
    "LDX-0030",
    ["expected E, got IoError"]
);
rejected!(
    let_enum_for_io_error,
    "",
    "let x: IoError = e;\n",
    "LDX-0030",
    ["expected IoError, got E"]
);
rejected!(
    let_int_for_io_error,
    "",
    "let x: IoError = n;\n",
    "LDX-0030",
    ["expected IoError, got I64"]
);
rejected!(
    assign_int_to_enum,
    "",
    "let x: E = E::A;\nx = n;\n",
    "LDX-0028",
    ["expected E, got I64"]
);
rejected!(
    assign_other_enum_to_enum,
    "",
    "let x: E = E::A;\nx = d;\n",
    "LDX-0028",
    ["expected E, got D"]
);
rejected!(
    assign_enum_to_io_error,
    "",
    "let x: IoError = io;\nx = e;\n",
    "LDX-0028",
    ["expected IoError, got E"]
);
rejected!(
    argument_int_for_enum,
    "function ue(e: E) -> I64 begin return e as I64; end\n",
    "print ue(n);\n",
    "LDX-0069",
    ["expected E, got I64"]
);
rejected!(
    argument_other_enum_for_enum,
    "function ue(e: E) -> I64 begin return e as I64; end\n",
    "print ue(d);\n",
    "LDX-0069",
    ["expected E, got D"]
);
rejected!(
    argument_enum_for_io_error,
    "function uio(i: IoError) -> I64 begin return i as I64; end\n",
    "print uio(e);\n",
    "LDX-0069",
    ["expected IoError, got E"]
);
rejected!(
    reference_call_int_for_enum,
    "function ue(e: E) -> I64 begin return e as I64; end\n",
    "let f: FN(E) -> I64 = ue;\nprint f(n);\n",
    "LDX-0069",
    ["expected E, got I64"]
);
rejected!(
    reference_call_other_enum_for_enum,
    "function ue(e: E) -> I64 begin return e as I64; end\n",
    "let f: FN(E) -> I64 = ue;\nprint f(d);\n",
    "LDX-0069",
    ["expected E, got D"]
);
rejected!(
    table_call_other_enum_for_enum,
    "function ue(e: E) -> I64 begin return e as I64; end\n",
    "let t: [FN(E) -> I64; 1] = [ue];\nprint t[0](d);\n",
    "LDX-0069",
    ["expected E, got D"]
);
rejected!(
    result_int_for_enum,
    "function r1() -> E begin return 3; end\n",
    "",
    "LDX-0088",
    ["expected E, got I64"]
);
rejected!(
    result_other_enum_for_enum,
    "function r2(d: D) -> E begin return d; end\n",
    "",
    "LDX-0088",
    ["expected E, got D"]
);
rejected!(
    result_enum_for_io_error,
    "function r3(e: E) -> IoError begin return e; end\n",
    "",
    "LDX-0088",
    ["expected IoError, got E"]
);
rejected!(
    field_int_for_enum,
    "struct S begin f: E; end\n",
    "let s: S = S(n);\n",
    "LDX-0069",
    ["expected E, got I64"]
);
rejected!(
    field_other_enum_for_enum,
    "struct S begin f: E; end\n",
    "let s: S = S(d);\n",
    "LDX-0069",
    ["expected E, got D"]
);
rejected!(
    field_assign_other_enum,
    "struct S begin f: E; end\n",
    "let s: S = S(E::A);\ns.f = d;\n",
    "LDX-0028",
    ["expected E, got D"]
);
rejected!(
    array_element_int_for_enum,
    "",
    "let a: [E; 2] = [E::A, n];\n",
    "LDX-0025",
    ["expected E, got I64"]
);
rejected!(
    array_element_other_enum_for_enum,
    "",
    "let a: [E; 2] = [E::A, d];\n",
    "LDX-0025",
    ["expected E, got D"]
);
rejected!(
    payload_int_for_enum,
    "enum P begin Q(E); R; end\n",
    "let p: P = P::Q(n);\n",
    "LDX-0201",
    ["expected E, got I64"]
);
rejected!(
    payload_other_enum_for_enum,
    "enum P begin Q(E); R; end\n",
    "let p: P = P::Q(d);\n",
    "LDX-0201",
    ["expected E, got D"]
);
rejected!(
    result_error_int_for_enum,
    "",
    "let r: Result<I64, E> = Err(9);\n",
    "LDX-0201",
    ["expected E, got I64"]
);
rejected!(
    result_error_other_enum_for_enum,
    "",
    "let r: Result<I64, E> = Err(d);\n",
    "LDX-0201",
    ["expected E, got D"]
);
rejected!(
    result_ok_other_enum_for_enum,
    "",
    "let r: Result<E, I64> = Ok(d);\n",
    "LDX-0201",
    ["expected E, got D"]
);
rejected!(
    constant_int_for_enum,
    "const K: E = 5;\n",
    "",
    "LDX-0058",
    []
);
rejected!(
    constant_other_enum_for_enum,
    "const J: D = D::X;\nconst K: E = J;\n",
    "",
    "LDX-0058",
    []
);
rejected!(
    fn_type_other_enum_parameter,
    "function ue(e: E) -> I64 begin return e as I64; end\n",
    "let f: FN(D) -> I64 = ue;\n",
    "LDX-0207",
    ["FN(E) -> I64", "FN(D) -> I64"]
);
rejected!(
    fn_type_int_parameter,
    "function ue(e: E) -> I64 begin return e as I64; end\n",
    "let f: FN(I64) -> I64 = ue;\n",
    "LDX-0207",
    ["FN(E) -> I64", "FN(I64) -> I64"]
);
rejected!(
    fn_type_other_enum_result,
    "function ud() -> D begin return D::X; end\n",
    "let f: FN() -> E = ud;\n",
    "LDX-0207",
    ["FN() -> D", "FN() -> E"]
);
rejected!(
    fn_argument_other_enum_parameter,
    "function ue(e: E) -> I64 begin return e as I64; end\nfunction go(f: FN(D) -> I64) -> I64 begin return 0; end\n",
    "print go(ue);\n",
    "LDX-0207",
    ["FN(E) -> I64", "FN(D) -> I64"]
);
rejected!(
    fn_table_other_enum_parameter,
    "function ue(e: E) -> I64 begin return e as I64; end\n",
    "let t: [FN(D) -> I64; 1] = [ue];\n",
    "LDX-0030",
    ["FN(E) -> I64", "FN(D) -> I64"]
);
rejected!(
    question_error_type_is_another_enum,
    "function pd(x: I64) -> Result<I64, D> begin return Ok(x); end\n\
function qe(x: I64) -> Result<I64, E> begin let v = pd(x)?; return Ok(v); end\n",
    "",
    "LDX-0213",
    ["D", "E"]
);
rejected!(
    question_success_type_is_another_enum,
    "function pd(x: I64) -> Result<D, E> begin return Ok(D::X); end\n\
function qs(x: I64) -> Result<I64, E> begin let v: E = pd(x)?; return Ok(1); end\n",
    "",
    "LDX-0030",
    ["expected E, got D"]
);
rejected!(
    inside_a_generic_function,
    "function g<T>(v: T) -> T begin let x: E = 77; return v; end\n",
    "print g(n);\n",
    "LDX-0030",
    ["expected E, got I64"]
);

// ---- rejected: an integer is expected -------------------------------------

rejected!(
    let_enum_for_int,
    "",
    "let x: I64 = e;\n",
    "LDX-0030",
    ["expected I64, got E"]
);
rejected!(
    let_io_error_for_int,
    "",
    "let x: I64 = io;\n",
    "LDX-0030",
    ["expected I64, got IoError"]
);
rejected!(
    assign_enum_to_int,
    "",
    "let x: I64 = 1;\nx = e;\n",
    "LDX-0028",
    ["expected I64, got E"]
);
rejected!(
    argument_enum_for_int,
    "function ui(k: I64) -> I64 begin return k; end\n",
    "print ui(e);\n",
    "LDX-0069",
    ["expected I64, got E"]
);
rejected!(
    result_enum_for_int,
    "function r4(e: E) -> I64 begin return e; end\n",
    "",
    "LDX-0088",
    ["expected I64, got E"]
);
rejected!(
    field_enum_for_int,
    "struct T begin f: I64; end\n",
    "let s: T = T(e);\n",
    "LDX-0069",
    ["expected I64, got E"]
);
rejected!(
    array_element_enum_for_int,
    "",
    "let a: [I64; 2] = [1, e];\n",
    "LDX-0025",
    ["expected I64, got E"]
);
rejected!(
    result_ok_enum_for_int,
    "",
    "let r: Result<I64, I64> = Ok(e);\n",
    "LDX-0201",
    ["expected I64, got E"]
);
rejected!(
    constant_enum_for_int,
    "const K: I64 = E::B;\n",
    "",
    "LDX-0058",
    []
);
rejected!(
    fn_type_enum_for_int_parameter,
    "function ui(k: I64) -> I64 begin return k; end\n",
    "let f: FN(E) -> I64 = ui;\n",
    "LDX-0207",
    ["FN(I64) -> I64", "FN(E) -> I64"]
);
rejected!(
    enum_as_array_index,
    "",
    "let a: [I64; 3] = [1, 2, 3];\nprint a[e];\n",
    "LDX-0022",
    ["E"]
);
rejected!(
    enum_as_range_end,
    "",
    "for i in 0..<e begin print i; end\n",
    "LDX-0029",
    ["E"]
);
rejected!(
    enum_as_range_start,
    "",
    "for i in e..<3 begin print i; end\n",
    "LDX-0029",
    ["E"]
);

// ---- rejected: casts ------------------------------------------------------

rejected!(cast_int_to_enum, "", "print 77 as E;\n", "LDX-0076", ["E"]);
rejected!(
    cast_int_variable_to_enum,
    "",
    "print n as E;\n",
    "LDX-0076",
    ["E"]
);
rejected!(
    cast_int_to_io_error,
    "",
    "print n as IoError;\n",
    "LDX-0076",
    ["IoError"]
);
rejected!(
    cast_enum_to_other_enum,
    "",
    "print e as D;\n",
    "LDX-0076",
    ["E", "D"]
);
rejected!(
    cast_enum_to_io_error,
    "",
    "print e as IoError;\n",
    "LDX-0076",
    ["E", "IoError"]
);
rejected!(
    cast_enum_to_itself,
    "",
    "print e as E;\n",
    "LDX-0076",
    ["E"]
);
rejected!(
    cast_enum_to_bool,
    "",
    "print e as Bool;\n",
    "LDX-0076",
    ["E", "Bool"]
);
rejected!(
    cast_enum_to_text,
    "",
    "print e as STR[4];\n",
    "LDX-0076",
    ["E"]
);
rejected!(
    cast_io_error_to_bool,
    "",
    "print io as Bool;\n",
    "LDX-0076",
    ["IoError", "Bool"]
);

// ---- rejected: operators --------------------------------------------------

rejected!(add_int_to_enum, "", "print e + 5;\n", "LDX-0029", ["E"]);
rejected!(add_enum_to_int, "", "print 5 + e;\n", "LDX-0029", ["E"]);
rejected!(add_two_enums, "", "print e + e;\n", "LDX-0029", ["E"]);
rejected!(subtract_from_enum, "", "print e - 1;\n", "LDX-0029", ["E"]);
rejected!(multiply_enum, "", "print e * 2;\n", "LDX-0029", ["E"]);
rejected!(
    add_to_io_error,
    "",
    "print io + 1;\n",
    "LDX-0029",
    ["IoError"]
);
rejected!(negate_enum, "", "print -e;\n", "LDX-0104", ["E"]);
rejected!(bit_and_enum, "", "print e & 1;\n", "LDX-0029", ["E"]);
rejected!(bit_or_enums, "", "print e | e;\n", "LDX-0029", ["E"]);
rejected!(bit_xor_enum, "", "print e xor 1;\n", "LDX-0029", ["E"]);
rejected!(shift_enum, "", "print e << 1;\n", "LDX-0029", ["E"]);
rejected!(order_two_enums, "", "print e < e;\n", "LDX-0029", ["E"]);
rejected!(order_enum_and_int, "", "print e <= n;\n", "LDX-0029", ["E"]);
rejected!(order_enum_greater, "", "print e > e;\n", "LDX-0029", ["E"]);
rejected!(
    order_io_errors,
    "",
    "print io >= io;\n",
    "LDX-0029",
    ["IoError"]
);
rejected!(
    compound_add_to_enum,
    "",
    "let x: E = E::A;\nx += 1;\n",
    "LDX-0029",
    ["E"]
);

// ---- rejected: equality ---------------------------------------------------

rejected!(
    equal_different_enums,
    "",
    "print d == e;\n",
    "LDX-0029",
    ["D", "E"]
);
rejected!(
    not_equal_different_enums,
    "",
    "print d != e;\n",
    "LDX-0029",
    ["D", "E"]
);
rejected!(equal_enum_and_int, "", "print e == 1;\n", "LDX-0029", ["E"]);
rejected!(equal_int_and_enum, "", "print 1 == e;\n", "LDX-0029", ["E"]);
rejected!(
    not_equal_enum_and_int_variable,
    "",
    "print e != n;\n",
    "LDX-0029",
    ["E"]
);
rejected!(
    equal_enum_and_io_error,
    "",
    "print e == io;\n",
    "LDX-0029",
    ["E", "IoError"]
);

// ---- the programs of section 1 of the decision ----------------------------

rejected!(
    section_1_last_arm_runs_for_77,
    "function pick(e: E) -> I64 begin match e begin E::A => begin return 1; end, E::B => begin return 2; end, E::C => begin return 3; end end return 0; end\n",
    "let x: E = 77;\nprint pick(x);\n",
    "LDX-0030",
    ["expected E, got I64"]
);
rejected!(
    section_1_another_enum_becomes_b,
    "",
    "let x: E = d;\n",
    "LDX-0030",
    ["expected E, got D"]
);
rejected!(
    section_1_arithmetic_on_an_enum,
    "",
    "let x: E = E::A;\nx = x + 5;\n",
    "LDX-0029",
    ["E"]
);
rejected!(
    section_1_two_enums_compared,
    "",
    "print d == e;\n",
    "LDX-0029",
    ["D", "E"]
);
rejected!(
    section_1_err_of_another_enum,
    "",
    "let r: Result<I64, E> = Err(d);\n",
    "LDX-0201",
    ["expected E, got D"]
);
rejected!(
    section_1_function_reference_of_another_enum,
    "function ue(e: E) -> I64 begin return e as I64; end\n",
    "let f: FN(D) -> I64 = ue;\n",
    "LDX-0207",
    ["FN(E) -> I64", "FN(D) -> I64"]
);

// ---- rejected: imported enums are distinct --------------------------------

fn imported_pair(name: &str, tail: &str, code: &str, texts: &[&str]) {
    let a = "public enum E begin A; B; end\npublic function mk() -> E begin return E::B; end\n";
    let b = "public enum E begin A; B; end\npublic function mk() -> E begin return E::A; end\n\
public function take(e: E) -> I64 begin return e as I64; end\n";
    let main = format!("import a;\nimport b;\nlet x: a.E = a.mk();\nlet y: b.E = b.mk();\n{tail}");
    for lang in ["en", "ms"] {
        let f = |s: &str| {
            if lang == "ms" {
                to_malay(s)
            } else {
                s.to_string()
            }
        };
        let (a, b, main) = (f(a), f(b), f(&main));
        let dir = scratch(
            &format!("{name}_{lang}"),
            &[("main.ldx", &main), ("a.ldx", &a), ("b.ldx", &b)],
        );
        let (ok, text) = driver(&dir, &["--lang", lang, "check", "main.ldx"]);
        assert!(!ok, "{name} {lang}: accepted\n{main}");
        let found = reported(&text);
        let got: Vec<&str> = found.iter().map(|d| d.0.as_str()).collect();
        assert_eq!(got, [code], "{name} {lang}: {text}");
        if lang == "en" {
            for want in texts {
                assert!(names(&found[0].2, want), "{name} {lang}: {text}");
            }
        }
    }
}

#[test]
fn imported_enums_of_two_modules_are_not_assignable() {
    imported_pair("imp_let", "let z: b.E = x;\n", "LDX-0030", &["E"]);
}

#[test]
fn imported_enums_of_two_modules_are_not_comparable() {
    imported_pair("imp_eq", "print x == y;\n", "LDX-0029", &["E"]);
}

#[test]
fn an_imported_enum_is_not_an_argument_of_the_other_module_enum() {
    imported_pair("imp_arg", "print b.take(x);\n", "LDX-0069", &["E"]);
}

#[test]
fn an_integer_is_not_an_imported_enum() {
    imported_pair("imp_int", "let z: a.E = 1;\n", "LDX-0030", &["E", "I64"]);
}

#[test]
fn an_imported_enum_is_not_an_integer() {
    imported_pair("imp_to_int", "let z: I64 = x;\n", "LDX-0030", &["E"]);
}

// ---- payloads of variants that hold different enums -----------------------

#[test]
fn a_variant_payload_is_judged_by_its_own_variant() {
    runs(
        "payload_by_variant",
        &with_enums(
            "enum Q begin M(E); N(D); R(I64, D); end\n\
function q(v: Q) -> I64 begin\n match v begin\n Q::M(a) => begin return a as I64; end,\n Q::N(a) => begin return 10 + (a as I64); end,\n Q::R(b, a) => begin return b + (a as I64); end\n end\nend\n\
function r(x: I64) -> Result<E, D> begin\n if x == 0 begin return Err(D::Y); end\n return Ok(E::C);\nend\n\
function s(x: I64) -> Result<E, IoError> begin\n if x == 0 begin return Err(IoError::Other); end\n return Ok(E::B);\nend\n",
        ),
        "print q(Q::M(E::C));\nprint q(Q::N(D::Y));\nprint q(Q::R(40, D::Y));\n\
match r(0) begin\n Ok(v) => begin print v; end,\n Err(x) => begin print 100 + (x as I64); end\nend\n\
match r(1) begin\n Ok(v) => begin print v; end,\n Err(x) => begin print x; end\nend\n\
match s(0) begin\n Ok(v) => begin print v; end,\n Err(x) => begin match x begin\n IoError::Other => begin print 77; end,\n _ => begin print 0; end\n end end\nend\n",
        "2\n11\n41\n101\n2\n77\n",
    );
}

#[test]
fn a_variant_of_another_enum_is_not_a_payload() {
    for (name, body) in [
        ("payload_first", "let v: Q = Q::M(D::X);\n"),
        ("payload_second", "let v: Q = Q::N(E::A);\n"),
        ("payload_err", "let v: Result<E, D> = Err(E::A);\n"),
        ("payload_ok", "let v: Result<E, D> = Ok(D::X);\n"),
    ] {
        reject_with(
            name,
            &with_enums("enum Q begin M(E); N(D); end\n"),
            body,
            "LDX-0201",
            &["E", "D"],
        );
    }
}
