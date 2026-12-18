#[test]
fn canonical_semantic_authority_is_explicit() {
    let main_source = include_str!("../src/driver.rs");
    let main_union = main_union_source();
    let codegen_source = include_str!("../src/codegen.rs");
    let gate_source = include_str!("../src/semantic_gate.rs");
    let lifecycle_doc = include_str!("../docs/architecture/semantic-lifecycle-status.md");

    assert!(
        main_source.contains("semantic_gate::SemanticContext"),
        "main compiler paths must use the canonical HIR semantic gate"
    );
    assert!(
        codegen_source.contains("crate::semantic_gate::validate_lowered_module"),
        "codegen must retain its defensive semantic boundary"
    );
    assert!(
        main_source.contains("codegen::compile_validated(")
            && main_source.contains("check_lowered_module_for_codegen(")
            && !main_union.contains("codegen::compile_lowered")
            && !main_union.contains("codegen::compile("),
        "production codegen must validate once and consume ValidatedHir"
    );
    assert!(
        !codegen_source.contains("PLAIN_HIR_CODEGEN_RETIRED")
            && !codegen_source.contains("Non-fatal: continue codegen"),
        "plain-HIR codegen entry must stay deleted and gate failures must be fatal"
    );
    assert!(
        gate_source.contains("ACTIVE / CANONICAL MEANING AUTHORITY"),
        "canonical semantic authority marker is missing"
    );
    assert!(
        lifecycle_doc.contains("semantic.rs::Analyzer")
            && lifecycle_doc.contains("LegacyReferenceOnly")
            && lifecycle_doc.contains("semantic.rs::SemanticError")
            && lifecycle_doc.contains("Active"),
        "semantic lifecycle classification record is incomplete"
    );
}

#[test]
fn retired_ast_analyzer_is_not_wired_into_main_or_codegen() {
    let main_source = main_union_source();
    let codegen_source = include_str!("../src/codegen.rs");

    assert!(
        !main_source.contains("Analyzer::"),
        "retired AST Analyzer must not be wired into the main compiler"
    );
    assert!(
        !codegen_source.contains("Analyzer::"),
        "retired AST Analyzer must not be wired into codegen"
    );
}

#[test]
fn future_reserved_semantic_subsystem_stays_outside_production_wiring() {
    use std::fs;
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

    let excluded = [
        source_root.join("semantic/type_checker.rs"),
        source_root.join("semantic/coercion.rs"),
        source_root.join("semantic/registry.rs"),
    ];

    let forbidden = [
        "TypeChecker::new",
        "semantic::type_checker::TypeChecker",
        "type_checker::TypeChecker",
        "CoercionEngine::new",
        "semantic::coercion::CoercionEngine",
        "TypeInspector::new",
        "semantic::registry::TypeInspector",
    ];

    let mut source_files = Vec::new();
    collect_rust_files(&source_root, &mut source_files);

    for path in source_files {
        if excluded.contains(&path) {
            continue;
        }

        let source = fs::read_to_string(&path).expect("read Rust source file");

        for symbol in forbidden {
            assert!(
                !source.contains(symbol),
                "FutureReserved semantic symbol `{symbol}` is wired in {}",
                path.display()
            );
        }
    }
}

fn production_rust_sources() -> Vec<(std::path::PathBuf, String)> {
    use std::fs;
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
    let mut files = Vec::new();
    collect_rust_files(&source_root, &mut files);
    files
        .into_iter()
        .map(|path| {
            let source = fs::read_to_string(&path).expect("read Rust source file");
            (path, source)
        })
        .collect()
}

fn non_comment_lines(source: &str) -> impl Iterator<Item = &str> {
    source
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//"))
}

#[test]
fn community_paths_do_not_depend_on_enterprise_semantics() {
    for (path, source) in production_rust_sources() {
        for line in non_comment_lines(&source) {
            assert!(
                !line.to_ascii_lowercase().contains("enterprise"),
                "community compiler path depends on Enterprise surface in {}: `{line}`",
                path.display()
            );
        }
    }
}

#[test]
fn dormant_future_reserved_surfaces_are_not_activated() {
    let inventory = include_str!("../docs/architecture/code-lifecycle-inventory.md");
    assert!(
        inventory.contains("`src/codegen_contract.rs`: crate-level `dead_code` | FutureReserved")
            && inventory.contains("`src/types.rs::LegacyType` | FutureReserved"),
        "FutureReserved lifecycle classification record is incomplete"
    );

    let dormant: [(&str, &[&str]); 2] = [
        ("src/codegen_contract.rs", &["codegen_contract::"]),
        ("src/types.rs", &["LegacyType"]),
    ];

    for (path, source) in production_rust_sources() {
        for (owner, symbols) in dormant {
            if path.ends_with(owner) {
                continue;
            }
            for line in non_comment_lines(&source) {
                for symbol in symbols {
                    assert!(
                        !line.contains(symbol),
                        "FutureReserved surface `{symbol}` is activated in {}",
                        path.display()
                    );
                }
            }
        }
    }
}

/// Union of every file the former `src/main.rs` content now lives in:
/// `src/main.rs`, `src/cli/**`, `src/driver.rs`, `src/driver/**`.
fn main_union_source() -> String {
    use std::fs;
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
