//! NR-3 / A19-1 (PR-19, NR-2 M2): canonical English catalog, separate language
//! templates, message classes, classification evidence and NR-3 scans.
//!
//! No Malay text appears in this file: expected Malay output lives in fixture data
//! under `tests/fixtures/nr3_m2/`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use logicodex::messages::{self, Catalog, MessageClass, ICE_HEADER_ID, LANG_EN, LANG_MS};

const PR19_FILES: &[&str] = &[
    "src/main.rs",
    "src/hir.rs",
    "src/parser.rs",
    "src/lexer.rs",
    "src/ffi.rs",
    "src/layout.rs",
    "src/codegen.rs",
    "src/semantic/registry.rs",
];

const KEY_PREFIXES: &[&str] = &[
    "hir.",
    "ffi.",
    "layout.",
    "registry.",
    "lexer.",
    "parser.",
    "cli.",
    "codegen.",
];

const MACROS: &[&str] = &[
    "anyhow!(",
    "bail!(",
    ".context(",
    ".with_context(",
    "panic!(",
    ".expect(",
    "unreachable!(",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

fn json(rel: &str) -> serde_json::Value {
    serde_json::from_str(&read(rel)).unwrap_or_else(|e| panic!("parse {rel}: {e}"))
}

fn embedded() -> Catalog {
    Catalog::parse(&read("dict/messages.json"), &read("dict/lang/ms.json"))
        .expect("embedded catalog validates")
}

// ---------------------------------------------------------------------------
// Source scanning helpers
// ---------------------------------------------------------------------------

/// Return source with `#[cfg(test)]` items removed, including items after them.
fn production_code_source(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut masked = chars.clone();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '/' && chars.get(i + 1) == Some(&'/') {
            let start = i;
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            for c in &mut masked[start..i] {
                *c = ' ';
            }
        } else if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
            let start = i;
            let mut depth = 1;
            i += 2;
            while i < chars.len() && depth > 0 {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            for c in &mut masked[start..i] {
                if *c != '\n' {
                    *c = ' ';
                }
            }
        } else if chars[i] == '"' {
            let quote = chars[i];
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' {
                    i += 2;
                } else if chars[i] == quote {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            for c in &mut masked[start..i] {
                if *c != '\n' {
                    *c = ' ';
                }
            }
        } else {
            i += 1;
        }
    }

    let mut removed = vec![false; chars.len()];
    let mut i = 0;
    while i < masked.len() {
        if masked[i] != '#' {
            i += 1;
            continue;
        }
        let attr_start = i;
        i += 1;
        while i < masked.len() && masked[i].is_whitespace() {
            i += 1;
        }
        if masked.get(i) != Some(&'[') {
            continue;
        }
        i += 1;
        let mut depth = 1;
        while i < masked.len() && depth > 0 {
            if masked[i] == '[' {
                depth += 1;
            }
            if masked[i] == ']' {
                depth -= 1;
            }
            i += 1;
        }
        if depth != 0 {
            break;
        }
        let normalized: String = masked[attr_start..i]
            .iter()
            .filter(|c| !c.is_whitespace())
            .collect();
        if normalized != "#[cfg(test)]" {
            continue;
        }

        let mut item_start = i;
        loop {
            while item_start < masked.len() && masked[item_start].is_whitespace() {
                item_start += 1;
            }
            if masked.get(item_start) != Some(&'#') {
                break;
            }
            let mut attr_end = item_start + 1;
            while attr_end < masked.len() && masked[attr_end].is_whitespace() {
                attr_end += 1;
            }
            if masked.get(attr_end) != Some(&'[') {
                break;
            }
            attr_end += 1;
            let mut attr_depth = 1;
            while attr_end < masked.len() && attr_depth > 0 {
                if masked[attr_end] == '[' {
                    attr_depth += 1;
                }
                if masked[attr_end] == ']' {
                    attr_depth -= 1;
                }
                attr_end += 1;
            }
            item_start = attr_end;
        }
        let mut j = item_start;
        let mut parens: usize = 0;
        let mut brackets: usize = 0;
        let item_end = loop {
            if j >= masked.len() {
                break masked.len();
            }
            match masked[j] {
                '(' => parens += 1,
                ')' => parens = parens.saturating_sub(1),
                '[' => brackets += 1,
                ']' => brackets = brackets.saturating_sub(1),
                ';' if parens == 0 && brackets == 0 => break j + 1,
                '{' if parens == 0 && brackets == 0 => {
                    let mut braces = 1;
                    j += 1;
                    while j < masked.len() && braces > 0 {
                        if masked[j] == '{' {
                            braces += 1;
                        }
                        if masked[j] == '}' {
                            braces -= 1;
                        }
                        j += 1;
                    }
                    break j;
                }
                _ => {}
            }
            j += 1;
        };
        for flag in &mut removed[attr_start..item_end] {
            *flag = true;
        }
        i = item_end;
    }

    chars
        .into_iter()
        .enumerate()
        .filter_map(|(i, c)| (!removed[i]).then_some(c))
        .collect()
}

