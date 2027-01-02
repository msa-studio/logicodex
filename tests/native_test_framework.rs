//! PR-23 native test framework (TF-1): `test function`, `logicodex test`.
//! Amendments A23-1 (contract), A23-2 (HIR / execution), A23-3 (reserved names).

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use logicodex::hir::{HirItem, LoweredModule, LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::Parser;
use logicodex::types::TypeRegistry;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_logicodex")
}

fn std_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("lib")
}

struct Tmp {
    dir: PathBuf,
}

impl Tmp {
    fn new(name: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let uniq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("ldx_tf1_{name}_{}_{}", std::process::id(), uniq));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        Tmp { dir }
    }

    fn file(&self, rel: &str, src: &str) -> PathBuf {
        let path = self.dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("mkdir parent");
        }
        std::fs::write(&path, src).expect("write");
        path
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

struct Ran {
    code: Option<i32>,
    stdout: String,
    text: String,
}

fn logicodex(args: &[&str], file: &Path) -> Ran {
    let output = Command::new(bin())
        .env("LOGICODEX_STD", std_root())
        .args(args)
        .arg(file)
        .output()
        .expect("spawn logicodex");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let mut text = stdout.clone();
    text.push_str(&ldx::categories(&String::from_utf8_lossy(&output.stderr)));
    Ran {
        code: output.status.code(),
        stdout,
        text,
    }
}

fn run_test_cmd(src: &str) -> Ran {
    let tmp = Tmp::new("t");
    let file = tmp.file("t.ldx", src);
    logicodex(&["test"], &file)
}

fn lines_with(text: &str, prefix: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with(prefix))
        .map(str::to_string)
        .collect()
}

fn lower(source: &str) -> Result<LoweredModule, String> {
    let lexicon = Lexicon::embedded().expect("lexicon");
    let tokens = Lexer::new(source, &lexicon)
        .tokenize()
        .map_err(|e| format!("{e}"))?;
    let program = Parser::new(tokens).parse().map_err(|e| format!("{e}"))?;
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut context = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    context
        .lower_program_with_metadata(program)
        .map_err(|diags| format!("{diags:?}"))
}

// 1. pass / fail / 256 -------------------------------------------------------

#[test]
fn passing_test_reports_pass_and_exits_zero() {
    let ran = run_test_cmd("test function passes() -> I64 begin return 0; end\n");
    assert_eq!(ran.code, Some(0), "{}", ran.text);
    assert_eq!(ran.stdout, "PASS passes\n1 tests: 1 passed, 0 failed\n");
}

#[test]
fn failing_tests_report_fail_and_exit_one_including_256() {
    for (name, value) in [("one", 1), ("wraps", 256)] {
        let ran = run_test_cmd(&format!(
            "test function {name}() -> I64 begin return {value}; end\n"
        ));
        assert_eq!(ran.code, Some(1), "{name}: {}", ran.text);
        assert_eq!(
            ran.stdout,
            format!("FAIL {name}\n1 tests: 0 passed, 1 failed\n")
        );
    }
}

// 2. mixed file ----------------------------------------------------------------

#[test]
fn mixed_file_reports_each_test_in_source_order_then_summary() {
    let ran = run_test_cmd(
        "test function alpha() -> I64 begin return 0; end\n\
         test function b() -> I64 begin return 7; end\n\
         test function gamma() -> I64 begin return 0; end\n",
    );
    assert_eq!(ran.code, Some(1), "{}", ran.text);
    assert_eq!(
        ran.stdout,
        "PASS alpha\nFAIL b\nPASS gamma\n3 tests: 2 passed, 1 failed\n"
    );
}

#[test]
fn runtime_failure_is_fail_and_remaining_tests_still_run() {
    // Index out of bounds ends the test process with status 70, not 1.
    let ran = run_test_cmd(
        "test function oob() -> I64 begin\n\
             let a: [I64; 2] = [1, 2];\n\
             let i: I64 = 5;\n\
             return a[i];\n\
         end\n\
         test function fine() -> I64 begin return 0; end\n",
    );
    assert_eq!(ran.code, Some(1), "{}", ran.text);
    assert_eq!(
        ran.stdout,
        "FAIL oob\nPASS fine\n2 tests: 1 passed, 1 failed\n"
    );
    assert!(ran.text.contains("logicodex-rt:1001"), "{}", ran.text);
    assert!(ran.text.contains("status 70"), "{}", ran.text);
}

