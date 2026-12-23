//! LEX-BC P0-2 (`OD-LEX-BC-P02-01` section 5): duplicate declarations within
//! one module are rejected before monomorphization.

use std::path::Path;

use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::span::{Diagnostic, DiagnosticCode};
use logicodex::types::TypeRegistry;

const MAIN: &str = "function main() -> I64 begin\n    return 0;\nend\n";
const MAIN_LINES: u32 = 3;

fn lowering_diagnostics(source: &str, module: Option<&str>) -> Vec<Diagnostic> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("load dictionary");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .unwrap_or_else(|error| panic!("parse: {error}\n{source}"));
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut context = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    match module {
        Some(name) => context.lower_module_program_with_metadata(name, program),
        None => context.lower_program_with_metadata(program),
    }
    .err()
    .unwrap_or_default()
}

/// Exactly one diagnostic: the second declaration's source name and line.
fn check(source: &str, module: Option<&str>, name: &str, line: u32) -> Option<String> {
    let found = lowering_diagnostics(source, module);
    let en = format!("Error: Name '{name}' is defined more than once");
    let ms = format!("Ralat: Nama '{name}' ditakrif lebih daripada sekali");
    let ok = matches!(&found[..], [d] if d.code == DiagnosticCode::DuplicateDefinition
        && d.message_en() == en
        && d.message_ms() == ms
        && d.primary_span.start_line == line);
    (!ok).then(|| {
        let got: Vec<_> = found
            .iter()
            .map(|d| (d.code, d.message_en(), d.primary_span.start_line))
            .collect();
        format!("{source:?} ({module:?}): got {got:?}")
    })
}

fn assert_duplicates(cases: &[(&str, &str, u32)]) {
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(source, name, line)| {
            // `main` goes first: a `function` directly after an `extern` line
            // is misparsed (recorded finding in OD-LEX-BC-P02-01).
            check(&format!("{MAIN}{source}"), None, name, line + MAIN_LINES)
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn duplicate_parameter_names_are_rejected() {
    assert_duplicates(&[
        (
            "function f(a: I64, a: I64) -> I64 begin return a; end\n",
            "a",
            1,
        ),
        (
            "function f<T>(a: T, a: T) -> T begin return a; end\n",
            "a",
            1,
        ),
        ("actor w(a: I64, a: I64) begin\nend\n", "a", 1),
        ("extern \"C\" fn e(a: I64, a: I64) -> I64;\n", "a", 1),
    ]);
}

#[test]
fn duplicate_type_parameters_are_rejected() {
    assert_duplicates(&[
        ("function f<T, T>(a: T) -> T begin return a; end\n", "T", 1),
        ("enum E<T, T> begin\n    A(T);\nend\n", "T", 1),
    ]);
}

#[test]
fn duplicate_enum_variants_are_rejected() {
    assert_duplicates(&[
        ("enum E begin\n    A;\n    A;\nend\n", "A", 3),
        ("enum E<T> begin\n    A(T);\n    A;\nend\n", "A", 3),
    ]);
}

#[test]
fn duplicate_types_are_rejected() {
    let s = "struct X begin a: I64; end\n";
    let e = "enum X begin A; end\n";
    let g = "enum X<T> begin B(T); end\n";
    for (first, second) in [(s, s), (s, e), (e, g), (g, s), (e, e), (g, g)] {
        assert_duplicates(&[(&format!("{first}{second}"), "X", 2)]);
    }
}

#[test]
fn duplicate_callables_are_rejected() {
    let f = "function f(a: I64) -> I64 begin return a; end\n";
    let g = "function f<T>(a: T) -> T begin return a; end\n";
    let x = "extern \"C\" fn f(a: I64) -> I64;\n";
    let y = "extern \"C\" fn f(a: I32) -> I64;\n";
    for (first, second) in [(f, g), (g, f), (g, g), (f, x), (g, x), (x, y)] {
        assert_duplicates(&[(&format!("{first}{second}"), "f", 2)]);
    }
}

#[test]
fn a_struct_and_a_callable_cannot_share_a_name() {
    let s = "struct f begin a: I64; end\n";
    let f = "function f(a: I64) -> I64 begin return a; end\n";
    let g = "function f<T>(a: T) -> T begin return a; end\n";
    let x = "extern \"C\" fn f(a: I64) -> I64;\n";
    for (first, second) in [(s, f), (f, s), (s, g), (g, s), (s, x), (x, s)] {
        assert_duplicates(&[(&format!("{first}{second}"), "f", 2)]);
    }
}

#[test]
fn imported_modules_are_checked_and_report_the_source_name() {
    let f = "function f() -> I64 begin return 1; end\n";
    let cases = [
        (format!("{f}{f}"), "f", 2),
        (
            "function f(a: I64, a: I64) -> I64 begin return a; end\n".to_string(),
            "a",
            1,
        ),
    ];
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(source, name, line)| check(source, Some("m"), name, *line))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn owner_stated_exceptions_stay_accepted() {
    let x = "extern \"C\" fn e(a: I64) -> I64;\n";
    let renamed = "extern \"C\" fn e(b: I64) -> I64;\n";
    let f = "function f() -> I64 begin return 1; end\n";
    for source in [
        format!("{MAIN}enum f begin A; end\n{f}"),
        format!("{MAIN}enum f<T> begin B(T); end\n{f}"),
        format!("{MAIN}{x}{x}"),
        format!("{MAIN}{x}{renamed}"),
        format!("actor f() begin\nend\nfunction f() -> I64 begin return 1; end\n{MAIN}"),
        format!("actor S() begin\nend\nstruct S begin a: I64; end\n{MAIN}"),
    ] {
        let found = lowering_diagnostics(&source, None);
        assert!(
            found.is_empty(),
            "{source:?}: {:?}",
            found.iter().map(|d| d.message_en()).collect::<Vec<_>>()
        );
    }
}

#[test]
fn malay_syntax_duplicates_are_rejected() {
    assert_duplicates(&[
        (
            "FUNGSI f(a: I64, a: I64) -> I64 MULA\n    PULANG a;\nTAMAT\n",
            "a",
            1,
        ),
        ("ENUM E MULA\n    A;\n    A;\nTAMAT\n", "A", 3),
    ]);
}