fn production_code(rel: &str) -> String {
    production_code_source(&read(rel))
}

/// `code` with `//` comments and block comments blanked, line structure kept.
fn strip_comments(code: &str) -> String {
    let bytes: Vec<char> = code.chars().collect();
    let mut out = String::with_capacity(code.len());
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == '"' {
            out.push(c);
            i += 1;
            while i < bytes.len() && bytes[i] != '"' {
                if bytes[i] == '\\' && i + 1 < bytes.len() {
                    out.push(bytes[i]);
                    i += 1;
                }
                out.push(bytes[i]);
                i += 1;
            }
            if i < bytes.len() {
                out.push('"');
                i += 1;
            }
        } else if c == '/' && bytes.get(i + 1) == Some(&'/') {
            while i < bytes.len() && bytes[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && bytes.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == '*' && bytes[i + 1] == '/') {
                if bytes[i] == '\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i += 2;
        } else if c == '\'' {
            // char literal such as '"' or '\n'; a lifetime has no closing quote.
            let plain = bytes.get(i + 2) == Some(&'\'');
            let escaped = bytes.get(i + 1) == Some(&'\\') && bytes.get(i + 3) == Some(&'\'');
            if plain {
                i += 3;
            } else if escaped {
                i += 4;
            } else {
                out.push(c);
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// `(line, content)` of every string literal in comment-stripped `code`.
fn string_literals(code: &str) -> Vec<(usize, String)> {
    let chars: Vec<char> = code.chars().collect();
    let mut found = Vec::new();
    let mut line = 1;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\n' => {
                line += 1;
                i += 1;
            }
            '"' => {
                let start_line = line;
                let mut text = String::new();
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                    }
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    text.push(chars[i]);
                    i += 1;
                }
                i += 1;
                found.push((start_line, text));
            }
            _ => i += 1,
        }
    }
    found
}

fn is_catalog_key_shape(text: &str) -> bool {
    KEY_PREFIXES.iter().any(|prefix| text.starts_with(prefix))
        && text.len() > 3
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.')
}

fn malay_words() -> BTreeSet<String> {
    read("tests/fixtures/nr3_m2/malay_words.txt")
        .lines()
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn contains_word(text: &str, words: &BTreeSet<String>) -> Option<String> {
    let lower = text.to_lowercase();
    for token in lower.split(|c: char| !c.is_alphanumeric()) {
        if words.contains(token) {
            return Some(token.to_string());
        }
    }
    None
}

// ---------------------------------------------------------------------------
// 1. Catalog schema and validation
// ---------------------------------------------------------------------------

#[test]
fn canonical_catalog_is_schema_2_english_only_with_params_and_class() {
    let canon = json("dict/messages.json");
    assert_eq!(canon["schema_version"], 2);
    let messages = canon["messages"].as_object().expect("messages object");
    assert!(!messages.is_empty());
    for (key, entry) in messages {
        let entry = entry.as_object().unwrap_or_else(|| panic!("{key}: entry"));
        let keys: BTreeSet<&str> = entry.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            BTreeSet::from(["class", "en", "params"]),
            "{key}: canonical entry holds only en, params and class"
        );
        assert!(
            matches!(entry["class"].as_str(), Some("U") | Some("R")),
            "{key}: class"
        );
        let en = entry["en"].as_str().expect("en text");
        let declared: BTreeSet<String> = entry["params"]
            .as_array()
            .expect("params")
            .iter()
            .map(|p| p.as_str().expect("param name").to_string())
            .collect();
        assert_eq!(
            messages::placeholders(en).expect("placeholders"),
            declared,
            "{key}: params match the English placeholders"
        );
    }
}

