//! PR-12 built-in generic `Option<T>`, `Result<T, E>` and `IoError`
//! (Amendment A12-1, RFC-B-GEN A12-1.1..A12-1.2, RFC-B-IO IO-2).
//!
//! Every test runs on the active source -> HIR -> `semantic_gate` -> LLVM path
//! through the production CLI. Native-run tests observe real exit codes.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_option_result_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&ldx::categories(&String::from_utf8_lossy(&output.stderr)));
    text
}

fn logicodex(args: &[&str], path: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .args(args)
        .arg(path)
        .output()
        .expect("run logicodex")
}

/// `check` result: (success, rendered output).
fn check(name: &str, source: &str) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["check"], &path);
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

fn assert_ok(name: &str, source: &str) {
    let (ok, out) = check(name, source);
    assert!(ok, "{name}: expected check success\n{out}");
}

fn assert_rejected(name: &str, source: &str, code: &str) -> String {
    let (ok, out) = check(name, source);
    assert!(!ok, "{name}: expected check failure\n{out}");
    assert!(
        out.contains(&format!("code: {code}")),
        "{name}: expected {code}\n{out}"
    );
    out
}

fn root_diagnostics(source: &str) -> Vec<logicodex::span::Diagnostic> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = logicodex::lexer::Lexicon::from_path(&root.join("dict/core_map.json"))
        .expect("load lexicon");
    let tokens = logicodex::lexer::Lexer::new(source, &lexicon)
        .tokenize()
        .expect("tokenize");
    let program = logicodex::parser::Parser::new(tokens)
        .with_pipeline(logicodex::parser::CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let mut symbols = logicodex::hir::SymbolTable::default();
    let mut types = logicodex::types::TypeRegistry::new();
    let mut lowering = logicodex::hir::LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    lowering.lower_program_with_metadata(program).unwrap_err()
}

fn module_diagnostics(module: &str, source: &str) -> Vec<logicodex::span::Diagnostic> {
    graph_diagnostics(&[("lib.ldx", module)], source)
}

fn graph_diagnostics(modules: &[(&str, &str)], source: &str) -> Vec<logicodex::span::Diagnostic> {
    let dir = scratch("unknown_names_module");
    for (file, module) in modules {
        fs::write(dir.join(file), module).expect("write module");
    }
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write root");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = logicodex::lexer::Lexicon::from_path(&root.join("dict/core_map.json"))
        .expect("load lexicon");
    let parse = |text: &str, _path: &std::path::Path| {
        let tokens = logicodex::lexer::Lexer::new(text, &lexicon)
            .tokenize()
            .map_err(|e| e.to_string())?;
        logicodex::parser::Parser::new(tokens)
            .with_pipeline(logicodex::parser::CompilerPipeline::Hir)
            .parse()
            .map_err(|e| e.to_string())
    };
    let graph = logicodex::module_loader::load_graph(&path, &parse).expect("load graph");
    let mut symbols = logicodex::hir::SymbolTable::default();
    let mut types = logicodex::types::TypeRegistry::new();
    let mut lowering = logicodex::hir::LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let diagnostics = match lowering.lower_module_graph(graph, logicodex::hir::TestSelection::All) {
        Ok(_) => Vec::new(),
        Err(logicodex::hir::GraphLoweringError::Diagnostics { diagnostics, .. }) => diagnostics,
        Err(other) => panic!("unexpected graph error: {other:?}"),
    };
    let _ = fs::remove_dir_all(&dir);
    diagnostics
}

fn assert_single_unknown(
    diagnostics: &[logicodex::span::Diagnostic],
    code: logicodex::span::DiagnosticCode,
    key: &str,
    name: &str,
    span: logicodex::span::Span,
) {
    assert_eq!(
        diagnostics.len(),
        1,
        "expected one diagnostic: {diagnostics:?}"
    );
    assert_eq!(diagnostics[0].code, code);
    assert_eq!(diagnostics[0].template(), key);
    assert_eq!(diagnostics[0].primary_span, span);
    let (en, ms) = match code {
        logicodex::span::DiagnosticCode::UnknownFunction => (
            format!("Error: Function '{name}' was not found"),
            format!("Ralat: Fungsi '{name}' tidak ditemui"),
        ),
        logicodex::span::DiagnosticCode::UnknownName => (
            format!("Error: Name '{name}' was not found"),
            format!("Ralat: Nama '{name}' tidak ditemui"),
        ),
        other => panic!("unexpected unknown diagnostic code: {other:?}"),
    };
    assert_eq!(diagnostics[0].message_en(), en);
    assert_eq!(diagnostics[0].message_ms(), ms);
}

#[test]
fn df9_unknown_names_keep_main_diagnostics_in_root_and_imported_module() {
    let cases = [
        (
            "match nofn(3) begin\n    Some(v) => begin PAPAR v; end,\n    None => begin PAPAR 0; end\nend\n",
            logicodex::span::DiagnosticCode::UnknownFunction,
            "hir.function_not_found",
            "nofn",
            ((1, 7, 1, 14), (2, 7, 2, 14)),
        ),
        (
            "match novar begin\n    Ok(v) => begin PAPAR v; end,\n    Err(e) => begin PAPAR e; end\nend\n",
            logicodex::span::DiagnosticCode::UnknownName,
            "hir.name_not_found",
            "novar",
            ((1, 1, 4, 4), (2, 1, 5, 4)),
        ),
        (
            "let o = Some(novar);\n",
            logicodex::span::DiagnosticCode::UnknownName,
            "hir.name_not_found",
            "novar",
            ((1, 1, 1, 21), (2, 1, 2, 21)),
        ),
        (
            "let o = Some(nofn(2));\n",
            logicodex::span::DiagnosticCode::UnknownFunction,
            "hir.function_not_found",
            "nofn",
            ((1, 14, 1, 21), (2, 14, 2, 21)),
        ),
        (
            "let o = nofn(2);\nmatch o begin\n    Some(v) => begin PAPAR v; end,\n    None => begin PAPAR 0; end\nend\n",
            logicodex::span::DiagnosticCode::UnknownFunction,
            "hir.function_not_found",
            "nofn",
            ((1, 9, 1, 16), (2, 9, 2, 16)),
        ),
    ];
    for (source, code, key, name, (root_coords, module_coords)) in cases.iter() {
        let root_diagnostics = root_diagnostics(source);
        let (line, col, end_line, end_col) = root_coords;
        let root_span = logicodex::span::Span::new(
            logicodex::span::FileId(0),
            *line,
            *col,
            *end_line,
            *end_col,
        );
        assert_single_unknown(&root_diagnostics, *code, key, name, root_span);
        let module = format!("public function f() -> I64 begin\n{source}    return 0;\nend\n");
        let root = "import lib;\nPAPAR lib.f();\n";
        let module_diagnostics = module_diagnostics(&module, root);
        let (line, col, end_line, end_col) = module_coords;
        let module_span = logicodex::span::Span::new(
            logicodex::span::FileId(0),
            *line,
            *col,
            *end_line,
            *end_col,
        );
        assert_single_unknown(&module_diagnostics, *code, key, name, module_span);
    }
}

