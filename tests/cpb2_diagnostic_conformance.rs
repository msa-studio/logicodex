//! CPB-2S item 3 conformance evidence (tests only; no closure claim).
//! Drives the real CLI over rejected and accepted sources and pins the coded
//! record, bilingual text, exact span and the absence of backend artifacts.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use logicodex::span::DiagnosticCode;

struct Proj {
    dir: PathBuf,
    src: String,
    dict: Vec<u8>,
}

impl Proj {
    fn new(src: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let uniq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("ldx_cpb2s_conf_{}_{uniq}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join("main.ldx"), src).expect("write fixture");
        fs::create_dir_all(dir.join("dict")).expect("mkdir dict");
        let seed = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("dict/core_map.json");
        let dict = fs::read(seed).expect("read dictionary");
        fs::write(dir.join("dict/core_map.json"), &dict).expect("copy dictionary");
        Proj {
            dir,
            src: src.to_string(),
            dict,
        }
    }
    fn path(&self) -> &Path {
        &self.dir
    }
    fn main(&self) -> PathBuf {
        self.dir.join("main.ldx")
    }
}
impl Drop for Proj {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// The dictionary path is cwd-relative, so run from the temp project, which
/// carries its own copy of `dict/core_map.json`.
fn cli(proj: &Proj, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .current_dir(proj.path())
        .env(
            "LOGICODEX_STD",
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .args(args)
        .output()
        .expect("spawn logicodex")
}

fn rendered(out: &Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        ldx::categories(&String::from_utf8_lossy(&out.stderr))
    )
}
struct Case {
    name: &'static str,
    src: &'static str,
    code: &'static str,
    ms: &'static str,
    en: &'static str,
    line: usize,
    span: &'static str,
}

const MISSING_RETURN_MS: &str =
    "Ralat: Fungsi yang memulangkan I64 mesti mempunyai laluan return yang dijamin";
const MISSING_RETURN_EN: &str = "Error: Function returning I64 must have a guaranteed return path";
const MISSING_RETURN_SRC: &str = "function foo() -> I64 begin\n    let x = 1;\nend\n";

#[rustfmt::skip]
fn cases() -> Vec<Case> {
    let c = |name, src, code, ms, en, line, span| Case { name, src, code, ms, en, line, span };
    let mr = |name, src| c(name, src, "TypeMismatch", MISSING_RETURN_MS, MISSING_RETURN_EN, 1, "span: main.ldx:1:1-1:28");
    vec![
        c("conf_type_mismatch_let_bilingual_span_no_artifact",
          "function f() -> I64 begin\n    let x: I64 = true;\n    return 1;\nend\n", "TypeMismatch",
          "Ralat: Jenis ikatan tidak sepadan: dijangka I64, diterima Bool",
          "Error: Binding type mismatch: expected I64, got Bool", 2, "span: main.ldx:2:5-2:23"),
        c("conf_type_mismatch_assign_bilingual_span_no_artifact",
          "function f() -> I64 begin\n    let x: I64 = 1;\n    x = true;\n    return 1;\nend\n", "TypeMismatch",
          "Ralat: Jenis tugasan tidak sepadan: dijangka I64, diterima Bool",
          "Error: Assignment type mismatch: expected I64, got Bool", 3, "span: main.ldx:3:5-3:14"),
        c("conf_type_mismatch_return_bilingual_span_no_artifact",
          "function f() -> I64 begin\n    return true;\nend\n", "TypeMismatch",
          "Ralat: Jenis pulangan tidak sepadan: dijangka I64, diterima Bool",
          "Error: Return type mismatch: expected I64, got Bool", 2, "span: main.ldx:2:5-2:17"),
        c("conf_unknown_name_bilingual_span_no_artifact",
          "function main() -> I64 begin\n    return undefined_var;\nend\n", "UnknownName",
          "Ralat: Nama 'undefined_var' tidak ditemui", "Error: Name 'undefined_var' was not found",
          2, "span: main.ldx:2:5-2:26"),
        c("conf_unknown_function_bilingual_span_no_artifact",
          "function main() -> I64 begin\n    return undefined_func(1);\nend\n", "UnknownFunction",
          "Ralat: Fungsi 'undefined_func' tidak ditemui", "Error: Function 'undefined_func' was not found",
          2, "span: main.ldx:2:12-2:29"),
        c("conf_call_arity_bilingual_span_no_artifact",
          "function add(a: I64, b: I64) -> I64 begin\n    return a + b;\nend\n\nfunction main() -> I64 begin\n    return add(1);\nend\n",
          "TypeMismatch", "Ralat: Bilangan argumen fungsi `add` tidak sepadan: dijangka 2, diterima 1",
          "Error: Function `add` argument count mismatch: expected 2, got 1", 6, "span: main.ldx:6:12-6:18"),
        mr("conf_missing_return_bilingual_span_no_artifact", MISSING_RETURN_SRC),
        c("conf_duplicate_definition_bilingual_span_no_artifact",
          "function duplicate_target() -> I64 begin\n    return 1;\nend\nfunction duplicate_target() -> I64 begin\n    return 2;\nend\n",
          "DuplicateDefinition", "Ralat: Fungsi 'duplicate_target' ditakrif lebih daripada sekali",
          "Error: Function 'duplicate_target' is defined more than once", 4, "span: main.ldx:4:1-4:41"),
        mr("conf_missing_return_partial_if_else_rejected_no_artifact",
           "function foo() -> I64 begin\n    if true begin\n        return 1;\n    end else begin\n        let x = 1;\n    end\nend\n"),
        mr("conf_missing_return_returning_while_rejected_no_artifact",
           "function foo() -> I64 begin\n    while true begin\n        return 1;\n    end\nend\n"),
    ]
}

fn case(name: &str) -> Case {
    cases()
        .into_iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("unknown case {name}"))
}

fn assert_record(text: &str, c: &Case) {
    let codes: Vec<&str> = text
        .lines()
        .map(|l| l.strip_prefix("Error: ").unwrap_or(l))
        .filter_map(|l| l.strip_prefix("code: "))
        .collect();
    assert_eq!(codes, vec![c.code], "{}: code records\n{text}", c.name);
    let pair = format!("{} / {}", c.ms, c.en);
    assert!(text.contains(&pair), "{}: bilingual text\n{text}", c.name);
    let span_line = text
        .lines()
        .find(|l| l.starts_with("span: main.ldx:"))
        .unwrap_or_else(|| panic!("{}: no span line\n{text}", c.name));
    let nums: Vec<usize> = span_line
        .trim_start_matches("span: main.ldx:")
        .split(|ch: char| !ch.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap())
        .collect();
    assert_eq!(nums.len(), 4, "{}: span shape {span_line}", c.name);
    let (l1, c1, l2, c2) = (nums[0], nums[1], nums[2], nums[3]);
    assert!(
        l1 == c.line && l2 == c.line,
        "{}: span line {span_line}",
        c.name
    );
    assert!(c1 >= 1 && c2 > c1, "{}: span columns {span_line}", c.name);
    assert!(
        text.contains(c.span),
        "{}: exact span {}\n{text}",
        c.name,
        c.span
    );
}

fn gone(p: &Path) {
    assert!(
        !p.exists() && p.symlink_metadata().is_err(),
        "backend artifact: {}",
        p.display()
    );
}

fn walk(dir: &Path, root: &Path, acc: &mut BTreeSet<String>) {
    for e in fs::read_dir(dir).expect("read_dir") {
        let e = e.expect("entry");
        let p = e.path();
        acc.insert(p.strip_prefix(root).unwrap().to_string_lossy().into_owned());
        if e.file_type().expect("file type").is_dir() {
            walk(&p, root, acc);
        }
    }
}

fn entries(proj: &Proj) -> BTreeSet<String> {
    let mut acc = BTreeSet::new();
    walk(proj.path(), proj.path(), &mut acc);
    acc
}

#[rustfmt::skip]
const BACKEND_SUFFIXES: [&str; 9] = ["", ".o", ".ll", ".bc", ".obj", ".exe", ".s", ".runtime.s", ".runtime_actor.c"];

fn assert_no_backend_artifacts(proj: &Proj, out: Option<&Path>) {
    if let Some(out) = out {
        let base = out.to_string_lossy().into_owned();
        for s in BACKEND_SUFFIXES.iter().chain(&[".wasm"]) {
            gone(Path::new(&format!("{base}{s}")));
        }
    }
    for s in BACKEND_SUFFIXES {
        gone(&proj.path().join(format!("main{s}")));
    }
    let expected: BTreeSet<String> = ["main.ldx", "dict", "dict/core_map.json"]
        .map(String::from)
        .into();
    assert_eq!(
        entries(proj),
        expected,
        "project dir must hold only main.ldx and the seeded dictionary"
    );
    assert_eq!(
        fs::read_to_string(proj.main()).unwrap(),
        proj.src,
        "source changed"
    );
    let dict = fs::read(proj.path().join("dict/core_map.json")).unwrap();
    assert!(dict == proj.dict, "seeded dictionary bytes changed");
}

#[rustfmt::skip]
const BACKSTOP: [&str; 6] = ["ImplicitReturnFallthrough", "ret i64 0", "define ", "LLVM IR written", "Object file written", "Native executable written"];

fn negative(c: &Case) {
    let runs = [
        ("check", false, false),
        ("compile -o", true, false),
        ("compile object", true, true),
        ("compile default", false, false),
    ];
    for (label, explicit_out, object_only) in runs {
        let proj = Proj::new(c.src);
        let main = proj.main();
        let out = proj.path().join("out");
        let (main_s, out_s) = (main.to_string_lossy(), out.to_string_lossy());
        let mut args: Vec<&str> = vec![if label == "check" { "check" } else { "compile" }, &main_s];
        if explicit_out {
            args.extend(["-o", &out_s, "--emit-ir"]);
        }
        if object_only {
            args.push("--object-only");
        }
        let res = cli(&proj, &args);
        let text = rendered(&res);
        assert!(
            !res.status.success(),
            "{} [{label}]: expected failure\n{text}",
            c.name
        );
        assert_record(&text, c);
        assert_no_backend_artifacts(&proj, explicit_out.then_some(out.as_path()));
        if label != "check" {
            for bad in BACKSTOP {
                assert!(
                    !text.contains(bad),
                    "{} [{label}]: found {bad:?}\n{text}",
                    c.name
                );
            }
        }
    }
}

macro_rules! negative_tests {
    ($($test:ident),* $(,)?) => {
        $(#[test] fn $test() { negative(&case(stringify!($test))); })*
    };
}

negative_tests!(
    conf_type_mismatch_let_bilingual_span_no_artifact,
    conf_type_mismatch_assign_bilingual_span_no_artifact,
    conf_type_mismatch_return_bilingual_span_no_artifact,
    conf_unknown_name_bilingual_span_no_artifact,
    conf_unknown_function_bilingual_span_no_artifact,
    conf_call_arity_bilingual_span_no_artifact,
    conf_missing_return_bilingual_span_no_artifact,
    conf_duplicate_definition_bilingual_span_no_artifact,
    conf_missing_return_partial_if_else_rejected_no_artifact,
    conf_missing_return_returning_while_rejected_no_artifact,
);

/// Shows the `ImplicitReturnFallthrough` codegen backstop is not reached from
/// this `.ldx` fixture set (row 7 and the partial-if/else and returning-while
/// companions). It does not claim unreachability in general.
#[test]
fn conf_missing_return_rejected_before_codegen_backstop_unreachable() {
    for name in [
        "conf_missing_return_bilingual_span_no_artifact",
        "conf_missing_return_partial_if_else_rejected_no_artifact",
        "conf_missing_return_returning_while_rejected_no_artifact",
    ] {
        let c = case(name);
        negative(&c);
        let proj = Proj::new(c.src);
        let main = proj.main().to_string_lossy().into_owned();
        let out = proj.path().join("out").to_string_lossy().into_owned();
        let res = cli(&proj, &["compile", &main, "-o", &out, "--emit-ir"]);
        let text = rendered(&res);
        assert!(!res.status.success(), "{name}\n{text}");
        let gate_rejected = text.contains("code: TypeMismatch");
        assert!(
            gate_rejected && !text.contains("ImplicitReturnFallthrough"),
            "{name}\n{text}"
        );
    }
}

fn assert_check_ok(proj: &Proj) {
    let main = proj.main().to_string_lossy().into_owned();
    let res = cli(proj, &["check", &main]);
    let text = rendered(&res);
    assert!(res.status.success(), "check failed\n{text}");
    assert!(!text.contains("code: "), "unexpected code record\n{text}");
    assert!(!text.contains("Error:"), "unexpected error text\n{text}");
    assert!(!text.trim().is_empty(), "check produced no output");
}

fn assert_compile_outputs(proj: &Proj) {
    let main = proj.main().to_string_lossy().into_owned();
    let out = proj.path().join("out");
    let out_s = out.to_string_lossy().into_owned();
    let res = cli(
        proj,
        &["compile", &main, "-o", &out_s, "--emit-ir", "--object-only"],
    );
    let text = rendered(&res);
    assert!(res.status.success(), "compile failed\n{text}");
    let stdout = String::from_utf8_lossy(&res.stdout).into_owned();
    assert!(
        stdout.contains(&format!("Object file written to {out_s}")),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!("LLVM IR written to {out_s}.ll")),
        "{stdout}"
    );

    let nonempty = |p: &Path| {
        let m = p.symlink_metadata().expect("output exists");
        assert!(
            m.file_type().is_file() && m.len() > 0,
            "not a non-empty file: {}",
            p.display()
        );
    };
    nonempty(&out);
    #[cfg(target_os = "linux")]
    assert_eq!(
        &fs::read(&out).unwrap()[..4],
        &[0x7F, b'E', b'L', b'F'],
        "not ELF"
    );
    let ll = proj.path().join("out.ll");
    nonempty(&ll);
    assert!(
        fs::read_to_string(&ll).unwrap().contains("define "),
        "IR lacks define"
    );

    let expected: BTreeSet<String> = ["main.ldx", "dict", "dict/core_map.json", "out", "out.ll"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(entries(proj), expected, "unexpected extra files");
}

#[test]
fn conf_positive_let_assign_return() {
    let proj = Proj::new(
        "function main() -> I64 begin\n    let x: I64 = 42;\n    x = 7;\n    return x;\nend\n",
    );
    assert_check_ok(&proj);
    assert_compile_outputs(&proj);
}

#[test]
fn conf_positive_name_and_call() {
    let proj = Proj::new("function add(a: I64, b: I64) -> I64 begin\n    return a + b;\nend\n\nfunction main() -> I64 begin\n    return add(10, 20);\nend\n");
    assert_check_ok(&proj);
    assert_compile_outputs(&proj);
}

#[test]
fn conf_positive_missing_return_fixed() {
    assert_check_ok(&Proj::new(
        "function foo() -> I64 begin\n    let x = 1;\n    return x;\nend\n",
    ));
}

#[test]
fn conf_positive_unique_definitions() {
    assert_check_ok(&Proj::new(
        "function first() -> I64 begin\n    return 1;\nend\nfunction second() -> I64 begin\n    return 2;\nend\n",
    ));
}

#[allow(dead_code)]
enum Coverage {
    HereCli,
    ElsewhereCli(&'static str),
    NotCheckReachable(&'static str),
}

#[rustfmt::skip]
fn coverage(code: DiagnosticCode) -> Coverage {
    use {Coverage::*, DiagnosticCode as D};
    match code {
        D::TypeMismatch | D::UnknownName | D::UnknownFunction | D::DuplicateDefinition => HereCli,
        D::ParserUnsupportedFeature | D::UnknownType | D::UnknownEnumVariant | D::EnumTypeMismatch | D::DivisionByZero =>
            ElsewhereCli("tests/p0_hardening_*.rs, tests/type_checker_hardening.rs"),
        D::UnsafeBoundaryViolation => ElsewhereCli("tests/cpb2_diagnostic_boundary_matrix.rs"),
        D::FfiBoundaryViolation => ElsewhereCli("tests/cpb2_diagnostic_boundary_matrix.rs, tests/cpb2_ffi_span_propagation.rs"),
        D::CallableMetadataIntegrity => ElsewhereCli("tests/cpb2_callable_semantic_consumers.rs"),
        D::LayoutError => NotCheckReachable("no CLI fixture; owner decision"),
        D::IndexOutOfBounds => NotCheckReachable("no CLI fixture here; covered by src/semantic_gate.rs unit tests"),
        D::UseAfterMove | D::MoveFromMaybeMovedValue => ElsewhereCli("tests/m13_affine_stage1.rs"),
        D::PartialMoveNotSupported => ElsewhereCli("tests/m13_soundness_sweep.rs"),
        D::InoutArgumentNotLocal | D::InoutAliasConflict | D::MoveOutOfBorrowedParam => ElsewhereCli("tests/m13_pass_modes.rs"),
        D::TextCapacityInvalid | D::TextLiteralExceedsCapacity | D::TextCapacityExceeded => ElsewhereCli("tests/m13_owned_text.rs"),
        D::TextRangeOutOfBounds | D::TextScalarBoundary | D::TextInvalidByte => ElsewhereCli("tests/text_stage2.rs"),
        D::GenericTypeNotInferred | D::GenericInstanceLimit | D::GenericAffineCopy => ElsewhereCli("tests/generics_core.rs"),
        D::IoUnavailableOnTarget | D::IoCapabilityDenied => ElsewhereCli("tests/std_io_stage_b.rs"),
        D::AffineAcrossActorBoundary => ElsewhereCli("tests/actor_boundary.rs"),
        D::IntegerDivideByZero | D::ShiftCountNegative => ElsewhereCli("tests/lex_hf2_defined_semantics.rs, tests/diag_identity_freeze.rs"),
        D::ActorRuntimeFailed => ElsewhereCli("tests/aud_actor_runtime.rs, tests/diag_identity_freeze.rs"),
        D::StackExhausted => ElsewhereCli("tests/f09_full_stack.rs, tests/diag_identity_freeze.rs"),
        D::LiteralOutOfRange | D::InvalidCast => ElsewhereCli("tests/numeric_casts.rs, tests/diag_identity_freeze.rs"),
        D::PrivateItemAccess => ElsewhereCli("tests/lex_bc_p02_modules.rs, tests/diag_identity_freeze.rs"),
        D::NonExhaustiveMatch | D::UnreachableMatchArm => ElsewhereCli("tests/lex_stage2_card13_match.rs, tests/diag_identity_freeze.rs"),
        D::UnsupportedConstruct | D::RuntimeFailureUnavailableOnTarget => ElsewhereCli("tests/diag_identity_freeze.rs, tests/diag_span_coverage.rs"),
        D::ViewPositionForbidden => ElsewhereCli("tests/lex_p05_v1_read_array.rs, tests/diag_identity_freeze.rs"),
    }
}

#[test]
fn conf_census_every_diagnostic_code_is_classified() {
    use DiagnosticCode as D;
    #[rustfmt::skip]
    let all = [D::ParserUnsupportedFeature, D::UnknownName, D::UnknownFunction, D::UnknownType, D::UnknownEnumVariant, D::EnumTypeMismatch, D::TypeMismatch,
               D::UnsafeBoundaryViolation, D::FfiBoundaryViolation, D::LayoutError, D::DuplicateDefinition, D::DivisionByZero, D::CallableMetadataIntegrity, D::IndexOutOfBounds, D::UseAfterMove, D::MoveFromMaybeMovedValue];
    assert_eq!(
        all.iter().collect::<HashSet<_>>().len(),
        16,
        "variant list drifted"
    );
    let here: BTreeSet<String> = all
        .iter()
        .filter(|c| matches!(coverage(**c), Coverage::HereCli))
        .map(|c| format!("{c:?}"))
        .collect();
    let fixtures: BTreeSet<String> = cases().iter().map(|c| c.code.to_string()).collect();
    assert_eq!(here, fixtures, "HereCli set must equal fixture code set");
}
