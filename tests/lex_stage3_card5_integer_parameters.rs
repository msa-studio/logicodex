//! LEX-BC Stage 3 Card 5: integer parameters, through the real CLI. Every case
//! runs from the root file and from an imported module, in English and Malay.
//! `decls` are top-level items; `body` is top-level code in the root variant
//! and the body of `ops.run()` in the module variant. A program that names
//! `geo.` also gets the `geo` module.
//!
//! Every rejection first compiles a valid twin, so it cannot pass only because
//! `const N` itself is unsupported.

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
            "import" => "GUNA",
            "begin" => "MULA",
            "end" => "TAMAT",
            "let" => "BINA",
            "print" => "PAPAR",
            "return" => "PULANG",
            "if" => "JIKA",
            "INOUT" => "UBAH",
            "SINK" => "AMBIL",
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
        let dir = std::env::temp_dir().join(format!("ldx_card5_{name}_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project");
        for (file, source) in files {
            std::fs::write(dir.join(file), source).expect("write source");
        }
        Self { dir }
    }

    /// Compiles `main.ldx`. A compiler that does not end within the limit, or
    /// that dies by a signal, is a failure of its own.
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

    /// Exit code, stdout and stderr of the compiled program.
    fn run(&self) -> Result<(Option<i32>, String, String), String> {
        let (ok, text) = self.compile()?;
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

const GEO: &str = "public const MAX: I64 = 4;\n";

/// The four variants of one program: (label, files, is_module).
fn variants(decls: &str, body: &str) -> Vec<(String, Files, bool)> {
    let geo = decls.contains("geo.") || body.contains("geo.");
    let import = if geo { "import geo;\n" } else { "" };
    let mut root = vec![("main.ldx", format!("{import}{decls}\n{body}"))];
    let mut module = vec![
        ("main.ldx", "import ops;\nprint ops.run();\n".to_string()),
        (
            "ops.ldx",
            format!(
                "{import}{}\npublic function run() -> I64 begin\n{body}\nreturn 0;\nend\n",
                exported(decls)
            ),
        ),
    ];
    if geo {
        root.push(("geo.ldx", GEO.to_string()));
        module.push(("geo.ldx", GEO.to_string()));
    }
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
        Ok((Some(0), out, _)) if out == expected => None,
        Ok((code, out, err)) => Some(format!(
            "[{label}] expected {expected:?}, got {out:?}, exit {code:?}, stderr {err:?}"
        )),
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

/// The program compiles and stops with the bounds failure, runtime ID 1001.
fn traps(name: &str, decls: &str, body: &str) {
    let failures = variants(decls, body)
        .iter()
        .filter_map(
            |(label, files, _)| match Project::new(name, files).run() {
                Ok((Some(70), _, err)) if err == "logicodex-rt:1001\n" => None,
                Ok((code, out, err)) => Some(format!(
                    "[{label}] expected runtime 1001, got exit {code:?}, stdout {out:?}, stderr {err:?}"
                )),
                Err(text) => Some(format!("[{label}] {text}")),
            },
        )
        .collect();
    report(name, failures);
}

/// `good` compiles; `bad` is rejected and reports every needle. Each pair is
/// `(decls, body)`.
fn reject(name: &str, good: (&str, &str), bad: (&str, &str), needles: &[&str]) {
    let mut failures = Vec::new();
    for ((label, good_files, _), (_, bad_files, _)) in variants(good.0, good.1)
        .iter()
        .zip(variants(bad.0, bad.1).iter())
    {
        match Project::new(name, good_files).compile() {
            Ok((true, _)) => {}
            Ok((false, text)) | Err(text) => {
                failures.push(format!("[{label}] valid twin did not compile\n{text}"));
                continue;
            }
        }
        match Project::new(name, bad_files).compile() {
            Ok((true, text)) => failures.push(format!("[{label}] unexpectedly compiled\n{text}")),
            Ok((false, text)) => {
                let missing: Vec<&&str> = needles.iter().filter(|n| !text.contains(**n)).collect();
                if !missing.is_empty() {
                    failures.push(format!("[{label}] missing {missing:?}\n{text}"));
                }
            }
            Err(text) => failures.push(format!("[{label}] {text}")),
        }
    }
    report(name, failures);
}

const VEC: &str = "struct FixedVec<T, const N: I64> begin\n items: [T; N];\n len: I64;\nend\n";

const PUSH: &str =
    "function push<T, const N: I64>(INOUT v: FixedVec<T, N>, SINK x: T) -> Bool begin\n\
 if v.len == N begin return false; end\n\
 v.items[v.len] = x;\n v.len += 1;\n return true;\nend\n";

// ---- Row: `[T; N]` in field, parameter, result, local; `N` in the body ----

#[test]
fn array_length_in_field_parameter_result_local_and_body() {
    let decls = format!(
        "{VEC}function copy<const N: I64>(a: [I64; N]) -> [I64; N] begin\n\
 let b: [I64; N] = a;\n let k: I64 = N;\n print k + N;\n return b;\nend\n\
function cap<T, const N: I64>(v: FixedVec<T, N>) -> I64 begin return N; end\n"
    );
    execute(
        "array_positions",
        &decls,
        "let a: [I64; 3] = [7, 8, 9];\nlet b: [I64; 3] = copy(a);\nprint b[0]; print b[2];\n\
let v: FixedVec<I64, 3> = FixedVec(b, 0);\nprint cap(v); print v.items[1];\n",
        "6\n7\n9\n3\n8\n",
    );
}

// ---- Row: `STR[N]` in field, parameter, result, local ----

#[test]
fn text_capacity_in_field_parameter_result_local_and_body() {
    let decls = "struct Name<const N: I64> begin text: STR[N]; end\n\
function keep<const N: I64>(SINK s: STR[N]) -> STR[N] begin\n\
 let t: STR[N] = s;\n print N;\n return t;\nend\n\
function cap<const N: I64>(n: Name<N>) -> I64 begin return N; end\n";
    execute(
        "text_positions",
        decls,
        "let n: Name<8> = Name(\"abcdefgh\");\nprint n.text; print cap(n);\n\
let s: STR[6] = \"hello\";\nlet r: STR[6] = keep(s);\nprint r;\n",
        "abcdefgh\n8\n6\nhello\n",
    );
}

// ---- Row: forwarding `f<T, N>` to `g<T, N>` ----

#[test]
fn forwarding_keeps_type_and_value() {
    let decls = format!(
        "{VEC}function g<T, const N: I64>(v: FixedVec<T, N>, a: [T; N]) -> I64 begin return N; end\n\
function f<T, const N: I64>(v: FixedVec<T, N>) -> I64 begin\n\
 let a: [T; N] = v.items;\n return g(v, a);\nend\n"
    );
    execute(
        "forwarding",
        &decls,
        "let a: [I64; 2] = [1, 2];\nlet b: [U8; 3] = [1u8, 2u8, 3u8];\n\
let v: FixedVec<I64, 2> = FixedVec(a, 0);\nlet w: FixedVec<U8, 3> = FixedVec(b, 0);\n\
print f(v); print f(w);\n",
        "2\n3\n",
    );
}

// ---- Row: value identity ----

#[test]
fn equal_values_are_one_type() {
    let decls = format!(
        "const MAX: I64 = 4;\n{VEC}function four(v: FixedVec<I64, 4>) -> I64 begin return v.items[3]; end\n"
    );
    execute(
        "identity",
        &decls,
        "let items: [I64; 4] = [1, 2, 3, 4];\n\
let a: FixedVec<I64, 4> = FixedVec(items, 4);\n\
let b: FixedVec<I64, MAX> = a;\n\
let c: FixedVec<I64, geo.MAX> = b;\n\
let d: FixedVec<I64, 4> = c;\n\
print four(b); print four(c); print d.len;\n",
        "4\n4\n4\n",
    );
}

#[test]
fn different_values_are_two_types_at_a_binding() {
    let bind = |n: u8| {
        format!(
            "let items: [I64; 4] = [1, 2, 3, 4];\nlet a: FixedVec<I64, 4> = FixedVec(items, 0);\n\
let b: FixedVec<I64, {n}> = a;\nprint b.len;\n"
        )
    };
    reject(
        "four_five_bind",
        (VEC, &bind(4)),
        (VEC, &bind(5)),
        &["LDX-0030", "FixedVec<I64, 4>", "FixedVec<I64, 5>"],
    );
}

#[test]
fn different_values_are_two_types_at_an_argument() {
    let take = |n: u8| {
        format!("{VEC}function take(v: FixedVec<I64, {n}>) -> I64 begin return v.len; end\n")
    };
    let body = "let items: [I64; 4] = [1, 2, 3, 4];\nlet a: FixedVec<I64, 4> = FixedVec(items, 0);\nprint take(a);\n";
    reject(
        "four_five_argument",
        (&take(4), body),
        (&take(5), body),
        &["LDX-0069", "FixedVec<I64, 4>", "FixedVec<I64, 5>"],
    );
}

// ---- Row: inference ----

#[test]
fn length_is_inferred_from_an_array_argument() {
    execute(
        "infer_six",
        "function count<const N: I64>(a: [I64; N]) -> I64 begin return N; end\n",
        "let a: [I64; 6] = [1, 2, 3, 4, 5, 6];\nprint count(a);\n",
        "6\n",
    );
}

#[test]
fn conflicting_inferred_values_show_both() {
    let decls =
        "function same<const N: I64>(a: [I64; N], b: [I64; N]) -> I64 begin return N; end\n";
    let lets = "let a: [I64; 4] = [1, 2, 3, 4];\nlet b: [I64; 5] = [1, 2, 3, 4, 5];\n";
    reject(
        "conflict",
        (decls, &format!("{lets}print same(a, a);\n")),
        (decls, &format!("{lets}print same(a, b);\n")),
        &["LDX-0011", "`N`", "`4`", "`5`"],
    );
}

// ---- Row: lengths 0, 1, largest and one above ----

#[test]
fn array_length_zero_and_one() {
    let decls = format!("{VEC}{PUSH}");
    execute(
        "array_zero_one",
        &decls,
        "let none: [I64; 0] = [];\nlet z: FixedVec<I64, 0> = FixedVec(none, 0);\nprint push(z, 5); print z.len;\n\
let one: [I64; 1] = [0];\nlet v: FixedVec<I64, 1> = FixedVec(one, 0);\nprint push(v, 5); print v.items[0]; print v.len;\n",
        "0\n0\n1\n5\n1\n",
    );
}

const BUF: &str = "struct Buf<const N: I64> begin items: [U8; N]; end\n";

/// Never called, so no storage of that size is made.
fn takes_buf(n: u64) -> String {
    format!("{BUF}function big(INOUT b: Buf<{n}>) -> I64 begin return 1; end\n")
}

#[test]
fn array_largest_length_is_accepted() {
    execute(
        "array_largest",
        &takes_buf(4_294_967_295),
        "print 1;\n",
        "1\n",
    );
}

#[test]
fn array_length_above_largest_is_rejected() {
    reject(
        "array_above",
        (&takes_buf(4_294_967_295), "print 1;\n"),
        (&takes_buf(4_294_967_296), "print 1;\n"),
        &["LDX-0129", "4294967296"],
    );
}

const NAME: &str = "struct Name<const N: I64> begin text: STR[N]; end\n";

#[test]
fn text_capacity_one_and_largest() {
    execute(
        "text_one_largest",
        NAME,
        "let a: Name<1> = Name(\"a\");\nlet b: Name<4096> = Name(\"big\");\nprint a.text; print b.text;\n",
        "a\nbig\n",
    );
}

#[test]
fn text_capacity_zero_is_rejected() {
    reject(
        "text_zero",
        (NAME, "let a: Name<1> = Name(\"\");\nprint 1;\n"),
        (NAME, "let a: Name<0> = Name(\"\");\nprint 1;\n"),
        &["LDX-0098"],
    );
}

#[test]
fn text_capacity_above_largest_is_rejected() {
    reject(
        "text_above",
        (NAME, "let a: Name<4096> = Name(\"\");\nprint 1;\n"),
        (NAME, "let a: Name<4097> = Name(\"\");\nprint 1;\n"),
        &["LDX-0098"],
    );
}

// ---- Row: full vector, wrong index, per-instance bounds and neighbours ----

#[test]
fn push_to_a_full_vector_returns_false_and_keeps_every_slot() {
    let decls = format!("{VEC}{PUSH}");
    execute(
        "push_full",
        &decls,
        "let a: [I64; 2] = [0, 0];\nlet b: [I64; 2] = [70, 80];\n\
let v: [FixedVec<I64, 2>; 2] = [FixedVec(a, 0), FixedVec(b, 9)];\n\
let w: FixedVec<I64, 2> = v[0];\n\
print push(w, 1); print push(w, 2); print push(w, 3);\n\
print w.items[0]; print w.items[1]; print w.len;\n\
v[0] = w;\nprint v[1].items[0]; print v[1].items[1]; print v[1].len;\n",
        "1\n1\n0\n1\n2\n2\n70\n80\n9\n",
    );
}

#[test]
fn unchecked_push_to_a_full_vector_traps() {
    let decls = format!(
        "{VEC}function force<T, const N: I64>(INOUT v: FixedVec<T, N>, SINK x: T) -> I64 begin\n\
 v.items[v.len] = x;\n v.len += 1;\n return v.len;\nend\n"
    );
    traps(
        "force_full",
        &decls,
        "let a: [I64; 1] = [0];\nlet v: FixedVec<I64, 1> = FixedVec(a, 0);\nprint force(v, 1);\nprint force(v, 2);\n",
    );
}

const GUARD: &str =
    "struct Guard<const N: I64> begin before: I64; items: [I64; N]; after: I64; end\n\
function set<const N: I64>(INOUT g: Guard<N>, i: I64, x: I64) -> I64 begin\n\
 g.items[i] = x;\n return N;\nend\n";

#[test]
fn each_instance_keeps_its_neighbours() {
    execute(
        "neighbours",
        GUARD,
        "let a: [I64; 2] = [1, 2];\nlet b: [I64; 4] = [3, 4, 5, 6];\n\
let s: Guard<2> = Guard(11, a, 22);\nlet l: Guard<4> = Guard(33, b, 44);\n\
print set(s, 1, 90); print set(l, 3, 91); print set(l, 2, 92);\n\
print s.before; print s.items[0]; print s.items[1]; print s.after;\n\
print l.before; print l.items[1]; print l.items[2]; print l.items[3]; print l.after;\n",
        "2\n4\n4\n11\n1\n90\n22\n33\n4\n92\n91\n44\n",
    );
}

#[test]
fn an_index_valid_for_the_longer_instance_traps_in_the_shorter() {
    traps(
        "short_bound",
        GUARD,
        "let a: [I64; 2] = [1, 2];\nlet b: [I64; 4] = [3, 4, 5, 6];\n\
let s: Guard<2> = Guard(11, a, 22);\nlet l: Guard<4> = Guard(33, b, 44);\n\
print set(l, 2, 90);\nprint set(s, 2, 91);\n",
    );
}

#[test]
fn a_negative_index_traps() {
    traps(
        "negative_index",
        GUARD,
        "let a: [I64; 2] = [1, 2];\nlet s: Guard<2> = Guard(11, a, 22);\nprint set(s, 0 - 1, 90);\n",
    );
}

// ---- Row: rejected values in place of `N` ----

/// A program that uses `ARG` as the length of a `Buf`, with `decls` before it.
fn buf_of(decls: &str, arg: &str) -> String {
    format!("{decls}{BUF}function use_it(INOUT b: Buf<{arg}>) -> I64 begin return 1; end\n")
}

#[test]
fn negative_value_is_rejected() {
    let decls = "const GOOD: I64 = 4;\nconst BAD: I64 = -1;\n";
    reject(
        "negative",
        (&buf_of(decls, "GOOD"), "print 1;\n"),
        (&buf_of(decls, "BAD"), "print 1;\n"),
        &["LDX-0129", "-1"],
    );
}

#[test]
fn bool_value_is_rejected() {
    let decls = "const GOOD: I64 = 4;\nconst BAD: Bool = true;\n";
    reject(
        "bool",
        (&buf_of(decls, "GOOD"), "print 1;\n"),
        (&buf_of(decls, "BAD"), "print 1;\n"),
        &["LDX-0129", "true"],
    );
}

#[test]
fn local_variable_as_an_array_length_in_a_generic_body_is_rejected() {
    let body = "let a: [I64; 2] = [1, 2];\nprint f(a);\n";
    let decls = |len: &str| {
        format!(
            "function f<const N: I64>(a: [I64; N]) -> I64 begin\n\
 let m: I64 = N;\n let b: [I64; {len}] = a;\n return m;\nend\n"
        )
    };
    reject(
        "local_length",
        (&decls("N"), body),
        (&decls("m"), body),
        &["LDX-0122", "'m'"],
    );
}

#[test]
fn arithmetic_on_a_parameter_argument_is_rejected() {
    let decls = |arg: &str| {
        format!("{BUF}function f<const N: I64>(INOUT b: Buf<{arg}>) -> I64 begin return N; end\n")
    };
    reject(
        "argument_plus",
        (&decls("N"), "print 1;\n"),
        (&decls("N + 1"), "print 1;\n"),
        &["LDX-0156", "`+`"],
    );
}

#[test]
fn arithmetic_on_a_parameter_array_length_is_rejected() {
    let decls = |len: &str| format!("struct V<T, const N: I64> begin items: [T; {len}]; end\n");
    reject(
        "length_plus",
        (&decls("N"), "print 1;\n"),
        (&decls("N + 1"), "print 1;\n"),
        &["LDX-0156", "`+`"],
    );
}

#[test]
fn a_type_in_place_of_a_value_is_rejected() {
    let decls = "const GOOD: I64 = 4;\n";
    reject(
        "type_argument",
        (&buf_of(decls, "GOOD"), "print 1;\n"),
        (&buf_of(decls, "Bool"), "print 1;\n"),
        &["LDX-0129", "Bool"],
    );
}

#[test]
fn a_u8_integer_parameter_is_rejected() {
    let decls = |ty: &str| format!("struct B<const N: {ty}> begin items: [U8; N]; end\n");
    reject(
        "u8_parameter",
        (&decls("I64"), "print 1;\n"),
        (&decls("U8"), "print 1;\n"),
        &["LDX-0156", "U8"],
    );
}

#[test]
fn a_failing_constant_as_an_argument_reports_its_own_cause() {
    let decls = |value: &str| format!("const SIZE: I64 = {value};\n");
    reject(
        "failing_constant",
        (&buf_of(&decls("8 / 2"), "SIZE"), "print 1;\n"),
        (&buf_of(&decls("8 / 0"), "SIZE"), "print 1;\n"),
        &["Division by zero"],
    );
}

// ---- Row: `N` is a value, not a type ----

#[test]
fn an_integer_parameter_in_a_type_position_is_rejected() {
    // A later `<N>` is an ordinary type parameter again.
    let decls = |body: &str| format!("{body}\nfunction id<N>(x: N) -> N begin return x; end\n");
    let cases = [
        (
            "type_position_parameter",
            "function f<const N: I64>(x: I64) -> I64 begin return x; end",
            "function f<const N: I64>(x: N) -> I64 begin return 1; end",
        ),
        (
            "type_position_result",
            "function f<const N: I64>(x: I64) -> I64 begin return x; end",
            "function f<const N: I64>(x: I64) -> N begin return x; end",
        ),
        (
            "type_position_field",
            "struct B<const N: I64> begin x: I64; end",
            "struct B<const N: I64> begin x: N; end",
        ),
        (
            "type_position_local",
            "function f<const N: I64>() -> I64 begin let y: I64 = 1; return y; end",
            "function f<const N: I64>() -> I64 begin let y: N = 1; return 1; end",
        ),
        (
            "type_position_element",
            "struct B<const N: I64> begin x: [I64; N]; end",
            "struct B<const N: I64> begin x: [N; 2]; end",
        ),
        (
            "type_position_option",
            "struct B<const N: I64> begin x: Option<I64>; end",
            "struct B<const N: I64> begin x: Option<N>; end",
        ),
    ];
    for (name, good, bad) in cases {
        reject(
            name,
            (&decls(good), "print id(1);\n"),
            (&decls(bad), "print id(1);\n"),
            &["LDX-0156", "found `N`"],
        );
    }
}

#[test]
fn an_integer_parameter_declaration_keeps_a_constants_diagnostic() {
    // An array constant is never valid, so the twin binds the array instead.
    let decls = |z: &str, array: &str| {
        format!("const Z: I64 = {z};\n{array}struct B<const N: I64> begin items: [I64; N]; end\n")
    };
    reject(
        "invalid_constant_beside_integer_parameter",
        (&decls("1", ""), "let a: [I64; Z] = [1];\nprint a[0];\n"),
        (&decls("-1", "const A: [I64; Z] = [1];\n"), "print 1;\n"),
        &["LDX-0129", "Array length `", "Z = -1` must be"],
    );
}

#[test]
fn an_unknown_name_as_an_argument_is_rejected() {
    let decls = "const GOOD: I64 = 4;\n";
    reject(
        "unknown_argument",
        (&buf_of(decls, "GOOD"), "print 1;\n"),
        (&buf_of(decls, "MXA"), "print 1;\n"),
        &["LDX-0122", "'MXA'"],
    );
}

/// In an expression a type parameter's name is not a value, so a constant with
/// that name keeps its meaning. An integer parameter hides the constant.
#[test]
fn a_constant_with_the_name_of_a_type_parameter_keeps_its_meaning() {
    let decls = "const T: I64 = 6;\nconst N: I64 = 1000;\nfunction tag<T>(x: T) -> I64 begin\n    return T;\nend\nfunction size<T, const N: I64>(a: [T; N]) -> I64 begin\n    return N;\nend\n";
    let body = "let a: [I64; 3] = [1, 2, 3];\nprint tag(true);\nprint size(a);\n";
    execute("constant_and_type_parameter", decls, body, "6\n3\n");
}
