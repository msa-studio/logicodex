use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn write_temp_source(name: &str, source: &str) -> std::path::PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();

    let path = std::env::temp_dir().join(format!(
        "logicodex_p1b3b_array_barrier_{name}_{}_{}.ldx",
        std::process::id(),
        unique
    ));

    fs::write(&path, source).expect("write test source");
    path
}

fn run_check(path: &std::path::Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("check")
        .arg(path)
        .output()
        .expect("run logicodex check");

    let mut rendered = String::new();
    rendered.push_str(&String::from_utf8_lossy(&output.stdout));
    rendered.push_str(&String::from_utf8_lossy(&output.stderr));

    (output.status.success(), rendered)
}

fn run_compile_emit_ir(path: &std::path::Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("compile")
        .arg(path)
        .arg("--emit-ir")
        .output()
        .expect("run logicodex compile");

    let mut rendered = String::new();
    rendered.push_str(&String::from_utf8_lossy(&output.stdout));
    rendered.push_str(&String::from_utf8_lossy(&output.stderr));

    (output.status.success(), rendered)
}

/// DEFECT-PIN-INVERTED (SR-3 / A26b2-1 Q26B2-4): LG-001 fixed; the program now
/// checks and compiles.
fn assert_check_ok_and_compiles(name: &str, source: &str) {
    let path = write_temp_source(name, source);

    let (check_ok, check_output) = run_check(&path);
    assert!(
        check_ok,
        "{name}: LG-001 fixed: check must pass\n{check_output}"
    );

    let (compile_ok, compile_output) = run_compile_emit_ir(&path);
    let _ = fs::remove_file(&path);

    assert!(
        compile_ok,
        "{name}: LG-001 fixed: array param/return must compile\n{compile_output}"
    );
}

#[test]
fn p1b3b_array_param_and_return_remain_codegen_barriers() {
    assert_check_ok_and_compiles(
        "array_param_unused",
        r#"
function len3(xs: [I64; 3]) -> I64 begin
    return 3;
end

function main() -> I64 begin
    let xs: [I64; 3] = [10, 20, 30];
    return len3(xs);
end
"#,
    );

    assert_check_ok_and_compiles(
        "array_param_index_read",
        r#"
function first(xs: [I64; 3]) -> I64 begin
    return xs[0];
end

function main() -> I64 begin
    let xs: [I64; 3] = [10, 20, 30];
    return first(xs);
end
"#,
    );

    // The array literal in a `return` position is still rejected (now by the
    // gate, `semantic_gate.array_literal_position_unsupported`); the typed
    // local form compiles.
    let path = write_temp_source(
        "array_return_literal",
        r#"
function make() -> [I64; 3] begin
    return [10, 20, 30];
end

function main() -> I64 begin
    let xs: [I64; 3] = make();
    return xs[1];
end
"#,
    );
    let (check_ok, check_output) = run_check(&path);
    let _ = fs::remove_file(&path);
    assert!(!check_ok, "array_return_literal: {check_output}");
    assert!(
        check_output.contains("only supported as the initializer"),
        "array_return_literal: {check_output}"
    );

    assert_check_ok_and_compiles(
        "array_return_value",
        r#"
function make() -> [I64; 3] begin
    let r: [I64; 3] = [10, 20, 30];
    return r;
end

function main() -> I64 begin
    let xs: [I64; 3] = make();
    return xs[1];
end
"#,
    );
}
