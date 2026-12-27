//! NR-3 message catalog.
//!
//! The canonical catalog `dict/messages.json` holds one English template per
//! stable key, with its named placeholders (`params`) and its class (`U` user
//! diagnostic, `R` reachable lowering rejection). Each language is a separate
//! template file `dict/lang/<code>.json` that maps keys to templates. Malay
//! (`dict/lang/ms.json`) is mandatory and complete; any further language is data
//! only. Both embedded files are validated on first use. Templates use `{field}`
//! placeholders that [`render`] fills from caller-supplied fields.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::OnceLock;

const CATALOG_JSON: &str = include_str!("../dict/messages.json");
const MS_JSON: &str = include_str!("../dict/lang/ms.json");

/// Mandatory catalog languages (NR-3).
pub const LANG_MS: &str = "ms";
pub const LANG_EN: &str = "en";

/// Catalog key of the bilingual header printed above every internal compiler error.
pub const ICE_HEADER_ID: &str = "cli.internal_compiler_error";

/// Language code to template text.
pub type Templates = BTreeMap<String, String>;

/// Label ids of the catalog `labels` section (A26b1-1 Q7). Producers pass these
/// as the value of a `label_params` field instead of a literal English word.
pub mod label {
    pub const ACTOR_CAPTURE: &str = "actor_capture";
    pub const ACTOR_CAPTURE_INOUT: &str = "actor_capture_inout";
    pub const BOOL: &str = "bool";
    pub const CHANNEL_SEND: &str = "channel_send";
    pub const CHANNEL_TRY_SEND: &str = "channel_try_send";
    pub const END_OF_LINE: &str = "end_of_line";
    pub const FIXED_ARRAY_NON_TEXT: &str = "fixed_array_non_text";
    pub const INTEGER: &str = "integer";
    pub const INTEGER_COMPARISON: &str = "integer_comparison";
    pub const MATCHING: &str = "matching";
    pub const NUMERIC: &str = "numeric";
    pub const TEXT: &str = "text";
}

/// Class of a catalog message (A19-1 2.2). Class `I` is never catalog data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageClass {
    /// User diagnostic.
    U,
    /// Reachable lowering rejection (temporary; tracked in the known-gaps file).
    R,
    /// Superseded key (A26b2-1 Q26B2-7): kept so the frozen catalog never loses
    /// a key, but no production code may emit it. Recorded in
    /// `retired_catalog_keys` of the diagnostic identity registry.
    Retired,
}

/// One canonical entry: English template, named placeholders, class.
#[derive(Debug, Clone)]
pub struct Entry {
    pub en: String,
    pub params: Vec<String>,
    /// Subset of `params` whose field value is a label id, rendered through the
    /// catalog `labels` section in the target language (A26b1-1 Q7).
    pub label_params: Vec<String>,
    pub class: MessageClass,
}

/// Parsed catalog: canonical entries plus every loaded language template file.
pub struct Catalog {
    entries: BTreeMap<String, Entry>,
    languages: BTreeMap<String, Templates>,
    /// Label id to text, per language (`en` is canonical).
    labels: BTreeMap<String, Templates>,
    /// Message key to its permanent `LDX-nnnn` code.
    codes: BTreeMap<String, String>,
}

/// Named placeholders of `text`, or an error for an unterminated `{`.
pub fn placeholders(text: &str) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let close = after
            .find('}')
            .ok_or_else(|| format!("unterminated placeholder in `{text}`"))?;
        found.insert(after[..close].to_string());
        rest = &after[close + 1..];
    }
    Ok(found)
}

fn parse_object(
    json: &str,
    what: &str,
) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let root: serde_json::Value =
        serde_json::from_str(json).map_err(|error| format!("invalid {what}: {error}"))?;
    root.as_object()
        .cloned()
        .ok_or_else(|| format!("{what} is not a JSON object"))
}

