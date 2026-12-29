//! LEX-BC Stage 3 Card 4: generic structs, through the real CLI. Every case
//! runs from the root file and from an imported module, in English and Malay.
//! `decls` are top-level items; `body` is top-level code in the root variant
//! and the body of `ops.run()` in the module variant.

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
            "enum" => "PILIHAN",
            "match" => "PADAN",
            "import" => "GUNA",
            "begin" => "MULA",
            "end" => "TAMAT",
            "let" => "BINA",
            "print" => "PAPAR",
            "return" => "PULANG",
            "if" => "JIKA",
            "INOUT" => "UBAH",
            "SINK" => "AMBIL",
            "replace" => "ganti",
            "swap" => "tukar",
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
    fn new(name: &str, files: &[(&str, String)]) -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("ldx_card4_{name}_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project");
        for (file, source) in files {
            std::fs::write(dir.join(file), source).expect("write source");
        }
        Self { dir }
    }

    /// Compiles `main.ldx`. A compiler that does not end within the limit, or
    /// that dies by a signal (stack overflow), is a failure of its own.
    fn compile(&self) -> Result<(bool, String), String> {
        let log = self.dir.join("compile.log");
        let file = std::fs::File::create(&log).expect("create log");
        let mut child = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .env_remove("LOGICODEX_LANG")
            .arg("compile")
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

    fn run(&self) -> Result<String, String> {
        let (ok, text) = self.compile()?;
        if !ok {
            return Err(text);
        }
        let output = Command::new(self.dir.join("main"))
            .output()
            .expect("run binary");
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.status.success() {
            return Err(format!("binary failed: {}\n{stdout}", output.status));
        }
        Ok(stdout)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `decls` with every top-level item made `public`. Items start a line.
fn exported(decls: &str) -> String {
    decls
        .lines()
        .map(|line| {
            if ["struct ", "enum ", "function "]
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

type Files = Vec<(&'static str, String)>;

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

fn check_output(name: &str, label: &str, files: &Files, expected: &str) -> Option<String> {
    match Project::new(name, files).run() {
        Ok(out) if out == expected => None,
        Ok(out) => Some(format!("[{label}] expected {expected:?}, got {out:?}")),
        Err(text) => Some(format!("[{label}] {text}")),
    }
}

fn check_rejected(name: &str, label: &str, files: &Files, needles: &[&str]) -> Option<String> {
    match Project::new(name, files).compile() {
        Ok((true, text)) => Some(format!("[{label}] unexpectedly compiled\n{text}")),
        Ok((false, text)) => {
            let missing: Vec<&&str> = needles.iter().filter(|n| !text.contains(**n)).collect();
            (!missing.is_empty()).then(|| format!("[{label}] missing {missing:?}\n{text}"))
        }
        Err(text) => Some(format!("[{label}] {text}")),
    }
}

/// `expected` is what `body` prints; the module variant also prints `run()`.
fn execute(name: &str, decls: &str, body: &str, expected: &str) {
    let failures = variants(decls, body)
        .iter()
        .filter_map(|(label, files, is_module)| {
            let tail = if *is_module { "0\n" } else { "" };
            check_output(name, label, files, &format!("{expected}{tail}"))
        })
        .collect();
    report(name, failures);
}

/// Every needle (diagnostic code, source-form type) must be reported.
fn reject(name: &str, decls: &str, body: &str, needles: &[&str]) {
    let failures = variants(decls, body)
        .iter()
        .filter_map(|(label, files, _)| check_rejected(name, label, files, needles))
        .collect();
    report(name, failures);
}

/// Multi-file programs, in English and Malay.
fn each_language(files: &[(&'static str, &str)], check: impl Fn(&str, &Files) -> Option<String>) {
    let en: Files = files.iter().map(|(f, s)| (*f, s.to_string())).collect();
    let ms: Files = files.iter().map(|(f, s)| (*f, malay(s))).collect();
    let failures = [("en", en), ("ms", ms)]
        .iter()
        .filter_map(|(label, files)| check(label, files))
        .collect();
    report("modules", failures);
}

const BOX: &str = "struct Box<T> begin v: T; end\n";
const NAME: &str = "struct Name begin text: STR[8]; end\nstruct Box<T> begin v: T; end\n";

// ---- Row: declare, construct, pass, return (annotated and inferred) ----

#[test]
fn annotated_and_inferred_box_i64() {
    execute(
        "annotated_inferred",
        BOX,
        "let a: Box<I64> = Box(5);\nlet b = Box(7);\nprint a.v; print b.v;\nb.v = 8;\nprint a.v; print b.v;\n",
        "5\n7\n5\n8\n",
    );
}

#[test]
fn pass_and_return_generic_struct() {
    let decls = "struct Pair<A, B> begin first: A; second: B; end\n\
function flip<A, B>(p: Pair<A, B>) -> Pair<B, A> begin return Pair(p.second, p.first); end\n\
function sum(p: Pair<I64, U8>) -> I64 begin return p.first; end\n";
    execute(
        "pass_return",
        decls,
        "let p: Pair<I64, U8> = Pair(300, 9u8);\nlet q: Pair<U8, I64> = flip(p);\nprint q.first; print q.second; print sum(p); print p.second;\n",
        "9\n300\n300\n9\n",
    );
}

#[test]
fn pass_and_return_reject_other_instance() {
    reject(
        "pass_other",
        &format!("{BOX}function take(b: Box<U8>) -> I64 begin return 1; end\n"),
        "let b: Box<I64> = Box(5);\nprint take(b);\n",
        &["LDX-0069", "Box<U8>", "Box<I64>"],
    );
    reject(
        "return_other",
        &format!("{BOX}function make(b: Box<I64>) -> Box<U8> begin return b; end\n"),
        "print 1;\n",
        &["LDX-0088", "Box<U8>", "Box<I64>"],
    );
}

// ---- Row: stored in a field, array, enum payload, Option, Result ----

#[test]
fn stored_in_field() {
    let decls = format!("{BOX}struct Hold begin low: U8; b: Box<I64>; high: U8; end\n");
    execute(
        "field",
        &decls,
        "let h: Hold = Hold(1u8, Box(5), 2u8);\nprint h.b.v;\nh.b.v = 900;\nprint h.low; print h.b.v; print h.high;\nh.b = Box(6);\nprint h.low; print h.b.v; print h.high;\n",
        "5\n1\n900\n2\n1\n6\n2\n",
    );
    reject(
        "field_other",
        &decls,
        "let b: Box<U8> = Box(5u8);\nlet h: Hold = Hold(1u8, b, 2u8);\n",
        &["LDX-0069", "Box<I64>", "Box<U8>"],
    );
}

#[test]
fn stored_in_array() {
    execute(
        "array",
        BOX,
        "let a: [Box<I64>; 3] = [Box(1), Box(2), Box(3)];\na[1] = Box(20);\na[2].v = 30;\nprint a[0].v; print a[1].v; print a[2].v;\n",
        "1\n20\n30\n",
    );
    reject(
        "array_other",
        BOX,
        "let a: [Box<I64>; 1] = [Box(1)];\nlet b: Box<U8> = Box(2u8);\na[0] = b;\n",
        &["LDX-0028", "Box<I64>", "Box<U8>"],
    );
}

#[test]
fn stored_in_enum_payload() {
    let decls = format!("{BOX}enum Slot begin Full(Box<I64>, U8); Empty; end\n");
    execute(
        "payload",
        &decls,
        "let s: Slot = Slot::Full(Box(5), 9u8);\nmatch s begin\n Slot::Full(b, tail) => begin print b.v; print tail; end,\n Slot::Empty => begin print 0; end\nend\n",
        "5\n9\n",
    );
    reject(
        "payload_other",
        &decls,
        "let b: Box<U8> = Box(5u8);\nlet s: Slot = Slot::Full(b, 9u8);\n",
        &["LDX-0201", "Box<I64>", "Box<U8>"],
    );
}

#[test]
fn stored_in_option() {
    execute(
        "option",
        BOX,
        "let o: Option<Box<I64>> = Some(Box(5));\nmatch o begin\n Some(b) => begin print b.v; end,\n None => begin print 0; end\nend\n",
        "5\n",
    );
    reject(
        "option_other",
        BOX,
        "let b: Box<U8> = Box(5u8);\nlet o: Option<Box<I64>> = Some(b);\n",
        &["LDX-0201", "Box<I64>", "Box<U8>"],
    );
}

#[test]
fn stored_in_result() {
    execute(
        "result",
        BOX,
        "let r: Result<Box<I64>, Box<U8>> = Ok(Box(5));\nmatch r begin\n Ok(b) => begin print b.v; end,\n Err(e) => begin print e.v; end\nend\nlet s: Result<Box<I64>, Box<U8>> = Err(Box(7u8));\nmatch s begin\n Ok(b) => begin print b.v; end,\n Err(e) => begin print e.v; end\nend\n",
        "5\n7\n",
    );
    reject(
        "result_other",
        BOX,
        "let b: Box<U8> = Box(5u8);\nlet r: Result<Box<I64>, I64> = Ok(b);\n",
        &["LDX-0201", "Box<I64>", "Box<U8>"],
    );
}

// ---- Row: layout, with neighbours before and after the generic field ----

#[test]
fn layout_box_u8_keeps_neighbours() {
    let decls = "struct Box<T> begin before: I64; v: T; after: I64; end\n";
    execute(
        "layout_u8",
        decls,
        "let a: [Box<U8>; 2] = [Box(11, 200u8, 33), Box(44, 100u8, 66)];\na[0].v = 255u8;\nprint a[0].before; print a[0].v; print a[0].after;\nprint a[1].before; print a[1].v; print a[1].after;\na[0].after = 77;\nprint a[0].v; print a[0].after; print a[1].before;\n",
        "11\n255\n33\n44\n100\n66\n255\n77\n44\n",
    );
}

#[test]
fn layout_box_name_keeps_neighbours() {
    let decls = "struct Name begin text: STR[8]; end\nstruct Box<T> begin before: U8; v: T; after: I64; end\n";
    execute(
        "layout_name",
        decls,
        "let a: [Box<Name>; 2] = [Box(1u8, Name(\"abcdefgh\"), 33), Box(2u8, Name(\"second\"), 66)];\nlet old: Name = replace(a[0].v, Name(\"zz\"));\nprint old.text;\nprint a[0].before; print a[0].v.text; print a[0].after;\nprint a[1].before; print a[1].v.text; print a[1].after;\n",
        "abcdefgh\n1\nzz\n33\n2\nsecond\n66\n",
    );
}

#[test]
fn layout_rejects_wide_instance_in_narrow_slot() {
    reject(
        "layout_reject",
        "struct Box<T> begin before: I64; v: T; after: I64; end\n",
        "let a: [Box<U8>; 1] = [Box(1, 2u8, 3)];\nlet w: Box<I64> = Box(1, 2, 3);\na[0] = w;\n",
        &["LDX-0028", "Box<U8>", "Box<I64>"],
    );
}

// ---- Row: module identity ----

const GEO: &str = "public struct Box<T> begin v: T; end\n";

#[test]
fn imported_instance_is_one_type_across_modules() {
    let maker = "import geo;\n\
public function make() -> geo.Box<I64> begin return geo.Box(41); end\n\
public function read(b: geo.Box<I64>) -> I64 begin return b.v; end\n";
    let main = "import geo;\nimport maker;\n\
function bump(b: geo.Box<I64>) -> I64 begin return b.v + 1; end\n\
let a: geo.Box<I64> = maker.make();\nlet b = geo.Box(7);\n\
print bump(a); print maker.read(b); print a.v;\n";
    each_language(
        &[("main.ldx", main), ("maker.ldx", maker), ("geo.ldx", GEO)],
        |label, files| check_output("one_type", label, files, "42\n7\n41\n"),
    );
}

#[test]
fn two_modules_declaring_box_make_distinct_types() {
    let shape = "public struct Box<T> begin v: T; end\n";
    let ok = "import geo;\nimport shape;\n\
let a: geo.Box<I64> = geo.Box(1);\nlet b: shape.Box<I64> = shape.Box(2);\nprint a.v; print b.v;\n";
    each_language(
        &[("main.ldx", ok), ("geo.ldx", GEO), ("shape.ldx", shape)],
        |label, files| check_output("distinct_ok", label, files, "1\n2\n"),
    );
    let bad = "import geo;\nimport shape;\nlet a: geo.Box<I64> = shape.Box(2);\n";
    each_language(
        &[("main.ldx", bad), ("geo.ldx", GEO), ("shape.ldx", shape)],
        |label, files| check_rejected("distinct_bad", label, files, &["LDX-0030", "Box<I64>"]),
    );
}

#[test]
fn private_generic_struct_is_not_importable() {
    let hidden = "struct Box<T> begin v: T; end\npublic function z() -> I64 begin return 1; end\n";
    let main = "import geo;\nlet a: geo.Box<I64> = geo.Box(1);\n";
    each_language(
        &[("main.ldx", main), ("geo.ldx", hidden)],
        |label, files| check_rejected("private", label, files, &["LDX-0110"]),
    );
}

// ---- Row: Copy/Affine follows the instantiated field types ----

#[test]
fn copy_instance_copy_move_replace_swap() {
    execute(
        "copy_instance",
        BOX,
        "let a: Box<I64> = Box(1);\nlet b: Box<I64> = a;\nb.v = 2;\nprint a.v; print b.v;\n\
let x: [Box<I64>; 3] = [Box(10), Box(20), Box(30)];\nlet c: Box<I64> = x[0];\nprint c.v; print x[0].v;\n\
let old: Box<I64> = replace(x[1], a);\nprint old.v; print a.v;\nswap(x[0], x[1]);\nprint x[0].v; print x[1].v; print x[2].v;\n",
        "1\n2\n10\n10\n20\n1\n1\n10\n30\n",
    );
}

#[test]
fn affine_instance_move_replace_swap() {
    execute(
        "affine_instance",
        NAME,
        "let a: Box<Name> = Box(Name(\"aa\"));\nlet b: Box<Name> = a;\nprint b.v.text;\n\
let x: [Box<Name>; 3] = [Box(Name(\"x0\")), Box(Name(\"x1\")), Box(Name(\"x2\"))];\n\
let old: Box<Name> = replace(x[1], b);\nprint old.v.text;\nswap(x[0], x[1]);\nprint x[0].v.text; print x[1].v.text; print x[2].v.text;\n",
        "aa\nx1\naa\nx0\nx2\n",
    );
}

#[test]
fn affine_instance_rejects_use_after_move_and_partial_move() {
    reject(
        "affine_after_move",
        NAME,
        "let a: Box<Name> = Box(Name(\"aa\"));\nlet b: Box<Name> = a;\nprint a.v.text;\n",
        &["LDX-0021"],
    );
    reject(
        "affine_partial",
        NAME,
        "let x: [Box<Name>; 1] = [Box(Name(\"aa\"))];\nlet c: Box<Name> = x[0];\nprint c.v.text;\n",
        &["LDX-0085"],
    );
    reject(
        "affine_replace_moved",
        NAME,
        "let x: [Box<Name>; 1] = [Box(Name(\"aa\"))];\nlet n: Box<Name> = Box(Name(\"bb\"));\nlet old: Box<Name> = replace(x[0], n);\nprint n.v.text;\n",
        &["LDX-0021"],
    );
}

#[test]
fn flip_is_rejected_at_an_affine_instance() {
    let decls = "struct Name begin text: STR[8]; end\n\
struct Pair<A, B> begin first: A; second: B; end\n\
function flip<A, B>(p: Pair<A, B>) -> Pair<B, A> begin return Pair(p.second, p.first); end\n";
    reject(
        "flip_affine",
        decls,
        "let p: Pair<Name, I64> = Pair(Name(\"aa\"), 1);\nlet q: Pair<I64, Name> = flip(p);\nprint q.first;\n",
        &["LDX-0070", "flip<"],
    );
}

// ---- Row: wrong arguments, arity, inference, mismatch ----

#[test]
fn wrong_generic_arguments() {
    reject(
        "unknown_argument",
        BOX,
        "let b: Box<Nope> = Box(5);\n",
        &["LDX-0132", "Nope"],
    );
    reject(
        "wrong_value",
        BOX,
        "let b: Box<I64> = Box(true);\n",
        &["LDX-0069"],
    );
    reject(
        "conflicting",
        "struct Same<T> begin a: T; b: T; end\n",
        "let s = Same(1, true);\n",
        &["LDX-0011", "Same"],
    );
}

#[test]
fn wrong_arity() {
    reject(
        "too_many",
        BOX,
        "let b: Box<I64, U8> = Box(5);\n",
        &["LDX-0010", "Box"],
    );
    reject(
        "too_few",
        "struct Pair<A, B> begin first: A; second: B; end\n",
        "let p: Pair<I64> = Pair(1, 2);\n",
        &["LDX-0010", "Pair"],
    );
}

#[test]
fn uninferred_type() {
    reject(
        "phantom",
        "struct Tag<T> begin n: I64; end\n",
        "let t = Tag(1);\n",
        &["LDX-0012", "Tag"],
    );
    reject("bare_none", BOX, "let b = Box(None);\n", &["LDX-0012"]);
}

#[test]
fn mismatched_instances() {
    for (name, body) in [
        ("bind", "let a: Box<U8> = Box(1u8);\nlet b: Box<I64> = a;\n"),
        (
            "bind_reverse",
            "let a: Box<I64> = Box(1);\nlet b: Box<U8> = a;\n",
        ),
    ] {
        reject(name, BOX, body, &["LDX-0030", "Box<U8>", "Box<I64>"]);
    }
}

// ---- Row: recursion is rejected and the compiler ends ----
// `compile` fails on a time-out or a signal, so passing proves termination.

#[test]
fn recursion_direct_is_rejected_and_terminates() {
    let decls = "struct N<T> begin n: N<T>; end\n";
    reject("direct_unused", decls, "print 1;\n", &["LDX-0096"]);
    let used = format!("{decls}function f(x: N<I64>) -> I64 begin return 1; end\n");
    reject("direct_used", &used, "print 1;\n", &["LDX-0096"]);
}

#[test]
fn recursion_through_a_second_generic_is_rejected_and_terminates() {
    reject(
        "through_wrapper",
        "struct W<T> begin t: T; end\nstruct N<T> begin n: W<N<T>>; end\n",
        "print 1;\n",
        &["LDX-0096"],
    );
    reject(
        "mutual",
        "struct A<T> begin b: B<T>; end\nstruct B<T> begin a: A<T>; end\n",
        "print 1;\n",
        &["LDX-0096"],
    );
}

#[test]
fn recursion_with_growing_arguments_is_rejected_and_terminates() {
    reject(
        "growing",
        "struct W<T> begin t: T; end\nstruct N<T> begin n: N<W<T>>; end\n",
        "print 1;\n",
        &["LDX-0096"],
    );
}

// ---- Row: a field `FN(T) -> T` ----
// The field is bound to a local before the call: `s.f(8)` is Card 1b.

const APPLY: &str = "struct Op<T> begin low: U8; f: FN(T) -> T; high: U8; end\n\
function inc(x: I64) -> I64 begin return x + 1; end\n\
function same(x: U8) -> U8 begin return x; end\n";

#[test]
fn fn_field_of_t_works() {
    execute(
        "fn_field",
        APPLY,
        "let a: Op<I64> = Op(1u8, inc, 2u8);\nlet f: FN(I64) -> I64 = a.f;\nprint f(41); print a.low; print a.high;\n\
let b = Op(3u8, same, 4u8);\nlet g: FN(U8) -> U8 = b.f;\nprint g(9u8); print b.low; print b.high;\n",
        "42\n1\n2\n9\n3\n4\n",
    );
}

#[test]
fn fn_field_rejects_other_signature() {
    reject(
        "fn_field_other",
        APPLY,
        "let a: Op<I64> = Op(1u8, same, 2u8);\n",
        &["LDX-0207", "FN(I64) -> I64"],
    );
}