#[test]
fn signal_termination_is_fail_with_128_plus_signal_and_remaining_tests_run() {
    // No page is mapped at this address, so the access ends with signal 11.
    let ran = run_test_cmd(
        r#"test function boom() -> I64 begin
            HARDWARE register: I64 = ADDRESS 4096;
            HW_ZONE begin register = 5; end
            return 0;
        end
        test function fine() -> I64 begin return 0; end
"#,
    );
    assert_eq!(ran.code, Some(1), "{}", ran.text);
    assert_eq!(
        ran.stdout,
        "FAIL boom\nPASS fine\n2 tests: 1 passed, 1 failed\n"
    );
    assert!(ran.text.contains("status 139"), "{}", ran.text);
}

#[test]
fn a_full_stack_is_fail_with_status_70_and_remaining_tests_run() {
    // The live frame changes and is read after the recursive call, so LLVM
    // cannot turn this into a loop.
    let ran = run_test_cmd(
        r#"function down(n: I64) -> I64 begin
            let frame: [I64; 1] = [0];
            frame[0] = down(n + 1) + 1;
            print(frame[0]);
            return frame[0];
        end
        test function boom() -> I64 begin return down(0); end
        test function fine() -> I64 begin return 0; end
"#,
    );
    assert_eq!(ran.code, Some(1), "{}", ran.text);
    assert_eq!(
        ran.stdout,
        "FAIL boom\nPASS fine\n2 tests: 1 passed, 1 failed\n"
    );
    assert!(ran.text.contains("logicodex-rt:1009"), "{}", ran.text);
    assert!(ran.text.contains("status 70"), "{}", ran.text);
}

// 3. core.assert convention ----------------------------------------------------

#[test]
fn core_assert_convention_passes_and_mismatch_fails() {
    let ran = run_test_cmd(
        "import core.assert;\n\
         test function adds() -> I64 begin\n\
             return core.assert.is_false(core.assert.eq_i64(1 + 1, 2));\n\
         end\n\
         test function mismatch() -> I64 begin\n\
             return core.assert.is_false(core.assert.eq_i64(1 + 1, 3));\n\
         end\n",
    );
    assert_eq!(ran.code, Some(1), "{}", ran.text);
    assert_eq!(
        lines_with(&ran.text, "PASS "),
        vec!["PASS adds"],
        "{}",
        ran.text
    );
    assert_eq!(
        lines_with(&ran.text, "FAIL "),
        vec!["FAIL mismatch"],
        "{}",
        ran.text
    );
}

// 4. rejections ------------------------------------------------------------------

#[test]
fn test_command_rejects_root_main_with_new_catalog_key() {
    let ran = run_test_cmd(
        "function main() -> I64 begin return 0; end\n\
         test function t() -> I64 begin return 0; end\n",
    );
    assert_eq!(ran.code, Some(1), "{}", ran.text);
    assert!(ran.text.contains("logicodex test"), "{}", ran.text);
    assert!(!ran.text.contains("PASS "), "{}", ran.text);
}

#[test]
fn top_level_statement_is_rejected() {
    let ran = run_test_cmd("print(1);\ntest function t() -> I64 begin return 0; end\n");
    assert_eq!(ran.code, Some(1), "{}", ran.text);
    assert!(!ran.text.contains("PASS "), "{}", ran.text);
}

#[test]
fn wrong_signatures_and_public_are_parse_errors() {
    for src in [
        "test function t(x: I64) -> I64 begin return 0; end\n",
        "test function t() -> I32 begin return 0; end\n",
        "test function t() begin return 0; end\n",
        "public test function t() -> I64 begin return 0; end\n",
    ] {
        let tmp = Tmp::new("sig");
        let file = tmp.file("t.ldx", src);
        let ran = logicodex(&["check"], &file);
        assert_eq!(ran.code, Some(1), "{src}: {}", ran.text);
    }
}

#[test]
fn calling_a_test_function_is_unknown_function() {
    let tmp = Tmp::new("call");
    let file = tmp.file(
        "t.ldx",
        "test function t() -> I64 begin return 0; end\n\
         function other() -> I64 begin return t(); end\n",
    );
    let ran = logicodex(&["check"], &file);
    assert_eq!(ran.code, Some(1), "{}", ran.text);
    assert!(ran.text.to_lowercase().contains("unknown"), "{}", ran.text);
}

