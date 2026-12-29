//! LEX-HF-8: a parameter or local that holds a function hides every function
//! with its name, also in the generic body of an imported module. The body of a
//! module does not depend on the names of its importer.

use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

const MODULE: &str = "\
function own<T>(x: T) -> I64 begin return 900; end
public function parameter<T>(x: T, pred: FN(T) -> I64) -> I64 begin return pred(x); end
public function local<T>(x: T, f: FN(T) -> I64) -> I64 begin let q = f; return q(x); end
public function hides<T>(x: T, own: FN(T) -> I64) -> I64 begin return own(x); end
public function inner<T>(x: T, f: FN(T) -> I64, k: Bool) -> I64 begin
    if k begin let own: FN(T) -> I64 = f; return own(x); end
    return own(x);
end
public function arm<T>(x: T, o: Option<FN(T) -> I64>) -> I64 begin
    match o begin Some(own) => begin return own(x); end, None => begin return own(x); end end
end
public function twice<T>(x: T, own: FN(I64) -> I64, first: FN(T) -> I64) -> I64 begin
    return own(own(first(x)));
end
public function plain(x: I64, own: FN(I64) -> I64) -> I64 begin return own(x); end
";

const MAIN: &str = "\
function pred(x: I64) -> I64 begin return x * 2; end
function q(x: I64) -> I64 begin return 779; end
let some: Option<FN(I64) -> I64> = Some(pred);
let none: Option<FN(I64) -> I64> = None;
print m.parameter(5, pred);
print m.local(5, pred);
print m.hides(5, pred);
print m.inner(5, pred, true);
print m.inner(5, pred, false);
print m.arm(5, some);
print m.arm(5, none);
print m.twice(5, pred, pred);
print m.plain(5, pred);
";

const EXPECTED: &str = "10\n10\n10\n10\n900\n10\n900\n40\n10\n";

fn malay(source: &str) -> String {
    let words = [
        ("public ", "AWAM "),
        ("function ", "FUNGSI "),
        ("import ", "GUNA "),
        (" begin", " MULA"),
        ("end", "TAMAT"),
        ("let ", "BINA "),
        ("print ", "PAPAR "),
        ("return ", "PULANG "),
        ("match ", "PADAN "),
        ("if ", "JIKA "),
    ];
    words
        .iter()
        .fold(source.to_string(), |text, (en, ms)| text.replace(en, ms))
}

fn run(dir: &Path) -> String {
    let out = dir.join("main");
    let compiled = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env_remove("LOGICODEX_LANG")
        .arg("compile")
        .arg(dir.join("main.ldx"))
        .arg("-o")
        .arg(&out)
        .output()
        .expect("run compiler");
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let program = Command::new(&out).output().expect("run program");
    String::from_utf8_lossy(&program.stdout).into_owned()
}

fn check(name: &str, files: &[(&str, String)]) {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ldx_hf8_{name}_{}_{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create folder");
    for (file, source) in files {
        std::fs::write(dir.join(file), source).expect("write source");
    }
    let output = run(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(output, EXPECTED, "{name}");
}

#[test]
fn a_function_value_hides_functions_in_an_imported_module() {
    let main = format!("import m;\n{MAIN}");
    check(
        "module_en",
        &[("m.ldx", MODULE.to_string()), ("main.ldx", main.clone())],
    );
    check(
        "module_ms",
        &[("m.ldx", malay(MODULE)), ("main.ldx", malay(&main))],
    );
}

#[test]
fn a_function_value_hides_functions_in_the_root_file() {
    let source = format!(
        "{}{}",
        MODULE.replace("public ", ""),
        MAIN.replace("m.", "")
    );
    check("root_en", &[("main.ldx", source.clone())]);
    check("root_ms", &[("main.ldx", malay(&source))]);
}
