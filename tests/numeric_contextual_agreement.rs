//! Stage B PR-26b-3 (A26b3-2 §4): the type the gate computes for every
//! literal-polymorphic node equals `HirExpr.ty` on that node, for every accepted
//! program of the contextual-width evidence set and the Q26B3-5 table.

use logicodex::ffi::{CallableRegistry, CapabilityPolicy};
use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::semantic_gate::{self, IoGate, IoGrants, TargetClass};
use logicodex::types::{TypeKind, TypeRegistry};
use std::path::Path;

fn main_fn(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\nend\n")
}

use logicodex::hir::{
    BinaryOpAst as B, HirBlock, HirExpr, HirExprKind as K, HirExprKind, HirItem, HirStmt,
    LiteralAst, LoweredModule, UnaryOpAst,
};
use logicodex::span::Span;
use logicodex::types::TypeId;

/// One literal-polymorphic node found by walking the lowered HIR directly,
/// independent of the gate's trace.
#[derive(Debug, Clone)]
struct ExpectedLpe {
    /// Stable structural path, e.g. `main/s1/if.cond/L/R`.
    path: String,
    span: Span,
    node: usize,
    hir_ty: TypeId,
}

fn is_lpe(expr: &HirExpr) -> bool {
    match &expr.kind {
        K::Literal(LiteralAst::Integer(_)) => true,
        K::Unary {
            op: UnaryOpAst::Negate,
            expr,
        } => is_lpe(expr),
        K::Binary { left, op, right } => {
            matches!(
                op,
                B::Add
                    | B::Sub
                    | B::Mul
                    | B::Div
                    | B::Mod
                    | B::BitAnd
                    | B::BitOr
                    | B::BitXor
                    | B::ShiftLeft
                    | B::ShiftRight
            ) && is_lpe(left)
                && is_lpe(right)
        }
        _ => false,
    }
}

/// Every LPE node (the node and all its LPE descendants) under `expr`.
fn collect_expr(expr: &HirExpr, path: &str, out: &mut Vec<ExpectedLpe>) {
    if is_lpe(expr) {
        out.push(ExpectedLpe {
            path: path.to_string(),
            span: expr.span,
            node: expr as *const HirExpr as usize,
            hir_ty: expr.ty.id,
        });
    }
    match &expr.kind {
        K::Binary { left, right, .. } => {
            collect_expr(left, &format!("{path}/L"), out);
            collect_expr(right, &format!("{path}/R"), out);
        }
        K::Unary { expr, .. } | K::Cast { expr, .. } => {
            collect_expr(expr, &format!("{path}/U"), out)
        }
        K::Call { args, .. } | K::Spawn { args, .. } => {
            for (i, a) in args.iter().enumerate() {
                collect_expr(a, &format!("{path}/arg{i}"), out);
            }
        }
        K::ArrayFill { value } => collect_expr(value, &format!("{path}/fill"), out),
        K::ArrayLiteral { elements } => {
            for (i, a) in elements.iter().enumerate() {
                collect_expr(a, &format!("{path}/el{i}"), out);
            }
        }
        K::Field { base, .. } => collect_expr(base, &format!("{path}/base"), out),
        K::Index { base, index } => {
            // The index operand is a plain I64 position, not a contextual
            // value-flow site, so the gate does not type it as one.
            let _ = index;
            collect_expr(base, &format!("{path}/base"), out);
        }
        K::ResultOk { value } | K::ResultErr { value } | K::OptionSome { value } => {
            collect_expr(value, &format!("{path}/payload"), out)
        }
        _ => {}
    }
}

fn collect_block(block: &HirBlock, path: &str, out: &mut Vec<ExpectedLpe>) {
    for (i, stmt) in block.statements.iter().enumerate() {
        let p = format!("{path}/s{i}");
        match &stmt.node {
            HirStmt::Let { value: Some(v), .. } => collect_expr(v, &format!("{p}/let"), out),
            HirStmt::Assign { target, value } => {
                collect_expr(target, &format!("{p}/assign.target"), out);
                collect_expr(value, &format!("{p}/assign.value"), out);
            }
            HirStmt::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                collect_expr(condition, &format!("{p}/if.cond"), out);
                collect_block(then_branch, &format!("{p}/then"), out);
                if let Some(e) = else_branch {
                    collect_block(e, &format!("{p}/else"), out);
                }
            }
            HirStmt::While { condition, body } => {
                collect_expr(condition, &format!("{p}/while.cond"), out);
                collect_block(body, &format!("{p}/body"), out);
            }
            HirStmt::Loop { body } | HirStmt::UnsafeBlock(body) | HirStmt::HardwareZone(body) => {
                collect_block(body, &format!("{p}/body"), out)
            }
            HirStmt::Expr(e) | HirStmt::Return(Some(e)) => {
                collect_expr(e, &format!("{p}/expr"), out)
            }
            _ => {}
        }
    }
}

