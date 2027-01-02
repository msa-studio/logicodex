//! LEX-BC Stage 2 Card 9 (OD-LEX-BC-STAGE2-02 sections 2 and 4): permanent
//! diagnostic codes and one English-default front.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Catalog keys that are not errors: headings, warnings, success lines, labels.
const NOT_ERRORS: &[&str] = &[
    "cli.hir_lowering_frame",
    "cli.capability_not_standard",
    "cli.llvm_ir_written",
    "cli.object_written",
    "cli.wasm_linkable_written",
    "cli.freestanding_object_written",
    "cli.wasm_written",
    "cli.wasm_triple",
    "cli.wasm_usage",
    "cli.executable_written",
    "cli.security_plan_written",
    "cli.freestanding_plan_written",
    "cli.check_succeeded",
    "cli.tool_list",
    "cli.tool_help_sort",
    "cli.tool_help_count",
    "cli.tool_help_tolerance",
    "cli.tool_help_bytes",
    "cli.self_check_succeeded",
    "cli.test_passed",
    "cli.test_failed",
    "cli.test_summary",
    "cli.timing_front",
    "cli.timing_code",
    "cli.timing_optimize",
    "cli.timing_link",
    "cli.timing_total",
    "cli.timing_failed",
    "cli.timing_profile",
    "cli.timing_optimized",
    "cli.timing_not_optimized",
    "cli.label_error",
    "cli.label_caused_by",
    "cli.label_note",
    "cli.label_developer_detail",
];

