//! Match checks on `HirStmt::Match`: arm order, repeats, types, coverage. The branches are built from an accepted match only. Add match rules here.
use super::context::SemanticContext;
use crate::hir::{
    HirBlock, HirControlOrigin, HirExpr, HirExprKind, HirItem, HirMatchArm, HirMatchPattern,
    HirMatchScrutinee, HirModule, HirStmt, LiteralAst,
};
use crate::span::{Diagnostic, DiagnosticCode, Span, Spanned};
use crate::types::{PrimitiveType, TypeKind};
use std::collections::HashSet;

/// What a matched value is, as far as its arms are concerned.
enum Shape {
    /// An enum, by the name written in source, with its variants in order.
    Enum {
        name: String,
        variants: Vec<String>,
        /// How many values each variant holds; `None` for an enum without values.
        payloads: Option<Vec<usize>>,
    },
    Integer(PrimitiveType),
    Float,
    Text,
    /// Any other type: only `_` fits.
    Other,
    /// Not known: no arm is judged against it.
    Unknown,
}

/// What distinguishes one arm from another.
#[derive(PartialEq, Eq, Hash)]
enum Key {
    Int(i128),
    Text(String),
    Variant(String),
}

/// What the gate found out about one `match`, without a word of it reported yet.
pub(super) struct MatchJudgement {
    /// The errors of its arms and its coverage, in order.
    pub(super) diagnostics: Vec<Diagnostic>,
    /// The arms that drew an error: their tests are not judged again.
    pub(super) rejected: HashSet<Span>,
    /// Whether the value is an enum whose variants all have an arm, so that
    /// its last arm needs no test.
    pub(super) judged_enum: bool,
}

impl SemanticContext {
    /// Judges every `match` of `module` where it is written, as a whole, and
    /// reports what the arms and coverage say. Nothing is rewritten here.
    /// Whether the module has a `match`.
    pub(super) fn check_matches(&mut self, module: &HirModule) -> bool {
        let mut found = false;
        for item in &module.items {
            if let HirItem::Function(function) = &item.node {
                found |= self.check_match_block(&function.body);
            }
        }
        found
    }