fn expected_lpes(lowered: &LoweredModule) -> Vec<ExpectedLpe> {
    let mut out = Vec::new();
    for item in &lowered.module.items {
        if let HirItem::Function(f) = &item.node {
            collect_block(&f.body, &f.name, &mut out);
        }
    }
    out
}

/// Lowers `source`, validates it under the LPE trace, and requires: semantic
/// acceptance; a one-to-one match between the LPE nodes enumerated from HIR and
/// the gate's observations (exactly one observation per node, no extras); and
/// gate type == `HirExpr.ty` on each. Returns the lowered module, the
/// expected nodes, and the observations.
fn trace_agreement(
    source: &str,
) -> (
    LoweredModule,
    Vec<ExpectedLpe>,
    Vec<semantic_gate::LpeTypeObservation>,
    TypeRegistry,
) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("load dictionary");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let lowered = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    }
    .lower_program_with_metadata(program)
    .unwrap_or_else(|d| panic!("lowering rejected {} diagnostics\n{source}", d.len()));
    let (result, observed) = semantic_gate::validate_lowered_module_tracing_lpe_types(
        &lowered,
        types.clone(),
        CallableRegistry::default(),
        CapabilityPolicy::with_runtime_builtins(),
        IoGate {
            target: TargetClass::Unspecified,
            grants: IoGrants {
                storage_read: true,
                storage_write: true,
                console: true,
            },
        },
    );
    if let Err(diagnostics) = result {
        panic!(
            "expected ACCEPT, got {} diagnostics\n{source}",
            diagnostics.len()
        );
    }
    let expected = expected_lpes(&lowered);
    for (i, a) in expected.iter().enumerate() {
        assert!(
            expected[i + 1..].iter().all(|b| a.node != b.node),
            "node enumerated twice: {}\n{source}",
            a.path
        );
    }
    for e in &expected {
        let matches: Vec<_> = observed.iter().filter(|o| o.node == e.node).collect();
        assert_eq!(
            matches.len(),
            1,
            "LPE node {} at {:?} has {} gate observations, expected exactly 1\n{source}",
            e.path,
            e.span,
            matches.len()
        );
        assert_eq!(matches[0].span, e.span, "{}\n{source}", e.path);
        assert_eq!(matches[0].hir_ty, e.hir_ty, "{}\n{source}", e.path);
        assert_eq!(
            matches[0].gate_ty, e.hir_ty,
            "gate type disagrees with HirExpr.ty at {}\n{source}",
            e.path
        );
    }
    assert_eq!(
        observed.len(),
        expected.len(),
        "gate observed nodes that HIR does not enumerate as LPE\n{source}"
    );
    (lowered, expected, observed, types)
}

/// Asserts the exact, hand-counted number of LPE nodes for `source` (every
/// unsuffixed integer literal; suffixed literals are typed, not polymorphic, negation, and all-LPE arithmetic
/// node), on top of the structural one-to-one check in `trace_agreement`.
fn assert_agreement(source: &str, expected_count: usize) {
    let (_, expected, observed, _) = trace_agreement(source);
    assert_eq!(expected.len(), expected_count, "HIR LPE count\n{source}");
    assert_eq!(
        observed.len(),
        expected_count,
        "gate observation count\n{source}"
    );
}

const DEFS: &str = "struct P begin\n    a: U8;\nend\nfunction take(v: I8) -> I64 begin\n    return 0;\nend\nfunction give() -> I8 begin\n    return (100 + 100) / 2;\nend\n";

/// Nodes contributed by `DEFS` itself: `take` (`return 0`: 1) and `give`
/// (`(100 + 100) / 2`: three literals and two binaries = 5).
const DEFS_LPE: usize = 6;