impl Catalog {
    /// Parse the canonical catalog (schema 2) and the mandatory Malay language file.
    pub fn parse(canonical: &str, ms: &str) -> Result<Self, String> {
        let root = parse_object(canonical, "message catalog")?;
        if root
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
            != Some(2)
        {
            return Err("message catalog `schema_version` must be 2".to_string());
        }
        let messages = root
            .get("messages")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| "message catalog has no `messages` object".to_string())?;
        let mut en_labels = Templates::new();
        if let Some(labels) = root.get("labels") {
            let labels = labels
                .as_object()
                .ok_or_else(|| "message catalog `labels` is not an object".to_string())?;
            for (label, value) in labels {
                let en = value
                    .get("en")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| format!("label `{label}` has no `en` text"))?;
                en_labels.insert(label.clone(), en.to_string());
            }
        }
        let mut entries = BTreeMap::new();
        let mut codes = BTreeMap::new();
        for (id, entry) in messages {
            let entry = entry
                .as_object()
                .ok_or_else(|| format!("message `{id}` is not an entry object"))?;
            let en = entry
                .get("en")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| format!("message `{id}` has no `en` template"))?;
            let params = entry
                .get("params")
                .and_then(serde_json::Value::as_array)
                .ok_or_else(|| format!("message `{id}` has no `params` list"))?
                .iter()
                .map(|param| {
                    param
                        .as_str()
                        .map(str::to_string)
                        .ok_or_else(|| format!("message `{id}` has a non-text param"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let label_params = match entry.get("label_params") {
                None => Vec::new(),
                Some(list) => list
                    .as_array()
                    .ok_or_else(|| format!("message `{id}` `label_params` is not a list"))?
                    .iter()
                    .map(|param| {
                        param
                            .as_str()
                            .map(str::to_string)
                            .ok_or_else(|| format!("message `{id}` has a non-text label param"))
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            };
            if let Some(stray) = label_params.iter().find(|name| !params.contains(name)) {
                return Err(format!(
                    "message `{id}`: label param `{stray}` is not in `params`"
                ));
            }
            let class = match entry.get("class").and_then(serde_json::Value::as_str) {
                Some("U") => MessageClass::U,
                Some("R") => MessageClass::R,
                Some("retired") => MessageClass::Retired,
                other => return Err(format!("message `{id}` has unknown class {other:?}")),
            };
            let declared: BTreeSet<String> = params.iter().cloned().collect();
            if declared != placeholders(en)? {
                return Err(format!(
                    "message `{id}`: `params` do not match the `en` placeholders"
                ));
            }
            if let Some(code) = entry.get("id").and_then(serde_json::Value::as_str) {
                codes.insert(id.clone(), code.to_string());
            }
            entries.insert(
                id.clone(),
                Entry {
                    en: en.to_string(),
                    params,
                    label_params,
                    class,
                },
            );
        }
        let mut catalog = Self {
            entries,
            languages: BTreeMap::new(),
            labels: BTreeMap::from([(LANG_EN.to_string(), en_labels)]),
            codes,
        };
        catalog = catalog.with_language(ms)?;
        if catalog.languages.get(LANG_MS).is_none() {
            return Err("message catalog has no Malay language file".to_string());
        }
        for id in catalog.entries.keys() {
            if !catalog.languages[LANG_MS].contains_key(id) {
                return Err(format!("message `{id}` has no `ms` template"));
            }
        }
        for label in catalog.labels[LANG_EN].keys() {
            if !catalog
                .labels
                .get(LANG_MS)
                .is_some_and(|ms| ms.contains_key(label))
            {
                return Err(format!("label `{label}` has no `ms` text"));
            }
        }
        Ok(catalog)
    }

    /// Add one language template file `{"schema_version": 1, "language": code, "messages": {id: text}}`.
    /// A language file may not name an unknown key, change a placeholder set, or copy the English text.
    pub fn with_language(mut self, json: &str) -> Result<Self, String> {
        let root = parse_object(json, "language template")?;
        if root
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
            != Some(1)
        {
            return Err("language template `schema_version` must be 1".to_string());
        }
        let code = root
            .get("language")
            .and_then(serde_json::Value::as_str)
            .filter(|code| !code.is_empty() && *code != LANG_EN)
            .ok_or_else(|| "language template needs a `language` code other than `en`".to_string())?
            .to_string();
        let messages = root
            .get("messages")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| format!("language `{code}` has no `messages` object"))?;
        let mut templates = Templates::new();
        for (id, text) in messages {
            let entry = self
                .entries
                .get(id)
                .ok_or_else(|| format!("language `{code}` has unknown key `{id}`"))?;
            let text = text
                .as_str()
                .ok_or_else(|| format!("language `{code}` key `{id}` is not text"))?;
            let declared: BTreeSet<String> = entry.params.iter().cloned().collect();
            if placeholders(text)? != declared {
                return Err(format!("language `{code}` key `{id}`: placeholder drift"));
            }
            if text == entry.en {
                return Err(format!(
                    "language `{code}` key `{id}` copies the English text"
                ));
            }
            templates.insert(id.clone(), text.to_string());
        }
        let mut label_texts = Templates::new();
        if let Some(labels) = root.get("labels") {
            let labels = labels
                .as_object()
                .ok_or_else(|| format!("language `{code}` `labels` is not an object"))?;
            for (label, text) in labels {
                if !self.labels[LANG_EN].contains_key(label) {
                    return Err(format!("language `{code}` has unknown label `{label}`"));
                }
                let text = text
                    .as_str()
                    .ok_or_else(|| format!("language `{code}` label `{label}` is not text"))?;
                label_texts.insert(label.clone(), text.to_string());
            }
        }
        self.labels.insert(code.clone(), label_texts);
        self.languages.insert(code, templates);
        Ok(self)
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Label ids of the canonical `labels` section.
    pub fn label_ids(&self) -> impl Iterator<Item = &str> {
        self.labels[LANG_EN].keys().map(String::as_str)
    }

    /// Text of label `id` in `language`, if the catalog has it.
    pub fn label(&self, id: &str, language: &str) -> Option<&str> {
        self.labels
            .get(language)
            .and_then(|texts| texts.get(id))
            .map(String::as_str)
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.get(id)
    }

    /// Permanent user-facing code of message `id`, if it is an error.
    pub fn code(&self, id: &str) -> Option<&str> {
        self.codes.get(id).map(String::as_str)
    }

    /// Template of `id` in `language` (`en` is the canonical template).
    pub fn template(&self, id: &str, language: &str) -> Option<&str> {
        if language == LANG_EN {
            return self.entries.get(id).map(|entry| entry.en.as_str());
        }
        self.languages
            .get(language)
            .and_then(|templates| templates.get(id))
            .map(String::as_str)
    }

    /// Render `id` in one language. An unknown ID or language renders as the ID.
    pub fn render_language(&self, id: &str, language: &str, fields: &[(&str, String)]) -> String {
        match self.template(id, language) {
            Some(text) => {
                let label_params = self.entries.get(id).map(|entry| &entry.label_params);
                match label_params {
                    Some(names) if !names.is_empty() => {
                        let resolved: Vec<(&str, String)> = fields
                            .iter()
                            .map(|(name, value)| {
                                let value = if names.iter().any(|label| label == name) {
                                    self.label(value, language)
                                        .map_or_else(|| value.clone(), str::to_string)
                                } else {
                                    value.clone()
                                };
                                (*name, value)
                            })
                            .collect();
                        fill(text, &resolved)
                    }
                    _ => fill(text, fields),
                }
            }
            None => id.to_string(),
        }
    }
}

/// Named field values of a catalog message.
pub type Fields = Vec<(&'static str, String)>;

/// A message below the front: its key and fields, no text.
pub fn data(key: &str, fields: &[(&str, String)]) -> String {
    if fields.is_empty() {
        key.to_string()
    } else {
        format!("{key} {fields:?}")
    }
}

/// The embedded catalog. Parsed once; the embedded files are validated by tests.
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        Catalog::parse(CATALOG_JSON, MS_JSON).unwrap_or_else(|error| panic!("{error}"))
    })
}

/// Template text for `id` in `language`, if the catalog has it.
pub fn template(id: &str, language: &str) -> Option<&'static str> {
    catalog().template(id, language)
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
    catalog().render_language(id, language, fields)
}