    /// Whether the block holds a `match`, at any depth.
    fn check_match_block(&mut self, block: &HirBlock) -> bool {
        let mut found = false;
        for stmt in &block.statements {
            match &stmt.node {
                HirStmt::Match {
                    value,
                    value_span,
                    scrutinee,
                    arms,
                    ..
                } => {
                    found = true;
                    let judged = self.judge_match(value, *value_span, scrutinee, arms);
                    self.diagnostics.extend(judged.diagnostics);
                    for arm in arms {
                        self.check_match_block(&arm.body);
                    }
                }
                HirStmt::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    found |= self.check_match_block(then_branch);
                    if let Some(else_branch) = else_branch {
                        found |= self.check_match_block(else_branch);
                    }
                }
                HirStmt::While { body, .. }
                | HirStmt::Loop { body }
                | HirStmt::UnsafeBlock(body)
                | HirStmt::HardwareZone(body) => found |= self.check_match_block(body),
                _ => {}
            }
        }
        found
    }

    /// Whether the value is an enum: then every variant is an arm, or `_`.
    pub(super) fn is_judged_enum(&self, value: &HirExpr, scrutinee: &HirMatchScrutinee) -> bool {
        matches!(self.shape_of(value, scrutinee), Shape::Enum { .. })
    }

    /// Whether some arm of the match is always taken: `_`, or every variant of
    /// an enum named by an arm. A match that misses a variant is rejected, and
    /// may still fall through.
    pub(super) fn match_always_takes_an_arm(
        &self,
        value: &HirExpr,
        scrutinee: &HirMatchScrutinee,
        arms: &[HirMatchArm],
    ) -> bool {
        // An arm with no test is `_`, or an arm that can never match: only `_` is always taken.
        if arms
            .iter()
            .any(|arm| matches!(arm.pattern, HirMatchPattern::Wildcard))
        {
            return true;
        }
        let Shape::Enum { name, variants, .. } = self.shape_of(value, scrutinee) else {
            return false;
        };
        variants.iter().all(|variant| {
            arms.iter().any(|arm| {
                matches!(
                    &arm.pattern,
                    HirMatchPattern::Variant { enum_name, variant: v, .. }
                        if v == variant && (enum_name.is_empty() || *enum_name == name)
                )
            })
        })
    }

    fn shape_of(&self, value: &HirExpr, scrutinee: &HirMatchScrutinee) -> Shape {
        if let HirMatchScrutinee::PlainEnum(name) = scrutinee {
            if let Some(variants) = self.types.enum_variant_names(name) {
                return Shape::Enum {
                    name: name.clone(),
                    variants: variants.clone(),
                    payloads: None,
                };
            }
        }
        match self.types.resolve(value.ty.id) {
            TypeKind::Struct(id) => {
                let layout = self.types.get_struct_layout(*id);
                let tagged = layout.and_then(|layout| self.types.tagged_variants(&layout.name));
                match tagged {
                    Some((generic, variants)) => Shape::Enum {
                        name: generic.clone(),
                        variants: variants.clone(),
                        payloads: layout
                            .and_then(|layout| self.types.tagged_payload_counts(&layout.name))
                            .cloned(),
                    },
                    None => Shape::Other,
                }
            }
            _ if *scrutinee == HirMatchScrutinee::Rejected => Shape::Unknown,
            _ if *scrutinee == HirMatchScrutinee::Unknown
                && !matches!(
                    self.types.resolve(value.ty.id),
                    TypeKind::Primitive(_) | TypeKind::OwnedText { .. } | TypeKind::TextView
                ) =>
            {
                Shape::Unknown
            }
            TypeKind::Primitive(PrimitiveType::F32 | PrimitiveType::F64) => Shape::Float,
            TypeKind::Primitive(PrimitiveType::String)
            | TypeKind::OwnedText { .. }
            | TypeKind::TextView => Shape::Text,
            TypeKind::Primitive(
                p @ (PrimitiveType::I8
                | PrimitiveType::I16
                | PrimitiveType::I32
                | PrimitiveType::I64
                | PrimitiveType::U8
                | PrimitiveType::U16
                | PrimitiveType::U32
                | PrimitiveType::U64),
            ) => Shape::Integer(*p),
            _ => Shape::Other,
        }
    }

    /// Judges a `match` and returns what it found; nothing stays in `self.diagnostics`.
    pub(super) fn judge_match(
        &mut self,
        value: &HirExpr,
        value_span: Span,
        scrutinee: &HirMatchScrutinee,
        arms: &[HirMatchArm],
    ) -> MatchJudgement {
        let start = self.diagnostics.len();
        let mut rejected = HashSet::new();
        let judged_enum = self.is_judged_enum(value, scrutinee);
        let mut out_of_range = Vec::new();
        self.judge_arms(
            value,
            value_span,
            scrutinee,
            arms,
            &mut rejected,
            &mut out_of_range,
        );
        // Reported after the coverage, as the arm's own test once did.
        for (value_of_arm, span) in out_of_range {
            self.check_integer_literal_fits(value_of_arm, value.ty.id, span);
        }
        let diagnostics = self.diagnostics.split_off(start);
        let covered = !diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::NonExhaustiveMatch);
        MatchJudgement {
            diagnostics,
            rejected,
            judged_enum: judged_enum && covered,
        }
    }

    fn judge_arms(
        &mut self,
        value: &HirExpr,
        value_span: Span,
        scrutinee: &HirMatchScrutinee,
        arms: &[HirMatchArm],
        rejected: &mut HashSet<Span>,
        out_of_range: &mut Vec<(i128, Span)>,
    ) {
        let shape = self.shape_of(value, scrutinee);
        let value_type = match &shape {
            Shape::Enum { name, .. } if matches!(scrutinee, HirMatchScrutinee::PlainEnum(_)) => {
                name.clone()
            }
            _ => self.type_label(value.ty.id),
        };
        let value_ty = value.ty.id;
        let mut wildcard = false;
        let mut seen: HashSet<Key> = HashSet::new();
        let mut judged_variant_arm = false;
        let mut previous: Option<(Span, usize)> = None;
        for arm in arms {
            // An arm that drew an error is not a branch to check further.
            if let Some((span, errors)) = previous.take() {
                if self.diagnostics.len() > errors {
                    rejected.insert(span);
                }
            }
            previous = Some((arm.span, self.diagnostics.len()));
            if wildcard {
                self.push_error(
                    DiagnosticCode::UnreachableMatchArm,
                    arm.span,
                    "semantic_gate.match_arm_after_wildcard",
                    &[],
                );
                continue;
            }
            match &arm.pattern {
                HirMatchPattern::Wildcard => wildcard = true,
                HirMatchPattern::Literal(literal) => {
                    if !literal_fits(&shape, literal) {
                        self.arm_type(arm.span, &value_type);
                        continue;
                    }
                    // A value outside the matched type can never be matched: the
                    // arm is reported here, once, and never runs.
                    if let (Shape::Integer(_), Some(value)) = (&shape, literal.integer_literal()) {
                        if !self.integer_literal_fits(value, value_ty) {
                            rejected.insert(arm.span);
                            out_of_range.push((value, arm.span));
                            continue;
                        }
                    }
                    let (key, text) = literal_key(literal);
                    if !seen.insert(key) {
                        self.repeated_arm(arm.span, &text);
                    }
                }
                HirMatchPattern::Variant {
                    enum_name,
                    variant,
                    bindings,
                } => {
                    judged_variant_arm = true;
                    match &shape {
                        Shape::Unknown => continue,
                        Shape::Enum {
                            name,
                            variants,
                            payloads,
                        } => {
                            if !enum_name.is_empty() && enum_name != name {
                                // `Some`, `None`, `Ok` and `Err` are patterns of a type, not of an enum.
                                if matches!(enum_name.as_str(), "Option" | "Result") {
                                    self.arm_type(arm.span, &value_type);
                                    continue;
                                }
                                self.push_error(
                                    DiagnosticCode::EnumTypeMismatch,
                                    arm.span,
                                    "hir.enum_variant_mismatch",
                                    &[
                                        ("enum_name", enum_name.clone()),
                                        ("variant", variant.clone()),
                                        ("expected", name.clone()),
                                        ("context", "match".to_string()),
                                    ],
                                );
                                continue;
                            }
                            if !variants.contains(variant) {
                                // A plain enum keeps the message it always had.
                                let key = if matches!(scrutinee, HirMatchScrutinee::PlainEnum(_)) {
                                    "hir.enum_variant_not_found"
                                } else {
                                    "hir.generic_unknown_variant"
                                };
                                self.push_error(
                                    DiagnosticCode::UnknownEnumVariant,
                                    arm.span,
                                    key,
                                    &[
                                        // A bare variant is the matched enum's.
                                        (
                                            "enum_name",
                                            if enum_name.is_empty() {
                                                name.clone()
                                            } else {
                                                enum_name.clone()
                                            },
                                        ),
                                        ("variant", variant.clone()),
                                    ],
                                );
                                continue;
                            }
                            // A plain enum holds no values; a generic one, as declared.
                            let plain = matches!(scrutinee, HirMatchScrutinee::PlainEnum(_));
                            let expected = if plain {
                                Some(0)
                            } else {
                                variants
                                    .iter()
                                    .position(|v| v == variant)
                                    .and_then(|at| payloads.as_ref()?.get(at).copied())
                            };
                            // One error for the arm: its payload arity, else a repeated
                            // binding, else a repeated variant. The arm covers its variant
                            // whatever its fault.
                            let mut names = HashSet::new();
                            let repeated = bindings.iter().find(|b| !names.insert(*b));
                            let covered = !seen.insert(Key::Variant(variant.clone()));
                            if let Some(expected) = expected.filter(|n| *n != bindings.len()) {
                                let enum_name = if enum_name.is_empty() {
                                    name
                                } else {
                                    enum_name
                                };
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    arm.span,
                                    "hir.generic_variant_payload_arity",
                                    &[
                                        ("enum_name", enum_name.clone()),
                                        ("variant", variant.clone()),
                                        ("expected", expected.to_string()),
                                        ("found", bindings.len().to_string()),
                                    ],
                                );
                            } else if let Some(binding) = repeated {
                                self.push_error(
                                    DiagnosticCode::DuplicateDefinition,
                                    arm.span,
                                    "hir.duplicate_definition",
                                    &[("name", binding.clone())],
                                );
                            } else if covered {
                                self.repeated_arm(arm.span, &format!("{name}::{variant}"));
                            }
                        }
                        _ => self.arm_type(arm.span, &value_type),
                    }
                }
            }
        }
        if let Some((span, errors)) = previous {
            if self.diagnostics.len() > errors {
                rejected.insert(span);
            }
        }
        if wildcard {
            return;
        }
        match &shape {
            Shape::Enum { name, variants, .. } => {
                for variant in variants {
                    if !seen.contains(&Key::Variant(variant.clone())) {
                        self.push_error(
                            DiagnosticCode::NonExhaustiveMatch,
                            value_span,
                            "semantic_gate.match_missing_variant",
                            &[("enum_name", name.clone()), ("variant", variant.clone())],
                        );
                    }
                }
            }
            Shape::Unknown => {}
            _ if judged_variant_arm && matches!(scrutinee, HirMatchScrutinee::Unknown) => {}
            _ => self.push_error(
                DiagnosticCode::NonExhaustiveMatch,
                value_span,
                "semantic_gate.match_missing_wildcard",
                &[("type", value_type)],
            ),
        }
    }

    fn arm_type(&mut self, span: Span, value_type: &str) {
        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.match_arm_type",
            &[("type", value_type.to_string())],
        );
    }

    fn repeated_arm(&mut self, span: Span, pattern: &str) {
        self.push_error(
            DiagnosticCode::UnreachableMatchArm,
            span,
            "semantic_gate.match_arm_repeated",
            &[("pattern", pattern.to_string())],
        );
    }

    /// The module with each `match` replaced by its branches. Only a module
    /// that `semantic_gate` accepted whole is given here: no arm is rejected.
    pub(super) fn desugar_matches(&self, module: &HirModule) -> HirModule {
        let mut desugared = module.clone();
        for item in &mut desugared.items {
            if let HirItem::Function(function) = &mut item.node {
                self.desugar_block(&mut function.body);
            }
        }
        desugared
    }

    /// Replaces each `match` of the block, inner ones first.
    fn desugar_block(&self, block: &mut HirBlock) {
        for stmt in &mut block.statements {
            match &mut stmt.node {
                HirStmt::Match { arms, .. } => {
                    for arm in arms {
                        self.desugar_block(&mut arm.body);
                    }
                }
                HirStmt::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    self.desugar_block(then_branch);
                    if let Some(else_branch) = else_branch {
                        self.desugar_block(else_branch);
                    }
                }
                HirStmt::While { body, .. }
                | HirStmt::Loop { body }
                | HirStmt::UnsafeBlock(body)
                | HirStmt::HardwareZone(body) => self.desugar_block(body),
                _ => {}
            }
            if matches!(stmt.node, HirStmt::Match { .. }) {
                let span = stmt.span;
                let node = std::mem::replace(&mut stmt.node, HirStmt::Break { target_depth: 0 });
                stmt.node = self.branches(node, span);
            }
        }
    }

    /// The `if` chain of an accepted `match`: its hidden locals, the value if
    /// nothing tests it, and one `if` for each arm.
    fn branches(&self, node: HirStmt, span: Span) -> HirStmt {
        #[cfg(test)]
        tests::BRANCHES_BUILT.with(|built| built.set(built.get() + 1));
        let HirStmt::Match {
            holds,
            value,
            scrutinee,
            arms,
            ..
        } = node
        else {
            unreachable!("only a match is replaced");
        };
        let judged_enum = matches!(self.shape_of(&value, &scrutinee), Shape::Enum { .. });
        let tested = arms
            .iter()
            .any(|arm| !matches!(arm.pattern, HirMatchPattern::Wildcard));
        let mut otherwise: Option<HirBlock> = None;
        let mut conditional: Vec<(Span, HirExpr, HirBlock)> = Vec::new();
        for arm in arms {
            match arm.test {
                None => otherwise = otherwise.or(Some(arm.body)),
                Some(test) => conditional.push((arm.span, test, arm.body)),
            }
        }
        // Every variant is covered, so the last arm needs no test. When that
        // was the only test, the value is still evaluated and checked.
        let mut value_unread = !tested;
        if otherwise.is_none() && judged_enum {
            otherwise = conditional.pop().map(|(_, _, body)| body);
            value_unread |= conditional.is_empty();
        }
        let origin = if otherwise.is_some() {
            HirControlOrigin::LoweredExhaustiveMatch
        } else {
            HirControlOrigin::Plain
        };
        let mut acc = otherwise;
        for (arm_span, condition, body) in conditional.into_iter().rev() {
            acc = Some(HirBlock {
                statements: vec![Spanned {
                    node: HirStmt::If {
                        condition,
                        then_branch: body,
                        else_branch: acc.take(),
                        control_origin: origin,
                    },
                    span: arm_span,
                }],
            });
        }
        let mut statements = holds;
        if value_unread {
            statements.push(Spanned {
                node: HirStmt::Expr(value),
                span,
            });
        }
        statements.extend(acc.into_iter().flat_map(|block| block.statements));
        // A lone statement that declares no name needs no scope of its own.
        match statements.as_slice() {
            [] => HirStmt::Expr(HirExpr {
                kind: HirExprKind::Literal(LiteralAst::Unit),
                ty: crate::types::TypeRef {
                    id: self.types.primitive(PrimitiveType::Unit),
                },
                span,
            }),
            [only]
                if !matches!(
                    only.node,
                    HirStmt::Let { .. } | HirStmt::HardwareDecl { .. }
                ) =>
            {
                statements.remove(0).node
            }
            _ => HirStmt::If {
                condition: HirExpr {
                    kind: HirExprKind::Literal(LiteralAst::Boolean(true)),
                    ty: crate::types::TypeRef {
                        id: self.types.primitive(PrimitiveType::Bool),
                    },
                    span,
                },
                then_branch: HirBlock { statements },
                else_branch: None,
                control_origin: HirControlOrigin::LoweredExhaustiveMatch,
            },
        }
    }
}

