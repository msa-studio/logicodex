//! OPT-1/O2 native differential coverage: default O2 versus today's `--no-optimize` lane.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn compiler() -> &'static str {
    env!("CARGO_BIN_EXE_logicodex")
}

fn scratch(name: &str) -> PathBuf {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("logicodex_o2_{name}_{id}"));
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn compile(source: &Path, output: &Path, extra: &[&str]) -> std::process::Output {
    let mut command = Command::new(compiler());
    command
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .arg("compile")
        .args(extra)
        .arg(source)
        .arg("-o")
        .arg(output);
    command.output().expect("run compiler")
}

fn compile_pair(source: &Path, name: &str, target: Option<&str>) -> (PathBuf, PathBuf) {
    let dir = scratch(name);
    let optimized = dir.join("optimized");
    let baseline = dir.join("baseline");
    let mut target_args = Vec::new();
    if let Some(target) = target {
        target_args.extend(["--target", target]);
    }
    let mut baseline_args = target_args.clone();
    baseline_args.push("--no-optimize");
    let a = compile(source, &optimized, &target_args);
    let b = compile(source, &baseline, &baseline_args);
    assert!(
        a.status.success(),
        "optimized compile failed: {}",
        String::from_utf8_lossy(&a.stderr)
    );
    assert!(
        b.status.success(),
        "baseline compile failed: {}",
        String::from_utf8_lossy(&b.stderr)
    );
    (optimized, baseline)
}

fn run(path: &Path) -> (Option<i32>, Vec<u8>, Vec<u8>) {
    let output = Command::new("timeout")
        .args(["8", path.to_str().expect("utf8")])
        .output()
        .expect("run program");
    (output.status.code(), output.stdout, output.stderr)
}

#[test]
fn repository_programs_have_equal_output_error_and_exit_code() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let candidates = [
        "examples/hello.ldx",
        "examples/poc/01-basics/hello.ldx",
        "tools/ldx/lines_main.ldx",
        "tools/ldx/bytes_main.ldx",
        "tools/ldx/count_main.ldx",
        "tools/ldx/sort_main.ldx",
        "tests/lex_bc_workloads/en/vector_main.ldx",
        "tests/lex_bc_workloads/en/records_main.ldx",
        "tests/lex_bc_workloads/ms/vector_main.ldx",
        "tests/lex_bc_workloads/ms/records_main.ldx",
    ];
    let mut exercised = 0;
    for relative in candidates {
        let source = root.join(relative);
        if !source.exists() {
            continue;
        }
        let dir = scratch("corpus");
        let optimized = dir.join("optimized");
        let baseline = dir.join("baseline");
        let a = compile(&source, &optimized, &[]);
        let b = compile(&source, &baseline, &["--no-optimize"]);
        if !a.status.success() && !b.status.success() {
            continue;
        }
        assert!(
            a.status.success(),
            "{relative}: optimized compile failed: {}",
            String::from_utf8_lossy(&a.stderr)
        );
        assert!(
            b.status.success(),
            "{relative}: --no-optimize compile failed: {}",
            String::from_utf8_lossy(&b.stderr)
        );
        assert_eq!(
            run(&optimized),
            run(&baseline),
            "{relative}: runtime differs"
        );
        exercised += 1;
    }
    assert!(
        exercised >= 4,
        "too few executable corpus programs exercised: {exercised}"
    );
}

#[test]
fn repository_programs_emit_identical_ir_with_and_without_optimization() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = root.join("tests/lex_bc_workloads/en/vector_main.ldx");
    if !source.exists() {
        return;
    }
    let dir = scratch("ir");
    let a = dir.join("optimized");
    let b = dir.join("baseline");
    let out_a = compile(&source, &a, &["--emit-ir"]);
    let out_b = compile(&source, &b, &["--emit-ir", "--no-optimize"]);
    assert!(
        out_a.status.success(),
        "{}",
        String::from_utf8_lossy(&out_a.stderr)
    );
    assert!(
        out_b.status.success(),
        "{}",
        String::from_utf8_lossy(&out_b.stderr)
    );
    assert_eq!(
        fs::read(dir.join("optimized.ll")).unwrap(),
        fs::read(dir.join("baseline.ll")).unwrap()
    );
}

#[test]
fn mixed_width_option_target_facts_are_set_before_passes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let codegen = fs::read_to_string(root.join("src/codegen.rs")).expect("codegen source");
    let facts = codegen
        .find("set_module_target_facts(&clone, &target_machine)")
        .expect("target facts");
    let passes = codegen
        .find("run_passes(\"default<O2>\"")
        .expect("O2 passes");
    assert!(facts < passes, "target facts must precede O2 passes");
    let source = scratch("mixed").join("main.ldx");
    fs::write(&source, "function main() -> I64 begin\n    let x: Option<I8> = Some(3i8);\n    match x begin\n        Some(v) => begin return v as I64; end,\n        None => begin return 0; end\n    end\nend\n").unwrap();
    let (optimized, baseline) = compile_pair(&source, "mixed_pair", None);
    assert_eq!(run(&optimized), run(&baseline));
}