#[test]
fn malay_template_file_is_complete_consistent_and_never_a_copy() {
    let canon = json("dict/messages.json");
    let ms = json("dict/lang/ms.json");
    assert_eq!(ms["schema_version"], 1);
    assert_eq!(ms["language"], LANG_MS);
    let canon_messages = canon["messages"].as_object().expect("canonical");
    let ms_messages = ms["messages"].as_object().expect("ms messages");
    let canon_keys: BTreeSet<&String> = canon_messages.keys().collect();
    let ms_keys: BTreeSet<&String> = ms_messages.keys().collect();
    assert_eq!(canon_keys, ms_keys, "ms.json keys equal canonical keys");
    for (key, text) in ms_messages {
        let text = text.as_str().expect("template text");
        let en = canon_messages[key]["en"].as_str().expect("en");
        assert_ne!(text, en, "{key}: ms must not copy en");
        assert_eq!(
            messages::placeholders(text).expect("ms placeholders"),
            messages::placeholders(en).expect("en placeholders"),
            "{key}: placeholder drift"
        );
    }
    // The embedded copy used by the compiler passes the same validation.
    let catalog = messages::catalog();
    for key in catalog.ids() {
        assert!(messages::template(key, LANG_MS).is_some(), "{key}: ms");
        assert!(messages::template(key, LANG_EN).is_some(), "{key}: en");
    }
}

const CANON_OK: &str =
    r#"{"schema_version":2,"messages":{"t.x":{"en":"b {n}","params":["n"],"class":"U"}}}"#;
const MS_OK: &str = r#"{"schema_version":1,"language":"ms","messages":{"t.x":"a {n}"}}"#;

#[test]
fn validator_accepts_a_consistent_pair() {
    Catalog::parse(CANON_OK, MS_OK).expect("consistent pair");
}

#[test]
fn validator_rejects_missing_malay_template() {
    let ms = r#"{"schema_version":1,"language":"ms","messages":{}}"#;
    let error = Catalog::parse(CANON_OK, ms).err().expect("rejected");
    assert!(error.contains("no `ms` template"), "{error}");
}

#[test]
fn validator_rejects_extra_key_in_language_file() {
    let ms = r#"{"schema_version":1,"language":"ms","messages":{"t.x":"a {n}","t.extra":"c"}}"#;
    let error = Catalog::parse(CANON_OK, ms).err().expect("rejected");
    assert!(error.contains("unknown key `t.extra`"), "{error}");
}

#[test]
fn validator_rejects_placeholder_mismatch() {
    let ms = r#"{"schema_version":1,"language":"ms","messages":{"t.x":"a {other}"}}"#;
    let error = Catalog::parse(CANON_OK, ms).err().expect("rejected");
    assert!(error.contains("placeholder drift"), "{error}");
    let canon =
        r#"{"schema_version":2,"messages":{"t.x":{"en":"b {n}","params":["m"],"class":"U"}}}"#;
    let error = Catalog::parse(canon, MS_OK).err().expect("rejected");
    assert!(error.contains("`params` do not match"), "{error}");
}

#[test]
fn validator_rejects_ms_equal_to_en() {
    let ms = r#"{"schema_version":1,"language":"ms","messages":{"t.x":"b {n}"}}"#;
    let error = Catalog::parse(CANON_OK, ms).err().expect("rejected");
    assert!(error.contains("copies the English text"), "{error}");
}