/// Whether a literal arm can be compared with a value of this shape.
fn literal_fits(shape: &Shape, literal: &HirExpr) -> bool {
    let plain = match &literal.kind {
        HirExprKind::Unary { expr, .. } => &expr.kind,
        other => other,
    };
    let HirExprKind::Literal(lit) = plain else {
        // Not a literal: the ordinary checks of the comparison judge it.
        return true;
    };
    match (shape, lit) {
        (Shape::Unknown, _) => true,
        (Shape::Integer(_), LiteralAst::Integer(_)) => true,
        (Shape::Integer(want), LiteralAst::TypedInteger { ty, .. }) => ty == want,
        (Shape::Float, LiteralAst::Float { .. }) => true,
        (Shape::Text, LiteralAst::String(_)) => true,
        _ => false,
    }
}

/// The key of a literal arm and how its pattern is shown.
fn literal_key(literal: &HirExpr) -> (Key, String) {
    if let Some(value) = literal.integer_literal() {
        return (Key::Int(value), value.to_string());
    }
    match &literal.kind {
        HirExprKind::Literal(LiteralAst::String(text)) => {
            (Key::Text(text.clone()), format!("{text:?}"))
        }
        HirExprKind::Literal(LiteralAst::Float { bits, .. }) => (
            Key::Int(i128::from(*bits)),
            f64::from_bits(*bits).to_string(),
        ),
        _ => (Key::Text(format!("{:?}", literal.kind)), "_".to_string()),
    }
}

