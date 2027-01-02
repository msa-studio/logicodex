//! Statement lowering: AST statements become HIR statements, including channel annotation diagnostics. No semantic validation; semantic_gate decides meaning. New statement forms are added here.
use super::expressions::{
    lower_binary_op, lower_expr_ast, retype_lpe_operand, retype_to_expected, unknown_ref,
};
use super::generics::catalog_diagnostic;
use super::generics::find_view;
use super::matching::lower_match;
use super::module::lower_type_ast;
use crate::ast;
use crate::hir::builtins::{IO_ERROR, IO_ERROR_VARIANTS};
use crate::hir::model::*;
use crate::hir::LoweringContext;
use crate::module_loader::is_reserved_symbol;
use crate::span::{Diagnostic, DiagnosticCode, Span, Spanned};
use std::collections::{HashMap, HashSet};

impl<'a> LoweringContext<'a> {
    /// Holds the value and then each index of a lowered long form in hidden
    /// locals, so each runs once, in that order. A zero divisor and an
    /// out-of-range literal index are held too: they fail at run time.
    fn hold_compound_operands(
        &mut self,
        long: &mut HirStmt,
        span: Span,
        out: &mut Vec<Spanned<HirStmt>>,
    ) {
        let HirStmt::Assign { target, value } = long else {
            return;
        };
        let HirExprKind::Binary { left, op, right } = &mut value.kind else {
            return;
        };
        let zero_divisor =
            matches!(op, BinaryOpAst::Div | BinaryOpAst::Mod) && integer_literal(right) == Some(0);
        if self.is_number(right.ty) && (zero_divisor || !is_literal_only(right)) {
            out.push(self.hold("$compound_value", right, span));
        }
        self.hold_place_indexes(target, left, span, out);
    }

    /// Holds every index of a target place, left to right, and gives the read
    /// of the same place the held values, so that both use one element.
    fn hold_place_indexes(
        &mut self,
        target: &mut HirExpr,
        read: &mut HirExpr,
        span: Span,
        out: &mut Vec<Spanned<HirStmt>>,
    ) {
        match (&mut target.kind, &mut read.kind) {
            (HirExprKind::Field { base, .. }, HirExprKind::Field { base: read, .. }) => {
                self.hold_place_indexes(base, read, span, out);
            }
            (
                HirExprKind::Index { base, index },
                HirExprKind::Index {
                    base: read_base,
                    index: read_index,
                },
            ) => {
                self.hold_place_indexes(base, read_base, span, out);
                let in_range = match self.types.resolve(base.ty.id) {
                    crate::types::TypeKind::Array { len, .. } => integer_literal(index)
                        .is_some_and(|i| usize::try_from(i).is_ok_and(|i| i < *len)),
                    _ => false,
                };
                if self.is_number(index.ty) && !in_range {
                    out.push(self.hold("$compound_index", index, span));
                    read_index.clone_from(index);
                }
            }
            _ => {}
        }
    }

    /// Holds both bounds in hidden locals and returns the `while` to lower:
    /// `while next < end { let i = next; next = next + 1; body }`. The step
    /// runs before the body, so `continue` advances, and only while
    /// `next < end`, so it cannot overflow.
    ///
    /// With `inclusive` the last value is `end` itself, which can be the largest
    /// one of its type. So no value behind it is formed:
    /// `more = next <= end;
    /// while more { let i = next; more = next < end; if more { next = next + 1; } body }`.
    fn lower_for(
        &mut self,
        variable: String,
        start: ExprAst,
        end: ExprAst,
        inclusive: bool,
        body: BlockAst,
        span: Span,
        before: &mut Vec<Spanned<HirStmt>>,
    ) -> Spanned<StmtAst> {
        let start_span = self.part_span(span, 0).unwrap_or(span);
        let end_span = self.part_span(span, 1).unwrap_or(span);
        let mut start = self.lower_expr(start, start_span);
        let mut end = self.lower_expr(end, end_span);
        retype_lpe_operand(self.types, &mut start, &mut end);
        let start_ty = start.ty.id;
        // Wrong bounds take the other form, which reports them once.
        let inclusive = inclusive && start.ty == end.ty && self.is_number(start.ty);
        before.push(self.hold("$for_next", &mut start, span));
        before.push(self.hold("$for_end", &mut end, span));

        let at = |node| Spanned { node, span };
        let name = |name: &str| ExprAst::Variable(name.to_string());
        let binary = |left, op, right| ExprAst::Binary {
            left: Box::new(left),
            op,
            right: Box::new(right),
        };
        let one = ExprAst::Literal(LiteralAst::Integer(1));
        // An enum bound is rejected at the comparison; stepping it would report the same fault twice.
        let step = if matches!(
            self.types.resolve(start_ty),
            crate::types::TypeKind::Enum(_)
        ) {
            name("$for_next")
        } else {
            binary(name("$for_next"), BinaryOpAst::Add, one)
        };
        let assign = |target, value| {
            at(StmtAst::Assign {
                target: name(target),
                value,
                target_span: span,
                value_span: span,
            })
        };
        let below = |op| binary(name("$for_next"), op, name("$for_end"));
        let mut turn = vec![at(StmtAst::Let {
            name: variable,
            ty: None,
            value: Some(name("$for_next")),
            initializer_span: span,
        })];
        if inclusive {
            turn.push(assign("$for_more", below(BinaryOpAst::Lt)));
            turn.push(at(StmtAst::If {
                condition: name("$for_more"),
                condition_span: span,
                then_branch: BlockAst {
                    statements: vec![assign("$for_next", step)],
                },
                else_branch: None,
                control_origin: HirControlOrigin::Plain,
            }));
        } else {
            turn.push(assign("$for_next", step));
        }
        turn.extend(body.statements);
        // A bound type mismatch is reported at the whole range.
        let bounds = Span {
            end_line: end_span.end_line,
            end_col: end_span.end_col,
            ..start_span
        };
        let condition = if inclusive {
            let mut more = self.lower_expr(below(BinaryOpAst::Lte), bounds);
            before.push(self.hold("$for_more", &mut more, span));
            name("$for_more")
        } else {
            below(BinaryOpAst::Lt)
        };
        at(StmtAst::While {
            condition,
            condition_span: bounds,
            body: BlockAst {
                statements: vec![at(StmtAst::If {
                    condition: ExprAst::Literal(LiteralAst::Boolean(true)),
                    condition_span: span,
                    then_branch: BlockAst { statements: turn },
                    else_branch: None,
                    control_origin: HirControlOrigin::LoweredForBody,
                })],
            },
        })
    }