const DEFER_GEO: &str = "public function fine(n: I64) -> I64 begin\n    return n;\nend\nfunction hidden(n: I64) -> I64 begin\n    return n;\nend\n";

const DEFER_CHANNEL: &str = "    let ch = Channel::baru(1);\n";

/// `body` inside a function of the root file, then of an imported module:
/// (form, modules, root source).
fn defer_forms(
    imports: &str,
    body: &str,
) -> [(&'static str, Vec<(&'static str, String)>, String); 2] {
    let geo = ("geo.ldx", DEFER_GEO.to_string());
    let lib = format!("{imports}\npublic function f() -> I64 begin\n{body}    return 0;\nend\n");
    [
        (
            "root",
            vec![geo.clone()],
            format!("{imports}\nfunction main() -> I64 begin\n{body}    return 0;\nend\n"),
        ),
        (
            "imported",
            vec![geo, ("lib.ldx", lib)],
            "import lib;\nfunction main() -> I64 begin\n    return lib.f();\nend\n".to_string(),
        ),
    ]
}

fn defer_match(value: &str) -> String {
    format!("    match {value} begin\n        Some(v) => begin PAPAR v; end,\n        None => begin PAPAR 0; end\n    end\n")
}

type Expected = (
    logicodex::span::DiagnosticCode,
    &'static str,
    String,
    String,
);

fn not_found(module: &str, function: &str) -> Expected {
    (
        logicodex::span::DiagnosticCode::UnknownFunction,
        "hir.qualified_function_not_found",
        format!("Error: Function `{module}.{function}` was not found (it may not be declared `public`, or the module is not imported)"),
        format!("Ralat: Fungsi `{module}.{function}` tidak ditemui (mungkin tidak diisytiharkan `public`, atau modul tidak diimport)"),
    )
}

fn private(module: &str, function: &str) -> Expected {
    (
        logicodex::span::DiagnosticCode::PrivateItemAccess,
        "hir.qualified_function_private",
        format!("Error: Function `{module}.{function}` is private (not declared `public`); it cannot be called from outside module `{module}`"),
        format!("Ralat: Fungsi `{module}.{function}` adalah persendirian (tidak diisytiharkan `public`); ia tidak boleh dipanggil dari luar modul `{module}`"),
    )
}

fn timeout_recv() -> Expected {
    (
        logicodex::span::DiagnosticCode::UnknownFunction,
        "hir.function_not_found",
        "Error: Function 'logicodex_timeout_recv' was not found".to_string(),
        "Ralat: Fungsi 'logicodex_timeout_recv' tidak ditemui".to_string(),
    )
}

/// `span` is (line, column, end line, end column); all zero means unknown.
fn assert_diagnostic(
    label: &str,
    diagnostic: &logicodex::span::Diagnostic,
    expected: &Expected,
    span: (u32, u32, u32, u32),
) {
    let (code, key, en, ms) = expected;
    assert_eq!(diagnostic.code, *code, "{label}");
    assert_eq!(diagnostic.template(), *key, "{label}");
    assert_eq!(diagnostic.message_en(), *en, "{label}");
    assert_eq!(diagnostic.message_ms(), *ms, "{label}");
    let found = diagnostic.primary_span;
    assert_eq!(
        (
            found.start_line,
            found.start_col,
            found.end_line,
            found.end_col
        ),
        span,
        "{label}"
    );
}

#[test]
fn df9_rejected_calls_keep_base_hir_diagnostic_as_scrutinee_and_payload() {
    // A deferred `match` is reported at the whole statement.
    let at_match = (3, 5, 6, 8);
    let geo = "import geo;";
    let cases = [
        (
            geo,
            defer_match("geo.zz(1)"),
            not_found("geo", "zz"),
            at_match,
        ),
        (
            geo,
            "    let o = Some(geo.zz(1));\n".into(),
            not_found("geo", "zz"),
            (3, 13, 3, 28),
        ),
        (
            geo,
            "    let o = Some(Some(geo.zz(1)));\n".into(),
            not_found("geo", "zz"),
            (3, 13, 3, 34),
        ),
        (
            geo,
            defer_match("Some(geo.zz(1))"),
            not_found("geo", "zz"),
            at_match,
        ),
        (
            geo,
            defer_match("geo.hidden(1)"),
            private("geo", "hidden"),
            at_match,
        ),
        (
            geo,
            "    let o = Some(geo.hidden(1));\n".into(),
            private("geo", "hidden"),
            (3, 13, 3, 32),
        ),
        (
            "",
            defer_match("nomod.zz(1)"),
            not_found("nomod", "zz"),
            at_match,
        ),
        (
            "",
            format!("{DEFER_CHANNEL}{}", defer_match("ch.recv_timeout(5)")),
            not_found("ch", "recv_timeout"),
            (4, 5, 7, 8),
        ),
        (
            "",
            format!("{DEFER_CHANNEL}    let o = Some(ch.recv_timeout(5));\n"),
            not_found("ch", "recv_timeout"),
            (4, 13, 4, 37),
        ),
        (
            "",
            format!("{DEFER_CHANNEL}    let o = Ok(ch.recv_timeout(5));\n"),
            not_found("ch", "recv_timeout"),
            (4, 13, 4, 35),
        ),
        (
            "",
            format!("{DEFER_CHANNEL}{}", defer_match("ch.timeout_recv(5)")),
            timeout_recv(),
            (0, 0, 0, 0),
        ),
        (
            "",
            format!("{DEFER_CHANNEL}    let o = Some(ch.timeout_recv(5));\n"),
            timeout_recv(),
            (0, 0, 0, 0),
        ),
    ];
    for (imports, body, expected, span) in &cases {
        for (form, modules, source) in defer_forms(imports, body) {
            let modules: Vec<_> = modules.iter().map(|(f, s)| (*f, s.as_str())).collect();
            let diagnostics = graph_diagnostics(&modules, &source);
            let label = format!("{form}: {body}");
            assert_eq!(diagnostics.len(), 1, "{label}: {diagnostics:?}");
            assert_diagnostic(&label, &diagnostics[0], expected, *span);
        }
    }
}