#[cfg(test)]
mod tests {
    //! A `match` is kept whole until the gate has judged it whole: branches are built
    //! from an accepted match only, never from a rejected one.
    use super::*;
    use crate::ffi::{CallableRegistry, CapabilityPolicy};
    use crate::hir::{LoweringContext, SymbolTable};
    use crate::lexer::{Lexer, Lexicon};
    use crate::parser::{CompilerPipeline, Parser};
    use crate::semantic_gate::{validate_lowered_module_for_codegen, IoGate};
    use crate::types::TypeRegistry;
    use std::cell::Cell;
    use std::path::Path;

    thread_local! {
        pub(super) static BRANCHES_BUILT: Cell<usize> = const { Cell::new(0) };
    }

    fn built() -> usize {
        BRANCHES_BUILT.with(Cell::get)
    }

    fn lower(source: &str) -> (crate::hir::LoweredModule, TypeRegistry) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("dictionary");
        let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
        let program = Parser::new(tokens)
            .with_pipeline(CompilerPipeline::Hir)
            .parse()
            .unwrap_or_else(|error| panic!("parse: {error}\n{source}"));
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
        .unwrap_or_else(|error| panic!("lower: {error:?}\n{source}"));
        (lowered, types)
    }

    fn any_stmt(block: &HirBlock, found: &dyn Fn(&HirStmt) -> bool) -> bool {
        block.statements.iter().any(|stmt| {
            found(&stmt.node)
                || match &stmt.node {
                    HirStmt::Match { arms, .. } => {
                        arms.iter().any(|arm| any_stmt(&arm.body, found))
                    }
                    HirStmt::If {
                        then_branch,
                        else_branch,
                        ..
                    } => {
                        any_stmt(then_branch, found)
                            || else_branch.as_ref().is_some_and(|b| any_stmt(b, found))
                    }
                    HirStmt::While { body, .. }
                    | HirStmt::Loop { body }
                    | HirStmt::UnsafeBlock(body)
                    | HirStmt::HardwareZone(body) => any_stmt(body, found),
                    _ => false,
                }
        })
    }

    fn any_in(module: &HirModule, found: &dyn Fn(&HirStmt) -> bool) -> bool {
        module.items.iter().any(|item| match &item.node {
            HirItem::Function(function) => any_stmt(&function.body, found),
            _ => false,
        })
    }

    fn is_match(stmt: &HirStmt) -> bool {
        matches!(stmt, HirStmt::Match { .. })
    }

    fn is_branch(stmt: &HirStmt) -> bool {
        matches!(
            stmt,
            HirStmt::If {
                control_origin: HirControlOrigin::LoweredExhaustiveMatch,
                ..
            }
        )
    }

    fn judged(source: &str) -> (bool, usize) {
        let (lowered, types) = lower(source);
        // Lowering keeps the match whole and builds no branches.
        assert!(any_in(&lowered.module, &is_match), "{source}");
        assert!(!any_in(&lowered.module, &is_branch), "{source}");
        let before = built();
        let result = validate_lowered_module_for_codegen(
            lowered,
            types,
            CallableRegistry::default(),
            CapabilityPolicy::with_runtime_builtins(),
            IoGate::deny_all(),
        );
        let made = built() - before;
        if let Ok(validated) = &result {
            assert!(
                !any_in(&validated.lowered().module, &is_match),
                "an accepted match is replaced by its branches: {source}"
            );
        }
        (result.is_ok(), made)
    }

    fn main_of(decls: &str, body: &str) -> String {
        format!("{decls}function main() -> I64 begin\n{body}    return 0;\nend\n")
    }

    const E: &str = "enum E begin\n A;\n B;\nend\n";
    const G: &str = "enum G<T> begin\n A(T);\n B;\nend\n";

    #[test]
    fn a_rejected_match_builds_no_branches() {
        let rejected = [
            // Missing variant, no wildcard, wrong arm, wrong payload, repeated,
            // after a wildcard, and one rejected match beside an accepted one.
            main_of(E, "    let e: E = E::A;\n    match e begin\n E::A => begin print 1; end\n    end\n"),
            main_of("", "    let n: I64 = 3;\n    match n begin\n 1 => begin print 1; end\n    end\n"),
            main_of("", "    let n: I64 = 3;\n    match n begin\n \"a\" => begin print 1; end,\n _ => begin print 2; end\n    end\n"),
            main_of(G, "    let g: G<I64> = G::B;\n    match g begin\n G::A => begin print 1; end,\n G::B => begin print 2; end\n    end\n"),
            main_of("", "    let n: I64 = 3;\n    match n begin\n 1 => begin print 1; end,\n 1 => begin print 2; end,\n _ => begin print 3; end\n    end\n"),
            main_of("", "    let n: I64 = 3;\n    match n begin\n _ => begin print 1; end,\n 3 => begin print 2; end\n    end\n"),
            main_of("", "    let n: I64 = 3;\n    match n begin\n _ => begin print 1; end\n    end\n    match n begin\n 1 => begin print 2; end\n    end\n"),
        ];
        for source in &rejected {
            let (accepted, made) = judged(source);
            assert!(!accepted, "accepted:\n{source}");
            assert_eq!(
                made, 0,
                "a rejected match reached branch construction:\n{source}"
            );
        }
    }

    #[test]
    fn an_accepted_match_builds_its_branches_once_and_only_then() {
        let source = main_of(
            E,
            "    let e: E = E::A;\n    match e begin\n E::A => begin print 1; end,\n E::B => begin print 2; end\n    end\n    let n: I64 = 3;\n    match n begin\n 1 => begin print 1; end,\n _ => begin print 2; end\n    end\n",
        );
        let (accepted, made) = judged(&source);
        assert!(accepted);
        assert_eq!(made, 2, "one construction for each accepted match");
    }

    const MATCHES: &str = r#"enum E begin A; B; C; end
