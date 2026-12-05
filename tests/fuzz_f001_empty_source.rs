//! F-FUZZ-001 (PR-24): an empty source file made the parser underflow
//! `tokens[current - 1]` and panic. The root fix (A24-3) makes it a normal outcome:
//! exit 0, `semantic validation succeeded`. The removed `Parser::parse` guard gave
//! exit 1 ("expected program text"); the outcomes differ and are reported, not equalised.
//! Reproducer: fuzz/regressions/parser/f-fuzz-001.ldx (0 bytes).

use std::process::Command;

#[test]
fn empty_source_checks_without_panic_or_ice() {
    let dir = std::env::temp_dir().join(format!("ldx_f001_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let file = dir.join("empty.ldx");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fuzz/regressions/parser/f-fuzz-001.ldx"
        ),
        &file,
    )
    .expect("copy reproducer");
    let out = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("check")
        .arg(&file)
        .current_dir(&dir)
        .output()
        .expect("run logicodex check");
    let _ = std::fs::remove_dir_all(&dir);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(!stderr.contains("internal compiler error"), "{stderr}");
    assert!(
        stdout.contains("semantic validation succeeded")
            || stderr.contains("semantic validation succeeded"),
        "{stdout}{stderr}"
    );
}