#[test]
fn test_name_colliding_with_function_is_duplicate_definition() {
    let tmp = Tmp::new("dup");
    let file = tmp.file(
        "t.ldx",
        "function t() -> I64 begin return 0; end\n\
         test function t() -> I64 begin return 0; end\n",
    );
    let ran = logicodex(&["check"], &file);
    assert_eq!(ran.code, Some(1), "{}", ran.text);
    assert!(
        ran.text.contains("'t' is defined more than once"),
        "{}",
        ran.text
    );
}

#[test]
fn duplicate_test_names_are_duplicate_definition() {
    let ran = run_test_cmd(
        "test function t() -> I64 begin return 0; end\n\
         test function t() -> I64 begin return 0; end\n",
    );
    assert_eq!(ran.code, Some(1), "{}", ran.text);
    assert!(
        ran.text.contains("'t' is defined more than once"),
        "{}",
        ran.text
    );
}

// A23-3 reserved names -----------------------------------------------------------

#[test]
fn user_written_reserved_test_names_are_rejected() {
    for src in [
        "function __ldx_test_1() -> I64 begin return 0; end\n",
        "test function __ldx_test_1() -> I64 begin return 0; end\n",
        "function f() -> I64 begin let __ldx_test_1: I64 = 1; return __ldx_test_1; end\n",
    ] {
        let tmp = Tmp::new("reserved");
        let file = tmp.file("t.ldx", src);
        let ran = logicodex(&["check"], &file);
        assert_eq!(ran.code, Some(1), "{src}: {}", ran.text);
        assert!(ran.text.contains("__ldx_"), "{src}: {}", ran.text);
    }
}

fn parse(source: &str) -> logicodex::ast::Program {
    let lexicon = Lexicon::embedded().expect("lexicon");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
    Parser::new(tokens).parse().expect("parse")
}

const ROOT_WITH_TEST: &str = "test function t() -> I64 begin return 0; end\n";
const USER_RESERVED: &str = "public function __ldx_test_1() -> I64 begin return 0; end\n";

fn context<'a>(symbols: &'a mut SymbolTable, types: &'a mut TypeRegistry) -> LoweringContext<'a> {
    LoweringContext {
        symbols,
        types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    }
}

fn rejected_as_reserved<T: std::fmt::Debug>(result: Result<T, Vec<logicodex::span::Diagnostic>>) {
    let diagnostics = result.expect_err("user-origin `__ldx_test_1` must be rejected");
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message_en().contains("__ldx_test_1")),
        "{diagnostics:?}"
    );
}

#[test]
fn imported_user_reserved_name_is_rejected_whatever_the_lowering_order() {
    // Imported module lowered after the root (shared context): the generated
    // token of the root's `__ldx_test_1` must not exempt the user spelling.
    let (mut symbols, mut types) = (SymbolTable::default(), TypeRegistry::new());
    let mut ctx = context(&mut symbols, &mut types);
    ctx.lower_program_with_metadata(parse(ROOT_WITH_TEST))
        .expect("root with a generated test callable lowers");
    rejected_as_reserved(ctx.lower_module_program("helper", parse(USER_RESERVED)));

    // Imported module lowered before the root (the loader's real order).
    let (mut symbols, mut types) = (SymbolTable::default(), TypeRegistry::new());
    let mut ctx = context(&mut symbols, &mut types);
    rejected_as_reserved(ctx.lower_module_program("helper", parse(USER_RESERVED)));
    let mut ctx = context(&mut symbols, &mut types);
    ctx.lower_program_with_metadata(parse(ROOT_WITH_TEST))
        .expect("the generated callable is still exempt by provenance");
}

#[test]
fn imported_module_defining_reserved_test_name_fails_check_end_to_end() {
    let tmp = Tmp::new("impres");
    tmp.file("helper.ldx", USER_RESERVED);
    let root = tmp.file("t.ldx", &format!("import helper;\n{ROOT_WITH_TEST}"));
    let ran = logicodex(&["check"], &root);
    assert_eq!(ran.code, Some(1), "{}", ran.text);
    assert!(ran.text.contains("__ldx_test_1"), "{}", ran.text);
}