enum G<T> begin V(T); N; end
function plain(e: E) -> I64 begin
    match e begin
        E::A => begin return 1; end,
        E::B => begin return 2; end,
        E::C => begin return 3; end
    end
end
function rest(e: E) -> I64 begin
    match e begin
        E::B => begin return 1; end,
        _ => begin return 2; end
    end
end
function make(n: I64) -> E begin
    if n == 0 begin return E::A; end
    return E::C;
end
function called(n: I64) -> I64 begin
    match make(n) begin
        E::A => begin return 1; end,
        E::B => begin return 2; end,
        E::C => begin return 3; end
    end
end
function optional(o: Option<I64>) -> I64 begin
    match o begin
        Some(x) => begin return x; end,
        None => begin return 0; end
    end
end
function result(r: Result<I64, I64>) -> I64 begin
    match r begin
        Ok(x) => begin return x; end,
        Err(e) => begin return 0 - e; end
    end
end
function payload(g: G<I64>) -> I64 begin
    match g begin
        G::V(x) => begin return x; end,
        G::N => begin return 7; end
    end
end
function number(n: I64) -> I64 begin
    match n * 2 begin
        2 => begin return 1; end,
        4 => begin return 2; end,
        _ => begin return 3; end
    end
end
function word(t: STR[]) -> I64 begin
    match t begin
        "a" => begin return 1; end,
        _ => begin return 2; end
    end
end
"#;

    /// OPT-1 card O1, row A10: code generation puts an `unreachable` in the place
    /// of a missing `else`. It may do so only behind the constant `true`; a value
    /// of the program, such as an enum tag, never decides about it.
    #[test]
    fn a_branch_without_else_is_taken_by_a_constant() {
        let (lowered, types) = lower(&main_of(MATCHES, ""));
        let validated = validate_lowered_module_for_codegen(
            lowered,
            types,
            CallableRegistry::default(),
            CapabilityPolicy::with_runtime_builtins(),
            IoGate::deny_all(),
        )
        .expect("every match is accepted");
        let module = &validated.lowered().module;
        let without_else = |constant: bool| {
            move |stmt: &HirStmt| {
                let HirStmt::If {
                    condition,
                    else_branch: None,
                    control_origin: HirControlOrigin::LoweredExhaustiveMatch,
                    ..
                } = stmt
                else {
                    return false;
                };
                let literal = HirExprKind::Literal(LiteralAst::Boolean(true));
                (condition.kind == literal) == constant
            }
        };
        assert!(any_in(module, &without_else(true)), "no such branch at all");
        assert!(!any_in(module, &without_else(false)), "a value decides");
    }
}
