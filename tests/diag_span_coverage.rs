//! F2 span coverage: the baseline's sixteen real hits must be intrinsic HIR
//! spans; the four protected/synthesized misses remain explicitly named.

use std::path::Path;

use logicodex::ffi::{CallableRegistry, CapabilityPolicy};
use logicodex::hir::{LoweredModule, LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::semantic_gate::{self, IoGate, IoGrants, TargetClass};
use logicodex::span::{Diagnostic, Span};
use logicodex::types::TypeRegistry;

const CASES: [(&str, &str); 20] = [
    (
        "semantic_gate.condition_type_mismatch",
        r#"function main() -> I64 begin
    while 1 begin
        return 1;
    end
    return 0;
end
"#,
    ),
    (
        "semantic_gate.condition_type_mismatch",
        r#"function main() -> I64 begin
    if 1 begin
        return 1;
    end
    return 0;
end
"#,
    ),
    (
        "semantic_gate.binary_operand_types",
        r#"function main() -> I64 begin
    let a: I64 = 5;
    if a < 5u8 begin
        return 1;
    end
    return 2;
end
"#,
    ),
    (
        "semantic_gate.binary_operand_types",
        r#"function main() -> I64 begin
    let a: I64 = 5;
    if a == 5u8 begin
        return 1;
    end
    return 2;
end
"#,
    ),
    (
        "semantic_gate.condition_type_mismatch",
        r#"function main() -> I64 begin
 if 1 begin
  return 1;
 end
 return 0;
end
"#,
    ),
    (
        "semantic_gate.binary_operand_types",
        r#"function main() -> I64 begin
    let a: STR[4] = "abc";
    if a == 3 begin return 1; end
    return 0;
end
"#,
    ),
    (
        "semantic_gate.binary_operand_types",
        r#"function main() -> I64 begin
    let a: STR[4] = "abc";
    let b: STR[4] = "abd";
    if a < b begin return 1; end
    return 0;
end
"#,
    ),
    ("semantic_gate.binary_operand_types", "PAPAR true + false;\n"),
    (
        "semantic_gate.assignment_type_mismatch",
        "let x: I64 = 1;\nx = true;\nPAPAR 1;\n",
    ),
    (
        "semantic_gate.assignment_target_not_writable",
        "(1 + 2) = 3;\nPAPAR 1;\n",
    ),
    (
        "semantic_gate.assignment_target_not_writable",
        "function id(a: I64) -> I64 begin\n    return a;\nend\nid(1) = 2;\nPAPAR 1;\n",
    ),
    (
        "semantic_gate.condition_type_mismatch",
        "\nfunction main() -> I64 begin\n    if 1 begin\n        return 1;\n    end\n    return 0;\nend\n",
    ),
    (
        "semantic_gate.index_base_not_local_array",
        "let x: I64 = 1;\nPAPAR x[0];\n",
    ),
    (
        "semantic_gate.array_index_not_integer",
        "let xs: [I64; 3] = [1, 2, 3];\nPAPAR xs[true];\n",
    ),
    (
        "semantic_gate.binding_type_mismatch",
        "function flag() -> Bool begin\n    return true;\nend\nlet x: I64 = flag();\nPAPAR 1;\n",
    ),
    ("semantic_gate.binary_operand_types", "PAPAR 1 && 2;\n"),
    (
        "semantic_gate.array_literal_element_mismatch",
        "let xs: [I64; 3] = [1, true, 3];\nPAPAR 1;\n",
    ),
    (
        "semantic_gate.assignment_target_not_writable",
        "1 = 2;\nPAPAR 1;\n",
    ),
    (
        "semantic_gate.condition_type_mismatch",
        "\nfunction main() -> I64 begin\n    let a = 1;\n    if 1 begin\n        return 1;\n    end\n    return 0;\nend\n",
    ),
    ("semantic_gate.unary_operand_type", "PAPAR !1;\n"),
];

// The supplied baseline named these four misses.  This is the observed HEAD
// status: case01 remains unknown; the other three now have known spans.
const BASELINE_MISSES: [(&str, &str, bool); 4] = [
    ("case01", "residual unknown span", true),
    ("case08", "known span", false),
    ("case16", "known span", false),
    ("case20", "known span", false),
];
const CROSS_LINE_SOURCE_MARKERS: [(&str, &str); 5] = [
    ("case03", "a < 5u8"),
    ("case04", "a == 5u8"),
    ("case06", "a == 3"),
    ("case07", "a < b"),
    ("case14", "xs[true]"),
];

fn lower(source: &str) -> (LoweredModule, TypeRegistry) {
    let (lowered, types, _) = lower_with_symbols(source);
    (lowered, types)
}

fn lower_with_symbols(source: &str) -> (LoweredModule, TypeRegistry, SymbolTable) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("load dictionary");
    let tokens = Lexer::new(source, &lexicon)
        .tokenize()
        .expect("tokenize baseline case");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse baseline case");
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut lowering = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let lowered = lowering
        .lower_program_with_metadata(program)
        .expect("lower baseline case");
    (lowered, types, symbols)
}

