//! NR-2 M1 (PR-05) conformance: `dict/messages.json` and `src/semantic_gate.rs` plus `src/semantic_gate/*.rs`.

use std::collections::BTreeSet;

use logicodex::messages::{catalog, template, LANG_EN, LANG_MS};

fn placeholders(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let close = after.find('}').expect("unterminated placeholder");
        found.insert(after[..close].to_string());
        rest = &after[close + 1..];
    }
    found
}

fn gate_source() -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![
        root.join("src/semantic_gate.rs"),
        root.join("src/hir/lowering/statements.rs"),
        root.join("src/hir/lowering/generics.rs"),
    ];
    let mut children: Vec<_> = std::fs::read_dir(root.join("src/semantic_gate"))
        .expect("read src/semantic_gate")
        .map(|entry| entry.expect("dir entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .filter(|path| path.file_name().is_some_and(|name| name != "tests.rs"))
        .collect();
    children.sort();
    files.extend(children);
    files
        .iter()
        .map(|file| {
            let source = std::fs::read_to_string(file).expect("read semantic_gate source");
            let end = if file
                .file_name()
                .is_some_and(|name| name == "semantic_gate.rs")
            {
                source
                    .find("#[cfg(test)]\nmod tests")
                    .expect("test module marker")
            } else {
                source.len()
            };
            source[..end].to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_entry_has_ms_en_with_matching_placeholders() {
    for id in catalog().ids() {
        let ms = template(id, LANG_MS).unwrap_or_else(|| panic!("{id}: no ms"));
        let en = template(id, LANG_EN).unwrap_or_else(|| panic!("{id}: no en"));
        assert!(
            !ms.contains("{{") && !en.contains("{{"),
            "{id}: escaped brace"
        );
        assert_eq!(
            placeholders(ms),
            placeholders(en),
            "{id}: placeholder drift"
        );
    }
}

#[test]
fn semantic_gate_ids_and_catalog_agree() {
    let source = gate_source();
    let mut used = BTreeSet::new();
    let mut rest = source.as_str();
    while let Some(at) = rest.find("\"semantic_gate.") {
        let after = &rest[at + 1..];
        let end = after.find('"').expect("closing quote");
        used.insert(after[..end].to_string());
        rest = &after[end..];
    }
    let known: BTreeSet<String> = catalog()
        .ids()
        .filter(|id| id.starts_with("semantic_gate."))
        .map(str::to_string)
        .collect();
    assert_eq!(used, known, "semantic_gate ids vs dict/messages.json");
}

#[test]
fn semantic_gate_carries_no_message_prose() {
    let source = gate_source();
    for needle in ["Ralat", "Error:", "NR-2-PENDING"] {
        assert!(
            !source.contains(needle),
            "`{needle}` left in semantic_gate.rs"
        );
    }
}