    fn part_span(&self, statement: Span, index: usize) -> Option<Span> {
        self.symbols
            .part_spans
            .parts
            .get(&statement)
            .and_then(|parts| parts.get(index).copied())
    }

    /// Replaces `expr` with a new local and returns the `let` that fills it.
    fn hold(&mut self, name: &str, expr: &mut HirExpr, span: Span) -> Spanned<HirStmt> {
        let ty = expr.ty;
        let local = self.symbols.define_local(name, ty);
        let held = HirExpr {
            kind: HirExprKind::Local(local),
            ty,
            span: expr.span,
        };
        let value = Some(std::mem::replace(expr, held));
        Spanned {
            node: HirStmt::Let { local, ty, value },
            span,
        }
    }

    fn is_number(&self, ty: crate::types::TypeRef) -> bool {
        use crate::types::PrimitiveType as P;
        matches!(
            self.types.resolve(ty.id),
            crate::types::TypeKind::Primitive(
                P::I8
                    | P::I16
                    | P::I32
                    | P::I64
                    | P::U8
                    | P::U16
                    | P::U32
                    | P::U64
                    | P::F32
                    | P::F64
            )
        )
    }

    /// Statements the lowered one depends on are pushed to `before`.
    fn lower_statement(
        &mut self,
        stmt: Spanned<StmtAst>,
        before: &mut Vec<Spanned<HirStmt>>,
    ) -> Option<Spanned<HirStmt>> {
        let span = stmt.span;
        let node = match stmt.node {
            StmtAst::Let {
                name,
                ty,
                value,
                initializer_span,
            } => {
                let expected_enum = ty.as_ref().and_then(|ty| self.enum_annotation_name(ty));
                if let (Some(expected), Some(expr)) = (expected_enum.as_deref(), value.as_ref()) {
                    self.check_expr_matches_expected_enum(expected, expr, span, "binding");
                }

                // The value of a lowered `match` is reported at that value.
                let value_span = self
                    .part_span(initializer_span, 0)
                    .unwrap_or(initializer_span);
                let mut value = value.map(|expr| self.lower_expr(expr, value_span));
                self.symbols.array_length_use_span = Some(span);
                let declared = ty.map(|ty| self.lower_type(ty));
                self.symbols.array_length_use_span = None;
                if let (Some(declared), Some(value)) = (declared, value.as_mut()) {
                    retype_to_expected(self.types, value, declared.id);
                }
                let ty = declared
                    .or_else(|| value.as_ref().map(|expr| expr.ty))
                    .unwrap_or_else(|| unknown_ref(self.types));
                let local = self.symbols.define_local(name, ty);
                HirStmt::Let { local, ty, value }
            }
            StmtAst::CompoundAssign {
                target,
                op,
                value,
                target_span,
                value_span,
            } => {
                let long = StmtAst::Assign {
                    value: ExprAst::Binary {
                        left: Box::new(target.clone()),
                        op,
                        right: Box::new(value),
                    },
                    target,
                    target_span,
                    value_span,
                };
                let mut long = self
                    .lower_statement(Spanned { node: long, span }, before)?
                    .node;
                self.hold_compound_operands(&mut long, span, before);
                long
            }
            StmtAst::Assign {
                target,
                value,
                target_span,
                value_span,
            } => {
                let target = self.lower_expr(target, target_span);
                let mut value = self.lower_expr(value, value_span);
                retype_to_expected(self.types, &mut value, target.ty.id);
                HirStmt::Assign { target, value }
            }
            StmtAst::If {
                condition,
                condition_span,
                then_branch,
                else_branch,
                control_origin,
            } => HirStmt::If {
                control_origin,
                condition: self.lower_expr(condition, condition_span),
                then_branch: self.lower_block(then_branch),
                else_branch: else_branch.map(|b| self.lower_block(b)),
            },
            StmtAst::While {
                condition,
                condition_span,
                body,
            } => HirStmt::While {
                condition: {
                    let at = self.part_span(span, 0).unwrap_or(condition_span);
                    self.lower_expr(condition, at)
                },
                body: self.lower_block(body),
            },
            StmtAst::Loop { body } => HirStmt::Loop {
                body: self.lower_block(body),
            },
            StmtAst::For {
                variable,
                start,
                end,
                inclusive,
                body,
            } => {
                let long = self.lower_for(variable, start, end, inclusive, body, span, before);
                return self.lower_statement(long, before);
            }
            StmtAst::Break => HirStmt::Break { target_depth: 0 },
            StmtAst::Continue => HirStmt::Continue { target_depth: 0 },
            StmtAst::UnsafeBlock(block) => HirStmt::UnsafeBlock(self.lower_block(block)),
            StmtAst::HardwareZone(block) => HirStmt::HardwareZone(self.lower_block(block)),
            StmtAst::HardwareDecl { name, ty, address } => {
                let ty = ty
                    .map(|ty| self.lower_type(ty))
                    .unwrap_or_else(|| unknown_ref(self.types));
                let local = self.symbols.define_local(name, ty);
                HirStmt::HardwareDecl { local, ty, address }
            }
            StmtAst::Expr(expr) => HirStmt::Expr(self.lower_expr(expr, span)),
            StmtAst::Match {
                holds,
                value,
                runs_value,
                arms,
            } => self.lower_match_statement(span, holds, value, runs_value, arms),
            StmtAst::Return(expr) => {
                if let (Some(expected), Some(expr)) =
                    (self.current_return_enum.clone(), expr.as_ref())
                {
                    self.check_expr_matches_expected_enum(&expected, expr, span, "return");
                }

                HirStmt::Return(expr.map(|expr| self.lower_expr(expr, span)))
            }
        };
        Some(Spanned { node, span })
    }

