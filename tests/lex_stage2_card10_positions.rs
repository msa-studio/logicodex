//! LEX-BC Stage 2 Card 10 split (b): root-relative file names and real positions.

use std::path::{Path, PathBuf};
use std::process::Command;

struct Project(PathBuf);

impl Project {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("ldx_card10b_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (file, source) in files {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("create project");
            std::fs::write(path, source).expect("write source");
        }
        Project(dir)
    }

    fn run(&self, command: &str) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .current_dir(&self.0)
            .env(
                "LOGICODEX_STD",
                Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
            )
            .env_remove("LOGICODEX_LANG")
            .env_remove("RUST_BACKTRACE")
            .args(["--lang", "en", command, "main.ldx"])
            .output()
            .expect("run logicodex");
        assert!(!output.status.success(), "expected a rejection");
        String::from_utf8_lossy(&output.stderr).into_owned()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const ROOT_IMPORTS_DEP: &str = "import dep;\nfunction main() -> I64 begin\n    return 0;\nend\n";

fn function(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\n    return 0;\nend\n")
}

fn codes(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|line| line.strip_prefix("code: "))
        .collect()
}

fn spans(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|line| line.strip_prefix("span: "))
        .collect()
}

/// `source` is rejected once, as the root file and as an imported module, at
/// `at` of the file that holds it.
fn rejected_at(name: &str, source: &str, code: &str, at: &str) {
    let root = Project::new(&format!("{name}_root"), &[("main.ldx", source)]);
    let imported = Project::new(
        &format!("{name}_imp"),
        &[("main.ldx", ROOT_IMPORTS_DEP), ("dep.ldx", source)],
    );
    for (file, project) in [("main.ldx", root), ("dep.ldx", imported)] {
        let text = project.run("check");
        assert_eq!(codes(&text), [code], "{file}: {text}");
        assert_eq!(spans(&text), [format!("{file}:{at}")], "{file}: {text}");
        assert!(!text.contains("Diagnostic {"), "{file}: {text}");
    }
}

#[test]
fn a_parse_error_names_its_file() {
    rejected_at("parse", &function("    let x = ;"), "LDX-0157", "2:13-2:14");
}

#[test]
fn a_nested_module_is_named_from_the_root_folder() {
    let project = Project::new(
        "nested",
        &[
            (
                "main.ldx",
                "import models.user;\nfunction main() -> I64 begin\n    return 0;\nend\n",
            ),
            ("models/user.ldx", &function("    print(zzz);")),
        ],
    );
    let text = project.run("check");
    assert_eq!(spans(&text), ["models/user.ldx:2:5-2:16"], "{text}");
}

#[test]
fn a_gate_error_in_an_imported_module_names_that_module() {
    let project = Project::new(
        "gate",
        &[
            ("main.ldx", ROOT_IMPORTS_DEP),
            ("dep.ldx", &function("    let x: Bool = 5;")),
        ],
    );
    let text = project.run("check");
    assert_eq!(codes(&text).len(), 1, "{text}");
    assert!(spans(&text)[0].starts_with("dep.ldx:2:"), "{text}");
}

#[test]
fn each_unsupported_module_item_has_its_own_line() {
    let project = Project::new(
        "module_items",
        &[
            ("main.ldx", ROOT_IMPORTS_DEP),
            (
                "dep.ldx",
                "extern \"C\" fn abs(x: I32) -> I32;\nextern \"C\" fn labs(x: I64) -> I64;\n",
            ),
        ],
    );
    let text = project.run("check");
    assert_eq!(codes(&text), ["LDX-0109", "LDX-0109"], "{text}");
    assert_eq!(
        spans(&text),
        ["dep.ldx:1:1-1:34", "dep.ldx:2:1-2:35"],
        "{text}"
    );
}

#[test]
fn match_over_str_is_at_its_arm() {
    let body = "    let x: STR = \"abc\";\n    match x begin\n        \"xyz\" => begin print(1); end,\n        _ => begin print(2); end\n    end";
    rejected_at("match_str", &function(body), "LDX-0119", "4:9-4:37");
}

#[test]
fn while_str_comparison_is_at_its_condition() {
    let body = "    let x: STR = \"abc\";\n    while x != \"q\" begin\n        break;\n    end";
    rejected_at("while_str", &function(body), "LDX-0118", "3:11-3:19");
}

#[test]
fn while_condition_type_is_at_its_condition() {
    let body = "    while 1 begin\n    end";
    rejected_at("while_type", &function(body), "LDX-0054", "2:11-2:12");
}

#[test]
fn a_for_bound_is_at_the_bound() {
    rejected_at(
        "for_bound",
        &function("    for i in 0..zz begin end"),
        "LDX-0122",
        "2:17-2:19",
    );
}

