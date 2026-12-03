//! Stage B PR-17 files and I/O (IO-1..IO-7, D15) and amendment A17-1 gate.
//!
//! Every test runs through the production CLI on the canonical source ->
//! HIR -> `semantic_gate` -> LLVM path.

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
        "logicodex_io_{name}_{}_{unique}",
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

const PLAIN: &str = "function main() -> I64 begin\n    return 0;\nend\n";

/// `check` a plain program in a scratch dir, with an optional manifest.
fn check_plain(name: &str, manifest: Option<&str>, args: &[&str]) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, PLAIN).expect("write source");
    if let Some(text) = manifest {
        fs::write(dir.join("logicodex.toml"), text).expect("write manifest");
    }
    let output = logicodex(args, &path);
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

#[test]
fn unknown_grant_is_a_cli_error() {
    let (ok, out) = check_plain("grant_unknown", None, &["check", "--grant", "unknown.cap"]);
    assert!(!ok, "{out}");
    assert!(out.contains("unknown capability `unknown.cap`"), "{out}");
}

#[test]
fn known_grants_are_accepted_by_check_and_compile() {
    let (ok, out) = check_plain(
        "grant_known",
        None,
        &["check", "--grant", "storage.read,storage.write"],
    );
    assert!(ok, "{out}");
    let dir = scratch("grant_compile");
    let path = dir.join("main.ldx");
    fs::write(&path, PLAIN).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .args(["compile", "--grant", "storage.read", "--object-only", "-o"])
        .arg(dir.join("main.o"))
        .arg(&path)
        .output()
        .expect("run logicodex");
    let _ = fs::remove_dir_all(&dir);
    assert!(output.status.success(), "{}", render(&output));
}

#[test]
fn unknown_manifest_capability_key_is_a_manifest_error() {
    let (ok, out) = check_plain(
        "manifest_unknown",
        Some("[capabilities]\nnetwork = true\n"),
        &["check"],
    );
    assert!(!ok, "{out}");
    assert!(out.contains("network"), "{out}");
}

#[test]
fn manifest_storage_keys_are_accepted() {
    let (ok, out) = check_plain(
        "manifest_known",
        Some("[capabilities]\nstorage_read = true\nstorage_write = true\n"),
        &["check"],
    );
    assert!(ok, "{out}");
}
