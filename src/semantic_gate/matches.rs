//! Match checks on `HirStmt::Match`: arm order, repeats, types, coverage; then its branches. Add match rules here.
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

impl SemanticContext {
    /// Checks every `match` of `module`. `Ok(None)` when it has none; else the
    /// module with each `match` replaced by branches, built only after every
    /// `match` passed.
    pub(super) fn check_matches(
        &mut self,
        module: &HirModule,
    ) -> Result<Option<HirModule>, Vec<Diagnostic>> {
        let mut found = false;
        let mut rejected = HashSet::new();
        for item in &module.items {
            if let HirItem::Function(function) = &item.node {
                found |= self.check_match_block(&function.body, &mut rejected);
            }
        }
        if !found {
            return Ok(None);
        }
        // A rejected `match` is still replaced by branches, so the checks that
        // are independent of it (ranges, ownership) report their own errors.
        let mut desugared = module.clone();
        for item in &mut desugared.items {
            if let HirItem::Function(function) = &mut item.node {
                self.desugar_block(&mut function.body, &rejected);
            }
        }
        Ok(Some(desugared))
    }

    /// Whether the block holds a `match`, at any depth.
    fn check_match_block(&mut self, block: &HirBlock, rejected: &mut HashSet<Span>) -> bool {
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
                    self.check_match(value, *value_span, scrutinee, arms, rejected);
                    for arm in arms {
                        self.check_match_block(&arm.body, rejected);
                    }
                }
                HirStmt::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    found |= self.check_match_block(then_branch, rejected);
                    if let Some(else_branch) = else_branch {
                        found |= self.check_match_block(else_branch, rejected);
                    }
                }
                HirStmt::While { body, .. }
                | HirStmt::Loop { body }
                | HirStmt::UnsafeBlock(body)
                | HirStmt::HardwareZone(body) => found |= self.check_match_block(body, rejected),
                _ => {}
            }
        }
        found
    }

    fn shape_of(&self, value: &HirExpr, scrutinee: &HirMatchScrutinee) -> Shape {
        if let HirMatchScrutinee::PlainEnum(name) = scrutinee {
            if let Some(variants) = self.types.enum_variant_names(name) {
                return Shape::Enum {
                    name: name.clone(),
                    variants: variants.clone(),
                };
            }
        }
        match self.types.resolve(value.ty.id) {
            TypeKind::Struct(id) => {
                let tagged = self
                    .types
                    .get_struct_layout(*id)
                    .and_then(|layout| self.types.tagged_variants(&layout.name));
                match tagged {
                    Some((generic, variants)) => Shape::Enum {
                        name: generic.clone(),
                        variants: variants.clone(),
                    },
                    None => Shape::Other,
                }
            }
            _ if *scrutinee == HirMatchScrutinee::Rejected => Shape::Unknown,
            _ if *scrutinee == HirMatchScrutinee::Unknown
                && !matches!(
                    self.types.resolve(value.ty.id),
                    TypeKind::Primitive(_) | TypeKind::OwnedText { .. }
                ) =>
            {
                Shape::Unknown
            }
            TypeKind::Primitive(PrimitiveType::F32 | PrimitiveType::F64) => Shape::Float,
            TypeKind::Primitive(PrimitiveType::String) | TypeKind::OwnedText { .. } => Shape::Text,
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

    fn check_match(
        &mut self,
        value: &HirExpr,
        value_span: Span,
        scrutinee: &HirMatchScrutinee,
        arms: &[HirMatchArm],
        rejected: &mut HashSet<Span>,
    ) {
        let shape = self.shape_of(value, scrutinee);
        let value_type = match &shape {
            Shape::Enum { name, .. } if matches!(scrutinee, HirMatchScrutinee::PlainEnum(_)) => {
                name.clone()
            }
            _ => self.type_label(value.ty.id),
        };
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
                        Shape::Enum { name, variants } => {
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
                                self.push_error(
                                    DiagnosticCode::UnknownEnumVariant,
                                    arm.span,
                                    "hir.generic_unknown_variant",
                                    &[
                                        ("enum_name", enum_name.clone()),
                                        ("variant", variant.clone()),
                                    ],
                                );
                                continue;
                            }
                            // Plain enums have no values to bind.
                            let plain = matches!(scrutinee, HirMatchScrutinee::PlainEnum(_));
                            if plain && !bindings.is_empty() {
                                self.arm_type(arm.span, &value_type);
                                continue;
                            }
                            let mut names = HashSet::new();
                            for binding in bindings {
                                if !names.insert(binding) {
                                    self.push_error(
                                        DiagnosticCode::DuplicateDefinition,
                                        arm.span,
                                        "hir.duplicate_definition",
                                        &[("name", binding.clone())],
                                    );
                                }
                            }
                            if variants.contains(variant)
                                && !seen.insert(Key::Variant(variant.clone()))
                            {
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
            Shape::Enum { name, variants } => {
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

    /// Replaces each checked `match` of the block, inner ones first.
    fn desugar_block(&self, block: &mut HirBlock, rejected: &HashSet<Span>) {
        for stmt in &mut block.statements {
            match &mut stmt.node {
                HirStmt::Match { arms, .. } => {
                    for arm in arms {
                        self.desugar_block(&mut arm.body, rejected);
                    }
                }
                HirStmt::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    self.desugar_block(then_branch, rejected);
                    if let Some(else_branch) = else_branch {
                        self.desugar_block(else_branch, rejected);
                    }
                }
                HirStmt::While { body, .. }
                | HirStmt::Loop { body }
                | HirStmt::UnsafeBlock(body)
                | HirStmt::HardwareZone(body) => self.desugar_block(body, rejected),
                _ => {}
            }
            if matches!(stmt.node, HirStmt::Match { .. }) {
                let span = stmt.span;
                let node = std::mem::replace(&mut stmt.node, HirStmt::Break { target_depth: 0 });
                stmt.node = self.branches(node, span, rejected);
            }
        }
    }

    /// The `if` chain of a checked `match`: its hidden locals, the value if
    /// nothing tests it, and one `if` for each arm.
    fn branches(&self, node: HirStmt, span: Span, rejected: &HashSet<Span>) -> HirStmt {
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
                // Rejected: the test is not judged again, its body still is.
                Some(test) if rejected.contains(&arm.span) => {
                    let always = HirExpr {
                        kind: HirExprKind::Literal(LiteralAst::Boolean(true)),
                        ty: crate::types::TypeRef {
                            id: self.types.primitive(PrimitiveType::Bool),
                        },
                        span: test.span,
                    };
                    conditional.push((arm.span, always, arm.body));
                }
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
