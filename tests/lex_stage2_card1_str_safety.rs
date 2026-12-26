//! Stage 2 card 1: reject operations that cannot observe primitive STR bytes.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("ldx_stage2_card1_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project directory");
        Self { dir }
    }

    fn file(&self, name: &str, source: &str) -> PathBuf {
        let path = self.dir.join(name);
        std::fs::write(&path, source).expect("write source");
        path
    }

    fn check_lang(&self, root: &Path, lang: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .args(["check", "--lang", lang])
            .arg(root)
            .output()
            .expect("run logicodex check")
    }

    fn check(&self, root: &Path) -> Output {
        self.check_lang(root, "en")
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn text(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&ldx::categories(&String::from_utf8_lossy(&output.stderr)));
    text
}

fn assert_rejected(project: &Project, root: &Path, expected_message: &str) {
    let output = project.check(root);
    let rendered = text(&output);
    assert!(!output.status.success(), "expected rejection\n{rendered}");
    assert!(
        rendered.contains("code: UnsupportedConstruct"),
        "{rendered}"
    );
    assert!(
        rendered.contains(expected_message),
        "expected {expected_message}\n{rendered}"
    );
    assert!(
        !rendered.contains("0:0"),
        "diagnostic lost its real position\n{rendered}"
    );
}

#[test]
fn primitive_str_print_is_rejected_at_the_use() {
    let project = Project::new("root_print");
    let root = project.file(
        "main.ldx",
        "function main() -> I64 begin\n    let x: STR = \"hello\";\n    print(x);\n    return 0;\nend\n",
    );
    assert_rejected(
        &project,
        &root,
        "cannot inspect primitive STR text; write a fixed-size STR[N] such as STR[16] instead",
    );
}

#[test]
fn primitive_str_equality_is_rejected_but_empty_literal_remains_valid() {
    let project = Project::new("equality");
    let bad = project.file(
        "bad.ldx",
        "function main() -> I64 begin\n    let x: STR = \"abc\";\n    let same: Bool = x == \"xyz\";\n    if same begin return 1; end\n    return 0;\nend\n",
    );
    assert_rejected(
        &project,
        &bad,
        "cannot inspect primitive STR text; write a fixed-size STR[N] such as STR[16] instead",
    );

    let good = project.file(
        "good.ldx",
        "function main() -> I64 begin\n    let x: STR = \"abc\";\n    let same: Bool = x == \"\";\n    if same begin return 1; end\n    return 0;\nend\n",
    );
    let output = project.check(&good);
    assert!(
        output.status.success(),
        "empty comparison rejected\n{}",
        text(&output)
    );
}

#[test]
fn primitive_str_literal_equality_is_rejected() {
    let project = Project::new("literal_equality");
    let root = project.file(
        "main.ldx",
        "function main() -> I64 begin\n    let same: Bool = \"abc\" == \"xyz\";\n    if same begin return 1; end\n    return 0;\nend\n",
    );
    assert_rejected(
        &project,
        &root,
        "cannot inspect primitive STR text; write a fixed-size STR[N] such as STR[16] instead",
    );
}

fn assert_rejected_lang(project: &Project, root: &Path, lang: &str, expected_message: &str) {
    let output = project.check_lang(root, lang);
    let rendered = text(&output);
    assert!(!output.status.success(), "expected rejection\n{rendered}");
    assert!(
        rendered.contains(expected_message),
        "expected {expected_message}\n{rendered}"
    );
    assert!(
        !rendered.contains("0:0"),
        "diagnostic lost its real position\n{rendered}"
    );
}

#[test]
fn root_malay_str_print_equality_and_match_are_rejected() {
    let project = Project::new("root_ms_cases");
    let print = project.file(
        "print.ldx",
        "FUNGSI main() -> I64 MULA\n    BINA x: STR = \"hello\";\n    PAPAR(x);\n    PULANG 0;\nTAMAT\n",
    );
    assert_rejected_lang(
        &project,
        &print,
        "ms",
        "tidak boleh memeriksa teks STR primitif",
    );

    let equality = project.file(
        "equality.ldx",
        "FUNGSI main() -> I64 MULA\n    BINA x: STR = \"abc\";\n    PAPAR(x == \"xyz\");\n    PULANG 0;\nTAMAT\n",
    );
    assert_rejected_lang(
        &project,
        &equality,
        "ms",
        "tidak boleh memeriksa teks STR primitif",
    );
}

#[test]
fn imported_english_str_equality_and_match_are_rejected() {
    let project = Project::new("imported_en_cases");
    project.file(
        "lib.ldx",
        "public function equality() -> I64 begin\n    let x: STR = \"abc\";\n    let same: Bool = x == \"xyz\";\n    if same begin return 1; end\n    return 0;\nend\npublic function matching() -> I64 begin\n    let x: STR = \"abc\";\n    match x begin\n        \"xyz\" => begin return 1; end,\n        _ => begin return 0; end\n    end\nend\n",
    );
    let root = project.file(
        "main.ldx",
        "import lib;\nfunction main() -> I64 begin\n    return lib.equality() + lib.matching();\nend\n",
    );
    let output = project.check(&root);
    let rendered = text(&output);
    assert!(!output.status.success(), "expected rejection\n{rendered}");
    for expected in [
        "`==` cannot inspect primitive STR text",
        "`match` cannot compare a STR value with \"xyz\"",
    ] {
        assert_eq!(
            rendered.matches(expected).count(),
            1,
            "{expected}\n{rendered}"
        );
    }
}

