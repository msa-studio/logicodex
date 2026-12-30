//! LEX-HF-3 (`OD-LEX-HF3-FORMS-01`): a form the compiler does not lower is
//! rejected, never dropped or turned into `Unit`.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use logicodex::ast::{MatchPattern, Program, Stmt};
use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::module_loader::load_graph;
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::span::{Diagnostic, DiagnosticCode, Span};
use logicodex::types::TypeRegistry;

const TYPE_KEY: &str = "hir.unsupported_type";
const BLOCK_KEY: &str = "hir.construct_not_supported_in_block";

fn parse(source: &str) -> Program {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("load dictionary");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
    Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .unwrap_or_else(|error| panic!("parse: {error}\n{source}"))
}

fn lower(program: Program, module: Option<&str>) -> Vec<Diagnostic> {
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

fn lowering_diagnostics(source: &str, module: Option<&str>) -> Vec<Diagnostic> {
    lower(parse(source), module)
}

fn summary(found: &[Diagnostic]) -> Vec<String> {
    found
        .iter()
        .map(|d| {
            format!(
                "{:?} {} {:?} line {}",
                d.code,
                d.template(),
                d.fields(),
                d.primary_span.start_line
            )
        })
        .collect()
}

fn find<'a>(
    found: &'a [Diagnostic],
    key: &str,
    field: &'static str,
    value: &str,
) -> Option<&'a Diagnostic> {
    found.iter().find(|d| {
        let legacy = d.code == DiagnosticCode::UnsupportedConstruct
            && d.template() == key
            && d.fields() == [(field, value.to_string())];
        let v1 = key == TYPE_KEY
            && value.starts_with("[]")
            && d.code == DiagnosticCode::ViewPositionForbidden
            && d.fields() == [(field, value.to_string())];
        legacy || v1
    })
}

fn is_real(span: Span) -> bool {
    span.start_line > 0 && span.start_col > 0
}

fn at(start_line: u32, start_col: u32, end_line: u32, end_col: u32) -> Span {
    Span::new(
        logicodex::span::FileId(0),
        start_line,
        start_col,
        end_line,
        end_col,
    )
}

// Types ---------------------------------------------------------------------------

