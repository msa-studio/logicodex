//! F-NR3-LBL-001 (A26b1-1 Q7): label values in diagnostics are catalog label
//! ids, rendered per language; no English label word is hard-coded in a
//! Malay message.

use logicodex::messages::{self, label};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn source(file: &str) -> String {
    fs::read_to_string(root().join(file)).unwrap_or_else(|e| panic!("read {file}: {e}"))
}

/// Every `pub const NAME: &str = "id";` of `messages::label`, read from source.
fn label_constants() -> Vec<(String, String)> {
    let text = source("src/messages.rs");
    let start = text.find("pub mod label {").expect("label module");
    let body = &text[start..text[start..].find("\n}\n").map(|o| start + o).unwrap()];
    body.lines()
        .filter_map(|line| {
            let line = line.trim().strip_prefix("pub const ")?;
            let (name, rest) = line.split_once(": &str = \"")?;
            Some((name.to_string(), rest.trim_end_matches("\";").to_string()))
        })
        .collect()
}

#[test]
fn every_label_constant_is_a_catalog_label_with_en_and_ms() {
    let constants = label_constants();
    assert_eq!(constants.len(), 12, "{constants:?}");
    let catalog = messages::catalog();
    let ids: Vec<&str> = catalog.label_ids().collect();
    for (name, id) in &constants {
        assert!(ids.contains(&id.as_str()), "{name}: `{id}` not in catalog");
    }
    // Parser phrase labels are named by the parser's own literals.
    for id in ids.iter().filter(|id| !id.starts_with("expected_")) {
        assert!(
            constants.iter().any(|(_, value)| value == id),
            "catalog label `{id}` has no `label::` constant"
        );
        for language in ["en", "ms"] {
            assert!(
                catalog.label(id, language).is_some_and(|t| !t.is_empty()),
                "label `{id}` missing {language}"
            );
        }
    }
}

#[test]
fn parser_expected_ids_and_labels_match_exactly() {
    let used: std::collections::BTreeSet<String> = fs::read_dir(root().join("src/parser"))
        .expect("read src/parser")
        .flat_map(|entry| {
            let text = fs::read_to_string(entry.expect("dir entry").path()).expect("read");
            text.split('"')
                .filter(|part| {
                    part.starts_with("expected_")
                        && part
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b == b'_' || b.is_ascii_digit())
                })
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect();
    let labels: std::collections::BTreeSet<String> = messages::catalog()
        .label_ids()
        .filter(|id| id.starts_with("expected_"))
        .map(str::to_string)
        .collect();
    assert_eq!(used, labels);
    for id in &labels {
        assert!(
            messages::catalog().label(id, "ms").is_some(),
            "label `{id}` missing ms"
        );
    }
}

#[test]
fn every_label_param_value_resolves_to_a_label_id() {
    let catalog = messages::catalog();
    let constants = label_constants();
    let mut declared = 0;
    for key in catalog.ids() {
        let entry = catalog.entry(key).expect("entry");
        for param in &entry.label_params {
            declared += 1;
            assert!(entry.params.contains(param), "{key}: stray `{param}`");
        }
    }
    assert!(declared >= 5, "label params declared: {declared}");
    // Every constant renders to a distinct, non-id text in both languages
    // through a real label param.
    for (name, id) in &constants {
        for language in ["en", "ms"] {
            let rendered = messages::render_language(
                "semantic_gate.non_scalar_across_actor_boundary",
                language,
                &[("type", "T".to_string()), ("boundary", id.clone())],
            );
            let text = catalog.label(id, language).expect("label");
            assert!(rendered.contains(text), "{name}/{language}: {rendered}");
        }
    }
}

/// The gate passes only `label::` constants for label params, never a literal.
#[test]
fn gate_emitting_sites_use_label_constants_not_literals() {
    let mut files = vec!["src/semantic_gate.rs".to_string()];
    let mut children: Vec<String> = fs::read_dir(root().join("src/semantic_gate"))
        .expect("read src/semantic_gate")
        .map(|entry| entry.expect("dir entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .filter(|path| path.file_name().is_some_and(|name| name != "tests.rs"))
        .map(|path| {
            format!(
                "src/semantic_gate/{}",
                path.file_name().unwrap().to_string_lossy()
            )
        })
        .collect();
    children.sort();
    assert!(
        !children.is_empty(),
        "no semantic_gate child sources scanned"
    );
    files.extend(children);
    assert!(
        files.iter().any(|f| f == "src/semantic_gate.rs") && files.len() > 1,
        "coordinator and a child source must be scanned: {files:?}"
    );
    let production: String = files
        .iter()
        .map(|file| {
            let text = source(file);
            text[..text.find("#[cfg(test)]\nmod tests").unwrap_or(text.len())].to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");
    let compact: String = production.split_whitespace().collect::<Vec<_>>().join(" ");
    for helper in ["push_binary_operator_error(", "push_unary_operator_error("] {
        let mut calls = 0;
        let mut rest = compact.as_str();
        while let Some(at) = rest.find(helper) {
            rest = &rest[at + helper.len()..];
            if rest.trim_start().starts_with("&mut self") {
                continue; // the definition
            }
            let args: Vec<&str> = rest.splitn(3, ',').collect();
            if args.len() < 3 || args[1].trim_start().starts_with("expected:") {
                continue;
            }
            calls += 1;
            assert!(
                args[1].trim_start().starts_with("label::"),
                "{helper} label argument is not a `label::` constant: `{}`",
                args[1]
            );
        }
        assert!(calls > 0, "{helper} has no call sites");
    }
    // A numeric literal is a count, not a label (`text_intrinsic_argument_count`).
    for param in ["expected", "boundary"] {
        let literal = format!("(\"{param}\", \"");
        for (at, _) in compact.match_indices(&literal) {
            let value = &compact[at + literal.len()..];
            assert!(
                value.starts_with(|c: char| c.is_ascii_digit()),
                "a `{param}` field is a string literal in the semantic gate production sources: {}",
                &value[..value.len().min(40)]
            );
        }
    }
}

fn check_in(lang: &str, source: &str) -> String {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("ldx_catalog_labels_{lang}_{}", std::process::id()));
    fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("--lang")
        .arg(lang)
        .arg("check")
        .arg(&path)
        .output()
        .expect("spawn");
    let _ = fs::remove_dir_all(&dir);
    assert!(!output.status.success(), "expected rejection");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

const MISMATCH: &str =
    "function main() -> I64 begin\n    let a: I64 = 1;\n    let b: Bool = true;\n    return a == b;\nend\n";

#[test]
fn malay_binary_operand_message_localizes_the_label() {
    let ms = check_in("ms", MISMATCH);
    assert!(ms.contains("sepadan"), "{ms}");
    assert!(!ms.contains("matching"), "{ms}");
    let en = check_in("en", MISMATCH);
    assert!(en.contains("matching"), "{en}");
}

#[test]
fn labels_render_in_each_language_for_operator_expectations() {
    for (id, en, ms) in [
        (label::INTEGER, "integer", "integer"),
        (label::MATCHING, "matching", "sepadan"),
        (label::NUMERIC, "numeric", "numerik"),
        (label::TEXT, "text", "teks"),
        (label::BOOL, "Bool", "Bool"),
    ] {
        let given = [
            ("expected", id.to_string()),
            ("left", "L".to_string()),
            ("right", "R".to_string()),
        ];
        let key = "semantic_gate.binary_operand_types";
        assert!(messages::render_language(key, "en", &given).contains(&format!("expected {en},")));
        assert!(messages::render_language(key, "ms", &given).contains(&format!("dijangka {ms},")));
    }
}