/// Render `id` as `(ms, en)`, the pair current `Diagnostic` callers consume.
pub fn render(id: &str, fields: &[(&str, String)]) -> (String, String) {
    (
        render_language(id, LANG_MS, fields),
        render_language(id, LANG_EN, fields),
    )
}

/// Render `id` as the single bilingual line `ms / en` used by CLI and tool errors.
pub fn render_pair(id: &str, fields: &[(&str, String)]) -> String {
    let (ms, en) = render(id, fields);
    format!("{ms} / {en}")
}

/// A catalog-backed error (class U or R). It renders as `ms / en` and is what
/// `main` recognises as a user-facing failure rather than an internal compiler error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogError {
    id: String,
    message_ms: String,
    message_en: String,
    detail: Option<String>,
}

impl CatalogError {
    pub fn new(id: &str, fields: &[(&str, String)]) -> Self {
        let (message_ms, message_en) = render(id, fields);
        Self {
            id: id.to_string(),
            message_ms,
            message_en,
            detail: None,
        }
    }

    /// Append pre-rendered text (already-catalog diagnostics) on its own lines.
    pub fn with_detail(mut self, detail: String) -> Self {
        self.detail = Some(detail);
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn message_ms(&self) -> &str {
        &self.message_ms
    }

    pub fn message_en(&self) -> &str {
        &self.message_en
    }

    /// Already-rendered text appended below the message.
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_deref()
    }
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} / {}", self.message_ms, self.message_en)?;
        if let Some(detail) = &self.detail {
            write!(f, "\n{detail}")?;
        }
        Ok(())
    }
}