fn diagnostics(source: &str) -> Vec<Diagnostic> {
    let (lowered, types) = lower(source);
    semantic_gate::validate_lowered_module(
        &lowered,
        types,
        CallableRegistry::default(),
        CapabilityPolicy::with_runtime_builtins(),
    )
    .expect_err("baseline case must diagnose")
}

fn unknown(span: Span) -> bool {
    span.file_id.0 == 0
        && span.start_line == 0
        && span.start_col == 0
        && span.end_line == 0
        && span.end_col == 0
}

fn source_slice(source: &str, span: Span) -> String {
    if unknown(span) {
        return String::new();
    }
    let lines: Vec<&str> = source.lines().collect();
    let mut out = String::new();
    for line_no in span.start_line..=span.end_line {
        let line = lines[(line_no - 1) as usize];
        let start = if line_no == span.start_line {
            span.start_col - 1
        } else {
            0
        };
        let end = if line_no == span.end_line {
            span.end_col - 1
        } else {
            line.len() as u32
        };
        out.push_str(&line[start as usize..end as usize]);
        if line_no != span.end_line {
            out.push('\n');
        }
    }
    out
}

#[test]
fn f2_all_twenty_cases_have_expected_keys_and_span_evidence() {
    let mut residuals = Vec::new();
    for (index, (expected_key, source)) in CASES.iter().enumerate() {
        let name = format!("case{:02}", index + 1);
        let all = diagnostics(source);
        let diagnostic = all
            .iter()
            .find(|diagnostic| diagnostic.template() == *expected_key)
            .unwrap_or_else(|| panic!("{name}: missing diagnostic key {expected_key}: {all:?}"));
        if let Some((_, status, expected_unknown)) = BASELINE_MISSES
            .iter()
            .find(|(case_name, _, _)| *case_name == name)
        {
            assert_eq!(
                unknown(diagnostic.primary_span),
                *expected_unknown,
                "{name}: baseline miss status is `{status}`"
            );
        }
        if unknown(diagnostic.primary_span) {
            residuals.push(name.clone());
        } else {
            let slice = source_slice(source, diagnostic.primary_span);
            assert!(!slice.trim().is_empty(), "{name}: span has no source slice");
            if let Some((_, marker)) = CROSS_LINE_SOURCE_MARKERS
                .iter()
                .find(|(case_name, _)| *case_name == name)
            {
                assert!(
                    slice.contains(marker),
                    "{name}: cross-line correction slice `{slice}` lacks `{marker}`"
                );
            }
        }
    }
    assert_eq!(
        residuals,
        ["case01"],
        "new unknown spans beyond the named residuals"
    );
}

