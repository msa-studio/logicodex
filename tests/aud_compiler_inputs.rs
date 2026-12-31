//! Independent audit of 2026-12-31, findings F-07 and F-08: `compile` never
//! replaces a source file or leaves files that it was not asked for, and no short
//! source file makes the compiler overflow its stack or run without end.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_aud_input_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    dir
}

fn start(dir: &Path, args: &[&str]) -> Child {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .current_dir(dir)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run compiler")
}

/// Exit code and error text; a run longer than a minute is a failure.
fn finish(name: &str, mut child: Child) -> (Option<i32>, String) {
    let started = Instant::now();
    while child.try_wait().expect("wait for compiler").is_none() {
        if started.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            panic!("{name}: the compiler did not end");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().expect("compiler output");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (output.status.code(), stderr)
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("read test folder")
        .map(|entry| entry.expect("entry").file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

// ---- F-07 ----

#[test]
fn an_output_never_replaces_a_source_file() {
    let dir = folder("source");
    std::fs::write(dir.join("a.ldx"), "import b;\nprint b.one();\n").expect("write");
    let module = "public function one() -> I64 begin return 1; end\n";
    std::fs::write(dir.join("b.ldx"), module).expect("write");
    std::os::unix::fs::symlink("b.ldx", dir.join("link")).expect("symlink");
    let before = names(&dir);
    for output in ["a.ldx", "b.ldx", "./b.ldx", "link", "new.ldx"] {
        for extra in [&[][..], &["--object-only"][..]] {
            let args = [&["compile", "a.ldx", "-o", output][..], extra].concat();
            let (code, stderr) = finish(output, start(&dir, &args));
            assert_eq!(code, Some(1), "{output}\n{stderr}");
            assert!(stderr.contains(output), "{output}\n{stderr}");
        }
    }
    assert_eq!(names(&dir), before);
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).expect("read");
    assert_eq!(read("a.ldx"), "import b;\nprint b.one();\n");
    assert_eq!(read("b.ldx"), module);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn compile_writes_no_file_beside_its_results() {
    let dir = folder("beside");
    std::fs::write(dir.join("a.ldx"), "print 1;\n").expect("write");
    for name in ["program.runtime.s", "program.runtime_actor.c"] {
        std::fs::write(dir.join(name), "mine").expect("write");
    }
    let args = ["compile", "a.ldx", "--profile", "actor", "-o", "program"];
    let (code, stderr) = finish("beside", start(&dir, &args));
    assert_eq!(code, Some(0), "{stderr}");
    for name in ["program.runtime.s", "program.runtime_actor.c"] {
        let text = std::fs::read_to_string(dir.join(name)).expect("read");
        assert_eq!(text, "mine", "{name}");
        std::fs::remove_file(dir.join(name)).expect("remove");
    }
    assert_eq!(names(&dir), ["a.ldx", "program", "program.o"]);
    let _ = std::fs::remove_dir_all(dir);
}

// ---- F-08 ----

/// `compile` ends with 0 and the program prints `expected`.
fn compiles(name: &str, source: &str, expected: &str) {
    let dir = folder(name);
    std::fs::write(dir.join("a.ldx"), source).expect("write");
    let (code, stderr) = finish(name, start(&dir, &["compile", "a.ldx", "-o", "program"]));
    assert_eq!(code, Some(0), "{name}\n{stderr}");
    let ran = Command::new(dir.join("program")).output().expect("run");
    assert_eq!(String::from_utf8_lossy(&ran.stdout), expected, "{name}");
    let _ = std::fs::remove_dir_all(dir);
}

/// `check` ends with an ordinary error that has `text`.
fn rejects(name: &str, source: &str, text: &str) {
    let dir = folder(name);
    std::fs::write(dir.join("a.ldx"), source).expect("write");
    let (code, stderr) = finish(name, start(&dir, &["check", "a.ldx"]));
    let shown: String = stderr.chars().take(400).collect();
    assert_eq!(code, Some(1), "{name}\n{shown}");
    assert!(stderr.contains(text), "{name}\n{shown}");
    let _ = std::fs::remove_dir_all(dir);
}

fn sum_of(terms: usize) -> String {
    format!("let a: I64 = 0{};\nprint a;\n", " + 1".repeat(terms))
}

#[test]
fn a_long_chain_compiles_up_to_its_limit() {
    compiles("chain", &sum_of(4096), "4096\n");
    rejects("chain_over", &sum_of(4097), "the limit of 4096");
    // The height of a chain inside another one counts for both.
    let inner = format!("(0{})", " + 1".repeat(2048));
    let outer = |more| format!("print {inner}{};\n", " + 1".repeat(more));
    compiles("chain_inner", &outer(2048), "4096\n");
    rejects("chain_inner_over", &outer(2049), "the limit of 4096");
    // Chains side by side do not.
    let items = vec![format!("0{}", " + 1".repeat(100)); 100].join(", ");
    let source = format!("let a: [I64; 100] = [{items}];\nprint a[99];\n");
    compiles("chain_items", &source, "100\n");
}

#[test]
fn every_long_chain_ends_with_an_ordinary_error() {
    for (name, start, link) in [
        ("field", "a", ".b"),
        ("index", "a", "[0]"),
        ("cast", "a", " as I64"),
        ("try", "a", "?"),
        ("call", "f()", "()"),
        ("product", "a", " * 1"),
        ("compare", "a", " == 1"),
        ("and", "true", " && true"),
    ] {
        let source = format!("let a: I64 = 1;\nprint {start}{};\n", link.repeat(50_000));
        rejects(name, &source, "the limit of 4096");
    }
}

#[test]
fn a_type_nests_as_deep_as_an_expression() {
    for (name, open, close) in [
        ("option", "Option<", ">"),
        ("array", "[", "; 1]"),
        ("function", "FN(", ")"),
        ("slice", "[]", ""),
        ("result", "Result<I64, ", ">"),
    ] {
        let source = format!(
            "function f(a: {}I64{}) begin end\n",
            open.repeat(20_000),
            close.repeat(20_000)
        );
        rejects(name, &source, "the limit of 128");
    }
}

/// `count` structs, each holding two of the one before.
fn doubling(count: usize) -> String {
    let mut source = "struct S0 begin a: I64; end\n".to_string();
    for i in 1..count {
        source += &format!("struct S{i} begin a: S{0}; b: S{0}; end\n", i - 1);
    }
    let last = count - 1;
    source + &format!("function f(x: S{last}) -> I64 begin return 1; end\nprint 1;\n")
}

#[test]
fn structs_that_double_take_no_exponential_time() {
    compiles("doubling", &doubling(40), "1\n");
    rejects("doubling_over", &doubling(70), "size overflow");
}

#[test]
fn a_large_struct_is_copied_whole() {
    // 1,024 fields: above the size that is copied in line.
    let mut source = "struct S0 begin a: I64; b: U8; end\n".to_string();
    for i in 1..10 {
        source += &format!("struct S{i} begin a: S{0}; b: S{0}; end\n", i - 1);
    }
    source += "let z: S0 = S0(1, 2u8);\n";
    let mut before = "z".to_string();
    for i in 1..10 {
        source += &format!("let v{i}: S{i} = S{i}({before}, {before});\n");
        before = format!("v{i}");
    }
    let first = ".a".repeat(10);
    let last = format!("{}.a", ".b".repeat(9));
    source += &format!(
        "function f(x: S9) -> I64 begin let y: S9 = x; y{first} = 50; return y{first} + y{last} + x{first}; end\n\
v9{last} = 7;\nlet w: S9 = v9;\nw{first} = 3;\n\
print f(w);\nprint w{first};\nprint w{last};\nprint v9{first};\nprint v9{0}.b;\n",
        ".b".repeat(9)
    );
    compiles("large_copy", &source, "60\n3\n7\n1\n2\n");
}