    /// Keeps the `match` whole for `semantic_gate`: the matched place, each arm
    /// with the test that takes it, and the scope of its hidden locals. No arm is
    /// judged here.
    fn lower_match_statement(
        &mut self,
        span: Span,
        holds: Vec<(String, ExprAst)>,
        value: ExprAst,
        runs_value: bool,
        arms: Vec<MatchArmAst>,
    ) -> HirStmt {
        let value_span = self.part_span(span, 0).unwrap_or(span);
        let scrutinee = self
            .symbols
            .match_scrutinees
            .get(&span)
            .cloned()
            .unwrap_or(HirMatchScrutinee::Unknown);
        self.symbols.enter_scope();
        let mut hold_stmts = Vec::new();
        for (name, expr) in holds {
            let hold = StmtAst::Let {
                name,
                ty: None,
                value: Some(expr),
                initializer_span: span,
            };
            let mut before = Vec::new();
            if let Some(lowered) = self.lower_statement(Spanned { node: hold, span }, &mut before) {
                hold_stmts.extend(before);
                hold_stmts.push(lowered);
            }
        }
        // The value is reported once, where it is written. Each test below
        // reads it again, so a test reports only what is its own.
        let reported = self.diagnostics.len();
        let value_hir = self.lower_expr(value.clone(), value_span);
        let value_rejected = self.diagnostics.len() > reported;
        let mut lowered_arms = Vec::new();
        let mut after_wildcard = false;
        for arm in arms {
            let (pattern, test) = match arm.pattern {
                MatchPatternAst::Wildcard => {
                    after_wildcard = true;
                    (HirMatchPattern::Wildcard, None)
                }
                // Never run, and rejected by the gate: it needs no test.
                MatchPatternAst::Variant {
                    enum_name,
                    variant,
                    bindings,
                } if after_wildcard => (
                    HirMatchPattern::Variant {
                        enum_name,
                        variant,
                        bindings,
                    },
                    None,
                ),
                MatchPatternAst::Literal(literal) => {
                    let before = self.diagnostics.len();
                    let test = self.lower_comparison(
                        value.clone(),
                        value_span,
                        BinaryOpAst::Eq,
                        literal.clone(),
                        arm.span,
                    );
                    if value_rejected {
                        self.diagnostics.truncate(before);
                    }
                    let reported = self.diagnostics.len();
                    let literal = self.lower_expr(literal, arm.span);
                    self.diagnostics.truncate(reported);
                    (HirMatchPattern::Literal(literal), Some(test))
                }
                MatchPatternAst::Variant {
                    enum_name,
                    variant,
                    bindings,
                } => {
                    // An enum with values is compared by its tag; any other by its value.
                    let compared = match self.tagged_variant_index(&value_hir, &variant) {
                        Some(index) => (
                            ExprAst::Field {
                                base: Box::new(value.clone()),
                                field: "tag".to_string(),
                            },
                            ExprAst::Literal(LiteralAst::Integer(index as i64)),
                        ),
                        None => (
                            value.clone(),
                            ExprAst::EnumVariant {
                                enum_name: enum_name.clone(),
                                variant: variant.clone(),
                            },
                        ),
                    };
                    // An arm of another enum has nothing to compare: the gate rejects it.
                    let test = if self
                        .variant_cannot_match(&value_hir, &scrutinee, &enum_name, &variant)
                    {
                        None
                    } else {
                        let before = self.diagnostics.len();
                        let test = self.lower_comparison(
                            compared.0,
                            value_span,
                            BinaryOpAst::Eq,
                            compared.1,
                            arm.span,
                        );
                        if value_rejected {
                            self.diagnostics.truncate(before);
                        }
                        Some(test)
                    };
                    (
                        HirMatchPattern::Variant {
                            enum_name,
                            variant,
                            bindings,
                        },
                        test,
                    )
                }
            };
            lowered_arms.push(HirMatchArm {
                pattern,
                test,
                body: self.lower_block(arm.body),
                span: arm.span,
            });
        }
        self.symbols.exit_scope();
        HirStmt::Match {
            holds: hold_stmts,
            value: value_hir,
            value_span,
            scrutinee,
            runs_value,
            arms: lowered_arms,
        }
    }