// A26b2-1 Q26B2-7: every new key reports a real source span. Wasm cases drive
// the target-dependent keys through the same gate `check --target wasm` uses.
const A26B2_CASES: [(&str, TargetClass, &str); 10] = [
    (
        "semantic_gate.array_literal_position_unsupported",
        TargetClass::Unspecified,
        "function f(a: [I64; 3]) -> I64 begin\n    return a[0];\nend\nfunction main() -> I64 begin\n    return f([1, 2, 3]);\nend\n",
    ),
    (
        "semantic_gate.affine_array_by_value_unsupported",
        TargetClass::Unspecified,
        "struct P begin\n    name: STR[8];\nend\nfunction f(a: [P; 2]) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n",
    ),
    (
        "semantic_gate.declaration_used_as_value",
        TargetClass::Unspecified,
        "struct P begin x: I64; end\nfunction main() -> I64 begin\n    let x = P;\n    return 0;\nend\n",
    ),
    (
        "semantic_gate.text_array_element_unsupported",
        TargetClass::Unspecified,
        "function f(a: [STR[8]; 2]) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n",
    ),
    (
        "semantic_gate.struct_name_reserved",
        TargetClass::Unspecified,
        "struct Color begin\n    r: I64;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n",
    ),
    (
        "semantic_gate.color_constructor_literal_only",
        TargetClass::Unspecified,
        "struct Color begin\n    r: I64;\n    g: I64;\n    b: I64;\n    a: I64;\nend\nfunction main() -> I64 begin\n    let n: I64 = 1;\n    let paint = Color(n, 2, 3, 4);\n    return 0;\nend\n",
    ),
    (
        "semantic_gate.print_owned_text_unavailable_on_target",
        TargetClass::Wasm,
        "function main() -> I64 begin\n    let s: STR[8] = \"a\";\n    PAPAR s;\n    return 0;\nend\n",
    ),
    (
        "semantic_gate.dynamic_index_unavailable_on_target",
        TargetClass::Wasm,
        "function main() -> I64 begin\n    let xs: [I64; 3] = [1, 2, 3];\n    let i: I64 = 1;\n    return xs[i];\nend\n",
    ),
    (
        "semantic_gate.text_operation_unavailable_on_target",
        TargetClass::Wasm,
        "function main() -> I64 begin\n    let s: STR[8] = \"ab\";\n    return text_byte_at(s, 0);\nend\n",
    ),
    (
        "semantic_gate.extern_signature_type_unsupported",
        TargetClass::Unspecified,
        "function main() -> I64 begin\n    return 0;\nend\nextern \"C\" fn take(s: STR) -> I32;\n",
    ),
];

#[test]
fn a26b2_new_keys_report_real_source_spans() {
    for (expected_key, target, source) in A26B2_CASES {
        let (lowered, types) = lower(source);
        let gate = IoGate {
            target,
            grants: IoGrants {
                storage_read: true,
                storage_write: true,
                console: true,
            },
        };
        let all = semantic_gate::validate_lowered_module_with_gate(
            &lowered,
            types,
            CallableRegistry::default(),
            CapabilityPolicy::with_runtime_builtins(),
            gate,
        )
        .expect_err("case must diagnose");
        let diagnostic = all
            .iter()
            .find(|diagnostic| diagnostic.template() == expected_key)
            .unwrap_or_else(|| panic!("{expected_key}: missing from {all:?}"));
        assert!(
            !unknown(diagnostic.primary_span),
            "{expected_key}: span is unknown"
        );
        let slice = source_slice(source, diagnostic.primary_span);
        assert!(
            !slice.trim().is_empty(),
            "{expected_key}: span has no source slice"
        );
        // A26b2-2: declaration diagnostics start on the declaring keyword.
        let keyword = match expected_key {
            "semantic_gate.struct_name_reserved" => Some("struct"),
            "semantic_gate.extern_signature_type_unsupported" => Some("extern"),
            _ => None,
        };
        if let Some(keyword) = keyword {
            let line = source
                .lines()
                .nth((diagnostic.primary_span.start_line - 1) as usize)
                .expect("span start line exists");
            assert!(
                line.trim_start().starts_with(keyword),
                "{expected_key}: span must start on the `{keyword}` line, got {line:?}"
            );
            assert!(
                slice.trim_start().starts_with(keyword),
                "{expected_key}: span slice must start at `{keyword}`, got {slice:?}"
            );
        }
    }
}

// A26b2-2 normalized-output guard: the complete HIR (all fields, all nested
// spans) is compared against the committed origin/main (6c97a4b) baseline,
// normalizing only top-level struct/extern item spans; span assertions below
// are separate. The repair changes only those item spans.
// Source text covered by a (possibly multi-line) span; columns are 1-based,
// end column exclusive.
fn multiline_slice(source: &str, span: Span) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let (sl, el) = (span.start_line as usize - 1, span.end_line as usize - 1);
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate().take(el + 1).skip(sl) {
        let from = if i == sl {
            span.start_col as usize - 1
        } else {
            0
        };
        let to = if i == el {
            span.end_col as usize - 1
        } else {
            line.len()
        };
        out.push(&line[from..to]);
    }
    out.join("\n")
}