#[test]
fn imported_malay_str_equality_is_rejected() {
    let project = Project::new("imported_ms_equality");
    project.file(
        "lib.ldx",
        "AWAM FUNGSI bad() -> I64 MULA\n    BINA x: STR = \"abc\";\n    BINA same: BOOL = x == \"xyz\";\n    JIKA same MULA PULANG 1; TAMAT\n    PULANG 0;\nTAMAT\n",
    );
    let root = project.file(
        "main.ldx",
        "IMPORT lib;\nFUNGSI main() -> I64 MULA\n    PULANG lib.bad();\nTAMAT\n",
    );
    assert_rejected_lang(
        &project,
        &root,
        "ms",
        "tidak boleh memeriksa teks STR primitif",
    );
}

#[test]
fn imported_module_str_print_is_rejected_in_malay_module() {
    let project = Project::new("imported_print_ms");
    project.file(
        "lib.ldx",
        "AWAM FUNGSI bad() -> I64 MULA\n    BINA x: STR = \"hello\";\n    PAPAR(x);\n    PULANG 0;\nTAMAT\n",
    );
    let root = project.file(
        "main.ldx",
        "IMPORT lib;\nFUNGSI main() -> I64 MULA\n    PULANG lib.bad();\nTAMAT\n",
    );
    let output = project.check_lang(&root, "ms");
    let rendered = text(&output);
    assert!(
        !output.status.success(),
        "expected Malay rejection\n{rendered}"
    );
    assert!(
        rendered.contains("tidak boleh memeriksa teks STR primitif"),
        "{rendered}"
    );
    assert!(
        !rendered.contains("0:0"),
        "diagnostic lost its real position\n{rendered}"
    );
}

#[test]
fn primitive_str_match_is_rejected_in_imported_malay_module() {
    let project = Project::new("imported_match_ms");
    project.file(
        "lib.ldx",
        "AWAM FUNGSI bad() -> I64 MULA\n    BINA x: STR = \"abc\";\n    MATCH x MULA\n        \"xyz\" => MULA PULANG 1; TAMAT,\n        _ => MULA PULANG 0; TAMAT\n    TAMAT\nTAMAT\n",
    );
    let root = project.file(
        "main.ldx",
        "IMPORT lib;\nFUNGSI main() -> I64 MULA\n    PULANG lib.bad();\nTAMAT\n",
    );
    let output = project.check_lang(&root, "ms");
    let rendered = text(&output);
    assert!(
        !output.status.success(),
        "expected Malay rejection\n{rendered}"
    );
    assert!(
        rendered.contains("`match` tidak boleh membandingkan nilai STR dengan \"xyz\""),
        "{rendered}"
    );
}

#[test]
fn primitive_str_equality_not_equal_is_rejected() {
    let project = Project::new("not_equal");
    let root = project.file(
        "main.ldx",
        "function main() -> I64 begin\n    let x: STR = \"abc\";\n    let different: Bool = x != \"xyz\";\n    if different begin return 1; end\n    return 0;\nend\n",
    );
    assert_rejected(
        &project,
        &root,
        "cannot inspect primitive STR text; write a fixed-size STR[N] such as STR[16] instead",
    );
}

#[test]
fn imported_module_fixed_str_program_still_checks_in_malay() {
    let project = Project::new("accepted_ms");
    project.file(
        "lib.ldx",
        "AWAM FUNGSI text() -> STR[8] MULA\n    PULANG \"world\";\nTAMAT\n",
    );
    let root = project.file(
        "main.ldx",
        "IMPORT lib;\nFUNGSI main() -> I64 MULA\n    BINA x: STR[8] = \"hello\";\n    PAPAR(\"literal\");\n    PAPAR(x);\n    PAPAR(lib.text());\n    PULANG 0;\nTAMAT\n",
    );
    let output = project.check_lang(&root, "ms");
    assert!(
        output.status.success(),
        "fixed Malay text regression\n{}",
        text(&output)
    );
}

#[test]
fn imported_module_str_print_is_rejected_in_the_module() {
    let project = Project::new("imported_print");
    project.file(
        "lib.ldx",
        "public function bad() -> I64 begin\n    let x: STR = \"hello\";\n    print(x);\n    return 0;\nend\n",
    );
    let root = project.file(
        "main.ldx",
        "import lib;\nfunction main() -> I64 begin\n    return lib.bad();\nend\n",
    );
    assert_rejected(
        &project,
        &root,
        "cannot inspect primitive STR text; write a fixed-size STR[N] such as STR[16] instead",
    );
}

#[test]
fn primitive_str_match_is_rejected_at_the_pattern_comparison() {
    let project = Project::new("match");
    let root = project.file(
        "main.ldx",
        "function main() -> I64 begin\n    let x: STR = \"abc\";\n    match x begin\n        \"xyz\" => begin return 1; end,\n        _ => begin return 0; end\n    end\nend\n",
    );
    // The position is added with DF-7 (card 10); the message names the arm.
    let output = project.check(&root);
    let rendered = text(&output);
    assert!(!output.status.success(), "expected rejection\n{rendered}");
    assert_eq!(
        rendered
            .matches("`match` cannot compare a STR value with \"xyz\"")
            .count(),
        1,
        "{rendered}"
    );
}

#[test]
fn fixed_text_and_literals_remain_printable() {
    let project = Project::new("accepted");
    let root = project.file(
        "main.ldx",
        "const N: STR = \"hello\";\nfunction text() -> STR[8] begin\n    return \"world\";\nend\nfunction main() -> I64 begin\n    let x: STR[8] = \"hello\";\n    print(\"literal\");\n    print(x);\n    print(N);\n    print(text());\n    let same: Bool = x == \"abc\";\n    if same begin return 1; end\n    return 0;\nend\n",
    );
    let output = project.check(&root);
    assert!(
        output.status.success(),
        "fixed text regression\n{}",
        text(&output)
    );
}
