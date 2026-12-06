//! M13 D5 production semantics: every currently representable type is `Copy`
//! until D8 `STR[N]`, so aggregate (`Struct` / `Array`) "moves" are copies and
//! produce no ownership diagnostics through the production CLI. Affine engine
//! coverage (3-state tracking, reachability) lives in the `semantic_gate`
//! in-crate unit tests under a test-only affine override.

use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn run_check_path(name: &str, source: &str) -> (bool, String) {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "logicodex_m13_affine_{name}_{}_{}.ldx",
        std::process::id(),
        unique
    ));
    fs::write(&path, source).expect("write test source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("check")
        .arg(&path)
        .output()
        .expect("run logicodex check");
    let mut rendered = String::from_utf8_lossy(&output.stdout).into_owned();
    rendered.push_str(&String::from_utf8_lossy(&output.stderr));
    let _ = fs::remove_file(&path);
    (output.status.success(), rendered)
}

fn assert_ok(name: &str, source: &str) {
    let (ok, out) = run_check_path(name, source);
    assert!(ok, "{name}: expected check success\n{out}");
}

const POINT: &str = "struct Point begin\n    x: I64;\n    y: I64;\nend\n";

#[test]
fn struct_copies_remain_usable() {
    assert_ok(
        "struct_copy",
        &format!(
            "{POINT}function main() -> I64 begin\n    let a: Point = Point(1, 2);\n    let b: Point = a;\n    let d: Point = a;\n    return b.x + d.y + a.x;\nend\n"
        ),
    );
}

#[test]
fn array_copies_remain_usable() {
    assert_ok(
        "array_copy",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = a;\n    return a[0] + b[1];\nend\n",
    );
    assert_ok(
        "array_assign_copy",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = [3, 4];\n    b = a;\n    return a[0] + b[0];\nend\n",
    );
}

#[test]
fn nested_copy_aggregates_copy() {
    assert_ok(
        "nested_array_copy",
        "function main() -> I64 begin\n    let p: [I64; 2] = [1, 2];\n    let s: [I64; 2] = [3, 4];\n    let a: [[I64; 2]; 2] = [p, s];\n    let b: [[I64; 2]; 2] = a;\n    let r: [I64; 2] = b[1];\n    let q: [I64; 2] = a[0];\n    return r[1] + q[0];\nend\n",
    );
    assert_ok(
        "array_of_struct_copy",
        &format!(
            "{POINT}function main() -> I64 begin\n    let a: [Point; 1] = [Point(1, 2)];\n    let b: [Point; 1] = a;\n    return a[0].x + b[0].y;\nend\n"
        ),
    );
}

#[test]
fn aggregate_copies_in_control_flow_remain_usable() {
    assert_ok(
        "branch_and_loop_copy",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 0;\n    while i < 2 begin\n        if i == 1 begin\n            let b: [I64; 2] = a;\n        end\n        i = i + 1;\n    end\n    return a[0];\nend\n",
    );
}

#[test]
fn primitive_copy_is_accepted() {
    assert_ok(
        "primitive_copy",
        "function main() -> I64 begin\n    let a: I64 = 1;\n    let b: I64 = a;\n    let d: I64 = a;\n    return b + d;\nend\n",
    );
}

#[test]
fn field_and_index_reads_do_not_consume() {
    assert_ok(
        "field_read",
        &format!(
            "{POINT}function main() -> I64 begin\n    let a: Point = Point(1, 2);\n    let x: I64 = a.x;\n    let y: I64 = a.y;\n    return x + y + a.x;\nend\n"
        ),
    );
    assert_ok(
        "index_read",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let x: I64 = a[0];\n    return x + a[1];\nend\n",
    );
}

#[test]
fn shipped_aggregate_examples_still_check() {
    for example in ["04a_struct.ldx", "05_comprehensive.ldx"] {
        let path = format!("{}/examples/{example}", env!("CARGO_MANIFEST_DIR"));
        let out = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .arg("check")
            .arg(&path)
            .output()
            .expect("run check");
        assert!(
            out.status.success(),
            "{example}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