#[test]
fn validator_rejects_unknown_class_and_wrong_schema() {
    let canon =
        r#"{"schema_version":2,"messages":{"t.x":{"en":"b {n}","params":["n"],"class":"I"}}}"#;
    let error = Catalog::parse(canon, MS_OK).err().expect("rejected");
    assert!(error.contains("unknown class"), "{error}");
    let canon = r#"{"schema_version":1,"messages":{}}"#;
    let error = Catalog::parse(canon, MS_OK).err().expect("rejected");
    assert!(error.contains("schema_version"), "{error}");
}

#[test]
fn third_language_fixture_renders_without_code_change() {
    let dir = std::env::temp_dir().join(format!("ldx_nr3_lang_{}", std::process::id()));
    fs::create_dir_all(dir.join("dict/lang")).expect("mkdir");
    let canon = embedded();
    let key = "cli.unknown_grant_capability";
    let entry = canon.entry(key).expect("key");
    assert_eq!(entry.params, vec!["capability".to_string()]);
    let fixture = format!(
        r#"{{"schema_version":1,"language":"xx","messages":{{"{key}":"XX {{capability}}"}}}}"#
    );
    fs::write(dir.join("dict/lang/xx.json"), fixture).expect("write xx");
    let loaded = fs::read_to_string(dir.join("dict/lang/xx.json")).expect("read xx");
    let catalog = embedded().with_language(&loaded).expect("xx validates");
    let fields = [("capability", "c1".to_string())];
    assert_eq!(catalog.render_language(key, "xx", &fields), "XX c1");
    assert_eq!(
        catalog.render_language(key, LANG_MS, &fields),
        messages::render_language(key, LANG_MS, &fields),
        "adding a language leaves the others unchanged"
    );
    let _ = fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// 2. One test per class
// ---------------------------------------------------------------------------

fn run_cli(args: &[&str]) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(args)
        .output()
        .expect("spawn logicodex");
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    (output.status.code().unwrap_or(-1), text)
}

fn temp_source(name: &str, source: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_nr3_{name}_{}", std::process::id()));
    fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    path
}

