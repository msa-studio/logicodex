//! PR-21: structured `Diagnostic` fields, field accessors and `--lang`.

#[path = "support/ldx_categories.inc"]
mod ldx;

use logicodex::span::{Diagnostic, DiagnosticCode, DiagnosticNote, Severity, Span};
use std::fs;
use std::process::Command;

fn name_not_found() -> Diagnostic {
    Diagnostic::from_catalog(
        DiagnosticCode::UnknownName,
        Severity::Error,
        "hir.name_not_found",
        vec![("name", "total".to_string())],
        Span::unknown(),
    )
}

#[test]
fn diagnostic_exposes_key_and_fields_and_renders_on_demand() {
    let diagnostic = name_not_found();
    assert_eq!(diagnostic.template(), "hir.name_not_found");
    assert_eq!(diagnostic.fields(), &[("name", "total".to_string())]);
    assert_eq!(diagnostic.field("name"), Some("total"));
    assert_eq!(diagnostic.field("missing"), None);
    assert_eq!(diagnostic.message_en(), "Error: Name 'total' was not found");
    assert_eq!(diagnostic.message_ms(), "Ralat: Nama 'total' tidak ditemui");
    assert_eq!(diagnostic.message_in("en"), diagnostic.message_en());
    assert_eq!(diagnostic.message_in("ms"), diagnostic.message_ms());
}

#[test]
fn note_renders_from_catalog_key_and_fields() {
    let note =
        DiagnosticNote::from_catalog("hir.name_not_found", vec![("name", "x".to_string())], None);
    assert_eq!(note.template(), "hir.name_not_found");
    assert_eq!(note.message_en(), "Error: Name 'x' was not found");
    let diagnostic = name_not_found().with_note(note.clone());
    assert_eq!(diagnostic.notes, vec![note]);
}

#[test]
fn source_needle_reads_fields_not_prose() {
    assert_eq!(name_not_found().source_needle().as_deref(), Some("total"));
    let enum_variant = Diagnostic::from_catalog(
        DiagnosticCode::UnknownEnumVariant,
        Severity::Error,
        "hir.enum_variant_not_found",
        vec![
            ("enum_name", "Color".to_string()),
            ("variant", "Teal".to_string()),
        ],
        Span::unknown(),
    );
    assert_eq!(enum_variant.source_needle().as_deref(), Some("Color::Teal"));
    let unrelated = Diagnostic::from_catalog(
        DiagnosticCode::UnknownName,
        Severity::Error,
        "hir.actor_not_defined",
        vec![("actor_name", "A".to_string())],
        Span::unknown(),
    );
    assert_eq!(unrelated.source_needle(), None);
}

fn check_with_lang(lang: Option<&str>) -> String {
    let dir = std::env::temp_dir().join(format!(
        "ldx_diag_fields_{}_{}",
        lang.unwrap_or("default"),
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("main.ldx");
    fs::write(&path, "fn main() -> I64 begin\n    return missing;\nend\n").expect("write");
    let mut command = Command::new(env!("CARGO_BIN_EXE_logicodex"));
    command.env("LOGICODEX_LANG", "both");
    if let Some(lang) = lang {
        command.arg("--lang").arg(lang);
    }
    let output = command.arg("check").arg(&path).output().expect("spawn");
    let _ = fs::remove_dir_all(&dir);
    assert!(!output.status.success());
    ldx::categories(&String::from_utf8_lossy(&output.stderr))
}

#[test]
fn lang_option_selects_diagnostic_language() {
    let default = check_with_lang(None);
    assert_eq!(default, check_with_lang(Some("both")));
    assert!(default
        .contains("Ralat: Nama 'missing' tidak ditemui / Error: Name 'missing' was not found"));
    let ms = check_with_lang(Some("ms"));
    assert!(
        ms.contains("Ralat: Nama 'missing' tidak ditemui\n") || ms.ends_with("tidak ditemui\n")
    );
    assert!(!ms.contains("was not found"));
    let en = check_with_lang(Some("en"));
    assert!(en.contains("Error: Name 'missing' was not found"));
    assert!(!en.contains("tidak ditemui"));
    assert!(
        en.contains("span: main.ldx:2:5-2:20"),
        "span recovery is language independent: {en}"
    );
}

#[test]
fn debug_keeps_the_rendered_message_shape() {
    let debug = format!("{:?}", name_not_found());
    assert!(debug.starts_with("Diagnostic { code: UnknownName, severity: Error, message_ms: "));
    assert!(debug.contains("message_en: \"Error: Name 'total' was not found\""));
    assert!(debug.ends_with("notes: [] }"));
}

/// F-DIAG-001 residual (A26b1): `main.rs` recovers no span from rendered prose.
/// Every `TypeMismatch` diagnostic reaches the CLI with a span from HIR, so the
/// keyword-matching recovery was deleted; this guards against its return.
#[test]
fn main_rs_span_recovery_reads_no_rendered_prose() {
    let source = main_union_source();
    let start = source
        .find("fn is_unknown_span")
        .expect("span recovery section present");
    let end = source[start..]
        .find("fn hir_lowering_error")
        .map(|offset| start + offset)
        .expect("span recovery section end");
    let section = &source[start..end];
    for forbidden in [
        "message_ms()",
        "message_en()",
        "to_lowercase()",
        "semantic_type_mismatch_span",
        "source_span_for_first_line_keyword",
    ] {
        assert!(
            !section.contains(forbidden),
            "span recovery must not match rendered prose: found `{forbidden}`"
        );
    }
}

/// Union of every file the former `src/main.rs` content now lives in:
/// `src/main.rs`, `src/cli/**`, `src/driver.rs`, `src/driver/**`.
fn main_union_source() -> String {
    use std::path::{Path, PathBuf};

    fn collect_rust_files(directory: &Path, files: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(directory).expect("read source directory") {
            let path = entry.expect("read source entry").path();

            if path.is_dir() {
                collect_rust_files(&path, files);
            } else if path.extension().and_then(|value| value.to_str()) == Some("rs") {
                files.push(path);
            }
        }
    }

    let source_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![source_root.join("main.rs"), source_root.join("driver.rs")];
    let mut nested = Vec::new();
    collect_rust_files(&source_root.join("cli"), &mut nested);
    collect_rust_files(&source_root.join("driver"), &mut nested);
    nested.sort();
    files.extend(nested);
    files
        .iter()
        .map(|path| fs::read_to_string(path).expect("read Rust source file"))
        .collect::<Vec<_>>()
        .join("\n")
}