/// Complete `{:?}` of `HirModule` for `A26B2_2_FIXTURE` as produced by
/// origin/main at commit `6c97a4b` (the PR-26b-1 merge). Every HIR field and
/// every nested/body span is preserved verbatim. Generated by lowering the
/// fixture on that commit and formatting `lowered.module` after setting only
/// the top-level struct/extern item spans to `Span::unknown()`. Self-contained:
/// nothing is read at test runtime. Ids (symbols, callables, types) are the
/// registry values the fixture yields on that commit and must not change.
const A26B2_2_MAIN_BASELINE_6C97A4B: &str = r####"HirModule { items: [Spanned { node: Struct(HirStructDecl { name: "P", symbol: SymbolId(0), fields: [HirField { name: "x", ty: TypeRef { id: TypeId(4) } }, HirField { name: "y", ty: TypeRef { id: TypeId(4) } }], declaration_field_enums: [None, None] }), span: Span { file_id: FileId(0), start_line: 0, start_col: 0, end_line: 0, end_col: 0 } }, Spanned { node: Enum(HirEnumDecl { symbol: SymbolId(1), variants: [HirEnumVariant { name: "A", payload: [] }, HirEnumVariant { name: "B", payload: [] }] }), span: Span { file_id: FileId(0), start_line: 0, start_col: 0, end_line: 0, end_col: 0 } }, Spanned { node: Function(HirFunction { callable: CallableId(22), name: "main", symbol: SymbolId(2), params: [], return_type: TypeRef { id: TypeId(4) }, body: HirBlock { statements: [Spanned { node: Return(Some(HirExpr { kind: Literal(Integer(0)), ty: TypeRef { id: TypeId(4) }, span: Span { file_id: FileId(0), start_line: 10, start_col: 5, end_line: 10, end_col: 14 } })), span: Span { file_id: FileId(0), start_line: 10, start_col: 5, end_line: 10, end_col: 14 } }] }, safety: Safe, declaration_param_enums: [], declaration_return_enum: None }), span: Span { file_id: FileId(0), start_line: 9, start_col: 1, end_line: 9, end_col: 29 } }, Spanned { node: ExternFunction(HirExternFunction { callable: CallableId(23), name: "f1", params: [TypeId(4)], return_type: TypeId(4), is_variadic: false }), span: Span { file_id: FileId(0), start_line: 0, start_col: 0, end_line: 0, end_col: 0 } }, Spanned { node: ExternFunction(HirExternFunction { callable: CallableId(24), name: "f2", params: [TypeId(3)], return_type: TypeId(12), is_variadic: false }), span: Span { file_id: FileId(0), start_line: 0, start_col: 0, end_line: 0, end_col: 0 } }] }"####;

const A26B2_2_FIXTURE: &str = "struct P begin\n    x: I64;\n    y: I64;\nend\nenum E begin\n    A;\n    B;\nend\nfunction main() -> I64 begin\n    return 0;\nend\nextern \"C\" fn f1(a: I64) -> I64;\nfn f2(b: I32);\n";

/// Complete structured representation of the lowered module: a clone with
/// only the authorized top-level struct/enum/extern item spans normalized to the
/// unknown sentinel. Function item spans and all nested spans are kept.
fn normalized_hir(lowered: &LoweredModule) -> String {
    use logicodex::hir::HirItem;
    let mut module = lowered.module.clone();
    for item in &mut module.items {
        if matches!(
            item.node,
            HirItem::Struct(_) | HirItem::Enum(_) | HirItem::ExternFunction(_)
        ) {
            item.span = Span::unknown();
        }
    }
    format!("{module:?}")
}

