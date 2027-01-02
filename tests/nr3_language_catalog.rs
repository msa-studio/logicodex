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
    "src/cli/mod.rs",
    "src/driver.rs",
    "src/driver/render.rs",
    "src/driver/report.rs",
    "src/driver/tool.rs",
    "src/hir.rs",
    "src/hir/builtins.rs",
    "src/hir/context.rs",
    "src/hir/lowering/callables.rs",
    "src/hir/lowering/expressions.rs",
    "src/hir/lowering/generics.rs",
    "src/hir/lowering/matching.rs",
    "src/hir/lowering/mod.rs",
    "src/hir/lowering/module.rs",
    "src/hir/lowering/names.rs",
    "src/hir/lowering/recursion.rs",
    "src/hir/lowering/statements.rs",
    "src/hir/model.rs",
    "src/hir/symbols.rs",
    "src/hir/walk.rs",
    "src/parser.rs",
    "src/parser/cursor.rs",
    "src/parser/declarations.rs",
    "src/parser/expressions.rs",
    "src/parser/statements.rs",
    "src/parser/type_syntax.rs",
    "src/lexer.rs",
    "src/lexer/error.rs",
    "src/lexer/lexicon.rs",
    "src/lexer/literals.rs",
    "src/lexer/scanner.rs",
    "src/lexer/tests.rs",
    "src/lexer/token.rs",
    "src/ffi.rs",
    "src/types/layout.rs",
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

#[path = "nr3_enforcement.rs"]
mod enforcement_support;
use enforcement_support::nr3_scan::{production_code_source, string_literals, strip_comments};
use enforcement_support::resolve_anchor;

fn production_code(rel: &str) -> String {
    if enforcement_support::nr3_scan::is_test_only_file(rel) {
        return String::new();
    }
    production_code_source(&read(rel))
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
        let mut expected = BTreeSet::from(["class", "en", "params"]);
        if entry.contains_key("label_params") {
            expected.insert("label_params");
        }
        if entry.contains_key("id") {
            expected.insert("id");
        }
        assert_eq!(
            keys, expected,
            "{key}: canonical entry holds only en, params, class and optional label_params"
        );
        assert!(
            matches!(
                entry["class"].as_str(),
                Some("U") | Some("R") | Some("retired")
            ),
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

#[test]
fn v3_view_part_texts_match_the_approved_review() {
    let canon = json("dict/messages.json");
    let ms = json("dict/lang/ms.json");
    for (key, en, translated) in [
        (
            "semantic_gate.view_part_position",
            "Error: A part `[x..<y]` can be used only as an argument for a parameter of type `[]T` or `STR[]`",
            "Ralat: Bahagian `[x..<y]` hanya boleh digunakan sebagai argumen untuk parameter berjenis `[]T` atau `STR[]`",
        ),
        (
            "semantic_gate.view_part_range",
            "Error: The part `[{start}..{sign}{end}]` is not valid for length {length}",
            "Ralat: Bahagian `[{start}..{sign}{end}]` tidak sah untuk panjang {length}",
        ),
    ] {
        assert_eq!(canon["messages"][key]["en"].as_str(), Some(en), "{key}: en");
        assert_eq!(ms["messages"][key].as_str(), Some(translated), "{key}: ms");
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
    let (code, out) = run_cli(&[
        "check",
        "--lang",
        "both",
        path.to_str().unwrap(),
        "--grant",
        "zz",
    ]);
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
fn retired_keys_render_bilingual_are_recorded_and_never_listed_as_gaps() {
    // A26b2-1 Q26B2-7: the nine former class-R codegen keys (PR-26b-2) and
    // `parser.unrecognized_pipeline` (MOD-LV2) and `cli.hir_lowering_failed`
    // (LEX-BC card 10) and `lexer.identifier_alias_collision` (DIAG-1) are
    // retired, not removed.
    let registry = json("docs/governance/stage-b-diagnostic-identities.json");
    let retired = registry["retired_catalog_keys"]
        .as_array()
        .expect("retired_catalog_keys");
    assert_eq!(retired.len(), 12);
    let gaps = json("docs/governance/stage-b-known-lowering-gaps.json");
    assert!(gaps["gaps"].as_array().unwrap().is_empty());
    let catalog = embedded();
    for record in retired {
        let id = record["key"].as_str().unwrap();
        if id.starts_with("codegen.") {
            assert_eq!(record["retired_by"], "PR-26b-2", "{id}");
        } else if id == "cli.hir_lowering_failed" {
            assert_eq!(record["retired_by"], "LEX-BC-10", "{id}");
        } else if id == "lexer.identifier_alias_collision" {
            assert_eq!(record["retired_by"], "DIAG-1", "{id}");
        } else {
            assert_eq!(id, "parser.unrecognized_pipeline");
            assert_eq!(record["retired_by"], "MOD-LV2", "{id}");
        }
        assert_eq!(
            catalog.entry(id).expect("entry").class,
            MessageClass::Retired,
            "{id}"
        );
        let (ms, en) = messages::render(id, &[]);
        assert_ne!(ms, en, "{id}");
    }
    let recorded: BTreeSet<&str> = retired.iter().map(|r| r["key"].as_str().unwrap()).collect();
    for id in catalog.ids() {
        let retired_class = catalog.entry(id).unwrap().class == MessageClass::Retired;
        assert_eq!(
            retired_class,
            recorded.contains(id),
            "`{id}`: retired class and retired_catalog_keys disagree"
        );
    }
}

#[test]
fn no_production_string_literal_names_a_retired_key() {
    let catalog = embedded();
    let retired: BTreeSet<&str> = catalog
        .ids()
        .filter(|id| catalog.entry(id).unwrap().class == MessageClass::Retired)
        .collect();
    assert!(!retired.is_empty());
    let mut files = Vec::new();
    let mut pending = vec![root().join("src")];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).expect("read src") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                files.push(path);
            }
        }
    }
    assert!(!files.is_empty());
    for path in files {
        let rel = path
            .strip_prefix(root())
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        let code = strip_comments(&production_code(&rel));
        for (line, text) in string_literals(&code) {
            assert!(
                !retired.contains(text.as_str()),
                "{rel}:{line}: production code names retired key `{text}`"
            );
        }
    }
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
        let (code, out) = run_cli(&["check", "--lang", "both", work.to_str().unwrap()]);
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
            if *rel == "src/lexer/lexicon.rs" && is_alias_table_row(source_line) {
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
    // The gate types constructor values, so it emits that `hir.` key.
    let extra = ["src/messages.rs", "src/semantic_gate/control_flow.rs"];
    for rel in PR19_FILES.iter().chain(extra.iter()) {
        let code = strip_comments(&production_code(rel));
        for (_, text) in string_literals(&code) {
            used.insert(text);
        }
    }
    for key in catalog.ids() {
        if key.starts_with("semantic_gate.") {
            continue; // M1 keys, covered by tests/nr2_m1_catalog_conformance.rs
        }
        if catalog.entry(key).unwrap().class == MessageClass::Retired {
            continue; // retired keys have no production site by definition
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
        let line = resolve_anchor(&site["anchor"]).unwrap_or_else(|e| panic!("{e}"));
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
            .insert(resolve_anchor(&site["anchor"]).unwrap_or_else(|e| panic!("{e}")));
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
        if key.starts_with("semantic_gate.")
            || catalog.entry(key).unwrap().class == MessageClass::Retired
        {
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