#[test]
fn a_missing_enum_variant_is_at_its_arm() {
    let source = "enum E begin A; B; end\nfunction main() -> I64 begin\n    let e: E = E::A;\n    match e begin\n        E::A => begin print(1); end,\n        E::Z => begin print(2); end,\n        _ => begin print(3); end\n    end\n    return 0;\nend\n";
    rejected_at("enum_arm", source, "LDX-0130", "6:9-6:36");
}

#[test]
fn a_rejected_call_is_the_only_error_after_a_copy_and_a_match() {
    let project = Project::new(
        "geo",
        &[
            (
                "main.ldx",
                "import geo;\nfunction main() -> I64 begin\n    let o = geo.zz(4);\n    let q = o;\n    match q begin\n        _ => begin print(1); end\n    end\n    return 0;\nend\n",
            ),
            (
                "geo.ldx",
                "public function a() -> I64 begin\n    return 1;\nend\n",
            ),
        ],
    );
    let text = project.run("check");
    assert_eq!(codes(&text), ["LDX-0125"], "{text}");
    assert_eq!(spans(&text), ["main.ldx:3:13-3:22"], "{text}");
}

#[test]
fn no_error_shows_an_empty_position() {
    let cases = [
        ("capacity", function("    let x: STR[0] = \"\";")),
        (
            "text_array",
            function("    let x: [STR[4]; 2] = [\"a\", \"b\"];"),
        ),
        ("if_type", function("    if 1 begin\n    end")),
        (
            "variant_twice",
            "enum E begin A; A; end\nfunction main() -> I64 begin\n    return 0;\nend\n"
                .to_string(),
        ),
        (
            "no_return",
            "function main() -> I64 begin\n    print(1);\nend\n".to_string(),
        ),
        (
            "loop_value",
            function("    loop begin\n        print(zz);\n    end"),
        ),
    ];
    for (name, source) in cases {
        let text = Project::new(name, &[("main.ldx", &source)]).run("check");
        assert!(!spans(&text).is_empty(), "{name}: {text}");
        assert!(!text.contains("0:0"), "{name}: {text}");
    }
}

#[test]
fn an_unknown_array_length_name_is_reported_once() {
    let body = "    let a: [I64; N] = [1];\n    let b: [I64; N] = [1];";
    let text = Project::new("array_n", &[("main.ldx", &function(body))]).run("check");
    assert_eq!(codes(&text), ["LDX-0122"], "{text}");
}

/// The `tokens` debug command keeps its output (baseline `tokens` lane).
#[test]
fn the_tokens_command_keeps_its_lexer_error_form() {
    let project = Project::new("tokens", &[("main.ldx", "@\n")]);
    assert_eq!(
        project.run("tokens"),
        "Error: unexpected character `@` at 1:1\n"
    );
}

/// An error inside a statement is reported there, not at an earlier statement.
#[test]
fn a_match_value_is_at_that_value() {
    let before = "    let x: I64 = 1;\n";
    let unknown = format!(
        "{before}    match zz begin 1 => begin print(1); end, _ => begin print(2); end end"
    );
    rejected_at("match_name", &function(&unknown), "LDX-0122", "3:11-3:13");
    for (name, line, at) in [
        (
            "match_none",
            "    match None begin Some(v) => begin print(1); end, None => begin print(2); end end",
            "main.ldx:3:11-3:15",
        ),
        ("print_none", "    print(None);", "main.ldx:3:5-3:17"),
    ] {
        let source = function(&format!("{before}{line}"));
        let text = Project::new(name, &[("main.ldx", &source)]).run("check");
        assert_eq!(codes(&text), ["LDX-0012"], "{text}");
        assert_eq!(spans(&text), [at], "{text}");
    }
}

/// Lowering renames an imported type; the position is found all the same.
#[test]
fn an_imported_type_error_has_a_position() {
    for (name, dep, at) in [
        (
            "recursive",
            "public struct N begin\n    n: N;\nend\n",
            "dep.ldx:1:8-3:4",
        ),
        (
            "forward",
            "public struct H begin\n    o: Option<Pt>;\nend\npublic struct Pt begin\n    x: I64;\nend\n",
            "dep.ldx:2:8-2:18",
        ),
    ] {
        let project = Project::new(name, &[("main.ldx", ROOT_IMPORTS_DEP), ("dep.ldx", dep)]);
        let text = project.run("check");
        assert_eq!(codes(&text), ["LDX-0132"], "{name}: {text}");
        assert_eq!(spans(&text), [at], "{name}: {text}");
    }
}

#[test]
fn an_actor_defined_twice_is_named_as_written() {
    let source = "actor w() begin\nend\nactor w() begin\nend\n";
    let text = Project::new("actor_twice", &[("main.ldx", source)]).run("check");
    assert_eq!(codes(&text), ["LDX-0060"], "{text}");
    assert_eq!(spans(&text), ["main.ldx:3:1-4:4"], "{text}");
    assert!(text.contains("Function 'w'"), "{text}");
}
