//! LEX-BC Stage 2 Card 4 leftovers: `C` is a name; `let` cannot bind a constructor.

use std::path::PathBuf;
use std::process::{Command, Output};

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_card4_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create project");
    dir
}

fn compile(dir: &std::path::Path, source: &str, extra: &[&str]) -> Output {
    let root = dir.join("main.ldx");
    std::fs::write(&root, source).expect("write source");
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", root.to_str().unwrap()])
        .args(extra)
        .output()
        .expect("compile project")
}

fn run(dir: &std::path::Path, output: Output) -> String {
    assert!(
        output.status.success(),
        "compile failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run project");
    assert!(run.status.success(), "run failed");
    String::from_utf8_lossy(&run.stdout).into_owned()
}

const ENUM_C: &str = "enum C begin X; Y; end\n";
const USE_C: &str = "let v: C = C::Y;\nmatch v begin\n    C::X => begin print 1; end,\n    C::Y => begin print 2; end\nend\n";

#[test]
fn enum_named_c_works_in_the_root_file() {
    let dir = project("root_c");
    let output = compile(&dir, &format!("{ENUM_C}{USE_C}"), &[]);
    assert_eq!(run(&dir, output), "2\n");
}

#[test]
fn enum_named_c_works_in_an_imported_module() {
    let dir = project("module_c");
    std::fs::write(
        dir.join("ops.ldx"),
        format!("{ENUM_C}public function pick() -> I64 begin\n{USE_C}return 3;\nend\n"),
    )
    .expect("write module");
    let output = compile(&dir, "import ops;\nprint ops.pick();\n", &[]);
    assert_eq!(run(&dir, output), "2\n3\n");
}

#[test]
fn old_dictionary_defining_c_interop_still_loads_and_frees_c() {
    let dir = project("old_dict");
    let dict = dir.join("old.json");
    std::fs::write(
        &dict,
        r#"{"tokens":{"C_INTEROP":{"expert":"C","primary_ms":"C_LUAR","aliases":["C_LEGACY"]}}}"#,
    )
    .expect("write dictionary");
    let output = compile(
        &dir,
        &format!("{ENUM_C}{USE_C}"),
        &["--dict", dict.to_str().unwrap()],
    );
    assert_eq!(run(&dir, output), "2\n");
}

#[test]
fn let_cannot_bind_an_option_constructor_name() {
    let dir = project("let_ctor");
    for name in ["ADA", "TIADA", "Some", "None"] {
        let output = compile(&dir, &format!("let {name}: I64 = 1;\n"), &[]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "`let {name}` was accepted");
        assert!(
            stderr.contains("so it cannot be a name"),
            "`let {name}`:\n{stderr}"
        );
    }
}

#[test]
fn constructor_names_stay_valid_as_enum_variants() {
    let dir = project("variant_ada");
    let source = "enum E begin ADA; TIADA; end\nlet v: E = E::ADA;\nmatch v begin\n    E::ADA => begin print 1; end,\n    E::TIADA => begin print 0; end\nend\n";
    let output = compile(&dir, source, &[]);
    assert_eq!(run(&dir, output), "1\n");
}