#[test]
fn df9_binding_then_match_preserves_rejected_qualified_function() {
    let body = "    let o = Some(geo.zz(4));\n    match o begin\n        Some(v) => begin PAPAR v; end,\n        None => begin PAPAR 0; end\n    end\n";
    for (form, modules, source) in defer_forms("import geo;", body) {
        let modules: Vec<_> = modules.iter().map(|(f, s)| (*f, s.as_str())).collect();
        let diagnostics = graph_diagnostics(&modules, &source);
        assert_eq!(diagnostics.len(), 1, "{form}: {diagnostics:?}");
        assert_eq!(
            diagnostics[0].template(),
            "hir.qualified_function_not_found",
            "{form}: {diagnostics:?}"
        );
        assert!(
            diagnostics[0]
                .message_en()
                .contains("Function `geo.zz` was not found"),
            "{form}: {diagnostics:?}"
        );
    }
}

#[test]
fn df9_rejected_binding_variants_keep_the_downstream_function_diagnostic() {
    let cases = [
        (
            "let o = Some(geo.zz(4));\n    match o begin\n        Some(v) => begin PAPAR v; end,\n        None => begin PAPAR 0; end\n    end\n",
            "hir.qualified_function_not_found",
            "Function `geo.zz` was not found",
        ),
        (
            "let o = Ok(geo.zz(4));\n    match o begin\n        Ok(v) => begin PAPAR v; end,\n        Err(e) => begin PAPAR e; end\n    end\n",
            "hir.qualified_function_not_found",
            "Function `geo.zz` was not found",
        ),
        (
            "let o = Err(geo.hidden(4));\n    match o begin\n        Ok(v) => begin PAPAR v; end,\n        Err(e) => begin PAPAR e; end\n    end\n",
            "hir.qualified_function_private",
            "Function `geo.hidden` is private",
        ),
    ];
    for (body, key, message) in cases {
        for (form, modules, source) in defer_forms("import geo;", body) {
            let modules: Vec<_> = modules.iter().map(|(f, s)| (*f, s.as_str())).collect();
            let diagnostics = graph_diagnostics(&modules, &source);
            assert_eq!(diagnostics.len(), 1, "{form}: {diagnostics:?}");
            assert_eq!(diagnostics[0].template(), key, "{form}: {diagnostics:?}");
            assert!(
                diagnostics[0].message_en().contains(message),
                "{form}: {diagnostics:?}"
            );
            assert!(
                diagnostics[0].primary_span.start_line > 0,
                "{form}: {diagnostics:?}"
            );
        }
    }
}

#[test]
fn df9_deferred_match_still_checks_arm_bodies() {
    let body = "    match geo.zz(1) begin\n        Some(v) => begin let w: I64 = v + nothing; end,\n        None => begin PAPAR 0; end\n    end\n";
    for (form, modules, source) in defer_forms("import geo;", body) {
        let modules: Vec<_> = modules.iter().map(|(f, s)| (*f, s.as_str())).collect();
        let diagnostics = graph_diagnostics(&modules, &source);
        let found: Vec<_> = diagnostics.iter().map(|d| d.template()).collect();
        assert_eq!(
            found,
            ["hir.qualified_function_not_found", "hir.name_not_found"],
            "{form}: {diagnostics:?}"
        );
    }
}

/// `try_send` / `try_recv` lower cleanly and are rejected by `semantic_gate`,
/// so these run the CLI and pin its whole report.
#[test]
fn df9_unbacked_channel_ops_keep_base_gate_diagnostic() {
    let cases = [
        (defer_match("ch.try_recv()"), "try_recv", "4:11-4:24"),
        (
            "    let o = Some(ch.try_recv());\n".into(),
            "try_recv",
            "4:13-4:32",
        ),
        (
            "    let o = Ok(ch.try_recv());\n".into(),
            "try_recv",
            "4:13-4:30",
        ),
        (defer_match("ch.try_send(1)"), "try_send", "4:11-4:25"),
        (
            "    let o = Some(ch.try_send(1));\n".into(),
            "try_send",
            "4:13-4:33",
        ),
    ];
    for (tail, op, span) in &cases {
        let body = format!("{DEFER_CHANNEL}{tail}");
        for (form, modules, source) in defer_forms("", &body) {
            let dir = scratch("unbacked_channel_op");
            for (file, module) in &modules {
                fs::write(dir.join(file), module).expect("write module");
            }
            let path = dir.join("main.ldx");
            fs::write(&path, &source).expect("write root");
            let output = logicodex(&["check"], &path);
            let _ = fs::remove_dir_all(&dir);
            assert!(!output.status.success());
            let file = if form == "imported" {
                "lib.ldx"
            } else {
                "main.ldx"
            };
            assert_eq!(
                render(&output).trim_end(),
                format!("code: UnsupportedConstruct\nspan: {file}:{span}\nRalat: operasi saluran `{op}` tiada backend masa larian dalam Stage B; gunakan hantar dan terima yang menyekat / Error: channel operation `{op}` has no runtime backend in Stage B; use blocking send and receive"),
                "{form}: {tail}"
            );
        }
    }
}

#[test]
fn df9_fixed_channel_results_infer_inside_generic_constructors() {
    assert_ok(
        "channel_recv_some",
        "let ch = Channel::baru(1);\nlet o = Some(ch.recv());\n",
    );
    assert_ok(
        "channel_recv_some_binding",
        "let ch = Channel::baru(1);\nlet g1 = ch.recv();\nlet o = Some(g1);\n",
    );
}

/// Native compile + run: (IR text, exit code).
fn run_native(name: &str, source: &str) -> (String, i32) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile", "--emit-ir"], &path);
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}",
        render(&output)
    );
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    (ir, run.status.code().expect("exit code"))
}

fn exit_code(name: &str, source: &str) -> i32 {
    run_native(name, source).1
}

// 0. DF-9: `Option<I64>` / `Result<I64, I64>` are ordinary tagged instances ------

/// Native compile + run of `dir/main.ldx`: stdout lines. Sibling modules are
/// written first.
fn run_lines(name: &str, modules: &[(&str, &str)], source: &str) -> Vec<String> {
    let dir = scratch(name);
    for (file, module) in modules {
        fs::write(dir.join(file), module).expect("write module");
    }
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile"], &path);
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}",
        render(&output)
    );
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    assert!(run.status.success(), "{name}: {:?}", run.status);
    String::from_utf8_lossy(&run.stdout)
        .lines()
        .map(|line| line.trim().to_string())
        .collect()
}

