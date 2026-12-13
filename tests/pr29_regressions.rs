use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> (PathBuf, PathBuf) {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("logicodex_pr29_{name}_{nonce}"));
    fs::create_dir_all(&dir).expect("scratch directory");
    let source = dir.join("main.ldx");
    (dir, source)
}

fn logicodex() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_logicodex"));
    command.env(
        "LOGICODEX_STD",
        Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
    );
    command
}

#[test]
fn array_valued_struct_field_read_is_lowered_without_panic() {
    let (dir, source) = scratch("array_field");
    fs::write(
        &source,
        "struct Rec begin\n    vals: [I64; 3];\nend\n\nfunction main() -> I64 begin\n    let src: [I64; 3] = [10, 20, 30];\n    let r: Rec = Rec(src);\n    let v: [I64; 3] = r.vals;\n    v[0] = 99;\n    let original: [I64; 3] = r.vals;\n    PAPAR original[0];\n    if src[0] != 10 begin return 12; end\n    PAPAR v[0];\n    return 0;\nend\n",
    )
    .expect("source");

    let check = logicodex()
        .args(["check", "--lang", "en"])
        .arg(&source)
        .output()
        .expect("check process");
    assert!(check.status.success(), "check failed: {:?}", check);

    let compile = logicodex()
        .args(["compile", "--lang", "en", "--emit-ir"])
        .arg(&source)
        .output()
        .expect("compile process");
    assert!(
        compile.status.success(),
        "array-valued field compile failed/panicked: stdout={} stderr={}",
        String::from_utf8_lossy(&compile.stdout),
        String::from_utf8_lossy(&compile.stderr)
    );

    let run = Command::new(dir.join("main"))
        .output()
        .expect("compiled program");
    assert!(run.status.success(), "program failed: {:?}", run);
    assert_eq!(String::from_utf8_lossy(&run.stdout), "10\n99\n");
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn import_with_explicit_main_does_not_synthesize_duplicate_main() {
    let (dir, source) = scratch("import_main");
    fs::write(
        &source,
        "import std.path;\n\nfunction main() -> I64 begin\n    return 0;\nend\n",
    )
    .expect("source");

    let check = logicodex()
        .args(["check", "--lang", "en"])
        .arg(&source)
        .output()
        .expect("check process");
    assert!(
        check.status.success(),
        "import + explicit main check failed: stdout={} stderr={}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );

    let compile = logicodex()
        .args(["compile", "--lang", "en", "--emit-ir"])
        .arg(&source)
        .output()
        .expect("compile process");
    assert!(
        compile.status.success(),
        "import + explicit main compile failed: stdout={} stderr={}",
        String::from_utf8_lossy(&compile.stdout),
        String::from_utf8_lossy(&compile.stderr)
    );
    fs::remove_dir_all(dir).expect("cleanup");
}