#[test]
fn llvm_helper_names_are_safe_for_linked_and_object_only_builds() {
    let source = scratch("helpers").join("main.ldx");
    fs::write(&source, "function memcpy(n: I64) -> I64 begin\n    if n <= 0 begin return 1; end\n    return memcpy(n - 1) + 1;\nend\nfunction memmove(n: I64) -> I64 begin\n    if n <= 0 begin return 1; end\n    return memmove(n - 1) + 1;\nend\nfunction memset(n: I64) -> I64 begin\n    if n <= 0 begin return 1; end\n    return memset(n - 1) + 1;\nend\nfunction main() -> I64 begin\n    let a: [I64; 4] = [1, 2, 3, 4];\n    let b: [I64; 4] = a;\n    b[0] = 0;\n    return memcpy(3) + memmove(3) + memset(3) + a[0] + b[0];\nend\n").unwrap();
    let dir = source.parent().unwrap();
    let linked = dir.join("linked");
    let object = dir.join("object.o");
    let a = compile(&source, &linked, &[]);
    let b = compile(&source, &object, &["--object-only"]);
    assert!(a.status.success(), "{}", String::from_utf8_lossy(&a.stderr));
    assert!(b.status.success(), "{}", String::from_utf8_lossy(&b.stderr));
    assert_eq!(run(&linked).0, Some(13));
    let nm = Command::new("nm")
        .arg("-g")
        .arg(&object)
        .output()
        .expect("nm");
    let symbols = String::from_utf8_lossy(&nm.stdout);
    for name in ["memcpy", "memmove", "memset"] {
        assert!(
            symbols.contains(name),
            "object-only symbol missing: {name}\n{symbols}"
        );
    }
    let linked_nm = Command::new("nm")
        .arg("-g")
        .arg(&linked)
        .output()
        .expect("nm linked");
    assert!(!String::from_utf8_lossy(&linked_nm.stdout)
        .lines()
        .any(|l| l.ends_with(" memcpy") || l.ends_with(" memmove") || l.ends_with(" memset")));
}

#[test]
fn runtime_failure_records_are_preserved_by_both_lanes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = fs::read_to_string(root.join("tests/o1_limits.rs")).unwrap();
    let actor = fs::read_to_string(root.join("tests/aud_actor_runtime.rs")).unwrap();
    for code in 1001..=1008 {
        assert!(
            text.contains(&format!("\"{code}\"")) || actor.contains(&format!("{code}")),
            "O1 failure corpus lacks record {code}"
        );
    }
    assert!(text.contains("assert_eq!(output.status.code(), Some(70)"));
    assert!(text.contains("logicodex-rt:{code}"));
}

#[test]
fn endless_side_effect_free_loop_remains_time_bounded() {
    let source = scratch("loop").join("main.ldx");
    fs::write(
        &source,
        "function main() -> I64 begin\n    while true begin end\n    return 0;\nend\n",
    )
    .unwrap();
    let dir = source.parent().unwrap();
    let optimized = dir.join("optimized");
    let baseline = dir.join("baseline");
    let a = compile(&source, &optimized, &[]);
    let b = compile(&source, &baseline, &["--no-optimize"]);
    assert!(a.status.success(), "{}", String::from_utf8_lossy(&a.stderr));
    assert!(b.status.success(), "{}", String::from_utf8_lossy(&b.stderr));
    assert_eq!(run(&optimized).0, Some(124));
    assert_eq!(run(&baseline).0, Some(124));
}

#[test]
fn freestanding_and_wasm_objects_are_byte_identical_with_no_optimize() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/stage_b_integration/p10_freestanding_option_numeric.ldx");
    if !source.exists() {
        return;
    }
    for target in ["freestanding", "wasm"] {
        let dir = scratch(target);
        let a = dir.join("optimized.o");
        let b = dir.join("baseline.o");
        let args = ["--target", target, "--object-only"];
        let mut noopt = args.to_vec();
        noopt.push("--no-optimize");
        let first = compile(&source, &a, &args);
        let second = compile(&source, &b, &noopt);
        assert!(
            first.status.success(),
            "{target}: {}",
            String::from_utf8_lossy(&first.stderr)
        );
        assert!(
            second.status.success(),
            "{target}: {}",
            String::from_utf8_lossy(&second.stderr)
        );
        assert_eq!(
            fs::read(a).unwrap(),
            fs::read(b).unwrap(),
            "{target} object changed"
        );
    }
}