#[test]
fn class_u_renders_malay_then_english() {
    let id = "cli.unknown_grant_capability";
    assert_eq!(
        messages::catalog().entry(id).expect("entry").class,
        MessageClass::U
    );
    let fields = [("capability", "zz".to_string())];
    let (ms, en) = messages::render(id, &fields);
    assert_ne!(ms, en);
    assert!(en.starts_with("unknown capability `zz`"), "{en}");
    assert_eq!(messages::render_pair(id, &fields), format!("{ms} / {en}"));

    let path = temp_source(
        "class_u",
        "function main() -> I64 begin\n    return 0;\nend\n",
    );
    let (code, out) = run_cli(&["check", path.to_str().unwrap(), "--grant", "zz"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(out, format!("Error: {ms} / {en}\n"));
    assert!(
        !out.contains(&messages::render(ICE_HEADER_ID, &[]).1),
        "a user error is not an internal compiler error"
    );
}

#[test]
fn class_i_renders_bilingual_header_then_english_detail() {
    let (ms_header, en_header) = messages::render(ICE_HEADER_ID, &[]);
    assert_ne!(ms_header, en_header);
    let error = anyhow::anyhow!("invariant detail").context("wrapped context");
    assert!(!messages::is_catalog_failure(&error));
    let rendered = messages::render_internal_error(&error);
    let lines: Vec<&str> = rendered.lines().collect();
    assert_eq!(lines[0], ms_header);
    assert_eq!(lines[1], en_header);
    assert!(
        lines[2].starts_with("detail (developer, English): wrapped context"),
        "{rendered}"
    );
    assert!(rendered.contains("invariant detail"));
    // Catalog failures, also under added context, are never reported as ICE.
    let user =
        anyhow::Error::new(messages::CatalogError::new("cli.linker_failed", &[])).context("outer");
    assert!(messages::is_catalog_failure(&user));
}

#[test]
fn class_r_renders_bilingual_and_is_listed_in_the_gaps_file() {
    let id = "codegen.global_symbol_unsupported";
    assert_eq!(
        messages::catalog().entry(id).expect("entry").class,
        MessageClass::R
    );
    let (ms, en) = messages::render(id, &[]);
    assert_ne!(ms, en);
    let gaps = json("docs/governance/stage-b-known-lowering-gaps.json");
    let listed = gaps["gaps"].as_array().expect("gaps").iter().any(|gap| {
        gap["catalog_keys"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k == id)
    });
    assert!(listed, "{id} must be in the known lowering gaps file");

    let path = temp_source(
        "class_r",
        "function main() -> I64 begin\n    let x = main;\n    return 0;\nend\n",
    );
    let (code, out) = run_cli(&["check", path.to_str().unwrap()]);
    assert_eq!(code, 0, "R programs pass check: {out}");
    let object = path.with_extension("o");
    let (code, out) = run_cli(&[
        "compile",
        path.to_str().unwrap(),
        "--emit-ir",
        "-o",
        object.to_str().unwrap(),
    ]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains(&format!("Error: {ms} / {en}\n")), "{out}");
    assert!(
        !out.contains(&messages::render(ICE_HEADER_ID, &[]).1),
        "{out}"
    );
}

// ---------------------------------------------------------------------------
// 3. Byte-identical pins for messages migrated from in-source bilingual pairs
// ---------------------------------------------------------------------------

#[test]
fn migrated_pairs_render_byte_identically() {
    let pins = json("tests/fixtures/nr3_m2/render_pins.json");
    let pins = pins["pins"].as_array().expect("pins");
    assert!(pins.len() >= 30, "pin table shrank: {}", pins.len());
    for pin in pins {
        let key = pin["key"].as_str().unwrap();
        let fields: Vec<(&str, String)> = pin["fields"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str().unwrap().to_string()))
            .collect();
        let (ms, en) = messages::render(key, &fields);
        assert_eq!(ms, pin["ms"].as_str().unwrap(), "{key}: ms drifted");
        assert_eq!(en, pin["en"].as_str().unwrap(), "{key}: en drifted");
    }
}

#[test]
fn migrated_diagnostics_are_byte_identical_through_the_cli() {
    let dir = root().join("tests/fixtures/nr3_m2");
    let mut cases: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("fixture dir")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("ldx"))
        .collect();
    cases.sort();
    assert!(cases.len() >= 17, "fixture set shrank: {}", cases.len());
    for case in cases {
        let name = case.file_stem().unwrap().to_string_lossy().into_owned();
        let expected = fs::read_to_string(case.with_extension("expected")).expect("expected");
        let work = temp_source(&format!("pin_{name}"), &fs::read_to_string(&case).unwrap());
        let (code, out) = run_cli(&["check", work.to_str().unwrap()]);
        let out = out.replace(work.to_str().unwrap(), "<FILE>");
        assert_eq!(code, 1, "{name}: expected rejection");
        assert_eq!(out, expected, "{name}: output drifted");
    }
}

// ---------------------------------------------------------------------------
// 4. NR-3 scans of the PR-19 files
// ---------------------------------------------------------------------------

/// Lexer alias-table rows such as `("word", TokenKind::Name),` are the one place
/// Malay spellings may stay in Rust source.
fn is_alias_table_row(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("(\"") && line.contains("\", TokenKind::")
}

