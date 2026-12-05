//! F2 span coverage: the baseline's sixteen real hits must be intrinsic HIR
//! spans; the four protected/synthesized misses remain explicitly named.

use std::path::Path;

use logicodex::ffi::{CallableRegistry, CapabilityPolicy};
use logicodex::hir::{LoweredModule, LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::semantic_gate;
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
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("load dictionary");
    let tokens = Lexer::new(source, &lexicon)
        .tokenize()
        .expect("tokenize baseline case");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::V130)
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
    (lowered, types)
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