impl std::error::Error for CatalogError {}

/// Already-rendered catalog diagnostics (`span::Diagnostic` lists formatted by the CLI).
/// Display is the rendered text unchanged, so the printed output is byte-identical.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedDiagnostics(pub String);

impl fmt::Display for RenderedDiagnostics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RenderedDiagnostics {}

/// `true` when `error` (or any cause in its chain) is a messages-owned catalog failure.
pub fn is_catalog_failure(error: &anyhow::Error) -> bool {
    error.downcast_ref::<CatalogError>().is_some()
        || error
            .chain()
            .any(|cause| cause.is::<CatalogError>() || cause.is::<RenderedDiagnostics>())
}

/// Bilingual header plus English developer detail for an internal compiler error.
pub fn render_internal_error(error: &anyhow::Error) -> String {
    let (ms, en) = render(ICE_HEADER_ID, &[]);
    format!("{ms}\n{en}\ndetail (developer, English): {error:?}")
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

    const CANON: &str =
        r#"{"schema_version":2,"messages":{"t.x":{"en":"b {n}","params":["n"],"class":"U"}}}"#;
    const MS: &str = r#"{"schema_version":1,"language":"ms","messages":{"t.x":"a {n}"}}"#;

    #[test]
    fn extra_language_is_catalog_data_only() {
        let catalog = Catalog::parse(CANON, MS)
            .expect("parse")
            .with_language(r#"{"schema_version":1,"language":"fr","messages":{"t.x":"c {n}"}}"#)
            .expect("fr");
        assert_eq!(
            catalog.render_language("t.x", "fr", &fields(&[("n", "1")])),
            "c 1"
        );
        assert_eq!(
            catalog.render_language("t.x", "ms", &fields(&[("n", "1")])),
            "a 1"
        );
    }

    const LABELED: &str = r#"{"schema_version":2,"messages":{"t.x":{"en":"b {k}","params":["k"],"label_params":["k"],"class":"U"}},"labels":{"one":{"en":"first"}}}"#;
    const LABELED_MS: &str = r#"{"schema_version":1,"language":"ms","messages":{"t.x":"a {k}"},"labels":{"one":"pertama"}}"#;

    #[test]
    fn label_params_render_in_the_target_language() {
        let catalog = Catalog::parse(LABELED, LABELED_MS).expect("parse");
        let given = fields(&[("k", "one")]);
        assert_eq!(catalog.render_language("t.x", "en", &given), "b first");
        assert_eq!(catalog.render_language("t.x", "ms", &given), "a pertama");
    }

    #[test]
    fn label_catalog_is_validated() {
        let no_ms_label = r#"{"schema_version":1,"language":"ms","messages":{"t.x":"a {k}"}}"#;
        assert!(Catalog::parse(LABELED, no_ms_label).is_err());
        let stray_param = LABELED.replace(r#""label_params":["k"]"#, r#""label_params":["z"]"#);
        assert!(Catalog::parse(&stray_param, LABELED_MS).is_err());
        let unknown_label =
            LABELED_MS.replace(r#""one":"pertama""#, r#""one":"pertama","two":"x""#);
        assert!(Catalog::parse(LABELED, &unknown_label).is_err());
    }

    #[test]
    fn missing_malay_template_is_rejected() {
        let error = Catalog::parse(
            CANON,
            r#"{"schema_version":1,"language":"ms","messages":{}}"#,
        )
        .err()
        .expect("rejected");
        assert!(error.contains("no `ms` template"), "{error}");
    }
}