/// (value, source expression): I64 minimum, maximum, 2^62, -2^62-1, 0, -1.
const EDGES: [(i64, &str); 6] = [
    (i64::MIN, "-9223372036854775807 - 1"),
    (i64::MAX, "9223372036854775807"),
    (1 << 62, "4611686018427387904"),
    (-(1 << 62) - 1, "-4611686018427387905"),
    (0, "0"),
    (-1, "-1"),
];

/// `main` sending every edge value to `roundtrip`.
fn edge_main(roundtrip: &str) -> String {
    let calls: String = EDGES
        .iter()
        .enumerate()
        .map(|(i, (_, expr))| {
            format!("    let v{i}: I64 = {expr};\n    let c{i}: I64 = {roundtrip}(v{i});\n")
        })
        .collect();
    main_fn(&format!("{calls}    return 0;"))
}

/// Each edge value printed once per `Some`, `Ok` and `Err`.
fn edge_lines() -> Vec<String> {
    EDGES
        .iter()
        .flat_map(|(v, _)| std::iter::repeat(v.to_string()).take(3))
        .collect()
}

/// Matches `o`, `r` and `e`, printing each payload; wrong arms print 111.
const PRINT_THREE: &str = "    match o begin\n        Some(a) => begin PAPAR a; end,\n        None => begin PAPAR 111; end\n    end\n    match r begin\n        Ok(b) => begin PAPAR b; end,\n        Err(x) => begin PAPAR 111; end\n    end\n    match e begin\n        Ok(b) => begin PAPAR 111; end,\n        Err(x) => begin PAPAR x; end\n    end\n    return 0;\n";

const MAKERS: &str = "function mk_some(n: I64) -> Option<I64> begin\n    return Some(n);\nend\nfunction mk_ok(n: I64) -> Result<I64, I64> begin\n    return Ok(n);\nend\nfunction mk_err(n: I64) -> Result<I64, I64> begin\n    return Err(n);\nend\n";

#[test]
fn df9_root_functions_keep_all_64_bits() {
    let source = format!(
        "{MAKERS}function show(n: I64) -> I64 begin\n    let o: Option<I64> = mk_some(n);\n    let r: Result<I64, I64> = mk_ok(n);\n    let e: Result<I64, I64> = mk_err(n);\n{PRINT_THREE}end\n{}",
        edge_main("show")
    );
    assert_eq!(run_lines("df9_root", &[], &source), edge_lines());
}

#[test]
fn df9_imported_module_keeps_all_64_bits() {
    let lib = "public function mk_some(n: I64) -> Option<I64> begin\n    return Some(n);\nend\npublic function mk_ok(n: I64) -> Result<I64, I64> begin\n    return Ok(n);\nend\npublic function mk_err(n: I64) -> Result<I64, I64> begin\n    return Err(n);\nend\n";
    let source = format!(
        "import lib;\nfunction show(n: I64) -> I64 begin\n    let o: Option<I64> = lib.mk_some(n);\n    let r: Result<I64, I64> = lib.mk_ok(n);\n    let e: Result<I64, I64> = lib.mk_err(n);\n{PRINT_THREE}end\n{}",
        edge_main("show")
    );
    assert_eq!(
        run_lines("df9_module", &[("lib.ldx", lib)], &source),
        edge_lines()
    );
}

#[test]
fn df9_generic_functions_keep_all_64_bits() {
    let source = format!(
        "function mk_some<T>(n: T) -> Option<T> begin\n    return Some(n);\nend\nfunction mk_ok<T>(n: T) -> Result<T, T> begin\n    return Ok(n);\nend\nfunction mk_err<T>(n: T) -> Result<T, T> begin\n    return Err(n);\nend\nfunction show(n: I64) -> I64 begin\n    let o: Option<I64> = mk_some(n);\n    let r: Result<I64, I64> = mk_ok(n);\n    let e: Result<I64, I64> = mk_err(n);\n{PRINT_THREE}end\n{}",
        edge_main("show")
    );
    assert_eq!(run_lines("df9_generic", &[], &source), edge_lines());
}

#[test]
fn df9_struct_fields_keep_all_64_bits() {
    let source = format!(
        "struct Holder begin\n    o: Option<I64>;\n    r: Result<I64, I64>;\n    e: Result<I64, I64>;\nend\nfunction show(n: I64) -> I64 begin\n    let h: Holder = Holder(Some(n), Ok(n), Err(n));\n    let o: Option<I64> = h.o;\n    let r: Result<I64, I64> = h.r;\n    let e: Result<I64, I64> = h.e;\n{PRINT_THREE}end\n{}",
        edge_main("show")
    );
    assert_eq!(run_lines("df9_field", &[], &source), edge_lines());
}

#[test]
fn df9_none_is_matched_as_none() {
    let source = format!(
        "function none() -> Option<I64> begin\n    return None;\nend\n{}",
        main_fn("    let o: Option<I64> = none();\n    match o begin\n        Some(v) => begin PAPAR v; end,\n        None => begin PAPAR 7; end\n    end\n    return 0;")
    );
    assert_eq!(run_lines("df9_none", &[], &source), ["7"]);
}

/// 10^6 iterations; per-iteration stack allocation would overflow the stack.
#[test]
fn df9_one_million_iteration_loop_does_not_grow_the_stack() {
    let source = format!(
        "{MAKERS}{}",
        main_fn("    let base: I64 = 4611686018427387904;\n    let i: I64 = 0;\n    let good: I64 = 0;\n    while i < 1000000 begin\n        let want: I64 = base + i;\n        let o: Option<I64> = mk_some(want);\n        let r: Result<I64, I64> = mk_ok(want);\n        let e: Result<I64, I64> = mk_err(want);\n        match o begin\n            Some(a) => begin if a == want begin good = good + 1; end end,\n            None => begin good = 0; end\n        end\n        match r begin\n            Ok(b) => begin if b == want begin good = good + 1; end end,\n            Err(x) => begin good = 0; end\n        end\n        match e begin\n            Ok(b) => begin good = 0; end,\n            Err(x) => begin if x == want begin good = good + 1; end end\n        end\n        i = i + 1;\n    end\n    PAPAR good;\n    return 0;")
    );
    assert_eq!(run_lines("df9_loop", &[], &source), ["3000000"]);
}