#[test]
fn a26b2_2_span_repair_changes_only_struct_and_extern_spans() {
    use logicodex::hir::HirItem;

    let source = A26B2_2_FIXTURE;
    let (lowered, types, symbols) = lower_with_symbols(source);
    // Complete equivalence with origin/main (6c97a4b): any change to any HIR
    // field or to any enum/function/nested span fails here; only the
    // top-level struct, enum and extern item spans are normalized.
    assert_eq!(
        normalized_hir(&lowered),
        A26B2_2_MAIN_BASELINE_6C97A4B,
        "HIR (struct/enum/extern item spans normalized) must equal the origin/main (6c97a4b) baseline"
    );
    let i64_ty = types.primitive(logicodex::types::PrimitiveType::I64);
    let i32_ty = types.primitive(logicodex::types::PrimitiveType::I32);
    let items = &lowered.module.items;
    let mut seen = Vec::new();
    let mut block_spans = Vec::new();
    for item in items {
        match &item.node {
            HirItem::Struct(s) => {
                assert_eq!(s.name, "P");
                assert_eq!(s.fields.len(), 2);
                assert_eq!(s.fields[0].name, "x");
                assert_eq!(s.fields[1].name, "y");
                assert_eq!(s.fields[0].ty.id, i64_ty);
                assert_eq!(s.fields[1].ty.id, i64_ty);
                assert!(!unknown(item.span), "struct span must be real");
                assert_eq!(item.span.start_line, 1);
                assert_eq!(item.span.end_line, 4);
                seen.push("struct");
            }
            HirItem::Enum(e) => {
                assert_eq!(symbols.lookup_symbol("E"), Some(e.symbol));
                let variants: Vec<_> = e.variants.iter().map(|v| v.name.as_str()).collect();
                assert_eq!(variants, ["A", "B"]);
                assert!(e.variants.iter().all(|v| v.payload.is_empty()));
                // Card 10: no user error shows an empty position.
                assert_eq!((item.span.start_line, item.span.end_line), (5, 8));
                seen.push("enum");
            }
            HirItem::ExternFunction(f) => {
                assert!(!unknown(item.span), "extern span must be real");
                // Owner authority A26b2-2 (docs/governance/
                // stage-b-pr26b2-amendment-a26b2-2.md) accepts ONE
                // whole-extern-block span for every function in the block;
                // per-function extern spans are FUT / out of Stage B. This
                // supersedes the span review's per-function (f2 line 13)
                // demand. Do not weaken to non-unknown: the block span must
                // start at the `extern` keyword and have an exact end.
                assert_eq!(
                    (item.span.start_line, item.span.start_col),
                    (12, 1),
                    "extern span must start at the `extern` keyword"
                );
                assert_eq!((item.span.end_line, item.span.end_col), (13, 15));
                assert_eq!(
                    multiline_slice(source, item.span),
                    "extern \"C\" fn f1(a: I64) -> I64;\nfn f2(b: I32);"
                );
                block_spans.push(item.span);
                match f.name.as_str() {
                    "f1" => {
                        assert_eq!(f.params, vec![i64_ty]);
                        assert_eq!(f.return_type, i64_ty);
                        seen.push("f1");
                    }
                    "f2" => {
                        assert_eq!(f.params, vec![i32_ty]);
                        assert_eq!(
                            f.return_type,
                            types.primitive(logicodex::types::PrimitiveType::Unit)
                        );
                        seen.push("f2");
                    }
                    other => panic!("unexpected extern {other}"),
                }
                assert!(!f.is_variadic);
            }
            HirItem::Function(f) => {
                assert_eq!(f.name, "main");
                assert!(f.params.is_empty());
                assert_eq!(f.return_type.id, i64_ty);
                // Function span is untouched by the repair (pre-existing header span).
                assert_eq!(
                    (item.span.start_line, item.span.start_col),
                    (9, 1),
                    "main span must start at `function`"
                );
                assert_eq!((item.span.end_line, item.span.end_col), (9, 29));
                // Nested body spans are untouched by the repair.
                for stmt in &f.body.statements {
                    assert_eq!((stmt.span.start_line, stmt.span.start_col), (10, 5));
                    assert_eq!((stmt.span.end_line, stmt.span.end_col), (10, 14));
                }
                assert_eq!(f.body.statements.len(), 1);
                seen.push("main");
            }
            HirItem::Const(_) => {}
        }
    }
    assert_eq!(seen, ["struct", "enum", "main", "f1", "f2"]);
    assert_eq!(block_spans.len(), 2);
    assert_eq!(
        block_spans[0], block_spans[1],
        "f1 and f2 must share the exact same whole-extern-block span"
    );
}

// A26b4-1: the new channel keys report real source spans.
fn lowering_errors(source: &str) -> Vec<Diagnostic> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("load dictionary");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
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
    lowering
        .lower_program_with_metadata(program)
        .expect_err("source must fail lowering")
}