    /// Whether no test can be built for an arm written as `enum_name::variant`:
    /// the value is another enum, or not an enum. Only the shape of the value
    /// is read; `semantic_gate` decides what the arm means.
    fn variant_cannot_match(
        &self,
        value: &HirExpr,
        scrutinee: &HirMatchScrutinee,
        enum_name: &str,
        variant: &str,
    ) -> bool {
        if let crate::types::TypeKind::Struct(id) = self.types.resolve(value.ty.id) {
            let tagged = self
                .types
                .get_struct_layout(*id)
                .and_then(|layout| self.types.tagged_variants(&layout.name));
            if let Some((generic, variants)) = tagged {
                return (!enum_name.is_empty() && enum_name != generic)
                    || !variants.iter().any(|v| v == variant);
            }
        }
        match scrutinee {
            HirMatchScrutinee::PlainEnum(name) => {
                (!enum_name.is_empty() && enum_name != name)
                    || self
                        .types
                        .enum_variant_names(name)
                        .is_some_and(|variants| !variants.iter().any(|v| v == variant))
            }
            HirMatchScrutinee::Other => true,
            HirMatchScrutinee::Unknown | HirMatchScrutinee::Rejected => false,
        }
    }

    /// Position of `variant` among the variants of the tagged instance `value` is.
    fn tagged_variant_index(&self, value: &HirExpr, variant: &str) -> Option<usize> {
        let crate::types::TypeKind::Struct(id) = self.types.resolve(value.ty.id) else {
            return None;
        };
        let name = &self.types.get_struct_layout(*id)?.name;
        let (_, variants) = self.types.tagged_variants(name)?;
        variants.iter().position(|v| v == variant)
    }

    pub(in crate::hir) fn lower_block(&mut self, block: BlockAst) -> HirBlock {
        self.symbols.enter_scope();
        let mut statements = Vec::new();
        for stmt in block.statements {
            if let Some(lowered) = self.lower_statement(stmt, &mut statements) {
                statements.push(lowered);
            }
        }
        self.symbols.exit_scope();
        HirBlock { statements }
    }
}

fn integer_literal(expr: &HirExpr) -> Option<i128> {
    match &expr.kind {
        HirExprKind::Literal(LiteralAst::Integer(value)) => Some(i128::from(*value)),
        HirExprKind::Literal(LiteralAst::TypedInteger { value, .. }) => Some(*value),
        _ => None,
    }
}

/// Literals cannot fail or run code, and stay literal-typed where they are.
fn is_literal_only(expr: &HirExpr) -> bool {
    match &expr.kind {
        HirExprKind::Literal(_) => true,
        HirExprKind::Unary { expr, .. } => is_literal_only(expr),
        HirExprKind::Binary { left, right, .. } => is_literal_only(left) && is_literal_only(right),
        _ => false,
    }
}

/// A26b4-1: Stage B channels carry `I64` messages only (the runtime ABI is
/// `int64`). `lower_type_ast` erases `Msg`, so annotations are checked here,
/// on the AST, before erasure: `let` annotations and function/actor parameters.
pub(in crate::hir) fn channel_message_type_diagnostics(stmts: &[ast::Stmt]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    collect_channel_message_diagnostics(stmts, Span::unknown(), &mut out);
    out
}

fn check_channel_annotation(ty: &ast::Type, span: Span, out: &mut Vec<Diagnostic>) {
    if let ast::Type::Channel { message_type, .. } = ty {
        if !message_type.eq_ignore_ascii_case("i64") {
            out.push(catalog_diagnostic(
                DiagnosticCode::UnsupportedConstruct,
                span,
                "hir.channel_message_type_unsupported",
                &[("type", message_type.clone())],
            ));
        }
    }
}

fn collect_channel_message_diagnostics(
    stmts: &[ast::Stmt],
    enclosing: Span,
    out: &mut Vec<Diagnostic>,
) {
    use ast::Stmt;
    for stmt in stmts {
        match stmt {
            Stmt::Let {
                declared_type: Some(ty),
                span,
                ..
            } => check_channel_annotation(ty, *span, out),
            Stmt::Function {
                params, body, span, ..
            }
            | Stmt::GenericFunction {
                params, body, span, ..
            } => {
                for param in params {
                    check_channel_annotation(&param.ty, *span, out);
                }
                collect_channel_message_diagnostics(body, *span, out);
            }
            // A26b4-3: the whole actor declaration span (`Param` carries none).
            Stmt::Actor {
                params, body, span, ..
            } => {
                for param in params {
                    check_channel_annotation(&param.ty, *span, out);
                }
                collect_channel_message_diagnostics(body, enclosing, out);
            }
            Stmt::TestFunction { body, span, .. } => {
                collect_channel_message_diagnostics(body, *span, out)
            }
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect_channel_message_diagnostics(then_branch, enclosing, out);
                collect_channel_message_diagnostics(else_branch, enclosing, out);
            }
            Stmt::While { body, .. }
            | Stmt::Loop { body, .. }
            | Stmt::For { body, .. }
            | Stmt::UnsafeBlock { body, .. }
            | Stmt::HardwareZone { body, .. } => {
                collect_channel_message_diagnostics(body, enclosing, out)
            }
            Stmt::Block { body, .. } => collect_channel_message_diagnostics(body, enclosing, out),
            Stmt::Match { arms, .. } => {
                for arm in arms {
                    collect_channel_message_diagnostics(&arm.body, enclosing, out);
                }
            }
            _ => {}
        }
    }
}

/// OD-LEX-HF3-FORMS-01: forms with no lowering are rejected on the AST, before
/// lowering and monomorphization. This decides no type rule.
pub(in crate::hir) fn unsupported_form_diagnostics(
    stmts: &[ast::Stmt],
    imported: bool,
    known_generics: HashSet<String>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let enums = Enums::of(stmts, known_generics);
    for stmt in stmts {
        if imported && matches!(stmt, ast::Stmt::TestFunction { .. }) {
            continue;
        }
        check_stmt(stmt, &enums, Span::unknown(), false, &mut out);
    }
    out
}

