//! LEX-BC Stage 3 Card 6: array fill `[v; N]` and annotated `None`, through the
//! real CLI. Every case runs from the root file and from an imported module, in
//! English and Malay. `decls` are top-level items; `body` is top-level code in
//! the root variant and the body of `ops.run()` in the module variant.
//!
//! A runtime case first runs a control with each fill written out by hand, and a
//! rejection first compiles a valid twin, so a failure says whether the fill or
//! the rest of the program is at fault.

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
            "const" => "TETAP",
            "match" => "PADAN",
            "import" => "GUNA",
            "begin" => "MULA",
            "end" => "TAMAT",
            "let" => "BINA",
            "print" => "PAPAR",
            "return" => "PULANG",
            "INOUT" => "UBAH",
            "SINK" => "AMBIL",
            "replace" => "ganti",
            other => other,
        });
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(name: &str, files: &Files) -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("ldx_card6_{name}_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project");
        for (file, source) in files {
            std::fs::write(dir.join(file), source).expect("write source");
        }
        Self { dir }
    }

    /// Compiles `main.ldx`. A compiler that does not end within the limit, or
    /// that dies by a signal, is a failure of its own.
    fn compile(&self, flags: &[&str]) -> Result<(bool, String), String> {
        let log = self.dir.join("compile.log");
        let file = std::fs::File::create(&log).expect("create log");
        let mut child = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .env_remove("LOGICODEX_LANG")
            .arg("compile")
            .args(flags)
            .arg(self.dir.join("main.ldx"))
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
                return Err(format!("compiler did not end within {COMPILE_LIMIT:?}"));
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let text = String::from_utf8_lossy(&std::fs::read(&log).expect("read log")).into_owned();
        if status.code().is_none() {
            return Err(format!("compiler died: {status}\n{text}"));
        }
        Ok((status.success(), text))
    }

    /// Exit code, stdout and stderr of the compiled program.
    fn run(&self) -> Result<(Option<i32>, String, String), String> {
        let (ok, text) = self.compile(&[])?;
        if !ok {
            return Err(text);
        }
        let output = Command::new(self.dir.join("main"))
            .output()
            .expect("run binary");
        Ok((
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ))
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

type Files = Vec<(&'static str, String)>;

/// `decls` with every top-level item made `public`. Items start a line.
fn exported(decls: &str) -> String {
    decls
        .lines()
        .map(|line| {
            if ["struct ", "function ", "const "]
                .iter()
                .any(|item| line.starts_with(item))
            {
                format!("public {line}\n")
            } else {
                format!("{line}\n")
            }
        })
        .collect()
}

/// The four variants of one program: (label, files, is_module).
fn variants(decls: &str, body: &str) -> Vec<(String, Files, bool)> {
    let root = vec![("main.ldx", format!("{decls}\n{body}"))];
    let module = vec![
        ("main.ldx", "import ops;\nprint ops.run();\n".to_string()),
        (
            "ops.ldx",
            format!(
                "{}\npublic function run() -> I64 begin\n{body}\nreturn 0;\nend\n",
                exported(decls)
            ),
        ),
    ];
    let mut all = Vec::new();
    for (place, files, is_module) in [("root", root, false), ("module", module, true)] {
        let ms = files.iter().map(|(f, s)| (*f, malay(s))).collect();
        all.push((format!("{place}/en"), files, is_module));
        all.push((format!("{place}/ms"), ms, is_module));
    }
    all
}

fn report(name: &str, failures: Vec<String>) {
    assert!(
        failures.is_empty(),
        "{name}: {} variant(s) failed\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Runs all four variants; `expected` is what `body` prints.
fn outputs(name: &str, decls: &str, body: &str, expected: &str) -> Vec<String> {
    variants(decls, body)
        .iter()
        .filter_map(|(label, files, is_module)| {
            let want = format!("{expected}{}", if *is_module { "0\n" } else { "" });
            match Project::new(name, files).run() {
                Ok((Some(0), out, _)) if out == want => None,
                Ok((code, out, err)) => Some(format!(
                    "[{label}] expected {want:?}, got {out:?}, exit {code:?}, stderr {err:?}"
                )),
                Err(text) => Some(format!("[{label}] {text}")),
            }
        })
        .collect()
}

fn execute(name: &str, decls: &str, body: &str, expected: &str) {
    report(name, outputs(name, decls, body, expected));
}

/// Like `execute`, after a control in which each `(fill, written_out)` pair is
/// substituted. The control must pass without array fill.
fn same(name: &str, decls: &str, body: &str, swaps: &[(&str, &str)], expected: &str) {
    let (mut control_decls, mut control_body) = (decls.to_string(), body.to_string());
    for (fill, written_out) in swaps {
        assert!(
            decls.contains(fill) || body.contains(fill),
            "{name}: `{fill}` is not in the program"
        );
        control_decls = control_decls.replace(fill, written_out);
        control_body = control_body.replace(fill, written_out);
    }
    report(
        &format!("{name} (control without fill)"),
        outputs(name, &control_decls, &control_body, expected),
    );
    execute(name, decls, body, expected);
}

/// `good` compiles; `bad` is rejected by a coded diagnostic that is not the
/// parser's `LDX-0156`, and reports every needle. Each pair is `(decls, body)`.
fn reject(name: &str, good: (&str, &str), bad: (&str, &str), needles: &[&str]) {
    let mut failures = Vec::new();
    for ((label, good_files, _), (_, bad_files, _)) in variants(good.0, good.1)
        .iter()
        .zip(variants(bad.0, bad.1).iter())
    {
        match Project::new(name, good_files).compile(&[]) {
            Ok((true, _)) => {}
            Ok((false, text)) | Err(text) => {
                failures.push(format!("[{label}] valid twin did not compile\n{text}"));
                continue;
            }
        }
        match Project::new(name, bad_files).compile(&[]) {
            Ok((true, text)) => failures.push(format!("[{label}] unexpectedly compiled\n{text}")),
            Ok((false, text)) => {
                let missing: Vec<&&str> = needles.iter().filter(|n| !text.contains(**n)).collect();
                if !missing.is_empty() || !text.contains("LDX-") || text.contains("LDX-0156") {
                    failures.push(format!(
                        "[{label}] wrong rejection, missing {missing:?}\n{text}"
                    ));
                }
            }
            Err(text) => failures.push(format!("[{label}] {text}")),
        }
    }
    report(name, failures);
}

const NAME: &str = "struct Name begin text: STR[8]; end\n";

// ---- Existing meaning (passes before Card 6) ----

#[test]
fn existing_array_types_literals_and_indexes_keep_their_meaning() {
    let decls = "const K: I64 = 2;\n\
function pick<const N: I64>(a: [I64; N], i: I64) -> I64 begin return a[i] + N; end\n";
    let body = "let a: [I64; 3] = [7, 8, 9];\nlet b: [I64; K] = [a[2], a[0]];\n\
let m: [[I64; 2]; 2] = [[1, 2], [3, 4]];\nlet z: [I64; 0] = [];\n\
print a[1]; print b[0]; print b[1]; print m[1][0]; print m[a[0] - 7][K - 1]; print pick(a, K - 1);\n\
a[K - 1] += a[0];\nprint a[1];\n";
    execute("existing", decls, body, "8\n9\n7\n3\n2\n11\n15\n");
}

// ---- `v` and `N`: literal, constant, integer parameter ----

#[test]
fn fill_with_a_literal_value_and_length() {
    same(
        "literal",
        "",
        "let a: [I64; 4] = [6; 4];\nprint a[0]; print a[3];\n",
        &[("[6; 4]", "[6, 6, 6, 6]")],
        "6\n6\n",
    );
}

#[test]
fn fill_with_a_constant_value_and_length() {
    same(
        "constant",
        "const V: I64 = 9;\nconst K: I64 = 3;\n",
        "let a: [I64; K] = [V; K];\nlet b: [I64; 3] = [a[1]; 2 + 1];\n\
print a[0]; print a[2]; print b[0]; print b[2];\n",
        &[
            ("[V; K]", "[V, V, V]"),
            ("[a[1]; 2 + 1]", "[a[1], a[1], a[1]]"),
        ],
        "9\n9\n9\n9\n",
    );
}

#[test]
fn fill_with_an_integer_parameter_value_and_length() {
    // `probe` is instantiated at length 2 only, so the control can spell it out.
    same(
        "parameter",
        "function probe<const N: I64>(tag: [I64; N]) -> I64 begin\n\
 let a: [I64; N] = [N; N];\n print a[0];\n print a[1];\n return N;\nend\n",
        "let t: [I64; 2] = [0, 0];\nprint probe(t);\n",
        &[("[N; N]", "[N, N]")],
        "2\n2\n2\n",
    );
}

// ---- `v` is evaluated once ----

const TICK: &str = "function tick() -> I64 begin print 99; return 5; end\n";

#[test]
fn fill_value_is_evaluated_once() {
    same(
        "once",
        TICK,
        "let a: [I64; 3] = [tick(); 3];\nprint a[0]; print a[1]; print a[2];\n",
        &[(
            "let a: [I64; 3] = [tick(); 3];",
            "let x: I64 = tick();\nlet a: [I64; 3] = [x, x, x];",
        )],
        "99\n5\n5\n5\n",
    );
}

#[test]
fn fill_value_is_evaluated_once_when_the_length_is_zero() {
    same(
        "once_zero",
        TICK,
        "let before: I64 = 11;\nlet a: [I64; 0] = [tick(); 0];\nlet after: I64 = 22;\n\
print before; print after;\n",
        &[(
            "let a: [I64; 0] = [tick(); 0];",
            "let x: I64 = tick();\nlet a: [I64; 0] = [];",
        )],
        "99\n11\n22\n",
    );
}

#[test]
fn fill_value_is_evaluated_once_when_an_integer_parameter_is_zero() {
    let decls = format!(
        "{TICK}function probe<const N: I64>(tag: [I64; N]) -> I64 begin\n\
 let a: [I64; N] = [tick(); N];\n return N;\nend\n"
    );
    same(
        "once_parameter_zero",
        &decls,
        "let t: [I64; 0] = [];\nprint probe(t);\n",
        &[(
            "let a: [I64; N] = [tick(); N];",
            "let x: I64 = tick();\n let a: [I64; N] = tag;",
        )],
        "99\n0\n",
    );
}

// ---- `None` takes its type from the annotation ----

/// Instantiated at length 2 only; `p` and `q` exist for the control.
const HOLE: &str = "function probe<T, const N: I64>(SINK x: T, SINK p: T, SINK q: T, tag: [I64; N]) -> Option<T> begin\n\
 let items: [Option<T>; N] = [None; N];\n\
 let first: Option<T> = replace(items[0], None);\n\
 match first begin Some(v) => begin print 1; end, None => begin print 0; end end\n\
 let before: Option<T> = replace(items[1], Some(x));\n\
 match before begin Some(v) => begin print 1; end, None => begin print 0; end end\n\
 let other: Option<T> = replace(items[0], None);\n\
 match other begin Some(v) => begin print 1; end, None => begin print 0; end end\n\
 return replace(items[1], None);\nend\n";

const HOLE_SWAP: (&str, &str) = (
    "let items: [Option<T>; N] = [None; N];",
    "let items: [Option<T>; 2] = [Some(p), Some(q)];\n\
 let c0: Option<T> = replace(items[0], None);\n\
 let c1: Option<T> = replace(items[1], None);",
);

#[test]
fn none_fill_in_a_generic_body_with_i64() {
    same(
        "hole_i64",
        HOLE,
        "let t: [I64; 2] = [0, 0];\nlet r: Option<I64> = probe(41, 1, 2, t);\n\
match r begin Some(v) => begin print v; end, None => begin print 5; end end\n",
        &[HOLE_SWAP],
        "0\n0\n0\n41\n",
    );
}

#[test]
fn none_fill_in_a_generic_body_with_an_owned_text_struct() {
    same(
        "hole_name",
        &format!("{NAME}{HOLE}"),
        "let t: [I64; 2] = [0, 0];\n\
let r: Option<Name> = probe(Name(\"abcdefgh\"), Name(\"p\"), Name(\"q\"), t);\n\
match r begin Some(v) => begin print v.text; end, None => begin print 5; end end\n",
        &[HOLE_SWAP],
        "0\n0\n0\nabcdefgh\n",
    );
}

const NOTHING: &str = "function nothing() -> Option<I64> begin return None; end\n";

const READ_TWO: &str = "let b: Option<I64> = replace(a[1], None);\n\
match b begin Some(v) => begin print v; end, None => begin print 0; end end\n\
let c: Option<I64> = replace(a[0], None);\n\
match c begin Some(v) => begin print v; end, None => begin print 0; end end\n";

#[test]
fn a_literal_of_two_none_values_takes_the_annotated_type() {
    same(
        "two_none",
        NOTHING,
        &format!(
            "let a: [Option<I64>; 2] = [None, None];\n\
let old: Option<I64> = replace(a[1], Some(8));\n{READ_TWO}"
        ),
        &[("[None, None]", "[nothing(), nothing()]")],
        "8\n0\n",
    );
}

#[test]
fn a_literal_of_two_none_values_in_a_generic_body() {
    same(
        "two_none_generic",
        "function probe<T>(SINK x: T, SINK p: T, SINK q: T) -> Option<T> begin\n\
 let items: [Option<T>; 2] = [None, None];\n\
 let before: Option<T> = replace(items[1], Some(x));\n\
 match before begin Some(v) => begin print 1; end, None => begin print 0; end end\n\
 return replace(items[1], None);\nend\n",
        "let r: Option<I64> = probe(41, 1, 2);\n\
match r begin Some(v) => begin print v; end, None => begin print 5; end end\n",
        &[(
            "let items: [Option<T>; 2] = [None, None];",
            "let items: [Option<T>; 2] = [Some(p), Some(q)];\n\
 let c1: Option<T> = replace(items[1], None);",
        )],
        "0\n41\n",
    );
}

// ---- Owned values are rejected ----

const TAG: &str = "struct Tag begin n: I64; end\n";

#[test]
fn an_owned_constructor_value_is_rejected() {
    let decls = format!("{NAME}{TAG}");
    reject(
        "owned_constructor",
        (&decls, "let a: [Tag; 2] = [Tag(1); 2];\nprint 1;\n"),
        (&decls, "let a: [Name; 2] = [Name(\"a\"); 2];\nprint 1;\n"),
        &["LDX-0021"],
    );
}

#[test]
fn an_owned_local_value_is_rejected() {
    let decls = format!("{NAME}{TAG}");
    reject(
        "owned_local",
        (
            &decls,
            "let n: Tag = Tag(1);\nlet a: [Tag; 2] = [n; 2];\nprint 1;\n",
        ),
        (
            &decls,
            "let n: Name = Name(\"a\");\nlet a: [Name; 2] = [n; 2];\nprint 1;\n",
        ),
        &["LDX-0021"],
    );
}

#[test]
fn some_of_an_owned_value_is_rejected() {
    reject(
        "owned_some",
        (
            NAME,
            "let n: I64 = 1;\nlet a: [Option<I64>; 2] = [Some(n); 2];\nprint 1;\n",
        ),
        (
            NAME,
            "let n: Name = Name(\"a\");\nlet a: [Option<Name>; 2] = [Some(n); 2];\nprint 1;\n",
        ),
        &["LDX-0021"],
    );
}

#[test]
fn a_value_owned_only_at_an_instance_is_rejected() {
    let decls = format!(
        "{NAME}function dup<T>(SINK x: T) -> I64 begin let a: [T; 2] = [x; 2]; return 1; end\n"
    );
    reject(
        "owned_instance",
        (&decls, "print dup(5);\n"),
        (&decls, "print dup(Name(\"a\"));\n"),
        &["LDX-0070", "Name>"],
    );
}

#[test]
fn some_of_a_value_owned_only_at_an_instance_is_rejected() {
    let decls = format!(
        "{NAME}function dup<T>(SINK x: T) -> I64 begin let a: [Option<T>; 2] = [Some(x); 2]; return 1; end\n"
    );
    reject(
        "owned_some_instance",
        (&decls, "print dup(5);\n"),
        (&decls, "print dup(Name(\"a\"));\n"),
        &["LDX-0070", "Name>"],
    );
}

// ---- Filled slots do not alias, and neighbours stay ----

#[test]
fn u8_slots_and_neighbours() {
    same(
        "slots_u8",
        "struct G begin before: U8; items: [U8; 3]; after: U8; end\n",
        "let x: U8 = 201u8;\nlet f: [U8; 3] = [7u8; 3];\nlet y: U8 = 202u8;\n\
let g: G = G(203u8, f, 204u8);\ng.items[1] = 9u8;\n\
print x; print f[0]; print f[1]; print f[2]; print y;\n\
print g.before; print g.items[0]; print g.items[1]; print g.items[2]; print g.after;\n",
        &[("[7u8; 3]", "[7u8, 7u8, 7u8]")],
        "201\n7\n7\n7\n202\n203\n7\n9\n7\n204\n",
    );
}

#[test]
fn bool_slots_and_neighbours() {
    same(
        "slots_bool",
        "struct G begin before: Bool; items: [Bool; 3]; after: Bool; end\n",
        "let x: Bool = false;\nlet f: [Bool; 3] = [true; 3];\nlet y: Bool = false;\n\
let g: G = G(false, f, false);\ng.items[1] = false;\n\
print x; print f[0]; print f[1]; print f[2]; print y;\n\
print g.before; print g.items[0]; print g.items[1]; print g.items[2]; print g.after;\n",
        &[("[true; 3]", "[true, true, true]")],
        "0\n1\n1\n1\n0\n0\n1\n0\n1\n0\n",
    );
}

#[test]
fn struct_slots_and_neighbours() {
    same(
        "slots_struct",
        "struct P begin x: I64; y: U8; end\n\
struct G begin before: I64; items: [P; 3]; after: I64; end\n",
        "let p: P = P(1, 2u8);\nlet f: [P; 3] = [p; 3];\nlet g: G = G(11, f, 22);\n\
g.items[1].x = 9;\np.x = 5;\n\
print g.before; print g.items[0].x; print g.items[0].y; print g.items[1].x; print g.items[1].y;\n\
print g.items[2].x; print g.items[2].y; print g.after; print f[1].x;\n",
        &[("[p; 3]", "[p, p, p]")],
        "11\n1\n2\n9\n2\n1\n2\n22\n1\n",
    );
}

#[test]
fn nested_array_slots_and_neighbours() {
    same(
        "slots_nested",
        "struct G begin before: I64; items: [[I64; 2]; 3]; after: I64; end\n",
        "let row: [I64; 2] = [1, 2];\nlet f: [[I64; 2]; 3] = [row; 3];\nlet g: G = G(11, f, 22);\n\
g.items[1][0] = 9;\nrow[1] = 5;\n\
print g.before; print g.items[0][0]; print g.items[0][1]; print g.items[1][0]; print g.items[1][1];\n\
print g.items[2][0]; print g.items[2][1]; print g.after; print f[1][0];\n",
        &[("[row; 3]", "[row, row, row]")],
        "11\n1\n2\n9\n2\n1\n2\n22\n1\n",
    );
}

#[test]
fn option_slots_and_neighbours() {
    same(
        "slots_option",
        "",
        "let x: I64 = 11;\nlet a: [Option<I64>; 3] = [Some(5); 3];\nlet y: I64 = 22;\n\
let old: Option<I64> = replace(a[1], Some(9));\nprint x;\n\
let p: Option<I64> = replace(a[0], None);\n\
match p begin Some(v) => begin print v; end, None => begin print 0; end end\n\
let q: Option<I64> = replace(a[1], None);\n\
match q begin Some(v) => begin print v; end, None => begin print 0; end end\n\
let r: Option<I64> = replace(a[2], None);\n\
match r begin Some(v) => begin print v; end, None => begin print 0; end end\n\
print y;\n",
        &[("[Some(5); 3]", "[Some(5), Some(5), Some(5)]")],
        "11\n5\n9\n5\n22\n",
    );
}

#[test]
fn none_filled_owned_option_slots_are_separate() {
    let decls = format!("{NAME}function nothing() -> Option<Name> begin return None; end\n");
    same(
        "slots_owned_option",
        &decls,
        "let x: I64 = 11;\nlet a: [Option<Name>; 3] = [None; 3];\nlet y: I64 = 22;\n\
let old: Option<Name> = replace(a[1], Some(Name(\"mid\")));\nprint x;\n\
let p: Option<Name> = replace(a[0], None);\n\
match p begin Some(v) => begin print v.text; end, None => begin print 0; end end\n\
let q: Option<Name> = replace(a[1], None);\n\
match q begin Some(v) => begin print v.text; end, None => begin print 0; end end\n\
let r: Option<Name> = replace(a[2], None);\n\
match r begin Some(v) => begin print v.text; end, None => begin print 0; end end\n\
print y;\n",
        &[("[None; 3]", "[nothing(), nothing(), nothing()]")],
        "11\n0\nmid\n0\n22\n",
    );
}

// ---- Lengths 0, 1, large, the limit and one above ----

#[test]
fn fill_length_zero_and_one() {
    same(
        "zero_one",
        "",
        "let x: I64 = 11;\nlet z: [I64; 0] = [3; 0];\nlet one: [I64; 1] = [4; 1];\nlet y: I64 = 22;\n\
print x; print one[0]; print y;\n",
        &[("[3; 0]", "[]"), ("[4; 1]", "[4]")],
        "11\n4\n22\n",
    );
}

#[test]
fn a_large_fill_writes_the_first_and_last_slot() {
    execute(
        "large",
        "",
        "let x: I64 = 11;\nlet a: [U8; 100000] = [7u8; 100000];\nlet y: I64 = 22;\n\
print x; print a[0]; print a[99999]; print y;\n",
        "11\n7\n7\n22\n",
    );
}

#[test]
fn a_large_nested_fill_needs_no_second_element_on_the_stack() {
    execute(
        "large_nested",
        "",
        "let x: I64 = 11;\nlet a: [[I64; 600000]; 1] = [[7; 600000]; 1];\nlet y: I64 = 22;\n\
print x; print a[0][0]; print a[0][599999]; print y;\n",
        "11\n7\n7\n22\n",
    );
}

#[test]
fn a_nested_fill_value_is_evaluated_once() {
    same(
        "nested_once",
        TICK,
        "let a: [[I64; 2]; 3] = [[tick(); 2]; 3];\nlet z: [[I64; 2]; 0] = [[tick(); 2]; 0];\n\
print a[0][0]; print a[2][1];\n",
        &[
            (
                "let a: [[I64; 2]; 3] = [[tick(); 2]; 3];",
                "let x: I64 = tick();\nlet a: [[I64; 2]; 3] = [[x, x], [x, x], [x, x]];",
            ),
            (
                "let z: [[I64; 2]; 0] = [[tick(); 2]; 0];",
                "let w: I64 = tick();\nlet z: [[I64; 2]; 0] = [];",
            ),
        ],
        "99\n99\n5\n5\n",
    );
}

#[test]
fn a_fill_length_diagnostic_points_at_the_length() {
    for (length, location) in [("zzz", "1:27-1:30"), ("-1", "1:23-1:25")] {
        let value = if length == "zzz" { "12345" } else { "0" };
        let source = format!("let a: [I64; 3] = [{value}; {length}];\nprint 1;\n");
        let (ok, text) = Project::new("length_span", &vec![("main.ldx", source)])
            .compile(&[])
            .expect("compiler ends");
        assert!(!ok, "{text}");
        assert!(
            text.contains(&format!("span: main.ldx:{location}\n")),
            "{text}"
        );
    }
}

/// Line and byte count of the IR for a program that is compiled, not run.
fn ir_size(name: &str, files: &Files) -> Result<(usize, usize), String> {
    let project = Project::new(name, files);
    let (ok, text) = project.compile(&["--emit-ir"])?;
    if !ok {
        return Err(text);
    }
    let ir = std::fs::read_to_string(project.dir.join("main.ll")).map_err(|e| e.to_string())?;
    Ok((ir.lines().count(), ir.len()))
}

/// `fill(n)` declares an uncalled function that fills `n` slots.
fn ir_does_not_grow(name: &str, fill: impl Fn(u64) -> String) {
    const LARGE: [u64; 3] = [1024, 1_000_000, 4_294_967_295];
    let programs: Vec<_> = [0, 1]
        .iter()
        .chain(&LARGE)
        .map(|&n| (n, variants(&fill(n), "print 1;\n")))
        .collect();
    let mut failures = Vec::new();
    for v in 0..4 {
        let label = &programs[0].1[v].0;
        let sizes: Result<Vec<_>, String> = programs
            .iter()
            .map(|(n, all)| ir_size(name, &all[v].1).map_err(|e| format!("N = {n}: {e}")))
            .collect();
        match sizes {
            Err(text) => failures.push(format!("[{label}] {text}")),
            Ok(sizes) => {
                let (lines, bytes) = sizes[2];
                // Longer numbers in the text may add a few bytes, never lines.
                let grows = sizes[3..]
                    .iter()
                    .any(|&(l, b)| l != lines || b > bytes + 256)
                    || sizes[..2].iter().any(|&(l, _)| l > lines);
                if grows {
                    failures.push(format!("[{label}] (lines, bytes) by N: {sizes:?}"));
                }
            }
        }
    }
    report(name, failures);
}

#[test]
fn ir_of_a_value_fill_does_not_grow_with_the_length() {
    ir_does_not_grow("ir_value", |n| {
        format!("function fill(x: U8) -> I64 begin let a: [U8; {n}] = [x; {n}]; return 1; end\n")
    });
}

#[test]
fn ir_of_a_none_fill_does_not_grow_with_the_length() {
    ir_does_not_grow("ir_none", |n| {
        format!(
            "function fill() -> I64 begin let a: [Option<U8>; {n}] = [None; {n}]; return 1; end\n"
        )
    });
}

#[test]
fn a_fill_one_above_the_largest_length_is_rejected() {
    let decls = |n: u64| {
        format!("function fill(x: U8) -> I64 begin let a: [U8; {n}] = [x; {n}]; return 1; end\n")
    };
    reject(
        "above",
        (&decls(4_294_967_295), "print 1;\n"),
        (&decls(4_294_967_296), "print 1;\n"),
        &["LDX-0129", "4294967296"],
    );
}

// ---- Row that stays rejected (passes before Card 6) ----

#[test]
fn a_fixed_vector_of_owned_text_stays_rejected() {
    let decls = |element: &str| {
        format!(
            "struct FixedVec<T, const N: I64> begin items: [T; N]; len: I64; end\n\
function f(INOUT v: FixedVec<{element}, 4>) -> I64 begin return 1; end\n"
        )
    };
    reject(
        "text_vector",
        (&decls("I64"), "print 1;\n"),
        (&decls("STR[8]"), "print 1;\n"),
        &["LDX-0097", "STR[N]"],
    );
}