#[test]
fn gate_and_hir_agree_on_every_accepted_evidence_program() {
    // (main body, hand-counted LPE nodes in the body only).
    let bodies: &[(&str, usize)] = &[
        // A26b3-2 §5 direct comparisons.
        ("    let v: U8 = 250;\n    if v + 10 == 4 begin\n        return 1;\n    end\n    return 2;", 5),
        ("    let v: U8 = 250;\n    if 10 + v == 4 begin\n        return 1;\n    end\n    return 2;", 5),
        ("    let v: I8 = 127;\n    if v + 1 == -128 begin\n        return 1;\n    end\n    return 2;", 6),
        ("    let v: U8 = 200;\n    if (v + 100) / 2 == 22 begin\n        return 1;\n    end\n    return 2;", 6),
        ("    let v: U8 = 16;\n    if v << 4 == 0 begin\n        return 1;\n    end\n    return 2;", 5),
        ("    let v: U16 = 65535;\n    if v + 1 == 0 begin\n        return 1;\n    end\n    return 2;", 5),
        ("    let v: U32 = 4294967295;\n    if v + 1 == 0 begin\n        return 1;\n    end\n    return 2;", 5),
        ("    let a: I8 = (100 + 100) / 2;\n    return 0;", 6),
        ("    let a: U8 = 200 + 100;\n    return 0;", 4),
        // Existing contextual-width evidence.
        ("    let v: U8 = 200;\n    if v > 100 begin\n        return 1;\n    end\n    return 2;", 4),
        ("    let v: I8 = -128;\n    if v / 2 == -64 begin\n        return 1;\n    end\n    return 2;", 7),
        ("    let v: U8 = 250;\n    let w: U8 = v + 10;\n    return w as I64;", 2),
        ("    let v: U8 = 250;\n    return (v + 10) as I64;", 2),
        // Q26B3-5 accepted rows.
        ("    let x8: I8 = 1i8;\n    let a: I8 = x8 + 1;\n    return 0;", 2),
        ("    let a: U8 = 100 + 50;\n    return 0;", 4),
        ("    let x8: I8 = 1i8;\n    let b: I32 = x8 as I32 + 1;\n    return 0;", 2),
        ("    let u8v: U8 = 5u8;\n    if u8v > 100 begin\n        return 1;\n    end\n    return 0;", 3),
        ("    let x64: I64 = 1;\n    let r: I64 = x64 << 3;\n    return 0;", 3),
        ("    let a: I8 = -128;\n    return 0;", 3),
        ("    let n = 5;\n    let a: I64 = n;\n    return 0;", 2),
        // Value-flow sites.
        ("    let a: I8 = 0i8;\n    a = (100 + 100) / 2;\n    return 0;", 6),
        ("    let p: P = P(100 + 100);\n    return 0;", 4),
        ("    let p: P = P(1u8);\n    p.a = 100 + 100;\n    return 0;", 4),
        ("    let xs: [U8; 2] = [100 + 100, 5];\n    return 0;", 5),
        ("    let xs: [U8; 2] = [1u8, 2u8];\n    xs[0] = 200 + 50;\n    return 0;", 4),
        // Generic instance lowers to a constructor call: tag literal + payload (3) + return.
        ("    let o: Option<U8> = Some(200 + 50);\n    return 0;", 5),
        ("    return take((100 + 100) / 2);", 5),
    ];
    for (body, count) in bodies {
        assert_agreement(&format!("{DEFS}{}", main_fn(body)), DEFS_LPE + count);
    }
    // Return site, in a function with a declared return type: `main` has no LPE.
    assert_agreement(
        &format!("{DEFS}function main() -> I64 begin\n    return give() as I64;\nend\n"),
        DEFS_LPE,
    );
}

/// The Option/Result contextual cases go through `semantic_gate`: the gate must
/// accept, observe exactly the payload LPE nodes, and its computed payload type
/// must equal both `HirExpr.ty` on the payload and the payload slot type of the
/// constructor's aggregate type.
#[test]
fn contextual_option_result_payload_types_agree_through_the_gate() {
    // (main body, hand-counted LPE nodes in the body only).
    let cases = [
        (
            "    let o: Option<I64> = Some(100 + 100);\n    return 0;",
            5,
        ),
        ("    let o: Option<I64> = Some(-5);\n    return 0;", 4),
        (
            "    let r: Result<I64, I64> = Ok(200 + 50);\n    return 0;",
            5,
        ),
        (
            "    let r: Result<I64, I64> = Err((100 + 100) / 2);\n    return 0;",
            7,
        ),
    ];
    for (body, count) in cases {
        let source = main_fn(body);
        let (lowered, expected, observed, types) = trace_agreement(&source);
        assert_eq!(expected.len(), count, "{body}");
        assert_eq!(observed.len(), count, "{body}");
        let main = lowered
            .module
            .items
            .iter()
            .find_map(|i| match &i.node {
                HirItem::Function(f) if f.name == "main" => Some(f),
                _ => None,
            })
            .expect("main");
        let HirStmt::Let {
            value: Some(agg), ..
        } = &main.body.statements[0].node
        else {
            panic!("first statement is not a let\n{body}");
        };
        // The constructor takes `(tag, the built variant's values)`; `Err`'s
        // value still lands in the second payload field.
        let slot_index = if body.contains("= Err(") { 2 } else { 1 };
        let (payload, slot) = match (&agg.kind, types.resolve(agg.ty.id)) {
            (K::Call { args, .. }, TypeKind::Struct(layout)) => (
                &args[1],
                types.get_struct_layout(*layout).expect("layout").fields[slot_index].ty,
            ),
            (kind, ty) => panic!("aggregate expr type mismatch: {kind:?} vs {ty:?}\n{body}"),
        };
        let payload_nodes: Vec<_> = observed
            .iter()
            .filter(|o| o.node == payload as *const HirExpr as usize)
            .collect();
        assert_eq!(payload_nodes.len(), 1, "payload observation\n{body}");
        assert_eq!(
            payload_nodes[0].gate_ty, slot,
            "gate type vs aggregate payload\n{body}"
        );
        assert_eq!(
            payload_nodes[0].gate_ty, payload.ty.id,
            "gate type vs HIR payload\n{body}"
        );
    }
}

