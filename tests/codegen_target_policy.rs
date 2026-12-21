//! MOD-12 source scan: Linux x86_64 specifics live only in `src/codegen/target/**`.
//!
//! The scan reads raw text (comments included) over `src/codegen.rs` and every
//! `src/codegen/**/*.rs`, excluding `src/codegen/tests.rs` and
//! `src/codegen/target/**`.

use std::fs;
use std::path::{Path, PathBuf};

/// Exact approved token set (substring match).
const TOKENS: &[&str] = &[
    "LINUX_",
    "LinuxX86_64",
    "\"syscall\"",
    "{ax}",
    "{r10}",
    "{di}",
    "{si}",
    "{dx}",
    "{rcx}",
    "{r11}",
    "\"x86_64\"",
    "== \"linux\"",
    "sigprocmask",
    "exit_group",
    "SIGPIPE",
];

/// Tokens found in `src`, in `TOKENS` order.
fn scan(src: &str) -> Vec<&'static str> {
    TOKENS.iter().copied().filter(|t| src.contains(t)).collect()
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        .map(|e| e.expect("dir entry").path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn rel(p: &Path) -> String {
    p.strip_prefix(root())
        .unwrap_or(p)
        .to_string_lossy()
        .replace('\\', "/")
}

fn is_excluded(rel_path: &str) -> bool {
    rel_path == "src/codegen/tests.rs" || rel_path.starts_with("src/codegen/target/")
}

/// All `.rs` files in the codegen tree as repo-relative paths.
fn all_files() -> Vec<String> {
    let mut paths = vec![root().join("src/codegen.rs")];
    collect(&root().join("src/codegen"), &mut paths);
    paths.iter().map(|p| rel(p)).collect()
}

fn scanned_files() -> Vec<String> {
    all_files()
        .into_iter()
        .filter(|p| !is_excluded(p))
        .collect()
}

#[test]
fn scanner_detects_every_token() {
    for token in TOKENS {
        let sample = format!("let x = {token};");
        assert!(
            scan(&sample).contains(token),
            "positive sample missed token {token}"
        );
    }
    let all: String = TOKENS.join("\n");
    assert_eq!(scan(&all), TOKENS);
    // `{ax}` also matches the format-string form.
    assert_eq!(scan("format!(\"{{ax}}\")"), vec!["{ax}"]);
}

#[test]
fn scanner_ignores_clean_text() {
    // Bare `x86_64` is deliberately not a token (error text, comments).
    let clean = "fn f() { /* hosted Linux x86_64 only */ let s = \"syscall number\"; \
                 let a = \"linux\"; let t = LinuxX; let u = LINUX; }";
    assert!(
        scan(clean).is_empty(),
        "negative sample flagged: {:?}",
        scan(clean)
    );
    assert!(scan("").is_empty());
}

#[test]
fn scope_and_exclusions_hold() {
    let all = all_files();
    let scanned = scanned_files();

    assert!(
        scanned.len() > 10,
        "expected more than 10 scanned files, got {}: {scanned:?}",
        scanned.len()
    );
    assert!(scanned.contains(&"src/codegen.rs".to_string()));
    assert!(scanned.contains(&"src/codegen/failure.rs".to_string()));
    assert!(scanned.contains(&"src/codegen/io.rs".to_string()));
    assert!(scanned.contains(&"src/codegen/text.rs".to_string()));

    assert!(all.contains(&"src/codegen/tests.rs".to_string()));
    assert!(!scanned.contains(&"src/codegen/tests.rs".to_string()));
    assert!(
        scanned
            .iter()
            .all(|p| !p.starts_with("src/codegen/target/")),
        "target/** must be excluded: {scanned:?}"
    );
}

#[test]
fn target_module_is_a_positive_control() {
    let path = root().join("src/codegen/target/linux_x86_64.rs");
    let src = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("control file {}: {e}", path.display()));
    assert!(
        !scan(&src).is_empty(),
        "control file src/codegen/target/linux_x86_64.rs contains no tokens; scan may be vacuous"
    );
}

#[test]
fn no_linux_tokens_outside_target() {
    let mut offenders = Vec::new();
    for path in scanned_files() {
        let src =
            fs::read_to_string(root().join(&path)).unwrap_or_else(|e| panic!("read {path}: {e}"));
        for (i, line) in src.lines().enumerate() {
            for token in scan(line) {
                offenders.push(format!("{path}:{}:{token}", i + 1));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "Linux-specific tokens outside src/codegen/target/**:\n{}",
        offenders.join("\n")
    );
}
