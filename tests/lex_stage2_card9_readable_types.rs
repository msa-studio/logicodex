//! LEX-BC Stage 2 Card 9 split (b): messages show types and names as the user
//! writes them (OD-LEX-BC-STAGE2-01 Card 9).
//!
//! Two outputs are exempt by owner decision and keep their bytes: the code
//! generator's enum developer trace (`src/codegen.rs`, Card 12) and the
//! imported-module lowering `Debug` dump (`src/driver.rs`, Card 10).

use std::path::PathBuf;
use std::process::Command;

const INTERNAL: &[&str] = &[
    "Primitive(",
    "StructLayoutId(",
    "OwnedText {",
    "TypeId(",
    "__ldx_mod_",
];

struct Project(PathBuf);

impl Project {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("ldx_card9b_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project");
        for (file, source) in files {
            std::fs::write(dir.join(file), source).expect("write source");
        }
        Project(dir)
    }

    /// stderr of a rejected `check`, in one language.
    fn rejected(&self, language: &str) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .current_dir(&self.0)
            .env(
                "LOGICODEX_STD",
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lib"),
            )
            .env_remove("LOGICODEX_LANG")
            .args(["--lang", language, "check", "main.ldx"])
            .output()
            .expect("run logicodex");
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(!output.status.success(), "accepted: {stderr}");
        stderr
    }

    /// Both languages say `en` / `ms`, with no internal name.
    fn says(&self, en: &str, ms: &str) {
        for (language, wanted) in [("en", en), ("ms", ms)] {
            let stderr = self.rejected(language);
            assert!(stderr.contains(wanted), "want {wanted:?} in {stderr}");
            for internal in INTERNAL {
                assert!(!stderr.contains(internal), "{internal} in {stderr}");
            }
        }
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn main_body(prelude: &str, body: &str) -> String {
    format!("{prelude}function main() -> I64 begin\n{body}    return 0;\nend\n")
}

const P: &str = "struct P begin\n    x: I64;\nend\n";

#[test]
fn primitives_are_shown_by_their_source_names() {
    let source = main_body("", "    let x: Bool = 5;\n");
    Project::new("primitive", &[("main.ldx", &source)])
        .says("expected Bool, got I64", "dijangka Bool, diterima I64");
}

#[test]
fn a_struct_is_shown_by_its_name() {
    let source = main_body(P, "    let p: P = P(1);\n    PAPAR p.y;\n");
    Project::new("struct", &[("main.ldx", &source)]).says(
        "Struct field `y` was not found on P",
        "Medan struct `y` tidak ditemui pada P",
    );
}

#[test]
fn owned_text_is_shown_as_str_with_its_capacity() {
    let source = main_body("", "    let s: STR[8] = \"a\";\n    let x: I64 = s;\n");
    Project::new("str", &[("main.ldx", &source)])
        .says("expected I64, got STR[8]", "dijangka I64, diterima STR[8]");
}

#[test]
fn option_is_shown_in_source_form() {
    let source = main_body(
        "",
        "    let o: Option<I64> = Some(1);\n    let x: I64 = o;\n",
    );
    Project::new("option", &[("main.ldx", &source)]).says(
        "expected I64, got Option<I64>",
        "dijangka I64, diterima Option<I64>",
    );
}

#[test]
fn result_is_shown_in_source_form() {
    let prelude = format!("{P}function f() -> Result<P, I64> begin\n    return Ok(P(1));\nend\n");
    let source = main_body(&prelude, "    let x: I64 = f();\n");
    Project::new("result", &[("main.ldx", &source)]).says(
        "expected I64, got Result<P, I64>",
        "dijangka I64, diterima Result<P, I64>",
    );
}

#[test]
fn arrays_and_pointers_are_shown_in_source_form() {
    let array = main_body("", "    let a: [I64; 2] = [1, 2];\n    let x: Bool = a;\n");
    Project::new("array", &[("main.ldx", &array)]).says(
        "expected Bool, got [I64; 2]",
        "dijangka Bool, diterima [I64; 2]",
    );
    let pointer = main_body(
        "function f(p: PTR<I64>) -> I64 begin\n    let x: Bool = p;\n    return 0;\nend\n",
        "",
    );
    Project::new("pointer", &[("main.ldx", &pointer)]).says(
        "expected Bool, got PTR<I64>",
        "dijangka Bool, diterima PTR<I64>",
    );
}

#[test]
fn an_imported_name_is_shown_dotted_in_the_root_module() {
    let geo = "public struct BIG begin\n    x: I64;\nend\n";
    let main = "import geo;\nlet b = geo.BIG(true);\n";
    Project::new("root_import", &[("geo.ldx", geo), ("main.ldx", main)]).says(
        "Function `geo.BIG` argument 1 type mismatch: expected I64, got Bool",
        "Jenis argumen fungsi `geo.BIG` tidak sepadan pada argumen 1: dijangka I64, diterima Bool",
    );
}

#[test]
fn an_imported_name_is_shown_dotted_inside_its_module() {
    let geo = "public struct BIG begin\n    x: I64;\nend\npublic function f() -> I64 begin\n    let b: BIG = BIG(1);\n    let n: I64 = b;\n    return n;\nend\n";
    let main = "import geo;\nPAPAR geo.f();\n";
    Project::new("in_import", &[("geo.ldx", geo), ("main.ldx", main)]).says(
        "expected I64, got geo.BIG",
        "dijangka I64, diterima geo.BIG",
    );
}

/// The dotted name must not become a needle that moves the position.
#[test]
fn a_dotted_name_does_not_move_the_position() {
    let color = "public enum Color begin\n    Red;\nend\n";
    let main = "import a;\nenum Color begin\n    Red;\nend\nlet col: Color = a.Color::Red;\n";
    let stderr = Project::new("span", &[("a.ldx", color), ("main.ldx", main)]).rejected("en");
    assert!(stderr.contains("span: main.ldx:5:1-"), "{stderr}");
}