#[test]
fn no_malay_words_in_pr19_sources_outside_lexer_alias_tables() {
    let words = malay_words();
    assert!(words.len() > 20);
    let mut offenders = Vec::new();
    for rel in PR19_FILES.iter().chain(["src/messages.rs"].iter()) {
        let code = strip_comments(&production_code(rel));
        for (line, text) in string_literals(&code) {
            let source_line = code.lines().nth(line - 1).unwrap_or("");
            if *rel == "src/lexer.rs" && is_alias_table_row(source_line) {
                continue;
            }
            if let Some(word) = contains_word(&text, &words) {
                offenders.push(format!("{rel}:{line}: `{word}`"));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "Malay in source:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn no_message_prose_is_passed_to_diagnostic_constructors() {
    let mut offenders = Vec::new();
    for rel in PR19_FILES {
        let code = strip_comments(&production_code(rel));
        for (index, line) in code.lines().enumerate() {
            for field in ["message_ms:", "message_en:"] {
                if let Some(at) = line.find(field) {
                    let value = line[at + field.len()..].trim_start();
                    if value.starts_with('"') || value.starts_with("format!") {
                        offenders.push(format!("{rel}:{}: {}", index + 1, line.trim()));
                    }
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "message prose:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn every_catalog_key_shaped_literal_in_scope_names_a_real_key() {
    let catalog = embedded();
    for rel in PR19_FILES {
        let code = strip_comments(&production_code(rel));
        for (line, text) in string_literals(&code) {
            if is_catalog_key_shape(&text) {
                assert!(
                    catalog.entry(&text).is_some(),
                    "{rel}:{line}: `{text}` is not a catalog key"
                );
            }
        }
    }
}

#[test]
fn every_pr19_catalog_key_is_used_by_an_in_scope_site() {
    let catalog = embedded();
    let mut used = BTreeSet::new();
    for rel in PR19_FILES.iter().chain(["src/messages.rs"].iter()) {
        let code = strip_comments(&production_code(rel));
        for (_, text) in string_literals(&code) {
            used.insert(text);
        }
    }
    for key in catalog.ids() {
        if key.starts_with("semantic_gate.") {
            continue; // M1 keys, covered by tests/nr2_m1_catalog_conformance.rs
        }
        assert!(
            used.contains(key),
            "catalog key `{key}` has no in-scope site"
        );
    }
}

// ---------------------------------------------------------------------------
// 5. Classification evidence, gaps file, Malay review list
// ---------------------------------------------------------------------------

fn classification() -> serde_json::Value {
    json("docs/governance/nr2-message-classification.json")
}

#[test]
fn classification_sites_are_well_formed_and_point_at_real_lines() {
    let record = classification();
    assert_eq!(record["schema_version"], 1);
    let catalog = embedded();
    let gaps = json("docs/governance/stage-b-known-lowering-gaps.json");
    let gap_ids: BTreeSet<String> = gaps["gaps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|gap| gap["id"].as_str().unwrap().to_string())
        .collect();
    let scope: BTreeSet<&str> = record["scope_files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_str().unwrap())
        .collect();
    for file in PR19_FILES {
        assert!(scope.contains(file), "{file} missing from scope_files");
    }
    let sites = record["sites"].as_array().expect("sites");
    let mut line_cache: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for site in sites {
        let file = site["file"].as_str().unwrap();
        let line = site["line"].as_u64().unwrap() as usize;
        let class = site["class"].as_str().unwrap();
        let key = site["key"].as_str().unwrap_or("");
        assert!(
            !site["text"].as_str().unwrap().is_empty(),
            "{file}:{line}: text"
        );
        let lines = line_cache
            .entry(file.to_string())
            .or_insert_with(|| read(file).lines().map(str::to_string).collect());
        let source_line = lines
            .get(line - 1)
            .unwrap_or_else(|| panic!("{file}:{line}"));
        match class {
            "I" => {
                assert_eq!(key, "ice", "{file}:{line}");
                assert!(
                    MACROS.iter().any(|m| source_line.contains(m))
                        || site.get("pinned_exception").is_some()
                        || source_line.contains("unreachable!"),
                    "{file}:{line}: no message macro on this line: {source_line}"
                );
            }
            "U" | "R" => {
                if site.get("pinned_exception").is_some() {
                    assert!(key.is_empty() || key == "none", "{file}:{line}");
                } else {
                    let entry = catalog
                        .entry(key)
                        .unwrap_or_else(|| panic!("{file}:{line}: `{key}` not in catalog"));
                    assert_eq!(
                        entry.class,
                        if class == "U" {
                            MessageClass::U
                        } else {
                            MessageClass::R
                        },
                        "{file}:{line}: class differs from catalog"
                    );
                    assert!(
                        source_line.contains(&format!("\"{key}\"")),
                        "{file}:{line}: key not on this line: {source_line}"
                    );
                }
                if class == "R" {
                    let gap = site["gap_id"].as_str().expect("R site needs gap_id");
                    assert!(gap_ids.contains(gap), "{file}:{line}: unknown gap {gap}");
                }
            }
            other => panic!("{file}:{line}: class {other}"),
        }
    }
}

#[test]
fn classification_covers_every_message_site_in_scope() {
    let record = classification();
    let mut covered: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for site in record["sites"].as_array().unwrap() {
        covered
            .entry(site["file"].as_str().unwrap().to_string())
            .or_default()
            .insert(site["line"].as_u64().unwrap() as usize);
    }
    let catalog = embedded();
    for rel in PR19_FILES {
        let code = strip_comments(&production_code(rel));
        let lines = covered.get(*rel).cloned().unwrap_or_default();
        for (index, line) in code.lines().enumerate() {
            let number = index + 1;
            let macro_line = MACROS.iter().any(|m| line.contains(m));
            if macro_line {
                assert!(
                    lines.contains(&number),
                    "{rel}:{number}: message site not classified: {}",
                    line.trim()
                );
            }
        }
        for (line, text) in string_literals(&code) {
            if catalog.entry(&text).is_some() {
                assert!(
                    lines.contains(&line),
                    "{rel}:{line}: catalog key `{text}` site not classified"
                );
            }
        }
    }
    // Every PR-19 catalog key is classified at least once.
    let keys: BTreeSet<&str> = record["sites"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["key"].as_str())
        .collect();
    for key in catalog.ids() {
        if key.starts_with("semantic_gate.") {
            continue;
        }
        assert!(keys.contains(key), "`{key}` is not in the classification");
    }
}

#[test]
fn gaps_file_lists_every_r_key_with_an_owner() {
    let gaps = json("docs/governance/stage-b-known-lowering-gaps.json");
    let catalog = embedded();
    let mut listed = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for gap in gaps["gaps"].as_array().unwrap() {
        let id = gap["id"].as_str().unwrap();
        assert!(ids.insert(id.to_string()), "duplicate gap id {id}");
        assert_eq!(gap["owning_pr"], "PR-26b", "{id}");
        assert_eq!(gap["check"], "PASS", "{id}");
        for key in gap["catalog_keys"].as_array().unwrap() {
            let key = key.as_str().unwrap();
            let entry = catalog.entry(key).unwrap_or_else(|| panic!("{id}: {key}"));
            assert_eq!(entry.class, MessageClass::R, "{id}: {key} must be class R");
            listed.insert(key.to_string());
        }
    }
    for key in catalog.ids() {
        if catalog.entry(key).unwrap().class == MessageClass::R {
            assert!(
                listed.contains(key),
                "R key `{key}` missing from the gaps file"
            );
        }
    }
}

#[test]
fn malay_review_is_reviewed_with_no_pending_keys() {
    let review = json("dict/lang/ms.review.json");
    assert_eq!(review["language"], LANG_MS);
    let catalog = embedded();
    // A19-1 2.5 / A20-1.2: the owner review is recorded; draft state is not accepted.
    assert_eq!(
        review["status"], "REVIEWED",
        "Malay review must be REVIEWED"
    );
    assert_eq!(
        review["pending"],
        serde_json::json!([]),
        "Malay review must have no pending keys"
    );
    let pending = review["pending"].as_array().unwrap();
    let mut seen = BTreeSet::new();
    for key in pending {
        let key = key.as_str().unwrap();
        assert!(
            catalog.entry(key).is_some(),
            "pending key `{key}` not in catalog"
        );
        assert!(
            seen.insert(key.to_string()),
            "duplicate pending key `{key}`"
        );
        assert!(
            !key.starts_with("semantic_gate."),
            "M1 keys are not new drafts: {key}"
        );
    }
}

#[test]
fn language_scan_keeps_prohibited_content_after_cfg_test_variants() {
    let source = r#"
#[cfg(test)]
mod tests { const HIDDEN: &str = "ralat"; }
#[cfg( test )]
mod more_tests { const HIDDEN_TOO: &str = "salah"; }
fn production_after_tests() { let message = "ralat selepas ujian"; }
"#;
    let code = strip_comments(&production_code_source(source));
    let literals: Vec<String> = string_literals(&code)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    assert!(literals
        .iter()
        .any(|text| text.contains("ralat selepas ujian")));
    assert!(!literals
        .iter()
        .any(|text| text == "ralat" || text == "salah"));
}