/// A form the check above rejects, or the parser cannot build, reached lowering.
pub(in crate::hir) fn unlowered_form(form: &str) -> ! {
    panic!("internal compiler error\ndetail (developer, English): {form} reached lowering")
}

/// The enum names lowering will know: the same sources as the variant registry.
struct Enums {
    plain: HashMap<String, Vec<String>>,
    generic: HashSet<String>,
}

impl Enums {
    fn of(stmts: &[ast::Stmt], mut generic: HashSet<String>) -> Self {
        let mut plain = HashMap::new();
        for stmt in stmts {
            match stmt {
                ast::Stmt::EnumDecl { name, variants, .. }
                    if variants.iter().any(|v| !v.payload.is_empty()) =>
                {
                    generic.insert(name.clone());
                }
                ast::Stmt::EnumDecl { name, variants, .. } => {
                    plain.insert(
                        name.clone(),
                        variants.iter().map(|v| v.name.clone()).collect(),
                    );
                }
                ast::Stmt::GenericEnumDecl { name, .. } => {
                    generic.insert(name.clone());
                }
                _ => {}
            }
        }
        let io_error = IO_ERROR_VARIANTS.iter().map(|v| v.to_string()).collect();
        plain.insert(IO_ERROR.to_string(), io_error);
        Enums { plain, generic }
    }

    /// OD-LEX-HF3-SPAN-ENUM-01 section 2: a plain enum variant holds no values.
    /// Generic enums are checked by monomorphization.
    fn check_payload(
        &self,
        enum_name: &str,
        variant: &str,
        found: usize,
        span: Span,
        in_pattern: bool,
        out: &mut Vec<Diagnostic>,
    ) {
        if found == 0 || self.generic.contains(enum_name) {
            return;
        }
        let mut fields = vec![
            ("enum_name", enum_name.to_string()),
            ("variant", variant.to_string()),
        ];
        let exists = self
            .plain
            .get(enum_name)
            .is_some_and(|variants| variants.iter().any(|v| v == variant));
        // The values of a `match` arm are judged by `semantic_gate`, at the arm,
        // also when the variant is not one of this enum's.
        // An enum of another module is resolved by name resolution, not known here.
        let known = self.plain.contains_key(enum_name);
        let imported = !known && is_reserved_symbol(enum_name);
        if (known || imported) && in_pattern {
            return;
        }
        let (code, key) = if exists {
            fields.push(("expected", "0".to_string()));
            fields.push(("found", found.to_string()));
            (
                DiagnosticCode::TypeMismatch,
                "hir.generic_variant_payload_arity",
            )
        } else {
            (
                DiagnosticCode::UnknownEnumVariant,
                "hir.enum_variant_not_found",
            )
        };
        out.push(catalog_diagnostic(code, span, key, &fields));
    }
}

fn unsupported_type(ty: &ast::Type) -> Option<String> {
    use ast::Type;
    match ty {
        Type::Slice { .. } | Type::TextView | Type::Buffer { .. } | Type::Opaque { .. } => {
            Some(ty.to_string())
        }
        Type::Pointer(inner) => unsupported_type(inner),
        Type::Array { element, .. }
        | Type::ArrayNamed { element, .. }
        | Type::ArrayParam { element, .. } => unsupported_type(element),
        Type::Option { some } => unsupported_type(some),
        Type::Result { ok, err } => unsupported_type(ok).or_else(|| unsupported_type(err)),
        Type::Generic { args, .. } => args.iter().find_map(unsupported_type),
        Type::FunctionRef {
            params,
            return_type,
        } => params
            .iter()
            .find_map(|(_, ty)| unsupported_type(ty))
            .or_else(|| return_type.as_deref().and_then(unsupported_type)),
        // The message type is kept as source text, so match the keyword spellings.
        Type::Channel { message_type, .. } => matches!(
            message_type.as_str(),
            "FileHandle" | "FILE_HANDLE" | "file_handle"
        )
        .then(|| "FileHandle".to_string()),
        Type::I8
        | Type::I16
        | Type::I32
        | Type::I64
        | Type::U8
        | Type::U16
        | Type::U32
        | Type::U64
        | Type::F32
        | Type::F64
        | Type::Bool
        | Type::String
        | Type::OwnedText { .. }
        | Type::OwnedTextParam { .. }
        | Type::ConstArg { .. }
        | Type::Named(_)
        | Type::Qualified { .. }
        | Type::QualifiedGeneric { .. } => None,
    }
}

/// A `module.Name` type that no graph resolution replaced.
fn unresolved_qualified(ty: &ast::Type) -> Option<(&str, &str)> {
    use ast::Type;
    match ty {
        Type::Qualified { module, name } | Type::QualifiedGeneric { module, name, .. } => {
            Some((module, name))
        }
        Type::Pointer(inner) => unresolved_qualified(inner),
        Type::Array { element, .. }
        | Type::ArrayNamed { element, .. }
        | Type::ArrayParam { element, .. } => unresolved_qualified(element),
        Type::Option { some } => unresolved_qualified(some),
        Type::Result { ok, err } => unresolved_qualified(ok).or_else(|| unresolved_qualified(err)),
        Type::Generic { args, .. } => args.iter().find_map(unresolved_qualified),
        _ => None,
    }
}

fn qualified_not_found(module: &str, type_name: &str, span: Span, out: &mut Vec<Diagnostic>) {
    out.push(catalog_diagnostic(
        DiagnosticCode::UnknownType,
        span,
        "hir.qualified_type_not_found",
        &[
            ("module", module.to_string()),
            ("type_name", type_name.to_string()),
        ],
    ));
}