const TYPE_ERROR: &str = "function main() -> I64 begin\n    return true;\nend\n";
const LEX_ERROR: &str = "function main() -> I64 begin\n    let s = \"abc;\nend\n";
const PARSE_ERROR: &str = "function main( -> I64 begin\nend\n";
const OK_MAIN: &str = "function main() -> I64 begin\n    return 0;\nend\n";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn json(rel: &str) -> serde_json::Value {
    let text = std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

struct Project(PathBuf);

impl Project {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("ldx_card9_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project");
        for (file, source) in files {
            std::fs::write(dir.join(file), source).expect("write source");
        }
        Project(dir)
    }

    /// `env` is the value of `LOGICODEX_LANG`; `None` removes it.
    fn run(&self, env: Option<&str>, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_logicodex"));
        command
            .current_dir(&self.0)
            .env("LOGICODEX_STD", root().join("lib"))
            .env_remove("LOGICODEX_LANG")
            .env_remove("RUST_BACKTRACE")
            .args(args);
        if let Some(value) = env {
            command.env("LOGICODEX_LANG", value);
        }
        command.output().expect("run logicodex")
    }

    fn stderr(&self, args: &[&str]) -> String {
        String::from_utf8_lossy(&self.run(None, args).stderr).into_owned()
    }

    fn stdout(&self, args: &[&str]) -> String {
        String::from_utf8_lossy(&self.run(None, args).stdout).into_owned()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn codes(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.strip_prefix("code: "))
        .map(str::to_string)
        .collect()
}

fn is_code(text: &str) -> bool {
    text.strip_prefix("LDX-")
        .is_some_and(|digits| digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// Catalog `key -> (class, id)`.
fn catalog_ids() -> BTreeMap<String, (String, Option<String>)> {
    json("dict/messages.json")["messages"]
        .as_object()
        .expect("messages")
        .iter()
        .map(|(key, entry)| {
            (
                key.clone(),
                (
                    entry["class"].as_str().expect("class").to_string(),
                    entry["id"].as_str().map(str::to_string),
                ),
            )
        })
        .collect()
}

/// Every way the catalog can drift from the committed `code -> key` list.
fn drift(
    catalog: &BTreeMap<String, (String, Option<String>)>,
    committed: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    for (key, (class, id)) in catalog {
        match id {
            Some(id) => {
                if !is_code(id) {
                    found.push(format!("{key}: malformed {id}"));
                }
                if !seen.insert(id.clone()) {
                    found.push(format!("{id}: repeated"));
                }
                if NOT_ERRORS.contains(&key.as_str()) {
                    found.push(format!("{key}: not an error, has {id}"));
                }
                if committed.get(id) != Some(key) {
                    found.push(format!("{key}: {id} differs from the committed list"));
                }
            }
            None if class != "retired" && !NOT_ERRORS.contains(&key.as_str()) => {
                found.push(format!("{key}: missing a code"));
            }
            None => {}
        }
    }
    for (index, (id, key)) in committed.iter().enumerate() {
        if *id != format!("LDX-{:04}", index + 1) {
            found.push(format!("{id}: gap in the committed list"));
        }
        if catalog.get(key).and_then(|(_, id)| id.as_ref()) != Some(id) {
            found.push(format!("{id}: removed or changed ({key})"));
        }
    }
    found
}

fn committed() -> BTreeMap<String, String> {
    json("docs/governance/lex-bc-diagnostic-codes.json")["codes"]
        .as_object()
        .expect("codes")
        .iter()
        .map(|(id, key)| (id.clone(), key.as_str().expect("key").to_string()))
        .collect()
}

#[test]
fn error_entries_match_the_committed_code_list() {
    let found = drift(&catalog_ids(), &committed());
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn every_shown_code_is_in_the_committed_list() {
    let project = Project::new("listed", &[("main.ldx", TYPE_ERROR)]);
    let shown = codes(&project.stderr(&["check", "main.ldx"]));
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(is_code(&shown[0]), "{shown:?}");
    assert!(committed().contains_key(&shown[0]), "{shown:?}");
}

#[test]
fn freeze_check_rejects_missing_repeated_changed_and_removed() {
    let row = |id: Option<&str>| ("U".to_string(), id.map(str::to_string));
    let list: BTreeMap<String, String> = [("LDX-0001", "a.one"), ("LDX-0002", "a.two")]
        .map(|(i, k)| (i.into(), k.into()))
        .into();
    let catalog = |one: Option<&str>, two: Option<&str>| {
        BTreeMap::from([
            ("a.one".to_string(), row(one)),
            ("a.two".to_string(), row(two)),
        ])
    };
    assert!(drift(&catalog(Some("LDX-0001"), Some("LDX-0002")), &list).is_empty());
    for broken in [
        catalog(None, Some("LDX-0002")),
        catalog(Some("LDX-0001"), Some("LDX-0001")),
        catalog(Some("LDX-0001"), Some("LDX-0003")),
        BTreeMap::from([("a.one".to_string(), row(Some("LDX-0001")))]),
    ] {
        assert!(!drift(&broken, &list).is_empty(), "{broken:?}");
    }
}

#[test]
fn one_error_has_one_code_in_every_language() {
    let project = Project::new("same_code", &[("main.ldx", TYPE_ERROR)]);
    let found: Vec<Vec<String>> = ["en", "ms", "both"]
        .iter()
        .map(|lang| codes(&project.stderr(&["check", "main.ldx", "--lang", lang])))
        .collect();
    assert!(found[0].len() == 1 && is_code(&found[0][0]), "{found:?}");
    assert!(found.iter().all(|c| *c == found[0]), "{found:?}");
}

#[test]
fn two_unsupported_constructs_have_different_codes() {
    let value = Project::new(
        "decl_value",
        &[(
            "main.ldx",
            "struct P begin x: I64; end\nfunction main() -> I64 begin\n    let x = P;\n    return 0;\nend\n",
        )],
    );
    let equality = Project::new(
        "struct_eq",
        &[(
            "main.ldx",
            "struct P begin x: I64; end\nfunction main() -> I64 begin\n    let p: P = P(1);\n    let same: Bool = p == p;\n    return 0;\nend\n",
        )],
    );
    let a = codes(&value.stderr(&["check", "main.ldx"]));
    let b = codes(&equality.stderr(&["check", "main.ldx"]));
    assert!(a.len() == 1 && b.len() == 1, "{a:?} {b:?}");
    assert!(is_code(&a[0]) && is_code(&b[0]) && a != b, "{a:?} {b:?}");
}

#[test]
fn no_flag_is_english() {
    let project = Project::new("default", &[("main.ldx", TYPE_ERROR)]);
    let text = project.stderr(&["check", "main.ldx"]);
    assert!(text.starts_with("code: LDX-"), "{text}");
    assert!(text.contains("\nError: "), "{text}");
    assert!(!text.contains("Ralat"), "{text}");
}

#[test]
fn each_language_shows_only_its_own_words() {
    let project = Project::new("words", &[("main.ldx", TYPE_ERROR)]);
    let en = project.stderr(&["check", "main.ldx", "--lang", "en"]);
    let ms = project.stderr(&["check", "main.ldx", "--lang", "ms"]);
    let both = project.stderr(&["check", "main.ldx", "--lang", "both"]);
    assert!(en.contains("Error: ") && !en.contains("Ralat"), "{en}");
    assert!(ms.contains("Ralat: ") && !ms.contains("Error"), "{ms}");
    assert!(
        both.contains("Ralat: ") && both.contains(" / Error: "),
        "{both}"
    );
}

#[test]
fn environment_sets_the_default_language() {
    let project = Project::new("env", &[("main.ldx", TYPE_ERROR)]);
    for (value, args) in [
        ("ms", &["check", "main.ldx"][..]),
        ("both", &["check", "main.ldx"][..]),
    ] {
        let text = String::from_utf8_lossy(&project.run(Some(value), args).stderr).into_owned();
        assert!(text.contains("Ralat: "), "{value}: {text}");
        assert_eq!(text.contains("Error: "), value == "both", "{value}: {text}");
    }
}

#[test]
fn flag_wins_over_environment() {
    let project = Project::new("flag", &[("main.ldx", TYPE_ERROR)]);
    for value in ["ms", "xx"] {
        let out = project.run(Some(value), &["check", "main.ldx", "--lang", "en"]);
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(text.starts_with("code: LDX-"), "{value}: {text}");
        assert!(!text.contains("Ralat"), "{value}: {text}");
    }
}

#[test]
fn invalid_environment_value_is_an_error() {
    let project = Project::new("bad_env", &[("main.ldx", OK_MAIN)]);
    for value in ["xx", ""] {
        let out = project.run(Some(value), &["check", "main.ldx"]);
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "`{value}` accepted");
        assert!(out.stdout.is_empty(), "`{value}`");
        assert!(text.starts_with("Error: "), "{text}");
        assert!(
            text.contains(&format!("LOGICODEX_LANG has unknown value `{value}`")),
            "{text}"
        );
    }
}

#[test]
fn help_names_the_english_default_and_ignores_the_environment() {
    let project = Project::new("help", &[]);
    let plain = project.run(None, &["help", "check"]);
    let set = project.run(Some("xx"), &["help", "check"]);
    assert!(plain.status.success() && set.status.success());
    assert_eq!(plain.stdout, set.stdout);
    let text = String::from_utf8_lossy(&plain.stdout);
    assert!(
        text.contains(
            "Language of compiler diagnostics: ms, en or both (default: English) [default: en] [possible values: ms, en, both]"
        ),
        "{text}"
    );
}

#[test]
fn lexer_parser_and_cli_errors_follow_the_language() {
    let lex = Project::new("lex", &[("main.ldx", LEX_ERROR)]);
    let parse = Project::new("parse", &[("main.ldx", PARSE_ERROR)]);
    let ok = Project::new("cli", &[("main.ldx", OK_MAIN)]);
    let cycle = Project::new(
        "cycle",
        &[
            (
                "main.ldx",
                "import a;\nfunction main() -> I64 begin\n    return 0;\nend\n",
            ),
            ("a.ldx", "import main;\n"),
        ],
    );
    let missing = Project::new(
        "missing",
        &[(
            "main.ldx",
            "import zzz;\nfunction main() -> I64 begin\n    return 0;\nend\n",
        )],
    );
    let broken = Project::new(
        "broken",
        &[
            (
                "main.ldx",
                "import a;\nfunction main() -> I64 begin\n    return 0;\nend\n",
            ),
            ("a.ldx", LEX_ERROR),
        ],
    );
    let cases: [(&Project, &[&str]); 7] = [
        (&lex, &["check", "main.ldx"]),
        (&parse, &["check", "main.ldx"]),
        (&ok, &["check", "main.ldx", "--grant", "nope"]),
        (&ok, &["check", "absent.ldx"]),
        (&cycle, &["check", "main.ldx"]),
        (&missing, &["check", "main.ldx"]),
        (&broken, &["check", "main.ldx"]),
    ];
    for (project, args) in cases {
        let en = project.stderr(args);
        let ms = project.stderr(&[args, &["--lang", "ms"]].concat());
        // A source or loader error starts at `code:`; its message follows.
        let message = |text: &str| {
            text.lines()
                .find(|line| !line.starts_with("code: ") && !line.starts_with("span: "))
                .unwrap_or_default()
                .to_string()
        };
        assert!(message(&en).starts_with("Error: "), "{args:?}: {en}");
        assert!(
            !en.contains(" / ") && !en.contains("Ralat"),
            "{args:?}: {en}"
        );
        assert!(message(&ms).starts_with("Ralat: "), "{args:?}: {ms}");
        for english in [
            "Error",
            "failed",
            "expected",
            "unterminated",
            "Caused by",
            "not found",
        ] {
            assert!(!ms.contains(english), "{args:?}: `{english}` in {ms}");
        }
    }
}

#[test]
fn success_and_test_runner_lines_follow_the_language() {
    let project = Project::new(
        "success",
        &[
            ("main.ldx", OK_MAIN),
            (
                "enum.ldx",
                "enum C begin\n    Red;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n",
            ),
            ("t.ldx", "test function a() -> I64 begin return 0; end\n"),
        ],
    );
    assert_eq!(
        project.stdout(&["check", "main.ldx"]),
        "main.ldx: semantic validation succeeded\n"
    );
    let ms = project.stdout(&["check", "main.ldx", "--lang", "ms"]);
    assert!(
        ms.starts_with("main.ldx: ") && !ms.contains("succeeded"),
        "{ms}"
    );

    let built = project.run(
        None,
        &["compile", "enum.ldx", "--object-only", "--lang", "ms"],
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&built.stdout),
        String::from_utf8_lossy(&built.stderr)
    );
    assert!(built.status.success(), "{text}");
    // One Malay success line and nothing else.
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(!text.contains("written"), "{text}");

    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        assert_eq!(
            project.stdout(&["test", "t.ldx"]),
            "PASS a\n1 tests: 1 passed, 0 failed\n"
        );
        let ms = project.stdout(&["test", "t.ldx", "--lang", "ms"]);
        assert!(!ms.contains("PASS") && !ms.contains("passed"), "{ms}");
    }
}

#[test]
fn imported_module_error_is_printed_once_under_a_selected_heading() {
    let project = Project::new(
        "dump",
        &[
            (
                "main.ldx",
                "import a;\nfunction main() -> I64 begin\n    return a.f();\nend\n",
            ),
            (
                "a.ldx",
                "public function f() -> I64 begin\n    return nope;\nend\n",
            ),
        ],
    );
    for (lang, heading, message) in [
        (
            "en",
            "Error: The program has errors:",
            "Error: Name 'nope' was not found",
        ),
        (
            "ms",
            "Ralat: Program ini mempunyai ralat:",
            "Ralat: Nama 'nope' tidak ditemui",
        ),
        (
            "both",
            "Error: Program ini mempunyai ralat: / The program has errors:",
            "Ralat: Nama 'nope' tidak ditemui / Error: Name 'nope' was not found",
        ),
    ] {
        assert_eq!(
            project.stderr(&["check", "main.ldx", "--lang", lang]),
            format!("{heading}\ncode: LDX-0122\nspan: a.ldx:2:5-2:17\n{message}\n"),
            "{lang}"
        );
    }
}

#[test]
fn both_mode_lexical_error_bytes_are_unchanged() {
    let project = Project::new("lex_both", &[("main.ldx", LEX_ERROR)]);
    assert_eq!(
        project.stderr(&["check", "main.ldx", "--lang", "both"]),
        "code: LDX-0155\nspan: main.ldx:2:13-2:14\nError: literal string tidak ditutup pada 2:13 / unterminated string literal at 2:13\n"
    );
}
