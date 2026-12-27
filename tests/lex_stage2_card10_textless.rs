//! LEX-BC Stage 2 Card 10 (OD-LEX-BC-STAGE2-02 section 3): no message text
//! below the front.

use std::path::{Path, PathBuf};

use logicodex::span::{Diagnostic, DiagnosticCode, DiagnosticNote, Severity, Span};

const FRONT: [&str; 2] = ["driver/render.rs", "messages.rs"];
const TEXT_MAKERS: [&str; 4] = ["message_en", "message_ms", "message_in", "render_pair"];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read src") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn only_the_front_and_tests_make_or_read_message_text() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    files.sort();

    let mut found = Vec::new();
    for path in files {
        let name = path.strip_prefix(&src).expect("under src");
        let name = name.to_string_lossy().replace('\\', "/");
        if FRONT.contains(&name.as_str()) || name.ends_with("tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read source");
        // An inline test module ends the production part of a file.
        let production = text
            .split_once("#[cfg(test)]\nmod ")
            .map_or(text.as_str(), |(before, _)| before);
        for (number, line) in production.lines().enumerate() {
            let used = line
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|word| TEXT_MAKERS.contains(&word));
            if used {
                found.push(format!("src/{name}:{}", number + 1));
            }
        }
    }
    assert!(
        found.is_empty(),
        "text below the front:\n{}",
        found.join("\n")
    );
}

#[test]
fn debug_of_a_diagnostic_shows_data_and_no_text() {
    let diagnostic = Diagnostic::from_catalog(
        DiagnosticCode::UnknownName,
        Severity::Error,
        "hir.name_not_found",
        vec![("name", "total".to_string())],
        Span::unknown(),
    )
    .with_note(DiagnosticNote::from_catalog(
        "hir.name_not_found",
        vec![("name", "other".to_string())],
        None,
    ));
    assert_eq!(
        format!("{diagnostic:?}"),
        "Diagnostic { code: UnknownName, severity: Error, key: \"hir.name_not_found\", \
         fields: [(\"name\", \"total\")], primary_span: Span { file_id: FileId(0), \
         start_line: 0, start_col: 0, end_line: 0, end_col: 0 }, \
         notes: [DiagnosticNote { span: None, key: \"hir.name_not_found\", \
         fields: [(\"name\", \"other\")] }] }"
    );
}
