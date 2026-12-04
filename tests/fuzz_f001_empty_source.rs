//! F-FUZZ-001 (PR-24): an empty source file made the parser underflow
//! `tokens[current - 1]` and panic. It is now an ordinary parse diagnostic.
//! Reproducer: fuzz/regressions/parser/F-FUZZ-001.ldx (0 bytes).

use std::process::Command;

#[test]
fn empty_source_is_a_diagnostic_not_a_panic() {
    let dir = std::env::temp_dir().join(format!("ldx_f001_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let file = dir.join("empty.ldx");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fuzz/regressions/parser/F-FUZZ-001.ldx"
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
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(stderr.contains("program text"), "{stderr}");
}
