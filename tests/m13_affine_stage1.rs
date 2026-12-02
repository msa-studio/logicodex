//! M13 Stage 1 candidate: affine 3-state tracking (Owned / Moved / MaybeMoved)
//! for `Struct` and `Array` locals in the canonical `semantic_gate`.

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

fn assert_code(name: &str, source: &str, code: &str) {
    assert_code_count(name, source, code, 1);
}

fn assert_code_count(name: &str, source: &str, code: &str, count: usize) {
    let (ok, out) = run_check_path(name, source);
    assert!(!ok, "{name}: expected failure\n{out}");
    assert!(
        out.contains(&format!("code: {code}")),
        "{name}: expected {code}\n{out}"
    );
    assert_eq!(
        out.matches(&format!("code: {code}")).count(),
        count,
        "{name}: unexpected diagnostic count\n{out}"
    );
    assert!(
        !out.contains("LLVM module verification failed"),
        "{name}: leaked past the gate\n{out}"
    );
}

const POINT: &str = "struct Point begin\n    x: I64;\n    y: I64;\nend\n";

#[test]
fn aggregate_move_then_use_is_rejected() {
    assert_code(
        "struct_move_use",
        &format!(
            "{POINT}function main() -> I64 begin\n    let a: Point = Point(1, 2);\n    let b: Point = a;\n    let d: Point = a;\n    return b.x;\nend\n"
        ),
        "UseAfterMove",
    );
    assert_code(
        "array_move_use",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = a;\n    return a[0];\nend\n",
        "UseAfterMove",
    );
}

#[test]
fn invalid_state_persists_after_diagnostic() {
    assert_code_count(
        "two_uses_after_move",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = a;\n    let x: I64 = a[0];\n    return a[1];\nend\n",
        "UseAfterMove",
        2,
    );
    assert_code_count(
        "two_uses_after_maybe_move",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    if true begin\n        let b: [I64; 2] = a;\n    end\n    let x: I64 = a[0];\n    return a[1];\nend\n",
        "MoveFromMaybeMovedValue",
        2,
    );
}

#[test]
fn aggregate_assignment_move_then_use_is_rejected_and_reassign_restores() {
    assert_code(
        "assign_move_use",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = [3, 4];\n    b = a;\n    return a[0];\nend\n",
        "UseAfterMove",
    );
    assert_ok(
        "reassign_after_move",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = a;\n    a = [5, 6];\n    return a[0] + b[0];\nend\n",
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
fn branch_disagreement_becomes_maybe_moved() {
    assert_code(
        "branch_disagree",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    if true begin\n        let b: [I64; 2] = a;\n    end else begin\n        let d: I64 = 0;\n    end\n    return a[0];\nend\n",
        "MoveFromMaybeMovedValue",
    );
    // Missing else joins with the pre-branch state.
    assert_code(
        "branch_missing_else",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    if true begin\n        let b: [I64; 2] = a;\n    end\n    return a[0];\nend\n",
        "MoveFromMaybeMovedValue",
    );
    // Both paths move: definitely Moved.
    assert_code(
        "branch_both_move",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    if true begin\n        let b: [I64; 2] = a;\n    end else begin\n        let d: [I64; 2] = a;\n    end\n    return a[0];\nend\n",
        "UseAfterMove",
    );
}

#[test]
fn loop_conservatively_joins() {
    assert_code_count(
        "while_move_then_use",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 0;\n    while i < 1 begin\n        let b: [I64; 2] = a;\n        i = i + 1;\n    end\n    return a[0];\nend\n",
        "MoveFromMaybeMovedValue",
        2, // second-iteration read in the body + read after the loop
    );
    // A move in one iteration is visible to the next.
    assert_code(
        "loop_second_iteration",
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 0;\n    while i < 2 begin\n        let b: [I64; 2] = a;\n        i = i + 1;\n    end\n    return 0;\nend\n",
        "MoveFromMaybeMovedValue",
    );
    assert_ok(
        "loop_local_move",
        "function main() -> I64 begin\n    let i: I64 = 0;\n    while i < 2 begin\n        let a: [I64; 2] = [1, 2];\n        let b: [I64; 2] = a;\n        i = i + 1;\n    end\n    return i;\nend\n",
    );
}

const MAIN_A: &str =
    "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 0;\n";

fn main_with(body: &str) -> String {
    format!("{MAIN_A}{body}end\n")
}

#[test]
fn return_terminated_branch_does_not_join() {
    // The moving branch returns, so the fallthrough state is still Owned.
    assert_ok(
        "return_branch",
        &main_with("    if i < 2 begin\n        let b: [I64; 2] = a;\n        return 0;\n    end\n    return a[0];\n"),
    );
    // Moving branch returns; else path moves: only the else state survives.
    assert_code(
        "return_branch_else_moves",
        &main_with("    if i < 2 begin\n        let b: [I64; 2] = a;\n        return 0;\n    end else begin\n        let d: [I64; 2] = a;\n    end\n    return a[0];\n"),
        "UseAfterMove",
    );
    // A non-terminating moving branch still yields MaybeMoved.
    assert_code(
        "no_return_branch_still_maybe",
        &main_with("    if i < 2 begin\n        let b: [I64; 2] = a;\n    end\n    return a[0];\n"),
        "MoveFromMaybeMovedValue",
    );
}

#[test]
fn statements_after_terminator_have_no_affine_effect() {
    // Move after `return` is unreachable and must not poison later state.
    assert_ok(
        "after_return_move",
        &main_with("    if i < 2 begin\n        return 0;\n        let b: [I64; 2] = a;\n    end\n    return a[0];\n"),
    );
    // Reads of a moved local in dead code are not reported as affine errors.
    assert_ok(
        "after_return_dead_read",
        &main_with("    let b: [I64; 2] = a;\n    return 0;\n    return a[0];\n"),
    );
}

#[test]
fn break_and_continue_stop_state_propagation() {
    for (name, term) in [("break", "break;"), ("continue", "continue;")] {
        assert_ok(
            &format!("{name}_then_move"),
            &main_with(&format!(
                "    while i < 2 begin\n        i = i + 1;\n        {term}\n        let b: [I64; 2] = a;\n    end\n    return a[0];\n"
            )),
        );
    }
    // Move before `break` is visible after the loop.
    assert_code(
        "move_then_break",
        &main_with("    loop begin\n        let b: [I64; 2] = a;\n        break;\n    end\n    return a[0];\n"),
        "UseAfterMove",
    );
    // Conditional break after a move: exit joins pre-loop and break states.
    assert_code(
        "conditional_move_break",
        &main_with("    while i < 2 begin\n        if i == 1 begin\n            let b: [I64; 2] = a;\n            break;\n        end\n        i = i + 1;\n    end\n    return a[0];\n"),
        "MoveFromMaybeMovedValue",
    );
    // A move that returns never reaches the next iteration or the loop exit.
    assert_ok(
        "move_return_in_loop",
        &main_with("    while i < 2 begin\n        if i == 1 begin\n            let b: [I64; 2] = a;\n            return 0;\n        end\n        let x: I64 = a[0];\n        i = i + 1;\n    end\n    return a[0];\n"),
    );
    // A move before `continue` reaches the next iteration.
    assert_code_count(
        "move_continue_next_iteration",
        &main_with("    while i < 2 begin\n        i = i + 1;\n        let x: I64 = a[0];\n        let b: [I64; 2] = a;\n        continue;\n    end\n    return 0;\n"),
        "MoveFromMaybeMovedValue",
        2,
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