/// A type at a place that takes no view; `site` is the diagnostic of the place.
fn check_placed_type(ty: &ast::Type, site: &'static str, span: Span, out: &mut Vec<Diagnostic>) {
    if unresolved_qualified(ty).is_none() {
        if let Some((around, view)) = find_view(ty, None) {
            out.push(catalog_diagnostic(
                DiagnosticCode::ViewPositionForbidden,
                span,
                around.unwrap_or(site),
                &[("type", view.to_string())],
            ));
            return;
        }
    }
    check_type(ty, span, out);
}

/// A function parameter is the one place for a read view `[]T`.
fn check_param_type(param: &ast::Param, span: Span, out: &mut Vec<Diagnostic>) {
    match &param.ty {
        ast::Type::Slice { element } if param.mode != ast::ParamMode::Sink => {
            match find_view(element, Some("semantic_gate.view_element")) {
                Some((Some(key), view)) => out.push(catalog_diagnostic(
                    DiagnosticCode::ViewPositionForbidden,
                    span,
                    key,
                    &[("type", view.to_string())],
                )),
                _ => check_type(element, span, out),
            }
        }
        ast::Type::TextView if param.mode != ast::ParamMode::Sink => {}
        ty @ (ast::Type::Slice { .. } | ast::Type::TextView) => check_type(ty, span, out),
        ty => check_placed_type(ty, "semantic_gate.view_element", span, out),
    }
}

fn check_type(ty: &ast::Type, span: Span, out: &mut Vec<Diagnostic>) {
    if let Some((module, name)) = unresolved_qualified(ty) {
        qualified_not_found(module, name, span, out);
        return;
    }
    if let Some(name) = unsupported_type(ty) {
        out.push(catalog_diagnostic(
            DiagnosticCode::UnsupportedConstruct,
            span,
            "hir.unsupported_type",
            &[("type", name)],
        ));
    }
}

/// `span` is the statement's own span; the caller's enclosing span is retained
/// for recursive context but is not used for these owner-approved variants.
fn check_stmt(
    stmt: &ast::Stmt,
    enums: &Enums,
    _enclosing: Span,
    in_block: bool,
    out: &mut Vec<Diagnostic>,
) {
    use ast::Stmt;
    let span = match stmt {
        Stmt::If { condition_span, .. } => *condition_span,
        _ => ast_stmt_span(stmt),
    };

    let nested_construct = match stmt {
        Stmt::Function { .. } | Stmt::GenericFunction { .. } => Some("function"),
        Stmt::TestFunction { .. } => Some("test function"),
        Stmt::StructDecl { .. } | Stmt::GenericStructDecl { .. } => Some("struct"),
        Stmt::EnumDecl { .. } | Stmt::GenericEnumDecl { .. } => Some("enum"),
        Stmt::Actor { .. } => Some("actor"),
        Stmt::ExternBlock { .. } => Some("extern"),
        Stmt::Use { .. } => Some("use"),
        Stmt::Service { .. } => Some("service"),
        Stmt::Const { .. } => Some("const"),
        _ => None,
    };
    if let (true, Some(construct)) = (in_block, nested_construct) {
        out.push(catalog_diagnostic(
            DiagnosticCode::UnsupportedConstruct,
            span,
            "hir.construct_not_supported_in_block",
            &[("construct", construct.to_string())],
        ));
    }

    let block = |body: &[Stmt], out: &mut Vec<Diagnostic>| {
        for stmt in body {
            check_stmt(stmt, enums, span, true, out);
        }
    };
    let expr = |value: &ast::Expr, out: &mut Vec<Diagnostic>| check_expr(value, enums, span, out);

    match stmt {
        Stmt::Function {
            params,
            return_type,
            body,
            ..
        }
        | Stmt::GenericFunction {
            params,
            return_type,
            body,
            ..
        } => {
            for param in params {
                check_param_type(param, span, out);
            }
            if let Some(ty) = return_type {
                check_placed_type(ty, "semantic_gate.view_return", span, out);
            }
            block(body, out);
        }
        Stmt::Actor { params, body, .. } => {
            for param in params {
                check_placed_type(&param.ty, "semantic_gate.view_actor", span, out);
            }
            block(body, out);
        }
        Stmt::StructDecl { fields, .. } | Stmt::GenericStructDecl { fields, .. } => {
            for field in fields {
                check_placed_type(&field.ty, "semantic_gate.view_field", span, out);
            }
        }
        Stmt::EnumDecl { variants, .. } | Stmt::GenericEnumDecl { variants, .. } => {
            for ty in variants.iter().flat_map(|v| v.payload.iter()) {
                check_placed_type(ty, "semantic_gate.view_payload", span, out);
            }
        }
        Stmt::ExternBlock { functions, .. } => {
            for function in functions {
                for param in &function.params {
                    check_placed_type(&param.ty, "semantic_gate.view_extern", span, out);
                }
                if let Some(ty) = &function.return_type {
                    check_placed_type(ty, "semantic_gate.view_extern", span, out);
                }
            }
        }
        Stmt::Const { ty, value, .. } => {
            check_placed_type(ty, "semantic_gate.view_constant", span, out);
            check_expr(value, enums, span, out);
        }
        Stmt::Let {
            declared_type,
            value,
            ..
        } => {
            if let Some(ty) = declared_type {
                check_placed_type(ty, "semantic_gate.view_local", span, out);
            }
            expr(value, out);
        }
        Stmt::HardwareDecl { ty, address, .. } => {
            check_type(ty, span, out);
            expr(address, out);
        }
        Stmt::Print { value, .. } | Stmt::Return { value, .. } | Stmt::ExprStmt { value, .. } => {
            expr(value, out)
        }
        Stmt::Assign { target, value, .. } | Stmt::CompoundAssign { target, value, .. } => {
            expr(target, out);
            expr(value, out);
        }
        Stmt::IndexAssign { index, value, .. } => {
            expr(index, out);
            expr(value, out);
        }
        Stmt::If {
            condition,
            then_branch,
            else_branch,
            ..
        } => {
            expr(condition, out);
            block(then_branch, out);
            block(else_branch, out);
        }
        Stmt::While {
            condition, body, ..
        } => {
            expr(condition, out);
            block(body, out);
        }
        Stmt::For { iterable, body, .. } => {
            expr(iterable, out);
            block(body, out);
        }
        Stmt::Match { value, arms, .. } => {
            expr(value, out);
            for arm in arms {
                check_pattern(&arm.pattern, enums, span, out);
                block(&arm.body, out);
            }
        }
        Stmt::TestFunction { body, .. }
        | Stmt::Loop { body, .. }
        | Stmt::UnsafeBlock { body, .. }
        | Stmt::HardwareZone { body, .. }
        | Stmt::Block { body, .. } => block(body, out),
        Stmt::Use { .. } | Stmt::Service { .. } | Stmt::Break { .. } | Stmt::Continue { .. } => {}
    }
}