/// The `define` lines of the three makers for `ty` on `target`.
fn maker_signatures(target: &str, ty: &str) -> Vec<String> {
    let dir = scratch(&format!("df9_abi_{target}_{ty}"));
    let path = dir.join("main.ldx");
    let source = format!("{}{}", MAKERS.replace("I64", ty), main_fn("    return 0;"));
    fs::write(&path, source).expect("write source");
    let artifact = dir.join("out.o");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .args(["compile", "--emit-ir", "--target", target, "-o"])
        .arg(&artifact)
        .arg(&path)
        .output()
        .expect("compile");
    assert!(output.status.success(), "{}", render(&output));
    let ir_path = artifact.with_extension("ll");
    let ir = fs::read_to_string(ir_path).expect("read IR");
    if target == "freestanding" {
        let nm = Command::new("nm")
            .arg("-u")
            .arg(&artifact)
            .output()
            .expect("run nm");
        assert!(nm.status.success());
        assert_eq!(String::from_utf8_lossy(&nm.stdout).trim(), "");
    }
    let _ = fs::remove_dir_all(&dir);
    let lines: Vec<String> = ir
        .lines()
        .filter(|line| {
            ["@mk_some(", "@mk_ok(", "@mk_err("]
                .iter()
                .any(|f| line.starts_with("define ") && line.contains(f))
        })
        .map(str::to_string)
        .collect();
    assert_eq!(lines.len(), 3, "{ir}");
    lines
}

#[test]
fn df9_wasm_uses_the_generic_tagged_abi_like_u64() {
    assert_eq!(
        maker_signatures("wasm", "I64"),
        maker_signatures("wasm", "U64")
    );
}

#[test]
fn df9_freestanding_uses_the_generic_tagged_abi_like_u64() {
    assert_eq!(
        maker_signatures("freestanding", "I64"),
        maker_signatures("freestanding", "U64")
    );
}