// 5. check / compile ----------------------------------------------------------

#[test]
fn check_accepts_tests_and_main_together_and_compile_builds_main() {
    let tmp = Tmp::new("mixed");
    let file = tmp.file(
        "m.ldx",
        "function main() -> I64 begin return 3; end\n\
         test function t() -> I64 begin return 0; end\n",
    );
    assert_eq!(logicodex(&["check"], &file).code, Some(0));
    let out = tmp.dir.join("m.out");
    let ran = logicodex(&["compile", "-o", out.to_str().unwrap()], &file);
    assert_eq!(ran.code, Some(0), "{}", ran.text);
    let status = Command::new(&out).status().expect("run main");
    assert_eq!(status.code(), Some(3));
}

#[test]
fn compile_rejects_test_only_file_pointing_to_logicodex_test_but_check_passes() {
    let tmp = Tmp::new("only");
    let file = tmp.file("o.ldx", "test function t() -> I64 begin return 0; end\n");
    assert_eq!(logicodex(&["check"], &file).code, Some(0));
    let ran = logicodex(&["compile", "--object-only"], &file);
    assert_eq!(ran.code, Some(1), "{}", ran.text);
    assert!(ran.text.contains("logicodex test"), "{}", ran.text);
}

// 6. imports -------------------------------------------------------------------

#[test]
fn imported_tests_are_dropped_and_helpers_are_usable() {
    let tmp = Tmp::new("imp");
    tmp.file(
        "helper.ldx",
        "public function two() -> I64 begin return 2; end\n\
         test function imported_failing() -> I64 begin return 1; end\n",
    );
    let root = tmp.file(
        "t.ldx",
        "import helper;\n\
         test function uses_helper() -> I64 begin\n\
             if helper.two() == 2 begin return 0; end\n\
             return 1;\n\
         end\n",
    );
    let ran = logicodex(&["test"], &root);
    assert_eq!(ran.code, Some(0), "{}", ran.text);
    assert_eq!(
        ran.stdout,
        "PASS uses_helper\n1 tests: 1 passed, 0 failed\n"
    );
    assert!(!ran.text.contains("imported_failing"), "{}", ran.text);
}

// 7. spellings / metadata -------------------------------------------------------

#[test]
fn test_spellings_lower_to_identical_hir() {
    let body = "uji_name() -> I64 begin return 0; end";
    let lowered: Vec<LoweredModule> = ["test", "TEST", "UJI"]
        .iter()
        .map(|kw| lower(&format!("{kw:<4} function {body}\n")).expect("lower"))
        .collect();
    assert_eq!(lowered[0], lowered[1]);
    assert_eq!(lowered[0], lowered[2]);
}

#[test]
fn lowering_emits_private_synthesized_functions_and_ordered_root_metadata() {
    let lowered = lower(
        "test function first() -> I64 begin return 0; end\n\
         function helper() -> I64 begin return 0; end\n\
         test function second() -> I64 begin return 0; end\n",
    )
    .expect("lower");
    let names: Vec<&str> = lowered
        .module
        .items
        .iter()
        .filter_map(|item| match &item.node {
            HirItem::Function(f) => Some(f.name.as_str()),
            _ => None,
        })
        .collect();
    assert!(names.contains(&"__ldx_test_1") && names.contains(&"__ldx_test_2"));
    assert!(!names.contains(&"first") && !names.contains(&"second"));
    let sources: Vec<&str> = lowered
        .tests
        .iter()
        .map(|t| t.source_name.as_str())
        .collect();
    assert_eq!(sources, vec!["first", "second"]);
    assert!(lowered.tests.iter().all(|t| t.root_module));
    for record in &lowered.tests {
        assert!(lowered.callable_signatures[&record.synthesized_callable]
            .name
            .starts_with("__ldx_test_"));
    }
}

#[test]
fn test_record_span_covers_the_whole_declaration_through_closing_end() {
    let lowered = lower(
        "test function first() -> I64 begin\n    return 0;\nend\n\
         test function second() -> I64 begin return 1; end\n",
    )
    .expect("lower");
    let spans: Vec<(u32, u32, u32, u32)> = lowered
        .tests
        .iter()
        .map(|t| {
            let s = t.source_span;
            (s.start_line, s.start_col, s.end_line, s.end_col)
        })
        .collect();
    // `test` keyword through the end of the closing `end` token.
    assert_eq!(spans, vec![(1, 1, 3, 4), (4, 1, 4, 50)]);
}