fn check_pattern(
    pattern: &ast::MatchPattern,
    enums: &Enums,
    span: Span,
    out: &mut Vec<Diagnostic>,
) {
    match pattern {
        ast::MatchPattern::Literal(value) => check_expr(value, enums, span, out),
        ast::MatchPattern::Variant {
            enum_name,
            variant,
            bindings,
        } if !bindings.is_empty() => {
            enums.check_payload(enum_name, variant, bindings.len(), span, true, out)
        }
        ast::MatchPattern::QualifiedVariant {
            module, enum_name, ..
        } => qualified_not_found(module, enum_name, span, out),
        ast::MatchPattern::Tuple(items) => {
            for item in items {
                check_pattern(item, enums, span, out);
            }
        }
        _ => {}
    }
}

/// Only casts carry a written type inside an expression.
fn check_expr(expr: &ast::Expr, enums: &Enums, span: Span, out: &mut Vec<Diagnostic>) {
    use ast::Expr;
    match expr {
        Expr::Cast { expr, target } => {
            check_type(target, span, out);
            check_expr(expr, enums, span, out);
        }
        Expr::Call { callee, args, .. } => {
            check_expr(callee, enums, span, out);
            for arg in args {
                check_expr(arg, enums, span, out);
            }
        }
        Expr::EnumConstruct {
            enum_name,
            variant,
            args,
            span: own,
        } => {
            enums.check_payload(enum_name, variant, args.len(), *own, false, out);
            for arg in args {
                check_expr(arg, enums, span, out);
            }
        }
        // Graph name resolution replaces this form; one left names no loaded module.
        Expr::QualifiedEnumConstruct {
            module,
            enum_name,
            span: own,
            ..
        } => qualified_not_found(module, enum_name, *own, out),
        Expr::QualifiedCall { args, .. }
        | Expr::MethodCall { args, .. }
        | Expr::Spawn { args, .. }
        | Expr::ArrayLiteral { elements: args, .. } => {
            for arg in args {
                check_expr(arg, enums, span, out);
            }
        }
        Expr::Binary { left, right, .. }
        | Expr::Range {
            start: left,
            end: right,
            ..
        } => {
            check_expr(left, enums, span, out);
            check_expr(right, enums, span, out);
        }
        Expr::ArrayFill { value, len, .. } => {
            check_expr(value, enums, span, out);
            check_expr(len, enums, span, out);
        }
        Expr::Index { base, index } => {
            check_expr(base, enums, span, out);
            check_expr(index, enums, span, out);
        }
        Expr::Unary { operand: inner, .. }
        | Expr::Try { value: inner, .. }
        | Expr::TryTyped { value: inner, .. }
        | Expr::Ok { value: inner }
        | Expr::Err { value: inner }
        | Expr::Some { value: inner }
        | Expr::FieldAccess { base: inner, .. }
        | Expr::ChannelCreate { capacity: inner }
        | Expr::Send { value: inner, .. }
        | Expr::TrySend { value: inner, .. }
        | Expr::Sleep { duration_ms: inner }
        | Expr::TimeoutRecv {
            timeout_ms: inner, ..
        }
        | Expr::Grouped(inner) => check_expr(inner, enums, span, out),
        Expr::Integer(_)
        | Expr::TypedInteger { .. }
        | Expr::Float { .. }
        | Expr::Boolean(_)
        | Expr::StringLiteral(_)
        | Expr::Variable(_)
        | Expr::AddressOfLiteral(_)
        | Expr::None
        | Expr::EnumVariant { .. }
        | Expr::Recv { .. }
        | Expr::Join { .. }
        | Expr::TryRecv { .. }
        | Expr::Yield => {}
    }
}

/// The position of a statement. An `if` has none of its own: `semantic_gate`
/// reads a condition at its statement's position as a lowered `match` arm.
pub(in crate::hir) fn ast_stmt_span(stmt: &ast::Stmt) -> Span {
    use ast::Stmt;
    match stmt {
        Stmt::If { .. } => Span::unknown(),
        Stmt::Function { span, .. }
        | Stmt::TestFunction { span, .. }
        | Stmt::GenericFunction { span, .. }
        | Stmt::GenericEnumDecl { span, .. }
        | Stmt::StructDecl { span, .. }
        | Stmt::GenericStructDecl { span, .. }
        | Stmt::ExternBlock { span, .. }
        | Stmt::Actor { span, .. }
        | Stmt::Let { span, .. }
        | Stmt::Const { span, .. }
        | Stmt::Assign { span, .. }
        | Stmt::CompoundAssign { span, .. }
        | Stmt::Return { span, .. }
        | Stmt::Print { span, .. }
        | Stmt::Break { span }
        | Stmt::Continue { span }
        | Stmt::Use { span, .. }
        | Stmt::HardwareDecl { span, .. }
        | Stmt::HardwareZone { span, .. }
        | Stmt::ExprStmt { span, .. }
        | Stmt::While { span, .. }
        | Stmt::Loop { span, .. }
        | Stmt::For { span, .. }
        | Stmt::Block { span, .. }
        | Stmt::EnumDecl { span, .. }
        | Stmt::UnsafeBlock { span, .. }
        | Stmt::Match { span, .. }
        | Stmt::IndexAssign { span, .. }
        | Stmt::Service { span, .. } => *span,
    }
}