/// Defect pin (external review 20261206): the trace must observe every LPE node
/// the gate typed, including both-LPE binary operands.
#[test]
fn lpe_trace_observes_every_gate_typed_node_including_both_lpe_binaries() {
    // (main body, hand-counted LPE nodes in the body only).
    let bodies = [
        // Both operands literal-polymorphic: no range check, still gate-typed.
        ("    if 1 + 2 == 3 begin\n        return 1;\n    end\n    return 2;", 6),
        ("    if -(1 + 2) * 3 == -9 begin\n        return 1;\n    end\n    return 2;", 10),
        ("    if (100 + 100) / 2 > 50 begin\n        return 1;\n    end\n    return 2;", 8),
        ("    if 1 << 4 == 16 begin\n        return 1;\n    end\n    return 2;", 6),
        // One side LPE, the other typed.
        ("    let v: U8 = 250;\n    if v + 5 == 255 begin\n        return 1;\n    end\n    return 2;", 5),
    ];
    for (body, count) in bodies {
        assert_agreement(&main_fn(body), count);
    }
}

/// Defect pin (external review 20261206-095938): an inferred array literal that
/// mixes an LPE with a typed integer element takes the typed element's type, in
/// either operand order. Every gate-observed LPE equals its HIR stamp, and the
/// aggregate type and every element carry the selected element type.
#[test]
fn inferred_array_literals_agree_with_the_gate_in_both_orders() {
    // (main body, hand-counted LPE nodes, expected element type).
    let cases = [
        ("    let a = [1, 2u8];\n    return 0;", 2, "U8"),
        ("    let a = [1u8, 2];\n    return 0;", 2, "U8"),
        ("    let a = [1, 2, 3i16];\n    return 0;", 3, "I16"),
        ("    let a = [1, 2 + 3, 4u8];\n    return 0;", 5, "U8"),
    ];
    for (body, count, elem) in cases {
        let source = main_fn(body);
        let (lowered, expected, observed, types) = trace_agreement(&source);
        assert_eq!(expected.len(), count, "{body}");
        assert_eq!(observed.len(), count, "{body}");
        let elem_id = types.primitive(match elem {
            "U8" => logicodex::types::PrimitiveType::U8,
            _ => logicodex::types::PrimitiveType::I16,
        });
        let main = lowered
            .module
            .items
            .iter()
            .find_map(|item| match &item.node {
                HirItem::Function(f) if f.name == "main" => Some(f),
                _ => None,
            })
            .expect("main");
        let HirStmt::Let {
            value: Some(value), ..
        } = &main.body.statements[0].node
        else {
            panic!("expected let\n{body}");
        };
        let HirExprKind::ArrayLiteral { elements } = &value.kind else {
            panic!("expected array literal\n{body}");
        };
        for e in elements {
            assert_eq!(e.ty.id, elem_id, "element HIR type\n{body}");
        }
        assert_eq!(
            types.resolve(value.ty.id),
            &TypeKind::Array {
                element: elem_id,
                len: elements.len()
            },
            "aggregate HIR type\n{body}"
        );
        // Every observation on an array element (not the trailing `return 0`).
        for o in observed.iter().filter(|o| {
            expected
                .iter()
                .any(|e| e.node == o.node && e.path.contains("/let/"))
        }) {
            assert_eq!(o.gate_ty, elem_id, "gate type\n{body}");
        }
    }
}
