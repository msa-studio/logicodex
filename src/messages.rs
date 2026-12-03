//! NR-2 message catalog (`dict/messages.json`, embedded with `include_str!`).
//!
//! Every catalog entry maps a message ID to a language map (DG-2). `ms` and
//! `en` are mandatory; any further language is catalog data only. Templates use
//! `{field}` placeholders that [`render`] fills from caller-supplied fields.

use std::collections::BTreeMap;
use std::sync::OnceLock;

const CATALOG_JSON: &str = include_str!("../dict/messages.json");

/// Mandatory catalog languages (DG-2).
pub const LANG_MS: &str = "ms";
pub const LANG_EN: &str = "en";

/// Language code to template text.
pub type Templates = BTreeMap<String, String>;

/// Parsed catalog: message ID to its language map.
pub struct Catalog {
    messages: BTreeMap<String, Templates>,
}

impl Catalog {
    /// Parse catalog JSON of the form `{"schema_version": 1, "messages": {id: {lang: text}}}`.
    pub fn parse(json: &str) -> Result<Self, String> {
        let root: serde_json::Value = serde_json::from_str(json)
            .map_err(|error| format!("invalid message catalog: {error}"))?;
        let entries = root
            .get("messages")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| "message catalog has no `messages` object".to_string())?;
        let mut messages = BTreeMap::new();
        for (id, languages) in entries {
            let languages = languages
                .as_object()
                .ok_or_else(|| format!("message `{id}` is not a language map"))?;
            let mut templates = Templates::new();
            for (language, text) in languages {
                let text = text
                    .as_str()
                    .ok_or_else(|| format!("message `{id}` language `{language}` is not text"))?;
                templates.insert(language.clone(), text.to_string());
            }
            for required in [LANG_MS, LANG_EN] {
                if !templates.contains_key(required) {
                    return Err(format!("message `{id}` has no `{required}` template"));
                }
            }
            messages.insert(id.clone(), templates);
        }
        Ok(Self { messages })
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.messages.keys().map(String::as_str)
    }

    pub fn templates(&self, id: &str) -> Option<&Templates> {
        self.messages.get(id)
    }
}

/// The embedded catalog. Parsed once; the embedded file is validated by tests.
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| Catalog::parse(CATALOG_JSON).unwrap_or_else(|error| panic!("{error}")))
}

/// Template text for `id` in `language`, if the catalog has it.
pub fn template(id: &str, language: &str) -> Option<&'static str> {
    catalog()
        .templates(id)
        .and_then(|languages| languages.get(language))
        .map(String::as_str)
}

/// Fill `{field}` placeholders of `template`. A placeholder with no matching
/// field is left verbatim so a catalog/caller mismatch stays visible.
pub fn fill(template: &str, fields: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let name = &after[..close];
                match fields.iter().find(|(field, _)| *field == name) {
                    Some((_, value)) => out.push_str(value),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Render `id` in one language. An unknown ID or language renders as the ID.
pub fn render_language(id: &str, language: &str, fields: &[(&str, String)]) -> String {
    match template(id, language) {
        Some(text) => fill(text, fields),
        None => id.to_string(),
    }
}

/// Render `id` as `(ms, en)`, the pair current `Diagnostic` callers consume.
pub fn render(id: &str, fields: &[(&str, String)]) -> (String, String) {
    (
        render_language(id, LANG_MS, fields),
        render_language(id, LANG_EN, fields),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(pairs: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
        pairs
            .iter()
            .map(|(name, value)| (*name, value.to_string()))
            .collect()
    }

    #[test]
    fn embedded_catalog_has_mandatory_languages() {
        for id in catalog().ids() {
            for language in [LANG_MS, LANG_EN] {
                assert!(template(id, language).is_some(), "{id} lacks {language}");
            }
        }
    }

    #[test]
    fn render_returns_ms_then_en() {
        let (ms, en) = render(
            "semantic_gate.duplicate_function_definition",
            &fields(&[("name", "f")]),
        );
        assert_eq!(ms, "Ralat: Fungsi 'f' ditakrif lebih daripada sekali");
        assert_eq!(en, "Error: Function 'f' is defined more than once");
    }

    #[test]
    fn unknown_id_renders_as_id_and_unknown_field_stays_visible() {
        assert_eq!(render("no.such.id", &[]).0, "no.such.id");
        assert_eq!(fill("a {x} b", &[]), "a {x} b");
        assert_eq!(fill("open {", &[]), "open {");
    }

    #[test]
    fn extra_language_is_catalog_data_only() {
        let catalog = Catalog::parse(
            r#"{"schema_version":1,"messages":{"t.x":{"ms":"a {n}","en":"b {n}","fr":"c {n}"}}}"#,
        )
        .expect("parse");
        let templates = catalog.templates("t.x").expect("entry");
        assert_eq!(fill(&templates["fr"], &fields(&[("n", "1")])), "c 1");
    }

    #[test]
    fn missing_mandatory_language_is_rejected() {
        let error = Catalog::parse(r#"{"schema_version":1,"messages":{"t.x":{"ms":"a"}}}"#)
            .err()
            .expect("rejected");
        assert!(error.contains("no `en` template"), "{error}");
    }
}