#[test]
fn df9_no_conversion_between_i64_and_option_or_result() {
    const TAKE: &str = "function take(n: I64) -> I64 begin\n    return n;\nend\n";
    let mut failures = Vec::new();
    for (ty, ctor) in [("Option<I64>", "Some(4)"), ("Result<I64, I64>", "Ok(4)")] {
        let from = format!("    let w: {ty} = {ctor};\n");
        let cases = [
            (
                "let_to",
                main_fn(&format!("{from}    let n: I64 = w;\n    return n;")),
            ),
            (
                "let_from",
                main_fn(&format!(
                    "    let n: I64 = 4;\n    let w: {ty} = n;\n    return 0;"
                )),
            ),
            (
                "assign_to",
                main_fn(&format!(
                    "{from}    let n: I64 = 0;\n    n = w;\n    return n;"
                )),
            ),
            (
                "assign_from",
                main_fn(&format!("{from}    w = 4;\n    return 0;")),
            ),
            ("return_to", main_fn(&format!("{from}    return w;"))),
            (
                "return_from",
                format!(
                    "function f() -> {ty} begin\n    return 4;\nend\n{}",
                    main_fn("    return 0;")
                ),
            ),
            (
                "arg_to",
                format!("{TAKE}{}", main_fn(&format!("{from}    return take(w);"))),
            ),
            (
                "arg_from",
                format!(
                    "function f(w: {ty}) -> I64 begin\n    return 0;\nend\n{}",
                    main_fn("    return f(4);")
                ),
            ),
            ("arithmetic", main_fn(&format!("{from}    return w + 1;"))),
            ("as_to", main_fn(&format!("{from}    return w as I64;"))),
            (
                "as_from",
                main_fn(&format!(
                    "    let n: I64 = 4;\n    let w: {ty} = n as {ty};\n    return 0;"
                )),
            ),
        ];
        for (name, source) in cases {
            let (ok, out) = check(&format!("df9_conv_{name}"), &source);
            let coded = out.contains("code: TypeMismatch") && !out.contains("InvalidCast");
            if ok || !coded {
                failures.push(format!("{ty} {name}: success={ok}\n{out}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

// 0b. OD-LEX-BC-DF9-01: inferred payload types ------------------------------------

/// (type, value, `1 + z` operand, its sum) at both limits of each type.
const LIMITS: [(&str, &str, &str, &str); 8] = [
    ("U8", "0", "0", "1"),
    ("U8", "255", "254", "255"),
    ("I8", "-128", "-128", "-127"),
    ("I8", "127", "126", "127"),
    ("U64", "0u64", "0u64", "1"),
    (
        "U64",
        "18446744073709551615u64",
        "18446744073709551614u64",
        "18446744073709551615",
    ),
    (
        "I64",
        "-9223372036854775808",
        "-9223372036854775808",
        "-9223372036854775807",
    ),
    (
        "I64",
        "9223372036854775807",
        "9223372036854775806",
        "9223372036854775807",
    ),
];

/// `function name()` printing every payload form for one limit.
fn payload_forms(
    name: &str,
    ty: &str,
    value: &str,
    operand: &str,
    annotated: bool,
) -> (String, usize) {
    // (payload type, payload expression)
    let forms = [
        (ty.to_string(), "x[0]"),
        (ty.to_string(), "a[1]"),
        (ty.to_string(), "1 + z"),
        (ty.to_string(), "q.p.x"),
        (format!("[{ty}; 2]"), "a"),
        ("Pt".to_string(), "Pt(y)"),
        ("Unit".to_string(), "u()"),
    ];
    let mut body = format!(
        "    let y: {ty} = {value};\n    let z: {ty} = {operand};\n    let x: [{ty}; 1] = [y];\n    let a = [y, y];\n    let q: Q = Q(Pt(y));\n"
    );
    for (i, (payload, expr)) in forms.iter().enumerate() {
        let note = if annotated {
            format!(": Option<{payload}>")
        } else {
            String::new()
        };
        let print = match payload.as_str() {
            "Pt" => format!("PAPAR v{i}.x;"),
            "Unit" => "PAPAR 5;".to_string(),
            _ if payload.starts_with('[') => format!("PAPAR v{i}[1];"),
            _ => format!("PAPAR v{i};"),
        };
        body.push_str(&format!(
            "    let o{i}{note} = Some({expr});\n    match o{i} begin\n        Some(v{i}) => begin {print} end,\n        None => begin PAPAR 111; end\n    end\n"
        ));
    }
    body.push_str("    match Some(x[0]) begin\n        Some(d) => begin PAPAR d; end,\n        None => begin PAPAR 111; end\n    end\n");
    for (ctor, result) in [
        ("Ok", format!("Result<{ty}, I64>")),
        ("Err", format!("Result<I64, {ty}>")),
    ] {
        // Unannotated `Ok`/`Err` infers the other side as `I64` only.
        let note = if annotated || ty != "I64" {
            format!(": {result}")
        } else {
            String::new()
        };
        body.push_str(&format!(
            "    let r{ctor}{note} = {ctor}(x[0]);\n    match r{ctor} begin\n        Ok(k{ctor}) => begin PAPAR k{ctor}; end,\n        Err(m{ctor}) => begin PAPAR m{ctor}; end\n    end\n"
        ));
    }
    let source = format!("public function {name}() -> I64 begin\n{body}    return 0;\nend\n");
    (source, forms.len())
}

const PAYLOAD_DECLS: &str = "public struct Pt begin\n    x: TY;\nend\npublic struct Q begin\n    p: Pt;\nend\nfunction u() begin\n    let n: I64 = 0;\nend\n";

#[test]
fn df9_inferred_payloads_match_their_annotated_form_in_root_and_module() {
    for (n, (ty, value, operand, sum)) in LIMITS.iter().enumerate() {
        let shown = value.trim_end_matches("u64");
        let expected = [
            shown, shown, sum, shown, shown, shown, "5", shown, shown, shown,
        ];
        let decls = PAYLOAD_DECLS.replace("TY", ty);
        for annotated in [true, false] {
            let (show, _) = payload_forms("show", ty, value, operand, annotated);
            let root = format!("{decls}{show}{}", main_fn("    return show();"));
            let name = format!("df9_infer_{n}_{annotated}");
            assert_eq!(run_lines(&name, &[], &root), expected, "{name} root");
            let lib = format!("{decls}{show}");
            let call = format!("import lib;\n{}", main_fn("    return lib.show();"));
            assert_eq!(
                run_lines(&name, &[("lib.ldx", &lib)], &call),
                expected,
                "{name} module"
            );
        }
    }
}

#[test]
fn df9_builtin_calls_and_generic_calls_keep_their_payload_type() {
    let source = format!(
        "function id<T>(v: T) -> T begin\n    return v;\nend\n{}",
        main_fn("    let t: STR[8] = \"abc\";\n    let x: [U8; 1] = [200];\n    let a: I8 = 5;\n    match Some(text_eq(t, t)) begin\n        Some(b) => begin PAPAR b; end,\n        None => begin PAPAR 111; end\n    end\n    match Some(text_len(t)) begin\n        Some(n) => begin PAPAR n; end,\n        None => begin PAPAR 111; end\n    end\n    match Some(-1 + a) begin\n        Some(m) => begin PAPAR m; end,\n        None => begin PAPAR 111; end\n    end\n    let g: U8 = id(x[0]);\n    PAPAR g;\n    let m = [1, x[0]];\n    match Some(m[0]) begin\n        Some(e) => begin PAPAR e; end,\n        None => begin PAPAR 111; end\n    end\n    return 0;")
    );
    assert_eq!(
        run_lines("df9_builtin_payload", &[], &source),
        ["1", "3", "4", "200", "1"]
    );
}

#[test]
fn df9_unannotated_ok_err_and_unknown_payloads_are_not_inferred() {
    const U: &str = "function u() begin\n    let n: I64 = 0;\nend\n";
    let lib =
        |body: &str| format!("{U}public function f() -> I64 begin\n{body}\n    return 0;\nend\n");
    for (name, body) in [
        ("ok_unit", "    let r = Ok(u());"),
        ("err_unit", "    let r = Err(u());"),
        ("ok_u8", "    let x: [U8; 1] = [1];\n    let r = Ok(x[0]);"),
        ("some_string", "    let o = Some(\"abc\");"),
    ] {
        let root = format!("{U}{}", main_fn(&format!("{body}\n    return 0;")));
        let out = assert_rejected(name, &root, "GenericTypeNotInferred");
        assert!(!out.contains("TypeMismatch"), "{name}\n{out}");
        // A module keeps today's leniency for a known `Ok`/`Err` payload.
        if name.starts_with("ok_u") || name == "err_unit" {
            continue;
        }
        let dir = scratch(&format!("df9_module_{name}"));
        fs::write(dir.join("lib.ldx"), lib(body)).expect("write module");
        let path = dir.join("main.ldx");
        let source = format!("import lib;\n{}", main_fn("    return lib.f();"));
        fs::write(&path, source).expect("write source");
        let out = render(&logicodex(&["check"], &path));
        let _ = fs::remove_dir_all(&dir);
        assert!(
            out.contains("code: GenericTypeNotInferred"),
            "{name} module\n{out}"
        );
    }
    for (name, ty) in [("ok_unit_typed", "Unit"), ("ok_u8_typed", "U8")] {
        let payload = if ty == "Unit" { "u()" } else { "7" };
        let source = format!(
            "{U}{}",
            main_fn(&format!(
                "    let r: Result<{ty}, I64> = Ok({payload});\n    return 0;"
            ))
        );
        assert_ok(name, &source);
    }
}

fn main_fn(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\nend\n")
}

/// Builds `Option<STR[8]>` holding "abc" in the callee, so the value must
/// survive the call boundary.
const MK_TEXT: &str = "function mk() -> Option<STR[8]> begin\n    let t: STR[8] = \"abc\";\n    return Some(t);\nend\nfunction clobber() -> I64 begin\n    let z: STR[8] = \"zzzzzz\";\n    return text_len(z);\nend\n";

// 2. Option<STR[8]> native ------------------------------------------------------

#[test]
fn option_text_constructs_returns_matches_and_reads_the_payload() {
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let o: Option<STR[8]> = mk();\n    let j: I64 = clobber();\n    match o begin\n        Some(v) => begin return text_len(v) * 10 + text_byte_at(v, 1) - 90; end,\n        None => begin return 0; end\n    end")
    );
    // len 3 -> 30, 'b' = 98 -> 30 + 98 - 90 = 38.
    assert_eq!(exit_code("option_text", &source), 38);
    let none = format!(
        "function mk() -> Option<STR[8]> begin\n    return None;\nend\n{}",
        main_fn("    let o: Option<STR[8]> = mk();\n    match o begin\n        Some(v) => begin return 1; end,\n        None => begin return 7; end\n    end")
    );
    assert_eq!(exit_code("option_text_none", &none), 7);
}

#[test]
fn result_text_error_pair_round_trips_across_a_call() {
    let source = "function mk(n: I64) -> Result<STR[8], IoError> begin\n    if n > 0 begin\n        let t: STR[8] = \"hi\";\n        return Ok(t);\n    end\n    return Err(IoError::TooLarge);\nend\nfunction main() -> I64 begin\n    let a: Result<STR[8], IoError> = mk(1);\n    let b: Result<STR[8], IoError> = mk(0);\n    let x: I64 = 0;\n    match a begin\n        Ok(v) => begin x = text_len(v); end,\n        Err(e) => begin x = 100; end\n    end\n    match b begin\n        Ok(v) => begin return 100; end,\n        Err(e) => begin return x * 10 + 1; end\n    end\nend\n";
    assert_eq!(exit_code("result_text", source), 21);
}

// 3. Moves ------------------------------------------------------------------------

#[test]
fn option_text_move_then_read_is_use_after_move() {
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let a: Option<STR[8]> = mk();\n    let b: Option<STR[8]> = a;\n    let d: Option<STR[8]> = a;\n    return 0;")
    );
    assert_rejected("option_text_move", &source, "UseAfterMove");
}

// 4. match consumes an Affine scrutinee ---------------------------------------------

#[test]
fn match_consumes_the_scrutinee() {
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let a: Option<STR[8]> = mk();\n    let n: I64 = 0;\n    match a begin\n        Some(v) => begin n = 1; end,\n        None => begin n = 2; end\n    end\n    let b: Option<STR[8]> = a;\n    return n;")
    );
    assert_rejected("match_consumes", &source, "UseAfterMove");
}

#[test]
fn conditional_match_leaves_the_scrutinee_maybe_moved() {
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let a: Option<STR[8]> = mk();\n    let n: I64 = 1;\n    if n > 0 begin\n        match a begin\n            Some(v) => begin n = 2; end,\n            None => begin n = 3; end\n        end\n    end\n    let b: Option<STR[8]> = a;\n    return n;")
    );
    assert_rejected("match_conditional", &source, "MoveFromMaybeMovedValue");
}

// 5. match on a borrowed Affine parameter ----------------------------------------------

#[test]
fn match_on_a_borrowed_affine_parameter_is_rejected() {
    for (name, mode) in [("let", ""), ("ubah", "UBAH ")] {
        let source = format!(
            "function f({mode}o: Option<STR[8]>) -> I64 begin\n    match o begin\n        Some(v) => begin return 1; end,\n        None => begin return 2; end\n    end\nend\n{}",
            main_fn("    return 0;")
        );
        assert_rejected(
            &format!("match_borrowed_{name}"),
            &source,
            "MoveOutOfBorrowedParam",
        );
    }
}

// 6. D16 unchanged ----------------------------------------------------------------------

#[test]
fn user_field_move_from_an_affine_struct_is_still_a_partial_move() {
    let source = "struct Person begin\n    name: STR[8];\n    age: I64;\nend\nfunction main() -> I64 begin\n    let p: Person = Person(\"ab\", 3);\n    let n: STR[8] = p.name;\n    return 0;\nend\n";
    assert_rejected("partial_move", source, "PartialMoveNotSupported");
}

// 7. None needs an expected type -----------------------------------------------------------

#[test]
fn none_requires_an_expected_type() {
    assert_rejected(
        "none_untyped",
        &main_fn("    let x = None;\n    return 0;"),
        "GenericTypeNotInferred",
    );
    assert_ok(
        "none_typed",
        &main_fn("    let x: Option<STR[8]> = None;\n    return 0;"),
    );
}

// 8. Result<I64, IoError> ---------------------------------------------------------------------

const IO_FN: &str = "function f(n: I64) -> Result<I64, IoError> begin\n    if n > 0 begin\n        return Ok(3);\n    end\n    return Err(IoError::TooLarge);\nend\n";

#[test]
fn result_i64_io_error_returns_and_matches_both_arms() {
    let source = format!(
        "{IO_FN}{}",
        main_fn("    let a: Result<I64, IoError> = f(1);\n    let b: Result<I64, IoError> = f(0);\n    let d: Result<I64, IoError> = a;\n    let x: I64 = 0;\n    match a begin\n        Ok(v) => begin x = v; end,\n        Err(e) => begin x = 50; end\n    end\n    match b begin\n        Ok(v) => begin return 99; end,\n        Err(e) => begin return x * 10 + 2; end\n    end")
    );
    // `a` is Copy (Result<I64, IoError>): it is used again after being copied.
    assert_eq!(exit_code("result_io", &source), 32);
}

// 9. Every IoError variant ------------------------------------------------------------------------

const IO_VARIANTS: [&str; 7] = [
    "NotFound",
    "PermissionDenied",
    "TooLarge",
    "InvalidUtf8",
    "EndOfInput",
    "Interrupted",
    "Other",
];

#[test]
fn every_io_error_variant_is_constructible_and_matchable() {
    let arms: String = IO_VARIANTS
        .iter()
        .enumerate()
        .map(|(i, v)| format!("        IoError::{v} => begin return {}; end,\n", i + 1))
        .collect();
    for (i, variant) in IO_VARIANTS.iter().enumerate() {
        let source = format!(
            "function main() -> I64 begin\n    let e: IoError = IoError::{variant};\n    match e begin\n{arms}        _ => begin return 99; end\n    end\nend\n"
        );
        assert_eq!(
            exit_code(&format!("io_variant_{variant}"), &source),
            i as i32 + 1,
            "{variant}"
        );
    }
    assert_rejected(
        "io_unknown_variant",
        &main_fn("    let e: IoError = IoError::Missing;\n    return 0;"),
        "UnknownEnumVariant",
    );
}

// 10. Built-in names cannot be redeclared -----------------------------------------------------------

#[test]
fn builtin_enums_cannot_be_redeclared() {
    for name in ["Option", "IoError"] {
        let source = format!(
            "enum {name} begin\n    A;\nend\n{}",
            main_fn("    return 0;")
        );
        let out = assert_rejected(&format!("redeclare_{name}"), &source, "DuplicateDefinition");
        assert!(
            out.contains("compiler built-in type") && !out.contains("hir.builtin_redeclared"),
            "{name}: catalog message expected\n{out}"
        );
    }
    // `Result` is a lexer keyword, so `enum Result` is already refused by the
    // parser before the monomorphizer can see the redeclaration.
    let source = format!(
        "enum Result begin\n    A;\nend\n{}",
        main_fn("    return 0;")
    );
    let (ok, out) = check("redeclare_Result", &source);
    assert!(!ok, "enum Result must be rejected\n{out}");
}

// 11. Other instances never coerce (`I64` forms: see the DF-9 section) ------------

#[test]
fn bool_option_does_not_coerce() {
    assert_rejected(
        "bool_option_no_coerce",
        &main_fn("    let o: Option<Bool> = Some(true);\n    let n: I64 = o;\n    return n;"),
        "TypeMismatch",
    );
}

// 12. Nested and `>>` (A12-2.4) -----------------------------------------------------------------------

#[test]
fn nested_option_constructs_and_matches() {
    let source = "function main() -> I64 begin\n    let o: Option<Option<I64>> = Some(Some(5));\n    match o begin\n        Some(inner) => begin\n            match inner begin\n                Some(v) => begin return v; end,\n                None => begin return 1; end\n            end\n        end,\n        None => begin return 2; end\n    end\nend\n";
    assert_eq!(exit_code("nested", source), 5);
}

#[test]
fn shift_right_splits_only_in_type_arguments() {
    let source = "function main() -> I64 begin\n    let a: I64 = 8;\n    let o: Option<Option<I64>> = None;\n    let r: Result<Option<STR[8]>, IoError> = Ok(None);\n    return a >> 1;\nend\n";
    assert_eq!(exit_code("shift_split", source), 4);
}

// 13. Instance counting (GN-6) --------------------------------------------------------------------------

fn many_option_instances(count: usize) -> String {
    let body: String = (1..=count)
        .map(|n| format!("    let o{n}: Option<STR[{n}]> = None;\n"))
        .collect();
    main_fn(&format!("{body}    return 0;"))
}

#[test]
fn builtin_instances_count_toward_the_256_limit() {
    assert_ok("limit_256", &many_option_instances(256));
    assert_rejected(
        "limit_257",
        &many_option_instances(257),
        "GenericInstanceLimit",
    );
}

// 15. Freestanding ----------------------------------------------------------------------------------------

#[test]
fn freestanding_object_with_option_text_has_no_undefined_symbols() {
    let dir = scratch("freestanding");
    let path = dir.join("main.ldx");
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let o: Option<STR[8]> = mk();\n    match o begin\n        Some(v) => begin return text_len(v); end,\n        None => begin return 0; end\n    end")
    );
    fs::write(&path, source).expect("write source");
    let object = dir.join("main.o");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .args(["compile", "--emit-ir", "--target", "freestanding", "-o"])
        .arg(&object)
        .arg(&path)
        .output()
        .expect("compile freestanding");
    assert!(output.status.success(), "{}", render(&output));
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    assert!(!ir.contains("memcpy") && !ir.contains("malloc"), "{ir}");
    let nm = Command::new("nm")
        .arg("-u")
        .arg(&object)
        .output()
        .expect("run nm");
    assert!(nm.status.success());
    assert_eq!(String::from_utf8_lossy(&nm.stdout).trim(), "");
    let _ = fs::remove_dir_all(&dir);
}

// A12-2.3 reserved prefix --------------------------------------------------------------------------------

#[test]
fn reserved_prefix_is_rejected_for_locals_parameters_and_bindings() {
    for (name, source) in [
        (
            "local",
            main_fn("    let __ldx_match_0: I64 = 1;\n    return 0;"),
        ),
        (
            "param",
            format!(
                "function f(__ldx_a: I64) -> I64 begin\n    return 0;\nend\n{}",
                main_fn("    return 0;")
            ),
        ),
        (
            "binding",
            main_fn("    let o: Option<I64> = Some(1);\n    match o begin\n        Some(__ldx_v) => begin return 1; end,\n        None => begin return 2; end\n    end"),
        ),
    ] {
        let out = assert_rejected(
            &format!("reserved_{name}"),
            &source,
            "ParserUnsupportedFeature",
        );
        assert!(out.contains("__ldx_"), "{name}: names the prefix\n{out}");
    }
}

#[test]
fn generated_match_temporaries_use_the_reserved_prefix() {
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let o: Option<STR[8]> = mk();\n    match o begin\n        Some(v) => begin return 1; end,\n        None => begin return 2; end\n    end")
    );
    let (ir, code) = run_native("temp_names", &source);
    assert_eq!(code, 1);
    assert!(!ir.contains("__match"), "old temporary name leaked\n{ir}");
}

