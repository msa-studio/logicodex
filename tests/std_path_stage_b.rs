//! Stage B PR-18 `std.path` (PA-1..PA-3): lexical path operations written in
//! Logicodex over `STR[1024]`. Every test compiles and runs a native program
//! through the production CLI with the repository standard library; results are
//! read from stdout, and the overflow tests observe the D1 emergency record.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_stdpath_b_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    text
}

fn logicodex(args: &[&str], path: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .args(args)
        .arg(path)
        .output()
        .expect("run logicodex")
}

/// Native compile + run: (IR text, exit code, stdout, stderr).
fn run_native(name: &str, source: &str) -> (String, i32, String, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile", "--emit-ir"], &path);
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}\n{source}",
        render(&output)
    );
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    (
        ir,
        run.status.code().expect("exit code"),
        String::from_utf8_lossy(&run.stdout).into_owned(),
        String::from_utf8_lossy(&run.stderr).into_owned(),
    )
}

fn linux_x86_64() -> bool {
    cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

/// One `probe` program per test: each case prints its result on its own line.
fn program(statements: &str) -> String {
    format!(
        "import std.path;\nfunction probe() -> I64 begin\n    let d: STR[1024] = \"\";\n{statements}    return 0;\nend\nPAPAR probe();\n"
    )
}

/// Run `(function, args, expected)` cases in one program. The destination is
/// pre-filled with junk to prove every writer clears it first.
fn assert_cases(name: &str, function: &str, cases: &[(&str, &str)]) {
    let mut statements = String::new();
    for (args, _) in cases {
        statements.push_str(&format!(
            "    text_copy(d, \"junk-before\");\n    std.path.{function}(d, {args});\n    PAPAR d;\n"
        ));
    }
    let (_, code, stdout, _) = run_native(name, &program(&statements));
    assert_eq!(code, 0, "{name}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), cases.len() + 1, "{name}: stdout\n{stdout}");
    for (i, (args, expected)) in cases.iter().enumerate() {
        assert_eq!(lines[i], *expected, "{name}: {function}({args})");
    }
    assert_eq!(lines[cases.len()], "0", "{name}: probe result");
}

// PA-2: join ------------------------------------------------------------------

#[test]
fn join_inserts_exactly_one_separator() {
    assert_cases(
        "join",
        "path_join",
        &[
            ("\"a\", \"b\"", "a/b"),
            ("\"a/\", \"b\"", "a/b"),
            ("\"/\", \"b\"", "/b"),
            ("\"a/b\", \"c/d\"", "a/b/c/d"),
            ("\"\", \"b\"", "b"),
            ("\"a\", \"\"", "a"),
            ("\"\", \"\"", ""),
            ("\"a\", \"/b\"", "/b"),
        ],
    );
}

// PA-2: normalize ---------------------------------------------------------------

#[test]
fn normalize_collapses_separators_and_dots() {
    assert_cases(
        "normalize_basic",
        "path_normalize",
        &[
            ("\"a//b\"", "a/b"),
            ("\"./a\"", "a"),
            ("\"a/./b\"", "a/b"),
            ("\"a/b/\"", "a/b"),
            ("\"a///b///c\"", "a/b/c"),
            ("\"/a//b\"", "/a/b"),
            ("\"/\"", "/"),
            ("\"//\"", "/"),
            ("\"\"", "."),
            ("\".\"", "."),
            ("\"./\"", "."),
        ],
    );
}

#[test]
fn normalize_resolves_parent_components_lexically() {
    assert_cases(
        "normalize_dotdot",
        "path_normalize",
        &[
            ("\"a/../b\"", "b"),
            ("\"a/b/../c\"", "a/c"),
            ("\"a/b/../../c\"", "c"),
            ("\"a/..\"", "."),
            ("\"/..\"", "/"),
            ("\"/../a\"", "/a"),
            ("\"/a/..\"", "/"),
            ("\"/a/../..\"", "/"),
            ("\"..\"", ".."),
            ("\"../a\"", "../a"),
            ("\"../..\"", "../.."),
            ("\"a/../../b\"", "../b"),
            ("\"../a/..\"", ".."),
            ("\"a/.../b\"", "a/.../b"),
            ("\"a/..b/c\"", "a/..b/c"),
        ],
    );
}

#[test]
fn normalize_keeps_multibyte_components() {
    assert_cases(
        "normalize_utf8",
        "path_normalize",
        &[("\"caf\u{e9}//dir/../x\"", "caf\u{e9}/x")],
    );
}

// PA-2: basename / dirname --------------------------------------------------------

#[test]
fn basename_takes_the_last_component() {
    assert_cases(
        "basename",
        "path_basename",
        &[
            ("\"a/b/c.txt\"", "c.txt"),
            ("\"c.txt\"", "c.txt"),
            ("\"/a\"", "a"),
            ("\"a/b/\"", "b"),
            ("\"a//b//\"", "b"),
            ("\"/\"", "/"),
            ("\"///\"", "/"),
            ("\"\"", ""),
        ],
    );
}

#[test]
fn dirname_drops_the_last_component() {
    assert_cases(
        "dirname",
        "path_dirname",
        &[
            ("\"a/b/c\"", "a/b"),
            ("\"a/b\"", "a"),
            ("\"a\"", "."),
            ("\"/a\"", "/"),
            ("\"/\"", "/"),
            ("\"a/b/\"", "a"),
            ("\"a//b\"", "a"),
            ("\"//a\"", "/"),
            ("\"\"", "."),
        ],
    );
}

// PA-2: extension ----------------------------------------------------------------

#[test]
fn extension_cases() {
    assert_cases(
        "extension",
        "path_extension",
        &[
            ("\"file.txt\"", "txt"),
            ("\"dir/file.txt\"", "txt"),
            // No dot.
            ("\"file\"", ""),
            ("\"dir.d/file\"", ""),
            ("\"\"", ""),
            // Leading dot only.
            ("\".bashrc\"", ""),
            ("\"dir/.bashrc\"", ""),
            // Multiple dots: the last one wins.
            ("\"a.tar.gz\"", "gz"),
            ("\"a..b\"", "b"),
            ("\".hidden.txt\"", "txt"),
            // Trailing dot yields an empty extension.
            ("\"a.\"", ""),
            // Trailing separator is ignored.
            ("\"a.txt/\"", "txt"),
        ],
    );
}

// PA-2: path_is_absolute returns Bool ------------------------------------------------

#[test]
fn path_is_absolute_returns_bool() {
    let source = "import std.path;\nfunction probe() -> I64 begin\n    let n: I64 = 0;\n    if std.path.path_is_absolute(\"/a\") begin n = n + 1; end\n    if std.path.path_is_absolute(\"/\") begin n = n + 2; end\n    if std.path.path_is_absolute(\"a/b\") begin n = n + 100; end\n    if std.path.path_is_absolute(\"\") begin n = n + 100; end\n    if std.path.path_is_absolute(\".\") begin n = n + 100; end\n    let yes: Bool = std.path.path_is_absolute(\"/x\");\n    let no: Bool = std.path.path_is_absolute(\"x\");\n    if yes begin n = n + 4; end\n    if no begin n = n + 100; end\n    return n;\nend\nPAPAR probe();\n";
    let (ir, code, stdout, _) = run_native("is_absolute", source);
    assert_eq!(code, 0);
    assert_eq!(stdout.trim(), "7");
    assert!(
        ir.contains("define internal i1 @__ldx_mod_std_path__path_is_absolute("),
        "{ir}"
    );
}

// Stage 1 API is preserved -----------------------------------------------------------

#[test]
fn stage1_predicates_still_resolve_next_to_stage_b_functions() {
    let source = "import std.path;\nPAPAR std.path.is_empty_path_i64(\"\");\nPAPAR std.path.not_empty_path_i64(\"a\");\nPAPAR std.path.select_by_empty_path_i64(\"\", 7, 9);\n";
    let (_, code, stdout, _) = run_native("stage1", source);
    assert_eq!(code, 0);
    assert_eq!(
        stdout.split_whitespace().collect::<Vec<_>>(),
        ["1", "1", "7"]
    );
}

// PA-3: overflow -> runtime 1002, no truncation ------------------------------------------

fn assert_overflow(name: &str, statements: &str) {
    if !linux_x86_64() {
        return;
    }
    let (_, code, stdout, stderr) = run_native(name, &program(statements));
    assert_eq!(code, 70, "{name}: exit code");
    assert_eq!(stderr, "logicodex-rt:1002\n", "{name}: record");
    assert!(!stdout.contains('/'), "{name}: no partial result\n{stdout}");
}

#[test]
fn join_overflow_fails_with_1002() {
    let a = "a".repeat(600);
    let b = "b".repeat(600);
    assert_overflow(
        "join_overflow",
        &format!("    std.path.path_join(d, \"{a}\", \"{b}\");\n    PAPAR d;\n"),
    );
}

#[test]
fn join_overflow_by_the_separator_alone_fails_with_1002() {
    // 1023 + "/" + 1 byte = 1025 > 1024.
    let a = "a".repeat(1023);
    assert_overflow(
        "join_overflow_sep",
        &format!("    std.path.path_join(d, \"{a}\", \"b\");\n    PAPAR d;\n"),
    );
}

#[test]
fn join_filling_the_destination_exactly_succeeds() {
    let a = "a".repeat(1022);
    let source = program(&format!(
        "    std.path.path_join(d, \"{a}\", \"b\");\n    PAPAR text_len(d);\n"
    ));
    let (_, code, stdout, _) = run_native("join_exact", &source);
    assert_eq!(code, 0);
    assert_eq!(stdout.split_whitespace().next(), Some("1024"));
}