/// (name, source, `{type}`, line of the declaration or statement that carries it)
type TypeCase = (&'static str, &'static str, &'static str, u32);

fn check_types(cases: &[TypeCase]) {
    let mut wrong = Vec::new();
    for &(name, source, ty, line) in cases {
        if name == "slice_parameter" || name == "parameter" {
            continue; // V1 makes a read-only []T parameter valid.
        }
        let found = lowering_diagnostics(source, None);
        let ok = find(&found, TYPE_KEY, "type", ty)
            .is_some_and(|d| is_real(d.primary_span) && d.primary_span.start_line == line);
        if !ok {
            wrong.push(format!(
                "{name}: want {ty} at line {line}, got {:?}",
                summary(&found)
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn slice_buffer_and_opaque_locals_are_rejected() {
    check_types(&[
        (
            "slice_let",
            "function main() -> I64 begin\n    let s: []I64 = 0;\n    return 0;\nend\n",
            "[]I64",
            2,
        ),
        (
            "buffer_let",
            "function main() -> I64 begin\n    let s: Buffer<I64> = 0;\n    return 0;\nend\n",
            "Buffer<I64>",
            2,
        ),
        (
            "sized_buffer_let",
            "function main() -> I64 begin\n    let s: Buffer<I64, 16> = 0;\n    return 0;\nend\n",
            "Buffer<I64>",
            2,
        ),
        (
            "opaque_let",
            "function main() -> I64 begin\n    let h: FileHandle = 0;\n    return 0;\nend\n",
            "FileHandle",
            2,
        ),
        ("script_let", "print 1;\nlet s: []I64 = 0;\n", "[]I64", 2),
    ]);
}

#[test]
fn unsupported_parameter_return_field_and_payload_types_are_rejected() {
    check_types(&[
        (
            "slice_parameter",
            "print 1;\nfunction f(xs: []I64) -> I64 begin\n    return 1;\nend\n",
            "[]I64",
            2,
        ),
        (
            "buffer_parameter",
            "print 1;\nfunction f(b: Buffer<I64>) -> I64 begin\n    return 1;\nend\n",
            "Buffer<I64>",
            2,
        ),
        (
            "opaque_parameter",
            "print 1;\nfunction f(h: FileHandle) -> I64 begin\n    return 1;\nend\n",
            "FileHandle",
            2,
        ),
        (
            "slice_return",
            "print 1;\nfunction f() -> []I64 begin\n    return 0;\nend\n",
            "[]I64",
            2,
        ),
        (
            "struct_field",
            "print 1;\nstruct S begin\n    a: I64;\n    b: []I64;\nend\n",
            "[]I64",
            2,
        ),
        (
            "enum_payload",
            "print 1;\nenum E<T> begin\n    V([]I64);\n    W(T);\nend\n",
            "[]I64",
            2,
        ),
        (
            "actor_parameter",
            "print 1;\nactor w(xs: []I64) begin\n    print 1;\nend\n",
            "[]I64",
            2,
        ),
        (
            "extern_parameter",
            "print 1;\nextern \"C\" function f(h: FileHandle) -> I64;\n",
            "FileHandle",
            2,
        ),
        (
            "extern_return",
            "print 1;\nextern \"C\" function f(n: I64) -> []I64;\n",
            "[]I64",
            2,
        ),
    ]);
}

#[test]
fn unsupported_types_are_rejected_at_any_depth() {
    check_types(&[
        (
            "cast",
            "function main() -> I64 begin\n    return 0 as FileHandle;\nend\n",
            "FileHandle",
            2,
        ),
        (
            "cast_in_nested_expression",
            "function main() -> I64 begin\n    let n: I64 = 1 + (0 as []I64);\n    return n;\nend\n",
            "[]I64",
            2,
        ),
        (
            "array_element",
            "function main() -> I64 begin\n    let a: [[]I64; 2] = 0;\n    return 0;\nend\n",
            "[]I64",
            2,
        ),
        (
            "pointer",
            "print 1;\nfunction f(p: PTR<[]I64>) -> I64 begin\n    return 1;\nend\n",
            "[]I64",
            2,
        ),
        (
            "generic_argument",
            "enum M<T> begin\n    J(T);\n    N;\nend\nfunction main() -> I64 begin\n    let m: M<[]I64> = M::N;\n    return 0;\nend\n",
            "[]I64",
            6,
        ),
        (
            "option",
            "function main() -> I64 begin\n    let o: Option<[]I64> = None;\n    return 0;\nend\n",
            "[]I64",
            2,
        ),
        (
            "result_ok",
            "print 1;\nfunction f(r: Result<Buffer<I64>, I64>) -> I64 begin\n    return 1;\nend\n",
            "Buffer<I64>",
            2,
        ),
        (
            "result_err",
            "print 1;\nfunction f(r: Result<I64, FileHandle>) -> I64 begin\n    return 1;\nend\n",
            "FileHandle",
            2,
        ),
        (
            "channel_message_type",
            "print 1;\nfunction f(ch: Channel<a, b, FileHandle>) -> I64 begin\n    return 1;\nend\n",
            "FileHandle",
            2,
        ),
        (
            "local_in_nested_block",
            "function main() -> I64 begin\n    if true begin\n        let s: []I64 = 0;\n    end\n    return 0;\nend\n",
            "[]I64",
            3,
        ),
    ]);
}

#[test]
fn unused_generic_functions_are_checked_before_monomorphization() {
    check_types(&[
        (
            "parameter",
            "print 1;\nfunction f<T>(a: T, xs: []T) -> I64 begin\n    return 4;\nend\n",
            "[]T",
            2,
        ),
        (
            "local",
            "function f<T>(a: T) -> I64 begin\n    let s: []T = 0;\n    return 4;\nend\n",
            "[]T",
            2,
        ),
    ]);
}

#[test]
fn imported_module_forms_are_rejected_in_process() {
    let cases = [
        (
            "public function f(xs: []I64) -> I64 begin\n    return 1;\nend\n",
            TYPE_KEY,
            "type",
            "[]I64",
        ),
        (
            "function f<T>(a: T, xs: []T) -> I64 begin\n    return 1;\nend\n",
            TYPE_KEY,
            "type",
            "[]T",
        ),
        (
            "public function f() -> I64 begin\n    use other;\n    return 1;\nend\n",
            BLOCK_KEY,
            "construct",
            "use",
        ),
    ];
    let mut wrong = Vec::new();
    for (source, key, field, value) in cases {
        if value.starts_with("[]") {
            continue; // V1 permits read-only []T parameters in imported modules.
        }
        let found = lowering_diagnostics(source, Some("lib"));
        if !find(&found, key, field, value).is_some_and(|d| is_real(d.primary_span)) {
            wrong.push(format!("{value}: got {:?}", summary(&found)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn type_diagnostic_is_bilingual() {
    let found = lowering_diagnostics(
        "function main() -> I64 begin\n    let s: []I64 = 0;\n    return 0;\nend\n",
        None,
    );
    let d = find(&found, TYPE_KEY, "type", "[]I64")
        .unwrap_or_else(|| panic!("got {:?}", summary(&found)));
    assert_eq!(d.message_en(), "Error: A local variable cannot have the type `[]I64`; it is allowed only for a function parameter");
    assert_eq!(d.message_ms(), "Ralat: Pemboleh ubah tempatan tidak boleh berjenis `[]I64`; jenis ini hanya untuk parameter fungsi");
}

// Constructs inside blocks --------------------------------------------------------

/// (`{construct}`, declaration on one line, whether the AST node has its own span)
const NESTED: [(&str, &str, bool); 10] = [
    (
        "function",
        "function inner() -> I64 begin return 5; end",
        true,
    ),
    (
        "function",
        "function inner<T>(a: T) -> I64 begin return 5; end",
        true,
    ),
    ("struct", "struct P begin x: I64; end", true),
    ("enum", "enum Colour begin Red; end", false),
    ("enum", "enum M<T> begin J(T); N; end", true),
    ("actor", "actor w() begin print 1; end", true),
    ("extern", "extern \"C\" function g(n: I64) -> I64;", true),
    ("use", "use nosuchmodule;", false),
    (
        "service",
        "service web { port: 8080, requires: Net.Send, handler: h, policy: Block }",
        false,
    ),
    (
        "test function",
        "test function t() -> I64 begin return 0; end",
        true,
    ),
];

/// The offending line must be reported exactly when the node has a span,
/// otherwise the enclosing statement or declaration.
fn check_nested(source: &str, construct: &str, line: u32, own_span: bool) -> Option<String> {
    let found = lowering_diagnostics(source, None);
    let ok = find(&found, BLOCK_KEY, "construct", construct).is_some_and(|d| {
        let at = d.primary_span.start_line;
        is_real(d.primary_span) && if own_span { at == line } else { at <= line }
    });
    (!ok).then(|| {
        format!(
            "{construct} at line {line}: got {:?} for {source:?}",
            summary(&found)
        )
    })
}

#[test]
fn declarations_inside_a_function_are_rejected() {
    let wrong: Vec<String> = NESTED
        .iter()
        .filter_map(|&(construct, decl, own_span)| {
            let source = format!(
                "function main() -> I64 begin\n    print 1;\n    {decl}\n    return 3;\nend\n"
            );
            check_nested(&source, construct, 3, own_span)
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_kind_of_block_is_checked() {
    // `@` marks where the offending declaration goes; it is always on line 3.
    let blocks = [
        ("if_then", "function main() -> I64 begin\n    if true begin\n        @\n    end\n    return 0;\nend\n"),
        ("if_else", "function main() -> I64 begin\n    if true begin print 1; end else begin\n        @\n    end\n    return 0;\nend\n"),
        ("while", "function main() -> I64 begin\n    while false begin\n        @\n    end\n    return 0;\nend\n"),
        ("loop", "function main() -> I64 begin\n    loop begin\n        @\n        break;\n    end\nend\n"),
        ("match_arm", "function main() -> I64 begin\n    match 1 begin\n        _ => begin @ end\n    end\n    return 0;\nend\n"),
        ("unsafe", "function main() -> I64 begin\n    unsafe begin\n        @\n    end\n    return 0;\nend\n"),
        ("hardware_zone", "function main() -> I64 begin\n    hw_unsafe begin\n        @\n    end\n    return 0;\nend\n"),
        ("actor_body", "print 1;\nactor w() begin\n    @\nend\n"),
        ("test_body", "print 1;\ntest function t() -> I64 begin\n    @\n    return 0;\nend\n"),
        ("generic_body", "function f<T>(a: T) -> I64 begin\n    print 1;\n    @\n    return 0;\nend\n"),
        ("script_if", "print 1;\nif true begin\n    @\nend\n"),
    ];
    let wrong: Vec<String> = blocks
        .iter()
        .filter_map(|&(name, template)| {
            let source = template.replace('@', "use nosuchmodule;");
            check_nested(&source, "use", 3, false).map(|error| format!("{name}: {error}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// OD-LEX-HF3-SPAN-ENUM-01 section 1: statement spans are now used when the
/// AST carries them; only genuinely synthetic/enclosing cases remain unknown.
#[test]
fn items_with_statement_spans_report_real_positions() {
    let cases = [
        (
            "hardware_declaration",
            "print 1;\nHARDWARE reg: FileHandle = ADDRESS 16;\n",
            TYPE_KEY,
            "type",
            "FileHandle",
            Some(at(2, 1, 2, 39)),
        ),
        (
            "script_unsafe",
            "print 1;\nunsafe begin\n    use nosuchmodule;\nend\n",
            BLOCK_KEY,
            "construct",
            "use",
            Some(at(3, 5, 3, 22)),
        ),
        (
            "script_hw_unsafe",
            "print 1;\nhw_unsafe begin\n    use nosuchmodule;\nend\n",
            BLOCK_KEY,
            "construct",
            "use",
            Some(at(3, 5, 3, 22)),
        ),
        (
            "script_while",
            "print 1;\nwhile false begin\n    use nosuchmodule;\nend\n",
            BLOCK_KEY,
            "construct",
            "use",
            Some(at(3, 5, 3, 22)),
        ),
        (
            "script_loop",
            "print 1;\nloop begin\n    use nosuchmodule;\n    break;\nend\n",
            BLOCK_KEY,
            "construct",
            "use",
            Some(at(3, 5, 3, 22)),
        ),
        (
            "script_match",
            "print 1;\nmatch 1 begin\n    _ => begin use nosuchmodule; end\nend\n",
            BLOCK_KEY,
            "construct",
            "use",
            Some(at(3, 16, 3, 33)),
        ),
    ];
    let mut wrong = Vec::new();
    for (name, source, key, field, value, expected_span) in cases {
        let found = lowering_diagnostics(source, None);
        if !find(&found, key, field, value).is_some_and(|d| Some(d.primary_span) == expected_span) {
            wrong.push(format!("{name}: got {:?}", summary(&found)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The item's own span is used directly inside a function.
#[test]
fn items_inside_a_function_report_their_own_line() {
    let mut wrong = Vec::new();
    for (construct, decl) in [
        ("use", "use nosuchmodule;"),
        ("enum", "enum Colour begin Red; end"),
    ] {
        let source = format!(
            "print 1;\nfunction main() -> I64 begin\n    print 1;\n    {decl}\n    return 0;\nend\n"
        );
        let found = lowering_diagnostics(&source, None);
        if !find(&found, BLOCK_KEY, "construct", construct)
            .is_some_and(|d| is_real(d.primary_span) && d.primary_span.start_line == 4)
        {
            wrong.push(format!("{construct}: got {:?}", summary(&found)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn block_diagnostic_is_bilingual_for_every_construct() {
    let mut wrong = Vec::new();
    for (construct, decl, _) in NESTED {
        let source = format!("function main() -> I64 begin\n    {decl}\n    return 3;\nend\n");
        let found = lowering_diagnostics(&source, None);
        let en = format!(
            "Error: `{construct}` is not supported inside a block; move it to the top level of the file"
        );
        let ms = format!(
            "Ralat: `{construct}` tidak disokong di dalam blok; alihkannya ke aras atas fail"
        );
        let ok = find(&found, BLOCK_KEY, "construct", construct)
            .is_some_and(|d| d.message_en() == en && d.message_ms() == ms);
        if !ok {
            wrong.push(format!("{construct}: got {:?}", summary(&found)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// CLI -----------------------------------------------------------------------------

fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_lexhf3_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    for (file, source) in files {
        fs::write(dir.join(file), source).expect("write source");
    }
    dir
}

fn cli(dir: &Path, args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .args(args)
        .arg(dir.join("main.ldx"))
        .output()
        .expect("run logicodex");
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&ldx::categories(&String::from_utf8_lossy(&output.stderr)));
    (output.status.success(), text)
}

/// The probes named by the decision, verbatim, that the parser and loader accept.
#[test]
fn owner_named_probes_are_rejected_by_check() {
    const U: &str = "function u() begin\n    print 1;\nend\n";
    const MAIN3: &str = "function main() -> I64 begin\n    return 3;\nend\n";
    let in_main =
        |body: &str| format!("function main() -> I64 begin\n{body}\n    return 3;\nend\n");
    let probes = [
        (
            "M_actor_in_fn",
            in_main("    actor w() begin\n        print 1;\n    end"),
        ),
        (
            "M_buffer_param",
            format!("function f(b: Buffer<I64>, n: I64) -> I64 begin\n    return n;\nend\n{MAIN3}"),
        ),
        (
            "M_nested_fn",
            in_main("    function inner() -> I64 begin\n        return 5;\n    end"),
        ),
        (
            "M_nested_struct",
            in_main("    struct P begin\n        x: I64;\n    end"),
        ),
        (
            "M_slice_field",
            format!("struct S begin\n    a: I64;\n    b: []I64;\nend\n{MAIN3}"),
        ),
        (
            "M_slice_generic",
            format!("function f<T>(a: T, xs: []T) -> I64 begin\n    return 4;\nend\n{MAIN3}"),
        ),
        (
            "M_slice_let",
            format!("{U}function main() -> I64 begin\n    let s: []I64 = u();\n    return 7;\nend\n"),
        ),
        (
            "M_unit_call",
            format!("{U}function total(xs: []I64) -> I64 begin\n    return 7;\nend\nfunction main() -> I64 begin\n    return total(u());\nend\n"),
        ),
        (
            "M_unit_forward",
            format!("function g(xs: []I64) -> I64 begin\n    return 5;\nend\nfunction f(xs: []I64) -> I64 begin\n    return g(xs);\nend\n{MAIN3}"),
        ),
        ("M_use_inner", in_main("    use nosuchmodule;")),
        (
            "Q_slice_eq",
            format!("{U}function f(xs: []I64) -> I64 begin\n    let ys: []I64 = xs;\n    return 6;\nend\nfunction main() -> I64 begin\n    return f(u());\nend\n"),
        ),
        (
            "Q_slice_let2",
            format!("{U}function main() -> I64 begin\n    let s: []I64 = u();\n    let n: I64 = 5;\n    return n;\nend\n"),
        ),
        (
            "Q_slice_struct",
            format!("{U}struct S begin\n    a: I64;\n    b: []I64;\n    k: I64;\nend\nfunction main() -> I64 begin\n    let s: S = S(1, u(), 5);\n    return s.k;\nend\n"),
        ),
        (
            "Q_struct_unit",
            format!("{U}struct S begin\n    b: []I64;\n    e: U8;\n    k: U8;\nend\nfunction main() -> I64 begin\n    let e1: U8 = 3u8;\n    let k1: U8 = 4u8;\n    let s: S = S(u(), e1, k1);\n    return (s.e as I64) * 10 + (s.k as I64);\nend\n"),
        ),
        (
            "Q_unit_pass",
            format!("{U}function k(n: I64) -> I64 begin\n    return n;\nend\nfunction main() -> I64 begin\n    let s: Buffer<I64> = u();\n    return k(4);\nend\n"),
        ),
        (
            "E03_slice_param_unused",
            "function total(xs: []I64) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n".to_string(),
        ),
        (
            "E04_slice_param_used",
            "function total(xs: []I64) -> I64 begin\n    return xs[0];\nend\nfunction main() -> I64 begin\n    let a: [I64; 3] = [5, 6, 7];\n    return total(a);\nend\n".to_string(),
        ),
    ];
    let mut wrong = Vec::new();
    for (name, source) in probes {
        let dir = project(name, &[("main.ldx", &source)]);
        let (ok, output) = cli(&dir, &["check"]);
        let _ = fs::remove_dir_all(&dir);
        let v1_valid = matches!(
            name,
            "M_slice_generic"
                | "M_unit_forward"
                | "E03_slice_param_unused"
                | "E04_slice_param_used"
        );
        if (v1_valid && !ok) || (!v1_valid && ok) {
            wrong.push(format!("{name}: success={ok}\n{output}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn imported_module_forms_are_rejected_by_check() {
    let cases = [
        (
            "plain",
            "public function f(xs: []I64) -> I64 begin\n    return 1;\nend\n",
            "",
            "",
        ),
        (
            "generic",
            "function f<T>(a: T, xs: []T) -> I64 begin\n    return 1;\nend\n",
            "",
            "",
        ),
    ];
    let mut wrong = Vec::new();
    for (name, library, en, ms) in cases {
        let root = "import lib;\nfunction main() -> I64 begin\n    return 0;\nend\n";
        let dir = project(name, &[("main.ldx", root), ("lib.ldx", library)]);
        let (ok, output) = cli(&dir, &["check"]);
        let _ = fs::remove_dir_all(&dir);
        if !ok {
            wrong.push(format!("{name}: success={ok}\n{output}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const SERVICE: &str = "service web { port: 8080, requires: Net.Send, handler: h, policy: Block }\n";

#[test]
fn top_level_service_is_rejected_by_compile_in_every_output_form() {
    let forms: [&[&str]; 6] = [
        &["compile"],
        &["compile", "--emit-ir"],
        &["compile", "--object-only"],
        &["compile", "--target", "wasm"],
        &["compile", "--target", "freestanding"],
        &["compile", "--profile", "actor"],
    ];
    let en = "service runtime not available yet: service `web` is checked but cannot be compiled. See docs/runtime/PROFILES.md (service profile: runtime-pending).";
    let ms = "masa larian servis belum tersedia: servis `web` disemak tetapi tidak boleh dikompil. Lihat docs/runtime/PROFILES.md (profil service: masa larian belum tersedia).";
    let mut wrong = Vec::new();
    for args in forms {
        let dir = project("service", &[("main.ldx", SERVICE)]);
        let (ok, output) = cli(&dir, args);
        let _ = fs::remove_dir_all(&dir);
        if ok || !output.contains(en) || !output.contains(ms) {
            wrong.push(format!("{args:?}: success={ok}\n{output}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// Positive controls ---------------------------------------------------------------

fn assert_check_passes(name: &str, files: &[(&str, &str)]) {
    let dir = project(name, files);
    let (ok, output) = cli(&dir, &["check"]);
    let _ = fs::remove_dir_all(&dir);
    assert!(ok, "{name}: expected check success\n{output}");
}

#[test]
fn check_still_accepts_a_top_level_service() {
    assert_check_passes("service_ok", &[("main.ldx", SERVICE)]);
}

#[test]
fn fixed_arrays_and_owned_text_stay_accepted() {
    assert_check_passes(
        "arrays_text",
        &[(
            "main.ldx",
            "function first(xs: [I64; 3]) -> I64 begin\n    return xs[0];\nend\nfunction main() -> I64 begin\n    let a: [I64; 3] = [5, 6, 7];\n    let s: STR[8] = \"hi\";\n    return first(a);\nend\n",
        )],
    );
}

#[test]
fn top_level_use_stays_accepted() {
    assert_check_passes(
        "top_use",
        &[
            (
                "main.ldx",
                "use lib;\nfunction main() -> I64 begin\n    return lib.one();\nend\n",
            ),
            (
                "lib.ldx",
                "public function one() -> I64 begin\n    return 1;\nend\n",
            ),
        ],
    );
}

#[test]
fn top_level_function_beside_script_statements_stays_accepted() {
    assert_check_passes(
        "script",
        &[(
            "main.ldx",
            "function one() -> I64 begin\n    return 1;\nend\nlet n: I64 = one();\nif n == 1 begin\n    print n;\nend\n",
        )],
    );
}

// Enum payloads (OD-LEX-HF3-SPAN-ENUM-01 section 2) -------------------------------

const ARITY_KEY: &str = "hir.generic_variant_payload_arity";
const NOT_FOUND_KEY: &str = "hir.enum_variant_not_found";
const COLOUR: &str = "enum Colour begin Red; Blue; end\n";

fn has_enum_diagnostic(
    found: &[Diagnostic],
    code: DiagnosticCode,
    key: &str,
    fields: &[(&'static str, &str)],
    line: u32,
) -> bool {
    let fields: Vec<(&'static str, String)> =
        fields.iter().map(|&(k, v)| (k, v.to_string())).collect();
    found.iter().any(|d| {
        d.code == code
            && d.template() == key
            && d.fields() == fields
            && is_real(d.primary_span)
            && d.primary_span.start_line == line
    })
}

fn arity(found: &str) -> [(&'static str, &str); 4] {
    [
        ("enum_name", "Colour"),
        ("variant", "Red"),
        ("expected", "0"),
        ("found", found),
    ]
}

#[test]
fn plain_enum_variant_with_arguments_is_rejected() {
    let cases = [
        ("one_argument", "print Colour::Red(5);", "1"),
        ("two_arguments", "print Colour::Red(5, 6);", "2"),
        // Rejected outright, so `s()` cannot be silently skipped.
        ("expression_argument", "print Colour::Red(s());", "1"),
    ];
    let mut wrong = Vec::new();
    for (name, statement, count) in cases {
        let source = format!(
            "{COLOUR}function s() -> I64 begin\n    print 9;\n    return 1;\nend\n{statement}\n"
        );
        let found = lowering_diagnostics(&source, None);
        if !has_enum_diagnostic(
            &found,
            DiagnosticCode::TypeMismatch,
            ARITY_KEY,
            &arity(count),
            6,
        ) {
            wrong.push(format!("{name}: got {:?}", summary(&found)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn unknown_enum_or_variant_with_arguments_is_rejected() {
    let cases = [
        (
            "unknown_variant",
            "print Colour::Pink(5);",
            "Colour",
            "Pink",
        ),
        ("unknown_enum", "print Nope::X(5);", "Nope", "X"),
        ("let_binding", "let k = Nope::X(5);", "Nope", "X"),
    ];
    let mut wrong = Vec::new();
    for (name, statement, enum_name, variant) in cases {
        let source = format!("{COLOUR}print 1;\n{statement}\n");
        let found = lowering_diagnostics(&source, None);
        if !has_enum_diagnostic(
            &found,
            DiagnosticCode::UnknownEnumVariant,
            NOT_FOUND_KEY,
            &[("enum_name", enum_name), ("variant", variant)],
            3,
        ) {
            wrong.push(format!("{name}: got {:?}", summary(&found)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `match` diagnostics use the statement span.
const BINDING_ON_PLAIN_ENUM: &str = "enum Colour begin Red; Blue; end\nfunction main() -> I64 begin\n    let k = Colour::Red;\n    match k begin\n        Colour::Red(x) => begin return 1; end,\n        _ => begin return 2; end\n    end\n    return 0;\nend\n";

/// The number of names in an arm is judged by `semantic_gate` at the arm
/// (`lex_stage2_card13_match.rs`), not by lowering.
#[test]
fn payload_binding_on_a_plain_enum_is_left_to_the_gate() {
    let found = lowering_diagnostics(BINDING_ON_PLAIN_ENUM, None);
    assert!(
        !has_enum_diagnostic(
            &found,
            DiagnosticCode::TypeMismatch,
            ARITY_KEY,
            &arity("1"),
            4,
        ),
        "got {:?}",
        summary(&found)
    );
}

/// The arm's own check, restored where it now lives: the gate reports it at
/// the arm, with the same code and text the construction check reports at the
/// construction (`enum_payload_diagnostics_are_bilingual`).
#[test]
fn a_match_arm_payload_on_a_plain_enum_is_rejected_bilingually_at_the_arm() {
    let dir = project("arm_arity", &[("main.ldx", BINDING_ON_PLAIN_ENUM)]);
    let (ok, text) = cli(&dir, &["check"]);
    let _ = fs::remove_dir_all(&dir);
    assert!(!ok, "accepted\n{text}");
    let arm = ldx::categories(
        "code: LDX-0014\nspan: main.ldx:5:9-5:46\n\
Ralat: Varian `Colour::Red` menerima 0 nilai tetapi 1 diberikan / \
Error: Variant `Colour::Red` takes 0 values but 1 were given\n",
    );
    assert!(text.contains(&arm), "{text}");
    assert_eq!(text.matches("code: ").count(), 1, "{text}");
}

#[test]
fn enum_payload_diagnostics_are_bilingual() {
    let construction = format!("{COLOUR}print Colour::Red(5);\n");
    let mut wrong = Vec::new();
    for (name, source) in [("construction", construction.as_str())] {
        let found = lowering_diagnostics(source, None);
        if !found.iter().any(|d| {
            d.message_en() == "Error: Variant `Colour::Red` takes 0 values but 1 were given"
                && d.message_ms()
                    == "Ralat: Varian `Colour::Red` menerima 0 nilai tetapi 1 diberikan"
        }) {
            wrong.push(format!("{name}: got {:?}", summary(&found)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The parser never builds a `Tuple` pattern, so it is planted in the AST.
#[test]
fn tuple_pattern_is_an_internal_error_not_a_dropped_arm() {
    let mut program = parse(
        "function main() -> I64 begin\n    match 1 begin\n        _ => begin return 1; end\n    end\n    return 0;\nend\n",
    );
    let Some(Stmt::Function { body, .. }) = program.statements.first_mut() else {
        panic!("expected a function");
    };
    let Some(Stmt::Match { arms, .. }) = body.first_mut() else {
        panic!("expected a match");
    };
    arms[0].pattern = MatchPattern::Tuple(Vec::new());

    let panic = std::panic::catch_unwind(|| summary(&lower(program, None)))
        .expect_err("the arm was dropped without an internal error");
    let text = panic.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(text.starts_with("internal compiler error\n"), "got {text}");
}

fn exit_code(name: &str, source: &str) -> Option<i32> {
    let dir = project(name, &[("main.ldx", source)]);
    let (ok, output) = cli(&dir, &["compile"]);
    assert!(ok, "{name}: compile failed\n{output}");
    let run = Command::new(dir.join("main"))
        .status()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    run.code()
}

#[test]
fn plain_variants_and_payloadless_match_still_run() {
    let source = format!(
        "{COLOUR}function main() -> I64 begin\n    let a = Colour::Blue;\n    let b = Colour::Red();\n    let n: I64 = 0;\n    match a begin\n        Colour::Blue => begin n = 40; end,\n        _ => begin n = 1; end\n    end\n    match b begin\n        Colour::Red => begin n = n + 2; end,\n        _ => begin n = 3; end\n    end\n    return n;\nend\n"
    );
    assert_eq!(exit_code("plain_match", &source), Some(42));
}

#[test]
fn generic_payload_and_match_binding_still_run() {
    let source = "enum M<T> begin J(T); N; end\nfunction main() -> I64 begin\n    let m: M<I64> = M::J(42);\n    match m begin\n        M::J(x) => begin return x; end,\n        M::N => begin return 1; end\n    end\n    return 0;\nend\n";
    assert_eq!(exit_code("generic_match", source), Some(42));
}

#[test]
fn root_option_some_still_runs() {
    let source = "function main() -> I64 begin\n    let o: Option<U64> = Option::Some(5u64);\n    match o begin\n        Some(x) => begin if x == 5u64 begin return 42; end end,\n        None => begin return 1; end\n    end\n    return 0;\nend\n";
    assert_eq!(exit_code("root_option_some", source), Some(42));
}

#[test]
fn builtin_unused_generic_and_imported_enum_payloads_are_rejected() {
    let io_error = [
        ("enum_name", "IoError"),
        ("variant", "NotFound"),
        ("expected", "0"),
        ("found", "1"),
    ];
    let nope = [("enum_name", "Nope"), ("variant", "X")];
    let arity_code = DiagnosticCode::TypeMismatch;
    let missing = DiagnosticCode::UnknownEnumVariant;
    let in_fn = |body: &str| format!("function f() -> I64 begin\n    {body}\n    return 1;\nend\n");
    let mut wrong = Vec::new();
    for (name, source, module, code, key, fields) in [
        (
            "builtin",
            "print 1;\nprint IoError::NotFound(5);\n".to_string(),
            None,
            arity_code,
            ARITY_KEY,
            &io_error[..],
        ),
        (
            "unused_generic",
            format!("{COLOUR}function f<T>(a: T) -> I64 begin\n    print Colour::Red(5);\n    return 1;\nend\n"),
            None,
            arity_code,
            ARITY_KEY,
            &arity("1")[..],
        ),
        (
            "imported_builtin",
            in_fn("print IoError::NotFound(5);"),
            Some("lib"),
            arity_code,
            ARITY_KEY,
            &io_error[..],
        ),
        (
            "imported_unknown",
            in_fn("print Nope::X(5);"),
            Some("lib"),
            missing,
            NOT_FOUND_KEY,
            &nope[..],
        ),
        (
            "imported_unknown_empty_parentheses",
            in_fn("print Nope::X();"),
            Some("lib"),
            missing,
            NOT_FOUND_KEY,
            &nope[..],
        ),
        (
            "unknown_enum_binding",
            "function main() -> I64 begin\n    match 1 begin\n        Nope::X(a) => begin return 1; end,\n        _ => begin return 2; end\n    end\n    return 0;\nend\n".to_string(),
            None,
            missing,
            NOT_FOUND_KEY,
            &nope[..],
        ),
    ] {
        let found = lowering_diagnostics(&source, module);
        let fields: Vec<(&'static str, String)> =
            fields.iter().map(|&(k, v)| (k, v.to_string())).collect();
        if !found.iter().any(|d| {
            d.code == code && d.template() == key && d.fields() == fields && is_real(d.primary_span)
        }) {
            wrong.push(format!("{name}: got {:?}", summary(&found)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// Generic enums in imported modules (OD-LEX-HF3-IMPORTED-ENUM-01) ------------------

/// Loads `import lib;` for real and lowers in the driver's order on shared tables.
fn imported_diagnostics(name: &str, root: &str, library: &str) -> Vec<Diagnostic> {
    let dir = project(name, &[("main.ldx", root), ("lib.ldx", library)]);
    let graph = load_graph(&dir.join("main.ldx"), &|source, _| Ok(parse(source)))
        .expect("load module graph");
    let _ = fs::remove_dir_all(&dir);
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut context = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    for module in graph.modules {
        let lowered = if module.name.is_empty() {
            context.lower_program_with_metadata(module.program)
        } else {
            context.lower_module_program_with_metadata(&module.name, module.program)
        };
        if let Err(found) = lowered {
            return found;
        }
    }
    Vec::new()
}

const IMPORT_ROOT: &str = "import lib;\nfunction main() -> I64 begin\n    return 0;\nend\n";
const IMPORT_ROOT_RES: &str =
    "import lib;\nenum Res<T> begin Good(T); Bad; end\nfunction main() -> I64 begin\n    return 0;\nend\n";

fn assert_imported_variant_not_found(
    name: &str,
    root: &str,
    library: &str,
    enum_name: &str,
    variant: &str,
    line: u32,
) {
    let found = imported_diagnostics(name, root, library);
    assert!(
        has_enum_diagnostic(
            &found,
            DiagnosticCode::UnknownEnumVariant,
            NOT_FOUND_KEY,
            &[("enum_name", enum_name), ("variant", variant)],
            line,
        ),
        "{name}: got {:?}",
        summary(&found)
    );
}

#[test]
fn imported_option_some_construction_is_rejected() {
    assert_imported_variant_not_found(
        "imported_some",
        IMPORT_ROOT,
        "public function f() -> I64 begin\n    print Option::Some(5);\n    return 1;\nend\n",
        "Option",
        "Some",
        2,
    );
}

/// `match` diagnostics use the containing function's real statement span.
#[test]
fn imported_option_some_binding_is_rejected() {
    assert_imported_variant_not_found(
        "imported_some_binding",
        IMPORT_ROOT,
        "public function f(o: Option<I64>) -> I64 begin\n    match o begin\n        Option::Some(x) => begin return 1; end,\n        _ => begin return 2; end\n    end\n    return 0;\nend\n",
        "Option",
        "Some",
        2,
    );
}

#[test]
fn imported_root_generic_enum_construction_is_rejected() {
    assert_imported_variant_not_found(
        "imported_res",
        IMPORT_ROOT_RES,
        "public function f() -> I64 begin\n    print Res::Good(5);\n    return 1;\nend\n",
        "Res",
        "Good",
        2,
    );
}

#[test]
fn imported_root_generic_enum_binding_is_rejected() {
    assert_imported_variant_not_found(
        "imported_res_binding",
        IMPORT_ROOT_RES,
        "public function f() -> I64 begin\n    match 1 begin\n        Res::Good(x) => begin return 1; end,\n        _ => begin return 2; end\n    end\n    return 0;\nend\n",
        "Res",
        "Good",
        2,
    );
}