// 14. V2 twin (Malay spelling lowers to identical HIR) -------------------------------------

use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon, TokenKind};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::types::TypeRegistry;
use std::collections::HashMap;

fn is_word(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// English keyword/identifier spelling -> primary Malay spelling.
fn malay_words() -> HashMap<String, String> {
    let raw = fs::read_to_string("dict/core_map.json").expect("read dictionary");
    let dict: serde_json::Value = serde_json::from_str(&raw).expect("parse dictionary");
    let mut words = HashMap::new();
    let mut add = |english: &str, malay: &str| {
        if is_word(english) && is_word(malay) && !english.eq_ignore_ascii_case(malay) {
            words.insert(english.to_ascii_uppercase(), malay.to_string());
        }
    };
    for entry in dict["tokens"].as_object().expect("tokens").values() {
        let malay = entry["primary_ms"].as_str().expect("primary_ms");
        add(entry["expert"].as_str().expect("expert"), malay);
        for alias in entry["aliases"].as_array().expect("aliases") {
            add(alias.as_str().expect("alias"), malay);
        }
    }
    words
}

fn malay_twin(source: &str, lexicon: &Lexicon) -> String {
    let words = malay_words();
    let tokens = Lexer::new(source, lexicon).tokenize().expect("lex");
    let mut lines: Vec<Vec<char>> = source.split('\n').map(|l| l.chars().collect()).collect();
    for token in tokens.iter().rev() {
        if token.kind == TokenKind::Identifier {
            continue;
        }
        let Some(malay) = words.get(&token.lexeme.to_ascii_uppercase()) else {
            continue;
        };
        let line = &mut lines[token.line - 1];
        let start = token.column - 1;
        let end = start + token.lexeme.chars().count();
        line.splice(start..end, malay.chars());
    }
    lines
        .into_iter()
        .map(|l| l.into_iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn mask_spans(dump: &str) -> String {
    let mut out = String::new();
    let mut rest = dump;
    while let Some(at) = rest.find("Span { ") {
        out.push_str(&rest[..at]);
        out.push_str("Span");
        let close = rest[at..].find('}').expect("unterminated Span dump");
        rest = &rest[at + close + 1..];
    }
    out.push_str(rest);
    out
}

fn hir_dump(source: &str, lexicon: &Lexicon) -> String {
    let tokens = Lexer::new(source, lexicon).tokenize().expect("lex");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut lowering = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let hir = lowering.lower_program(program).expect("lower to HIR");
    mask_spans(&format!("{hir:?}"))
}

#[test]
fn malay_twin_of_an_option_text_program_lowers_to_identical_hir() {
    let lexicon = Lexicon::embedded().expect("embedded dictionary");
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let o: Option<STR[8]> = mk();\n    let r: Result<I64, IoError> = Ok(1);\n    match o begin\n        Some(v) => begin return text_len(v); end,\n        None => begin return 0; end\n    end")
    );
    let twin = malay_twin(&source, &lexicon);
    assert_ne!(twin, source, "the twin must differ from the English source");
    assert_eq!(hir_dump(&source, &lexicon), hir_dump(&twin, &lexicon));
}