#[test]
fn a26b4_channel_message_type_unsupported_reports_real_span() {
    let source = "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, F64> = Channel::baru(2);\n    return 0;\nend\n";
    let all = lowering_errors(source);
    let diagnostic = all
        .iter()
        .find(|d| d.template() == "hir.channel_message_type_unsupported")
        .unwrap_or_else(|| panic!("missing from {all:?}"));
    assert!(!unknown(diagnostic.primary_span), "span is unknown");
    assert!(
        source_slice(source, diagnostic.primary_span)
            .trim_start()
            .starts_with("let ch"),
        "span must cover the `let` statement"
    );
}

#[test]
fn a26b4_channel_operation_unavailable_reports_real_span() {
    for (op, call) in [
        ("try_send", "ch.try_send(1)"),
        ("try_recv", "ch.try_recv()"),
    ] {
        let source = format!(
            "function main() -> I64 begin\n    let ch = Channel::baru(2);\n    let r = {call};\n    return 0;\nend\n"
        );
        let all = diagnostics(&source);
        let diagnostic = all
            .iter()
            .find(|d| d.template() == "semantic_gate.channel_operation_unavailable")
            .unwrap_or_else(|| panic!("{op}: missing from {all:?}"));
        assert!(!unknown(diagnostic.primary_span), "{op}: span is unknown");
        assert!(
            !source_slice(&source, diagnostic.primary_span)
                .trim()
                .is_empty(),
            "{op}: span has no source slice"
        );
    }
}

// A26b4-3 §3: actor-parameter channel diagnostics use the whole `Stmt::Actor`
// span, which starts on the actor keyword line and ends at the closing token.
const ACTOR_CHANNEL_PARAM: &str = "function main() -> I64 begin\n    return 0;\nend\n\nACTOR worker(ch: Channel<Sender, Receiver, F64>) MULA\n    PAPAR 1;\nTAMAT\n";

#[test]
fn a26b4_actor_parameter_channel_diagnostic_starts_on_actor_keyword_line() {
    let all = lowering_errors(ACTOR_CHANNEL_PARAM);
    let diagnostic = all
        .iter()
        .find(|d| d.template() == "hir.channel_message_type_unsupported")
        .unwrap_or_else(|| panic!("missing from {all:?}"));
    assert!(!unknown(diagnostic.primary_span), "span is unknown");
    assert_eq!(diagnostic.primary_span.start_line, 5, "actor keyword line");
    assert_eq!(diagnostic.primary_span.end_line, 7, "closing token line");
    assert!(
        source_slice(ACTOR_CHANNEL_PARAM, diagnostic.primary_span)
            .trim_start()
            .to_ascii_lowercase()
            .starts_with("actor worker"),
        "span must cover the actor declaration"
    );
}

/// Normalized-output guard: the new `Stmt::Actor` span never reaches HIR. Lowering
/// the parsed program and the same program with every actor span reset to
/// `Span::unknown()` yields identical HIR (so HIR equals `main`'s apart from the
/// parser-side span), for a fixture whose actor takes a channel parameter.
#[test]
fn a26b4_actor_span_does_not_change_lowered_hir() {
    let source = "ACTOR worker(ch: Channel<Sender, Receiver, I64>, n: I64) MULA\n    ch.send(n);\nTAMAT\nfunction main() -> I64 begin\n    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\n    SPAWN worker(ch, 41);\n    let got: I64 = ch.recv();\n    JOIN worker;\n    return got;\nend\n";
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("load dictionary");
    let parse = || {
        let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
        Parser::new(tokens)
            .with_pipeline(CompilerPipeline::Hir)
            .parse()
            .expect("parse")
    };
    let lower = |program: logicodex::ast::Program| {
        let mut symbols = SymbolTable::default();
        let mut types = TypeRegistry::new();
        let mut lowering = LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        };
        let lowered = lowering
            .lower_program_with_metadata(program)
            .expect("fixture lowers");
        format!("{:?}", lowered.module)
    };
    let real = parse();
    let mut actors = 0;
    let mut stripped = real.clone();
    for stmt in &mut stripped.statements {
        if let logicodex::ast::Stmt::Actor { span, .. } = stmt {
            assert!(!unknown(*span), "parser must set the actor span");
            *span = Span::unknown();
            actors += 1;
        }
    }
    assert_eq!(actors, 1);
    assert_eq!(lower(real), lower(stripped));
}
