//! CPB-3 candidate API compatibility smoke test.
//!
//! This test proves that the documented public surface remains available and
//! callable. It is not a semantic-qualification or closure claim.

use logicodex::ast::{BinaryOp, Expr, Param, ParamMode, Program, Stmt, Type};
use logicodex::codegen::{
    CodegenArtifact, CodegenOptions, HOSTED_RUNTIME_FAILURE_STATUS, INDEX_OOB_FAILURE_FN,
    TEXT_CAPACITY_FAILURE_FN,
};
use logicodex::codegen_contract::{CodegenBackend, CodegenInput};
use logicodex::hir::{BlockAst, ExprAst, FunctionAst, ItemAst, ModuleAst, StmtAst, TypeAst};
use logicodex::lexer::{Lexer, Lexicon, Token, TokenKind};
use logicodex::messages::{placeholders, Catalog, MessageClass, LANG_EN, LANG_MS};
use logicodex::module_loader::{
    library_roots, load_graph, resolve_module_path, LoadError, LoadedModule, ModuleGraph, ParseFn,
};
use logicodex::parser::{CompilerPipeline, ParseError, Parser};
use logicodex::span::{Diagnostic, DiagnosticCode, Severity, Span, Spanned};

#[test]
fn cpb3_documented_public_surface_is_available() {
    let lexicon = Lexicon::embedded().expect("embedded lexicon is part of the candidate API");
    let tokens = Lexer::new("begin end", &lexicon)
        .tokenize()
        .expect("lexer API must tokenize the minimal source");
    let mut parser = Parser::new(tokens).with_pipeline(CompilerPipeline::default());
    let program: Program = parser
        .parse()
        .expect("parser entry API must remain callable");

    let _token = Token::new(TokenKind::Start, "begin", 1, 1);
    let _ast_stmt = Stmt::ExprStmt {
        value: Expr::Integer(0),
        span: Span::unknown(),
    };
    let _ast_param = Param {
        name: "x".into(),
        ty: Type::I64,
        mode: ParamMode::Let,
        span: Span::unknown(),
    };
    let _ = program;

    let _hir_module = ModuleAst {
        items: Vec::<Spanned<ItemAst>>::new(),
    };
    let _hir_block = BlockAst {
        statements: Vec::<Spanned<StmtAst>>::new(),
    };
    let _hir_expr: Option<ExprAst> = None;
    let _hir_fn = FunctionAst {
        name: "main".into(),
        params: vec![],
        return_type: None,
        body: BlockAst { statements: vec![] },
        is_unsafe: false,
        is_public: true,
    };

    let _span = Span::unknown();
    let _severity = Severity::Error;
    let _diagnostic_code = DiagnosticCode::TypeMismatch;
    let _diagnostic_type = std::mem::size_of::<Diagnostic>();
    let _catalog_type = std::mem::size_of::<Catalog>();
    let _message_class = MessageClass::U;
    assert_eq!(LANG_MS, "ms");
    assert_eq!(LANG_EN, "en");
    assert!(placeholders("{name}")
        .expect("placeholder parser")
        .contains("name"));

    let _roots = library_roots();
    let _resolve = resolve_module_path(std::path::Path::new("."), "core");
    let _parse_fn: Option<&ParseFn<'static>> = None;
    let _load_error_type = std::mem::size_of::<LoadError>();
    let _loaded_module_type = std::mem::size_of::<LoadedModule>();
    let _module_graph_type = std::mem::size_of::<ModuleGraph>();
    let _load_graph_fn = load_graph;

    let _options_type = std::mem::size_of::<CodegenOptions>();
    let _artifact_type = std::mem::size_of::<CodegenArtifact>();
    let _input_type = std::mem::size_of::<CodegenInput<'static>>();
    let _backend_type = std::mem::size_of::<CodegenOptions>();
    // Items documented in compiler-api-freeze.md that CPB3-1 requires this test to use.
    fn _backend_is_a_trait<B: CodegenBackend>() {}
    let _parse_error_type = std::mem::size_of::<ParseError>();
    let _binary_op = BinaryOp::Add;
    let _hir_type = TypeAst::Named("I64".into());
    assert_eq!(HOSTED_RUNTIME_FAILURE_STATUS, 70);
    assert_eq!(INDEX_OOB_FAILURE_FN, "__logicodex_index_oob");
    assert_eq!(TEXT_CAPACITY_FAILURE_FN, "__logicodex_text_capacity");
}
