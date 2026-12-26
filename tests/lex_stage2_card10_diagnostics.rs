//! LEX-BC Stage 2 Card 10 (OD-LEX-BC-STAGE2-02 section 3): lower layers carry
//! code, fields and position only; errors show a file name and a real position.

use std::path::{Path, PathBuf};
use std::process::Command;

use logicodex::messages::{self, LANG_EN, LANG_MS};

const LANGS: [&str; 3] = ["en", "ms", "both"];

struct Project(PathBuf);

impl Project {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("ldx_card10_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project");
        for (file, source) in files {
            std::fs::write(dir.join(file), source).expect("write source");
        }
        Project(dir)
    }

    fn check(&self, lang: &str) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .current_dir(&self.0)
            .env(
                "LOGICODEX_STD",
                Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
            )
            .env_remove("LOGICODEX_LANG")
            .env_remove("RUST_BACKTRACE")
            .args(["check", "main.ldx", "--lang", lang])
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

/// The same broken source as the root file and as an imported module.
fn root_and_imported(name: &str, source: &str) -> [(&'static str, Project); 2] {
    let root = Project::new(&format!("{name}_root"), &[("main.ldx", source)]);
    let imported = Project::new(
        &format!("{name}_imp"),
        &[
            (
                "main.ldx",
                "import dep;\nfunction main() -> I64 begin\n    return 0;\nend\n",
            ),
            ("dep.ldx", source),
        ],
    );
    [("main.ldx", root), ("dep.ldx", imported)]
}

/// The message lines `lang` must show for one catalog key.
fn message(key: &str, fields: &[(&str, &str)], lang: &str) -> String {
    let text = |language: &str| {
        let fields: Vec<(&str, String)> = fields
            .iter()
            .map(|(name, value)| (*name, value.to_string()))
            .collect();
        messages::render_language(key, language, &fields)
    };
    match lang {
        "en" => format!("Error: {}", text(LANG_EN)),
        "ms" => format!("Ralat: {}", text(LANG_MS)),
        _ => format!("Error: {} / {}", text(LANG_MS), text(LANG_EN)),
    }
}

/// `code:`, `span:` (checked from the line number on) and the message.
fn assert_block(text: &str, code: &str, position: &str, message: &str, context: &str) {
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{context}: {text}");
    assert_eq!(lines[0], format!("code: {code}"), "{context}: {text}");
    assert!(lines[1].starts_with("span: "), "{context}: {text}");
    assert!(
        lines[1].ends_with(&format!(":{position}")),
        "{context}: {text}"
    );
    assert_eq!(lines[2], message, "{context}: {text}");
}

fn source_error(name: &str, body: &str, code: &str, at: &str, key: &str, fields: &[(&str, &str)]) {
    let source = format!("function main() -> I64 begin\n{body}\n    return 0;\nend\n");
    for (file, project) in root_and_imported(name, &source) {
        for lang in LANGS {
            let text = project.check(lang);
            assert_block(
                &text,
                code,
                at,
                &message(key, fields, lang),
                &format!("{file} {lang}"),
            );
        }
    }
}

#[test]
fn str_type_is_shown_as_str() {
    let source = "function main() -> I64 begin\n    let x: STR = 5;\n    return 0;\nend\n";
    for (file, project) in root_and_imported("str_name", source) {
        for lang in LANGS {
            let text = project.check(lang);
            assert!(text.contains("STR"), "{file} {lang}: {text}");
            assert!(!text.contains("String"), "{file} {lang}: {text}");
        }
    }
}

#[test]
fn ldx_0139_has_no_internal_name() {
    let key = "layout.struct_layout_not_cached";
    assert_eq!(messages::catalog().code(key), Some("LDX-0139"));
    for language in [LANG_EN, LANG_MS] {
        let text = messages::render_language(key, language, &[("id", "7".to_string())]);
        assert!(!text.contains("StructLayoutId"), "{text}");
        assert!(!text.contains("intern_struct"), "{text}");
        assert!(text.contains('7'), "{text}");
    }
}

#[test]
fn unexpected_token_has_code_position_and_one_language() {
    source_error(
        "unexpected_token",
        "    let x = ;",
        "LDX-0157",
        "2:13-2:14",
        "parser.unexpected_token",
        &[("found", ";"), ("line", "2"), ("column", "13")],
    );
}

#[test]
fn unfinished_text_has_code_position_and_one_language() {
    source_error(
        "unterminated",
        "    let s = \"abc;",
        "LDX-0155",
        "2:13-2:14",
        "lexer.unterminated_string",
        &[("line", "2"), ("column", "13")],
    );
}

#[test]
fn unknown_character_has_code_position_and_one_language() {
    source_error(
        "unknown_char",
        "    let x = 1 @",
        "LDX-0153",
        "2:15-2:16",
        "lexer.unexpected_character",
        &[("ch", "@"), ("line", "2"), ("column", "15")],
    );
}

/// The expected phrase is catalog data and a raw line break is named.
#[test]
fn expected_phrase_and_line_break_are_catalog_labels() {
    let source = "function main() -> I64 begin\n    let x\n    return 0;\nend\n";
    let label = |id: &str, language: &str| {
        messages::catalog()
            .label(id, language)
            .unwrap_or_else(|| panic!("label {id} lacks {language}"))
            .to_string()
    };
    for (file, project) in root_and_imported("line_break", source) {
        for lang in LANGS {
            let text = project.check(lang);
            let one = |language: &str| {
                let found = label("end_of_line", language);
                let fields = [
                    ("expected", "expected_assign_after_variable_name".to_string()),
                    ("found", found),
                    ("line", "2".to_string()),
                    ("column", "10".to_string()),
                ];
                messages::render_language("parser.expected_token", language, &fields)
            };
            let expected = match lang {
                "en" => format!("Error: {}", one(LANG_EN)),
                "ms" => format!("Ralat: {}", one(LANG_MS)),
                _ => format!("Error: {} / {}", one(LANG_MS), one(LANG_EN)),
            };
            assert_block(
                &text,
                "LDX-0156",
                "2:10-2:11",
                &expected,
                &format!("{file} {lang}"),
            );
        }
    }
    assert_eq!(label("end_of_line", LANG_EN), "end of line");
}

#[test]
fn missing_module_shows_code_and_import_position() {
    let project = Project::new(
        "missing",
        &[(
            "main.ldx",
            "import nope;\nfunction main() -> I64 begin\n    return 0;\nend\n",
        )],
    );
    let nested = Project::new(
        "missing_nested",
        &[
            (
                "main.ldx",
                "import dep;\nfunction main() -> I64 begin\n    return 0;\nend\n",
            ),
            ("dep.ldx", "\nimport nope;\n"),
        ],
    );
    for (project, position) in [(&project, ":1:1-"), (&nested, ":2:1-")] {
        for lang in LANGS {
            let text = project.check(lang);
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!(lines.len(), 3, "{lang}: {text}");
            assert_eq!(lines[0], "code: LDX-0197", "{text}");
            assert!(lines[1].contains(position), "{lang}: {text}");
            assert!(lines[2].contains("`nope`"), "{lang}: {text}");
        }
    }
}

#[test]
fn import_cycle_shows_code_position_and_the_root_file_name() {
    let project = Project::new(
        "cycle",
        &[
            (
                "main.ldx",
                "import a;\nfunction main() -> I64 begin\n    return 0;\nend\n",
            ),
            ("a.ldx", "import b;\n"),
            ("b.ldx", "import a;\n"),
        ],
    );
    for lang in LANGS {
        let text = project.check(lang);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{lang}: {text}");
        assert_eq!(lines[0], "code: LDX-0198", "{text}");
        assert!(lines[1].contains(":1:1-"), "{lang}: {text}");
        assert!(
            lines[2].contains("main.ldx -> a -> b -> a"),
            "{lang}: {text}"
        );
    }
}

/// `Debug` and `Display` of the lower-layer errors carry data, not catalog text.
#[test]
fn parse_and_lex_errors_display_data_only() {
    let error = logicodex::parser::ParseError::Unexpected {
        found: ";".to_string(),
        line: 2,
        column: 13,
    };
    let lex = logicodex::lexer::LexError::UnterminatedString { line: 2, column: 13 };
    for text in [error.to_string(), lex.to_string()] {
        assert!(!text.contains("unterminated string literal"), "{text}");
        assert!(!text.contains("unexpected token"), "{text}");
        assert!(text.contains("13"), "{text}");
    }
}