// 8. grants ------------------------------------------------------------------------

const READ_TEST: &str = "function code(r: Result<I64, IoError>) -> I64 begin\n\
    match r begin\n\
        Ok(n) => begin return n; end,\n\
        Err(e) => begin return 100; end\n\
    end\n\
end\n\
test function reads() -> I64 begin\n\
    let buf: STR[16] = \"\";\n\
    let r: I64 = code(file_read_text(\"@DIR@/missing.txt\", buf));\n\
    return 0;\n\
end\n";

#[test]
fn io_without_grant_is_denied_and_with_grant_runs() {
    let tmp = Tmp::new("grant");
    let src = READ_TEST.replace("@DIR@", tmp.dir.to_str().unwrap());
    let file = tmp.file("t.ldx", &src);
    let denied = logicodex(&["test"], &file);
    assert_eq!(denied.code, Some(1), "{}", denied.text);
    assert!(
        denied.text.contains("IoCapabilityDenied"),
        "{}",
        denied.text
    );
    assert!(!denied.text.contains("PASS "), "{}", denied.text);
    let granted = logicodex(&["test", "--grant", "storage.read"], &file);
    assert_eq!(granted.code, Some(0), "{}", granted.text);
    assert_eq!(granted.stdout, "PASS reads\n1 tests: 1 passed, 0 failed\n");
}

#[test]
fn manifest_storage_read_grant_runs_file_read_test_without_grant_flag() {
    let tmp = Tmp::new("manifest");
    tmp.file("logicodex.toml", "[capabilities]\nstorage_read = true\n");
    let data = tmp.file("hello.txt", "hello");
    let src = format!(
        "function code(r: Result<I64, IoError>) -> I64 begin\n\
             match r begin\n\
                 Ok(n) => begin return n; end,\n\
                 Err(e) => begin return 100; end\n\
             end\n\
         end\n\
         test function reads_granted_file() -> I64 begin\n\
             let buf: STR[16] = \"\";\n\
             let r: I64 = code(file_read_text(\"{}\", buf));\n\
             if r != 5 begin return 1; end\n\
             return 0;\n\
         end\n",
        data.display()
    );
    let file = tmp.file("t.ldx", &src);
    // No `--grant`: the grant comes only from the manifest through `io_gate_for`.
    let ran = logicodex(&["test"], &file);
    assert_eq!(ran.code, Some(0), "{}", ran.text);
    assert_eq!(
        ran.stdout,
        "PASS reads_granted_file\n1 tests: 1 passed, 0 failed\n"
    );

    // The same file without the manifest is denied (the manifest is the grant).
    std::fs::remove_file(tmp.dir.join("logicodex.toml")).expect("remove manifest");
    let denied = logicodex(&["test"], &file);
    assert_eq!(denied.code, Some(1), "{}", denied.text);
    assert!(
        denied.text.contains("IoCapabilityDenied"),
        "{}",
        denied.text
    );
}

// 9. run ---------------------------------------------------------------------------

#[test]
fn run_subcommand_is_rejected() {
    let tmp = Tmp::new("run");
    let file = tmp.file("t.ldx", "test function t() -> I64 begin return 0; end\n");
    let ran = logicodex(&["run"], &file);
    assert_ne!(ran.code, Some(0), "{}", ran.text);
}

// 10. targets ----------------------------------------------------------------------

#[test]
fn non_hosted_targets_are_rejected() {
    let tmp = Tmp::new("target");
    let file = tmp.file("t.ldx", "test function t() -> I64 begin return 0; end\n");
    for target in ["freestanding", "wasm"] {
        let ran = logicodex(&["test", "--target", target], &file);
        assert_eq!(ran.code, Some(1), "{target}: {}", ran.text);
        assert!(!ran.text.contains("PASS "), "{target}: {}", ran.text);
    }
}

#[test]
fn top_level_const_is_allowed_in_a_test_file() {
    let ran = run_test_cmd(
        "const N: I64 = 3;\n\
         test function t() -> I64 begin return N - 3; end\n",
    );
    assert_eq!(ran.code, Some(0), "{}", ran.text);
    assert!(ran.stdout.contains("PASS t"), "{}", ran.text);
}