pub(in crate::hir) fn lower_spanned_stmt(stmt: ast::Stmt) -> Spanned<StmtAst> {
    let span = ast_stmt_span(&stmt);
    Spanned {
        node: lower_stmt_ast(stmt),
        span,
    }
}
pub(in crate::hir) fn lower_stmt_ast(stmt: ast::Stmt) -> StmtAst {
    use ast::Stmt;
    match stmt {
        Stmt::Const { .. } => unreachable!("top-level const declarations are items"),
        Stmt::Let {
            name,
            declared_type,
            value,
            initializer_span,
            ..
        } => StmtAst::Let {
            name,
            ty: declared_type.map(lower_type_ast),
            value: Some(lower_expr_ast(value)),
            initializer_span,
        },
        Stmt::Print { value, span } => StmtAst::Expr(ExprAst::Call {
            callee: Box::new(ExprAst::Variable("print".to_string())),
            args: vec![lower_expr_ast(value)],
            span,
            arg_spans: vec![span],
        }),
        Stmt::Return { value, .. } => StmtAst::Return(Some(lower_expr_ast(value))),
        Stmt::ExprStmt { value, .. } => StmtAst::Expr(lower_expr_ast(value)),
        Stmt::Assign {
            target,
            value,
            target_span,
            value_span,
            ..
        } => StmtAst::Assign {
            target: lower_expr_ast(target),
            value: lower_expr_ast(value),
            target_span,
            value_span,
        },
        Stmt::CompoundAssign {
            target,
            op,
            value,
            target_span,
            value_span,
            ..
        } => StmtAst::CompoundAssign {
            target: lower_expr_ast(target),
            op: lower_binary_op(op),
            value: lower_expr_ast(value),
            target_span,
            value_span,
        },
        Stmt::If {
            condition,
            condition_span,
            then_branch,
            else_branch,
        } => StmtAst::If {
            condition: lower_expr_ast(condition),
            condition_span,
            control_origin: HirControlOrigin::Plain,
            then_branch: BlockAst {
                statements: then_branch.into_iter().map(lower_spanned_stmt).collect(),
            },
            else_branch: Some(BlockAst {
                statements: else_branch.into_iter().map(lower_spanned_stmt).collect(),
            }),
        },
        Stmt::While {
            condition, body, ..
        } => StmtAst::While {
            condition: lower_expr_ast(condition),
            condition_span: Span::unknown(),
            body: BlockAst {
                statements: body.into_iter().map(lower_spanned_stmt).collect(),
            },
        },
        Stmt::Loop { body, .. } => StmtAst::Loop {
            body: BlockAst {
                statements: body.into_iter().map(lower_spanned_stmt).collect(),
            },
        },
        Stmt::Break { .. } => StmtAst::Break,
        Stmt::Continue { .. } => StmtAst::Continue,
        Stmt::UnsafeBlock { body, .. } => StmtAst::UnsafeBlock(BlockAst {
            statements: body.into_iter().map(lower_spanned_stmt).collect(),
        }),
        // hardware zone preserved; codegen emits its memory ops as
        // volatile MMIO (see emit_hardware_zone). Body is lowered like a block.
        Stmt::HardwareZone { body, .. } => StmtAst::HardwareZone(BlockAst {
            statements: body.into_iter().map(lower_spanned_stmt).collect(),
        }),
        // hardware register decl binds `name` to a fixed
        // MMIO address; codegen resolves it via inttoptr (not an alloca).
        Stmt::HardwareDecl {
            name, ty, address, ..
        } => StmtAst::HardwareDecl {
            name,
            ty: Some(lower_type_ast(ty)),
            address: match address {
                ast::Expr::AddressOfLiteral(v) => v,
                _ => unlowered_form("non-literal hardware address"),
            },
        },
        Stmt::Use { .. }
        | Stmt::Function { .. }
        | Stmt::TestFunction { .. }
        | Stmt::StructDecl { .. }
        | Stmt::GenericStructDecl { .. }
        | Stmt::EnumDecl { .. }
        | Stmt::GenericFunction { .. }
        | Stmt::GenericEnumDecl { .. }
        | Stmt::ExternBlock { .. }
        | Stmt::Actor { .. }
        | Stmt::Service { .. } => unlowered_form("item in statement position"),
        Stmt::Match { value, arms, .. } => lower_match(value, arms),
        Stmt::For {
            variable,
            iterable:
                ast::Expr::Range {
                    start,
                    end,
                    inclusive,
                },
            body,
            ..
        } => StmtAst::For {
            variable,
            start: lower_expr_ast(*start),
            end: lower_expr_ast(*end),
            inclusive,
            body: BlockAst {
                statements: body.into_iter().map(lower_spanned_stmt).collect(),
            },
        },
        // The parser builds none of these.
        Stmt::For { .. } | Stmt::Block { .. } | Stmt::IndexAssign { .. } => {
            unlowered_form("unparsed statement form")
        }
    }
}
