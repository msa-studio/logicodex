#![allow(dead_code)]

// =========================================================================
// HIR and lowering contracts.
//
// Active module: the HIR types and AST->HIR lowering used by the single engine.
// (continued)
// parser, semantic analyzer, or LLVM codegen path until the roadmap activates
// HIR lowering for the executable subset.
// =========================================================================

use crate::abi::SafetyContext;
use crate::ast;
use crate::span::{Diagnostic, DiagnosticCode, Severity, Span, Spanned};
use crate::types::{
    CallableId, Mutability, PrimitiveType, TypeId, TypeKind, TypeRef, TypeRegistry,
};
use std::collections::HashMap;

mod builtins;
mod context;
mod model;
mod symbols;

pub(crate) use builtins::IO_RESULT_INSTANCE;
pub use builtins::MATCH_PAYLOAD_PREFIX;
pub use context::LoweringContext;
pub use model::{
    AttributeAst, BinaryOpAst, BlockAst, EnumDeclAst, EnumPayloadAst, EnumVariantAst, ExprAst,
    ExternBlockAst, ExternFnAst, FieldAst, FunctionAst, HirBlock, HirCallableKind,
    HirCallableSignature, HirCallableValueUse, HirControlOrigin, HirEnumDecl, HirEnumVariant,
    HirExpr, HirExprKind, HirExternFunction, HirField, HirFunction, HirItem, HirModule, HirParam,
    HirStmt, HirStructDecl, HirTestRecord, ItemAst, LiteralAst, LoweredModule, ModuleAst, ParamAst,
    StmtAst, StructDeclAst, TestSelection, TypeAst, UnaryOpAst, VisibilityAst,
};
pub use symbols::{LocalId, SymbolId, SymbolTable};

use builtins::*;
use model::TEST_CALLABLE_PREFIX;

impl<'a> LoweringContext<'a> {
    fn lower_statement(&mut self, stmt: Spanned<StmtAst>) -> Option<Spanned<HirStmt>> {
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

                let mut value = value.map(|expr| self.lower_expr(expr, initializer_span));
                let declared = ty.map(|ty| self.lower_type(ty));
                if let (Some(declared), Some(value)) = (declared, value.as_mut()) {
                    retype_to_expected(self.types, value, declared.id);
                }
                let ty = declared
                    .or_else(|| value.as_ref().map(|expr| expr.ty))
                    .unwrap_or_else(|| unknown_ref(self.types));
                let local = self.symbols.define_local(name, ty);
                HirStmt::Let { local, ty, value }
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
            StmtAst::While { condition, body } => HirStmt::While {
                condition: self.lower_expr(condition, span),
                body: self.lower_block(body),
            },
            StmtAst::Loop { body } => HirStmt::Loop {
                body: self.lower_block(body),
            },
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

    fn lower_block(&mut self, block: BlockAst) -> HirBlock {
        self.symbols.enter_scope();
        let statements = block
            .statements
            .into_iter()
            .filter_map(|stmt| self.lower_statement(stmt))
            .collect();
        self.symbols.exit_scope();
        HirBlock { statements }
    }

    fn lower_expr(&mut self, expr: ExprAst, span: Span) -> HirExpr {
        match expr {
            ExprAst::Literal(literal) => HirExpr {
                ty: literal_type(self.types, &literal),
                kind: HirExprKind::Literal(literal),
                span,
            },
            ExprAst::Variable(name) => {
                if let Some((local, ty)) = self.symbols.lookup_local(&name) {
                    HirExpr {
                        kind: HirExprKind::Local(local),
                        ty,
                        span,
                    }
                } else if let Some(symbol) = self.symbols.lookup_symbol(&name) {
                    HirExpr {
                        kind: HirExprKind::Global(symbol),
                        ty: unknown_ref(self.types),
                        span,
                    }
                } else {
                    self.push_lowering_diagnostic(
                        DiagnosticCode::UnknownName,
                        span,
                        "hir.name_not_found",
                        &[("name", name.to_string())],
                    );
                    HirExpr {
                        kind: HirExprKind::Global(SymbolId(u32::MAX)),
                        ty: unknown_ref(self.types),
                        span,
                    }
                }
            }
            ExprAst::Binary { left, op, right } => {
                let mut left = self.lower_expr(*left, span);
                let mut right = self.lower_expr(*right, span);
                retype_lpe_operand(self.types, &mut left, &mut right);
                let ty = binary_type(self.types, op, left.ty, right.ty);
                HirExpr {
                    kind: HirExprKind::Binary {
                        left: Box::new(left),
                        op,
                        right: Box::new(right),
                    },
                    ty,
                    span,
                }
            }
            ExprAst::Unary { op, expr } => {
                let lowered = self.lower_expr(*expr, span);
                let ty = match op {
                    UnaryOpAst::LogicalNot => bool_ref(self.types),
                    UnaryOpAst::AddressOf => {
                        let ptr_kind = TypeKind::Pointer {
                            pointee: lowered.ty.id,
                            mutability: Mutability::Immutable,
                        };
                        TypeRef {
                            id: self.types.intern(ptr_kind),
                        }
                    }
                    UnaryOpAst::Deref | UnaryOpAst::Negate => lowered.ty,
                };
                HirExpr {
                    kind: HirExprKind::Unary {
                        op,
                        expr: Box::new(lowered),
                    },
                    ty,
                    span,
                }
            }
            ExprAst::Call {
                callee,
                args,
                span: call_span,
                arg_spans,
            } => {
                let raw_args = args.clone();
                let mut lowered_args: Vec<_> = args
                    .into_iter()
                    .enumerate()
                    .map(|(index, arg)| {
                        self.lower_expr(arg, arg_spans.get(index).copied().unwrap_or(call_span))
                    })
                    .collect();
                let callee_id = match *callee {
                    ExprAst::Variable(name) => {
                        self.resolve_unqualified_callable(&name).unwrap_or_else(|| {
                            self.push_lowering_diagnostic(
                                DiagnosticCode::UnknownFunction,
                                call_span,
                                "hir.function_not_found",
                                &[("name", name.to_string())],
                            );
                            CallableId(u32::MAX)
                        })
                    }
                    other => {
                        let _ = self.lower_expr(other, call_span);
                        self.push_lowering_error(call_span, "hir.dynamic_callee_unsupported", &[]);
                        CallableId(u32::MAX)
                    }
                };
                self.check_call_argument_enum_qualifiers(callee_id, &raw_args, call_span);
                self.retype_call_arguments(callee_id, &mut lowered_args);
                HirExpr {
                    kind: HirExprKind::Call {
                        callee: callee_id,
                        args: lowered_args,
                    },
                    ty: self
                        .symbols
                        .callable_return(callee_id)
                        .map(|id| TypeRef { id })
                        .unwrap_or_else(|| unknown_ref(self.types)),
                    span: call_span,
                }
            }
            ExprAst::QualifiedCall {
                module,
                function,
                args,
            } => {
                let raw_args = args.clone();
                let mut lowered_args: Vec<_> = args
                    .into_iter()
                    .map(|arg| self.lower_expr(arg, span))
                    .collect();
                // The module is explicit data on the node, not inferred from a
                // bare name, so resolution mangles directly and looks the
                // mangled name up -- it does not go through
                // resolve_unqualified_callable, which is for the contextual
                // same-module case plain Call uses.
                let mangled = crate::module_loader::mangle_symbol(&module, &function);
                let callee_id = self.symbols.lookup_callable(&mangled).unwrap_or_else(|| {
                    self.push_lowering_diagnostic(
                        DiagnosticCode::UnknownFunction,
                        span,
                        "hir.qualified_function_not_found",
                        &[
                            ("module", module.to_string()),
                            ("function", function.to_string()),
                        ],
                    );
                    CallableId(u32::MAX)
                });
                // Visibility: a qualified cross-module call may target only a
                // `public` function. The symbol resolved (mangling makes every
                // module function findable), but privacy is enforced here: a
                // non-public target is denied with a clear bilingual error
                // rather than silently allowed.
                if callee_id != CallableId(u32::MAX) && !self.symbols.is_public_callable(&mangled) {
                    self.push_lowering_error(
                        span,
                        "hir.qualified_function_private",
                        &[
                            ("module", module.to_string()),
                            ("function", function.to_string()),
                        ],
                    );
                }
                self.check_call_argument_enum_qualifiers(callee_id, &raw_args, span);
                self.retype_call_arguments(callee_id, &mut lowered_args);
                HirExpr {
                    kind: HirExprKind::Call {
                        callee: callee_id,
                        args: lowered_args,
                    },
                    ty: self
                        .symbols
                        .callable_return(callee_id)
                        .map(|id| TypeRef { id })
                        .unwrap_or_else(|| unknown_ref(self.types)),
                    span,
                }
            }
            ExprAst::Index { base, index } => {
                let base = self.lower_expr(*base, span);
                let index = self.lower_expr(*index, span);
                let element_ty = match self.types.resolve(base.ty.id) {
                    TypeKind::Array { element, .. } => TypeRef { id: *element },
                    _ => i64_ref(self.types),
                };
                HirExpr {
                    kind: HirExprKind::Index {
                        base: Box::new(base),
                        index: Box::new(index),
                    },
                    ty: element_ty,
                    span,
                }
            }
            ExprAst::ArrayLiteral {
                elements,
                element_spans,
            } => {
                let mut lowered: Vec<HirExpr> = elements
                    .into_iter()
                    .enumerate()
                    .map(|(index, element)| {
                        self.lower_expr(element, element_spans.get(index).copied().unwrap_or(span))
                    })
                    .collect();
                let len = lowered.len();
                // Rule A: a literal-polymorphic element takes the type of the
                // others, so a leading one defers to the first non-literal
                // integer element (the selection `semantic_gate` makes).
                let element_id = match lowered.first() {
                    Some(first) if is_lpe(self.types, first) => {
                        lowered
                            .iter()
                            .find(|e| !is_lpe(self.types, e) && is_integer_ty(self.types, e.ty.id))
                            .unwrap_or(first)
                            .ty
                            .id
                    }
                    Some(first) => first.ty.id,
                    None => self.types.primitive(PrimitiveType::I64),
                };
                for element in lowered.iter_mut() {
                    retype_to_expected(self.types, element, element_id);
                }
                let array_id = self.types.intern(TypeKind::Array {
                    element: element_id,
                    len,
                });
                HirExpr {
                    kind: HirExprKind::ArrayLiteral { elements: lowered },
                    ty: TypeRef { id: array_id },
                    span,
                }
            }
            ExprAst::EnumVariant { enum_name, variant } => {
                let tag = self.types.enum_variant_tag(&enum_name, &variant);

                let tag = match tag {
                    Some(tag) => tag,
                    None => {
                        self.push_lowering_diagnostic(
                            DiagnosticCode::UnknownEnumVariant,
                            span,
                            "hir.enum_variant_not_found",
                            &[
                                ("enum_name", enum_name.to_string()),
                                ("variant", variant.to_string()),
                            ],
                        );
                        0
                    }
                };

                let i64_id = self.types.primitive(PrimitiveType::I64);
                HirExpr {
                    kind: HirExprKind::Literal(LiteralAst::Integer(tag)),
                    ty: TypeRef { id: i64_id },
                    span,
                }
            }
            ExprAst::ResultOk { value } => {
                let value = self.lower_expr(*value, span);
                HirExpr {
                    kind: HirExprKind::ResultOk {
                        value: Box::new(value),
                    },
                    ty: i64_ref(self.types),
                    span,
                }
            }
            ExprAst::ResultErr { value } => {
                let value = self.lower_expr(*value, span);
                HirExpr {
                    kind: HirExprKind::ResultErr {
                        value: Box::new(value),
                    },
                    ty: i64_ref(self.types),
                    span,
                }
            }
            ExprAst::OptionSome { value } => {
                let value = self.lower_expr(*value, span);
                HirExpr {
                    kind: HirExprKind::OptionSome {
                        value: Box::new(value),
                    },
                    ty: i64_ref(self.types),
                    span,
                }
            }
            ExprAst::OptionNone => HirExpr {
                kind: HirExprKind::OptionNone,
                ty: i64_ref(self.types),
                span,
            },
            ExprAst::Field { base, field } => {
                let base = self.lower_expr(*base, span);
                let struct_layout_id = match self.types.resolve(base.ty.id) {
                    TypeKind::Struct(lid) => Some(*lid),
                    _ => None,
                };
                let (field_index, field_ty) = if let Some(lid) = struct_layout_id {
                    match self.types.get_struct_layout(lid) {
                        Some(layout) => match layout.fields.iter().position(|f| f.name == field) {
                            Some(idx) => (
                                idx,
                                TypeRef {
                                    id: layout.fields[idx].ty,
                                },
                            ),
                            None => (0usize, unknown_ref(self.types)),
                        },
                        None => (0usize, unknown_ref(self.types)),
                    }
                } else {
                    (0usize, unknown_ref(self.types))
                };
                HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(base),
                        field_index,
                        field_name: field,
                    },
                    ty: field_ty,
                    span,
                }
            }
            ExprAst::Cast { expr, target } => {
                let lowered = self.lower_expr(*expr, span);
                let target = self.lower_type(target);
                HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(lowered),
                        target,
                    },
                    ty: target,
                    span,
                }
            }
            // ─── Threading (A3) — lowered to HIR ───
            ExprAst::Spawn { actor_name, args } => {
                // Copy the exact CallableId the pre-pass assigned to the actor's
                // lowered function `__actor_<name>`; never allocate one here.
                let actor_symbol = format!("__actor_{actor_name}");
                let actor_callable = self
                    .resolve_unqualified_callable(&actor_symbol)
                    .unwrap_or_else(|| {
                        self.push_lowering_diagnostic(
                            DiagnosticCode::UnknownFunction,
                            span,
                            "hir.actor_not_defined",
                            &[("actor_name", actor_name.to_string())],
                        );
                        CallableId(u32::MAX)
                    });
                let lowered_args: Vec<_> = args
                    .into_iter()
                    .map(|arg| self.lower_expr(arg, span))
                    .collect();
                HirExpr {
                    kind: HirExprKind::Spawn {
                        actor_name,
                        actor_callable,
                        args: lowered_args,
                    },
                    ty: unit_ref(self.types),
                    span,
                }
            }
            ExprAst::Join { actor_name } => HirExpr {
                kind: HirExprKind::Join { actor_name },
                ty: unit_ref(self.types),
                span,
            },
            ExprAst::ChannelCreate { capacity } => {
                let lowered = self.lower_expr(*capacity, span);
                HirExpr {
                    kind: HirExprKind::ChannelCreate {
                        capacity: Box::new(lowered),
                    },
                    // Channel::baru returns an i64 handle.
                    ty: i64_ref(self.types),
                    span,
                }
            }
            ExprAst::ChannelSend {
                channel_name,
                value,
            } => {
                // Resolve the channel variable to its handle (a Local), so the
                // HIR carries a value/handle, not a name. ABI-1 by-handle.
                let channel = self.lower_channel_ref(&channel_name, span);
                let lowered = self.lower_expr(*value, span);
                HirExpr {
                    kind: HirExprKind::ChannelSend {
                        channel: Box::new(channel),
                        value: Box::new(lowered),
                    },
                    ty: unit_ref(self.types),
                    span,
                }
            }
            ExprAst::ChannelRecv { channel_name } => HirExpr {
                kind: HirExprKind::ChannelRecv {
                    channel: Box::new(self.lower_channel_ref(&channel_name, span)),
                },
                // ABI-1 channels currently carry i64 payloads.
                ty: i64_ref(self.types),
                span,
            },
            // ─── Phase 3: Backpressure + Scheduler (A4) ───
            ExprAst::ChannelTrySend {
                channel_name,
                value,
            } => {
                let lowered = self.lower_expr(*value, span);
                HirExpr {
                    kind: HirExprKind::ChannelTrySend {
                        channel_name,
                        value: Box::new(lowered),
                    },
                    ty: bool_ref(self.types),
                    span,
                }
            }
            ExprAst::ChannelTryRecv { channel_name } => HirExpr {
                kind: HirExprKind::ChannelTryRecv { channel_name },
                ty: i64_ref(self.types), // Option<T> represented as i64 (0=None, else=Some)
                span,
            },
        }
    }

    fn push_lowering_diagnostic(
        &mut self,
        code: DiagnosticCode,
        span: Span,
        id: &'static str,
        fields: &[(&'static str, String)],
    ) {
        self.diagnostics
            .push(catalog_diagnostic(code, span, id, fields));
    }

    fn push_lowering_error(
        &mut self,
        span: Span,
        id: &'static str,
        fields: &[(&'static str, String)],
    ) {
        self.push_lowering_diagnostic(DiagnosticCode::ParserUnsupportedFeature, span, id, fields);
    }
}

fn literal_type(registry: &TypeRegistry, literal: &LiteralAst) -> TypeRef {
    match literal {
        LiteralAst::Integer(_) => TypeRef {
            id: registry.primitive(PrimitiveType::I64),
        },
        LiteralAst::TypedInteger { ty, .. } | LiteralAst::Float { ty, .. } => TypeRef {
            id: registry.primitive(*ty),
        },
        LiteralAst::Boolean(_) => bool_ref(registry),
        LiteralAst::String(_) => TypeRef {
            id: registry.primitive(PrimitiveType::String),
        },
        LiteralAst::Unit => unit_ref(registry),
    }
}

fn binary_type(registry: &TypeRegistry, op: BinaryOpAst, left: TypeRef, right: TypeRef) -> TypeRef {
    match op {
        BinaryOpAst::Eq
        | BinaryOpAst::NotEq
        | BinaryOpAst::Lt
        | BinaryOpAst::Lte
        | BinaryOpAst::Gt
        | BinaryOpAst::Gte
        | BinaryOpAst::LogicalAnd
        | BinaryOpAst::LogicalOr => bool_ref(registry),
        _ if left == right => left,
        _ => right,
    }
}

fn is_integer_ty(registry: &TypeRegistry, id: TypeId) -> bool {
    matches!(
        registry.resolve(id),
        TypeKind::Primitive(
            PrimitiveType::I8
                | PrimitiveType::I16
                | PrimitiveType::I32
                | PrimitiveType::I64
                | PrimitiveType::U8
                | PrimitiveType::U16
                | PrimitiveType::U32
                | PrimitiveType::U64
        )
    )
}

/// Literal-polymorphic expression (A26b3-1 Q26B3-1): an unsuffixed integer
/// literal, a negation of one, or an integer arithmetic/bitwise/shift operator
/// over two of them. Mirrors the gate's `is_literal_polymorphic`.
fn is_lpe(registry: &TypeRegistry, expr: &HirExpr) -> bool {
    match &expr.kind {
        HirExprKind::Literal(LiteralAst::Integer(_)) => is_integer_ty(registry, expr.ty.id),
        HirExprKind::Unary {
            op: UnaryOpAst::Negate,
            expr: inner,
        } => is_lpe(registry, inner),
        HirExprKind::Binary { left, op, right } => {
            is_lpe_arithmetic_op(*op) && is_lpe(registry, left) && is_lpe(registry, right)
        }
        _ => false,
    }
}

fn is_lpe_arithmetic_op(op: BinaryOpAst) -> bool {
    matches!(
        op,
        BinaryOpAst::Add
            | BinaryOpAst::Sub
            | BinaryOpAst::Mul
            | BinaryOpAst::Div
            | BinaryOpAst::Mod
            | BinaryOpAst::BitAnd
            | BinaryOpAst::BitOr
            | BinaryOpAst::BitXor
            | BinaryOpAst::ShiftLeft
            | BinaryOpAst::ShiftRight
    )
}

/// Give every node of an LPE subtree the integer type `id` (A26b3-2).
fn retype_lpe(expr: &mut HirExpr, id: TypeId) {
    expr.ty = TypeRef { id };
    match &mut expr.kind {
        HirExprKind::Unary { expr: inner, .. } => retype_lpe(inner, id),
        HirExprKind::Binary { left, right, .. } => {
            retype_lpe(left, id);
            retype_lpe(right, id);
        }
        _ => {}
    }
}

/// Rule A item 2: an LPE operand opposite a non-LPE integer operand takes that
/// operand's type, so the binary expression is typed the same either way round.
fn retype_lpe_operand(registry: &TypeRegistry, left: &mut HirExpr, right: &mut HirExpr) {
    match (is_lpe(registry, left), is_lpe(registry, right)) {
        (true, false) if is_integer_ty(registry, right.ty.id) => retype_lpe(left, right.ty.id),
        (false, true) if is_integer_ty(registry, left.ty.id) => retype_lpe(right, left.ty.id),
        _ => {}
    }
}

/// Rule A item 1: an LPE flowing into a place of integer type takes that type.
/// Array elements and `Some`/`Ok`/`Err` payloads are reached through the
/// expected aggregate type.
fn retype_to_expected(registry: &TypeRegistry, expr: &mut HirExpr, expected: TypeId) {
    if registry.get(expected).is_none() {
        return;
    }
    if is_integer_ty(registry, expected) {
        if is_lpe(registry, expr) {
            retype_lpe(expr, expected);
        }
        return;
    }
    match (&mut expr.kind, registry.resolve(expected)) {
        (HirExprKind::ArrayLiteral { elements }, TypeKind::Array { element, len })
            if elements.len() == *len =>
        {
            let element = *element;
            for item in elements.iter_mut() {
                retype_to_expected(registry, item, element);
            }
            if elements.iter().all(|item| item.ty.id == element) {
                expr.ty = TypeRef { id: expected };
            }
        }
        (HirExprKind::OptionSome { value }, TypeKind::Option { some }) => {
            let some = *some;
            retype_to_expected(registry, value, some);
            if value.ty.id == some {
                expr.ty = TypeRef { id: expected };
            }
        }
        (HirExprKind::ResultOk { value }, TypeKind::Result { ok, .. }) => {
            let ok = *ok;
            retype_to_expected(registry, value, ok);
            if value.ty.id == ok {
                expr.ty = TypeRef { id: expected };
            }
        }
        (HirExprKind::ResultErr { value }, TypeKind::Result { err, .. }) => {
            let err = *err;
            retype_to_expected(registry, value, err);
            if value.ty.id == err {
                expr.ty = TypeRef { id: expected };
            }
        }
        _ => {}
    }
}

/// `return` values flow into the function's declared return type.
fn retype_block_returns(registry: &TypeRegistry, block: &mut HirBlock, expected: TypeId) {
    for stmt in &mut block.statements {
        match &mut stmt.node {
            HirStmt::Return(Some(value)) => retype_to_expected(registry, value, expected),
            HirStmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                retype_block_returns(registry, then_branch, expected);
                if let Some(else_branch) = else_branch {
                    retype_block_returns(registry, else_branch, expected);
                }
            }
            HirStmt::While { body, .. } | HirStmt::Loop { body } => {
                retype_block_returns(registry, body, expected);
            }
            HirStmt::UnsafeBlock(body) | HirStmt::HardwareZone(body) => {
                retype_block_returns(registry, body, expected);
            }
            _ => {}
        }
    }
}

fn bool_ref(registry: &TypeRegistry) -> TypeRef {
    TypeRef {
        id: registry.primitive(PrimitiveType::Bool),
    }
}
fn unit_ref(registry: &TypeRegistry) -> TypeRef {
    TypeRef {
        id: registry.primitive(PrimitiveType::Unit),
    }
}
fn i64_ref(registry: &TypeRegistry) -> TypeRef {
    TypeRef {
        id: registry.primitive(PrimitiveType::I64),
    }
}
fn unknown_ref(registry: &TypeRegistry) -> TypeRef {
    TypeRef {
        id: registry.unknown(),
    }
}

// AST -> HIR conversion helpers

/// A26b4-1: Stage B channels carry `I64` messages only (the runtime ABI is
/// `int64`). `lower_type_ast` erases `Msg`, so annotations are checked here,
/// on the AST, before erasure: `let` annotations and function/actor parameters.
fn channel_message_type_diagnostics(stmts: &[ast::Stmt]) -> Vec<Diagnostic> {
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
            | Stmt::Loop { body }
            | Stmt::For { body, .. }
            | Stmt::UnsafeBlock { body }
            | Stmt::HardwareZone { body } => {
                collect_channel_message_diagnostics(body, enclosing, out)
            }
            Stmt::Block(body) => collect_channel_message_diagnostics(body, enclosing, out),
            Stmt::Match { arms, .. } => {
                for arm in arms {
                    collect_channel_message_diagnostics(&arm.body, enclosing, out);
                }
            }
            _ => {}
        }
    }
}

/// Lower a `MATCH value { pat => body, ... }` into a nested if/else chain.
///
/// Integer/enum patterns become equality tests. Result patterns are lowered
/// through the transitional scalar ABI:
///
/// - `Ok(v)`  = `(payload << 1) | 1`
/// - `Err(e)` = `(payload << 1)`
///
/// Match destructuring uses `(value & 1)` as the branch tag and `(value >> 1)`
/// as the payload binding. This is not the final ADT layout; it is a compiler
/// foundation step that preserves Ok/Err meaning instead of silently dropping
/// arms.
fn lower_match_to_if(value: ast::Expr, arms: Vec<ast::MatchArm>) -> StmtAst {
    fn int_lit(value: i64) -> ExprAst {
        ExprAst::Literal(LiteralAst::Integer(value))
    }

    fn bin(left: ExprAst, op: BinaryOpAst, right: ExprAst) -> ExprAst {
        ExprAst::Binary {
            left: Box::new(left),
            op,
            right: Box::new(right),
        }
    }

    fn eq(left: ExprAst, right: ExprAst) -> ExprAst {
        bin(left, BinaryOpAst::Eq, right)
    }

    fn result_abi_value(value: ExprAst) -> ExprAst {
        ExprAst::Cast {
            expr: Box::new(value),
            target: TypeAst::Named("i64".to_string()),
        }
    }

    fn result_tag(value: ExprAst) -> ExprAst {
        bin(result_abi_value(value), BinaryOpAst::BitAnd, int_lit(1))
    }

    fn result_payload(value: ExprAst) -> ExprAst {
        bin(result_abi_value(value), BinaryOpAst::ShiftRight, int_lit(1))
    }

    fn mk_body_block(body: Vec<ast::Stmt>) -> BlockAst {
        BlockAst {
            statements: body.into_iter().map(lower_spanned_stmt).collect(),
        }
    }

    fn option_abi_value(value: ExprAst) -> ExprAst {
        ExprAst::Cast {
            expr: Box::new(value),
            target: TypeAst::Named("i64".to_string()),
        }
    }

    fn option_tag(value: ExprAst) -> ExprAst {
        bin(option_abi_value(value), BinaryOpAst::BitAnd, int_lit(1))
    }

    fn option_payload(value: ExprAst) -> ExprAst {
        bin(option_abi_value(value), BinaryOpAst::ShiftRight, int_lit(1))
    }

    fn mk_bound_block(binding: String, payload: ExprAst, body: Vec<ast::Stmt>) -> BlockAst {
        let mut statements = Vec::with_capacity(body.len() + 1);
        statements.push(Spanned {
            node: StmtAst::Let {
                name: binding,
                ty: Some(TypeAst::Named("i64".to_string())),
                value: Some(payload),
                initializer_span: Span::unknown(),
            },
            span: Span::unknown(),
        });
        statements.extend(body.into_iter().map(|s| Spanned {
            node: lower_stmt_ast(s),
            span: Span::unknown(),
        }));
        BlockAst { statements }
    }

    let value_ast = lower_expr_ast(value);
    let mut else_branch: Option<BlockAst> = None;
    let mut conditional: Vec<(ExprAst, BlockAst)> = Vec::new();
    let mut has_wildcard = false;
    let mut has_ok = false;
    let mut has_err = false;
    let mut has_some = false;
    let mut has_none = false;

    for arm in arms {
        match arm.pattern {
            ast::MatchPattern::Wildcard => {
                has_wildcard = true;
                else_branch = Some(mk_body_block(arm.body));
            }
            ast::MatchPattern::Ok { binding } => {
                has_ok = true;
                let condition = eq(result_tag(value_ast.clone()), int_lit(1));
                let body = mk_bound_block(binding, result_payload(value_ast.clone()), arm.body);
                conditional.push((condition, body));
            }
            ast::MatchPattern::Err { binding } => {
                has_err = true;
                let condition = eq(result_tag(value_ast.clone()), int_lit(0));
                let body = mk_bound_block(binding, result_payload(value_ast.clone()), arm.body);
                conditional.push((condition, body));
            }
            ast::MatchPattern::Some { binding } => {
                has_some = true;
                let condition = eq(option_tag(value_ast.clone()), int_lit(1));
                let body = mk_bound_block(binding, option_payload(value_ast.clone()), arm.body);
                conditional.push((condition, body));
            }
            ast::MatchPattern::None => {
                has_none = true;
                let condition = eq(option_tag(value_ast.clone()), int_lit(0));
                conditional.push((condition, mk_body_block(arm.body)));
            }
            ast::MatchPattern::Identifier(name) => {
                let pat = ExprAst::EnumVariant {
                    enum_name: String::new(),
                    variant: name,
                };
                conditional.push((eq(value_ast.clone(), pat), mk_body_block(arm.body)));
            }
            ast::MatchPattern::Literal(expr) => {
                conditional.push((
                    eq(value_ast.clone(), lower_expr_ast(expr)),
                    mk_body_block(arm.body),
                ));
            }
            // A12-2.5: a payload-less `Enum::Variant` arm of a plain enum
            // (user enums and the built-in `IoError`) is an i64 tag test.
            ast::MatchPattern::Variant {
                enum_name,
                variant,
                binding: None,
            } => {
                let pat = ExprAst::EnumVariant { enum_name, variant };
                conditional.push((eq(value_ast.clone(), pat), mk_body_block(arm.body)));
            }
            ast::MatchPattern::Tuple(_) | ast::MatchPattern::Variant { .. } => {}
        }
    }

    let match_origin = if has_wildcard || (has_ok && has_err) || (has_some && has_none) {
        HirControlOrigin::LoweredExhaustiveMatch
    } else {
        HirControlOrigin::Plain
    };

    let mut acc: Option<BlockAst> = else_branch;
    for (condition, body) in conditional.into_iter().rev() {
        let if_stmt = StmtAst::If {
            condition,
            condition_span: Span::unknown(),
            then_branch: body,
            else_branch: acc.take(),
            control_origin: match_origin,
        };
        acc = Some(BlockAst {
            statements: vec![Spanned {
                node: if_stmt,
                span: Span::unknown(),
            }],
        });
    }

    match acc {
        Some(mut block) => {
            if block.statements.len() == 1 {
                block.statements.pop().unwrap().node
            } else {
                StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit))
            }
        }
        None => StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit)),
    }
}

fn ast_stmt_span(stmt: &ast::Stmt) -> Span {
    match stmt {
        ast::Stmt::Function { span, .. }
        | ast::Stmt::TestFunction { span, .. }
        | ast::Stmt::Let { span, .. }
        | ast::Stmt::Assign { span, .. }
        | ast::Stmt::Return { span, .. }
        | ast::Stmt::Print { span, .. }
        | ast::Stmt::Break { span }
        | ast::Stmt::Continue { span } => *span,
        _ => Span::unknown(),
    }
}

fn lower_spanned_stmt(stmt: ast::Stmt) -> Spanned<StmtAst> {
    let span = ast_stmt_span(&stmt);
    Spanned {
        node: lower_stmt_ast(stmt),
        span,
    }
}
fn lower_stmt_ast(stmt: ast::Stmt) -> StmtAst {
    use ast::Stmt;
    match stmt {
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
        Stmt::ExprStmt { value } => StmtAst::Expr(lower_expr_ast(value)),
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
        Stmt::While { condition, body } => StmtAst::While {
            condition: lower_expr_ast(condition),
            body: BlockAst {
                statements: body.into_iter().map(lower_spanned_stmt).collect(),
            },
        },
        Stmt::Loop { body } => StmtAst::Loop {
            body: BlockAst {
                statements: body.into_iter().map(lower_spanned_stmt).collect(),
            },
        },
        Stmt::Break { .. } => StmtAst::Break,
        Stmt::Continue { .. } => StmtAst::Continue,
        Stmt::UnsafeBlock { body } => StmtAst::UnsafeBlock(BlockAst {
            statements: body.into_iter().map(lower_spanned_stmt).collect(),
        }),
        // hardware zone preserved; codegen emits its memory ops as
        // volatile MMIO (see emit_hardware_zone). Body is lowered like a block.
        Stmt::HardwareZone { body } => StmtAst::HardwareZone(BlockAst {
            statements: body.into_iter().map(lower_spanned_stmt).collect(),
        }),
        // hardware register decl binds `name` to a fixed
        // MMIO address; codegen resolves it via inttoptr (not an alloca).
        Stmt::HardwareDecl { name, ty, address } => StmtAst::HardwareDecl {
            name,
            ty: Some(lower_type_ast(ty)),
            address: match address {
                ast::Expr::AddressOfLiteral(v) => v,
                _ => 0,
            },
        },
        Stmt::Use { .. } => {
            // Use imports are not yet HIR-lowered.
            StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit))
        }
        Stmt::Function { .. }
        | Stmt::TestFunction { .. }
        | Stmt::StructDecl { .. }
        | Stmt::EnumDecl { .. }
        | Stmt::GenericFunction { .. }
        | Stmt::GenericEnumDecl { .. }
        | Stmt::ExternBlock { .. } => {
            // These should have been extracted at the item level, not statements
            StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit))
        }
        Stmt::Match { value, arms } => lower_match_to_if(value, arms),
        _ => StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit)),
    }
}

fn lower_expr_ast(expr: ast::Expr) -> ExprAst {
    match expr {
        ast::Expr::Integer(v) => ExprAst::Literal(LiteralAst::Integer(v)),
        ast::Expr::TypedInteger { value, ty } => ExprAst::Literal(LiteralAst::TypedInteger {
            value,
            ty: match ty {
                ast::Type::I8 => PrimitiveType::I8,
                ast::Type::I16 => PrimitiveType::I16,
                ast::Type::I32 => PrimitiveType::I32,
                ast::Type::U8 => PrimitiveType::U8,
                ast::Type::U16 => PrimitiveType::U16,
                ast::Type::U32 => PrimitiveType::U32,
                ast::Type::U64 => PrimitiveType::U64,
                // The parser only builds suffixes for the eight integer widths.
                _ => PrimitiveType::I64,
            },
        }),
        ast::Expr::Float { bits, ty } => ExprAst::Literal(LiteralAst::Float {
            bits,
            ty: match ty {
                ast::Type::F32 => PrimitiveType::F32,
                _ => PrimitiveType::F64,
            },
        }),
        ast::Expr::Cast { expr, target } => ExprAst::Cast {
            expr: Box::new(lower_expr_ast(*expr)),
            target: lower_type_ast(target),
        },
        ast::Expr::Boolean(v) => ExprAst::Literal(LiteralAst::Boolean(v)),
        ast::Expr::StringLiteral(s) => ExprAst::Literal(LiteralAst::String(s)),
        ast::Expr::Variable(name) => ExprAst::Variable(name),
        ast::Expr::AddressOfLiteral(v) => ExprAst::Literal(LiteralAst::Integer(v)),
        ast::Expr::Call {
            callee,
            args,
            span,
            arg_spans,
        } => ExprAst::Call {
            callee: Box::new(lower_expr_ast(*callee)),
            args: args.into_iter().map(lower_expr_ast).collect(),
            span,
            arg_spans,
        },
        ast::Expr::QualifiedCall {
            module,
            function,
            args,
        } => ExprAst::QualifiedCall {
            module,
            function,
            args: args.into_iter().map(lower_expr_ast).collect(),
        },
        ast::Expr::Binary { left, op, right } => ExprAst::Binary {
            left: Box::new(lower_expr_ast(*left)),
            op: lower_binary_op(op),
            right: Box::new(lower_expr_ast(*right)),
        },
        ast::Expr::Index { base, index } => ExprAst::Index {
            base: Box::new(lower_expr_ast(*base)),
            index: Box::new(lower_expr_ast(*index)),
        },
        ast::Expr::ArrayLiteral {
            elements,
            element_spans,
        } => ExprAst::ArrayLiteral {
            elements: elements.into_iter().map(lower_expr_ast).collect(),
            element_spans,
        },
        ast::Expr::Grouped(inner) => lower_expr_ast(*inner),
        // ─── Threading (A3) — lowered to ExprAst ───
        ast::Expr::Spawn { actor_name, args } => ExprAst::Spawn {
            actor_name,
            args: args.into_iter().map(lower_expr_ast).collect(),
        },
        ast::Expr::Join { actor_name } => ExprAst::Join { actor_name },
        ast::Expr::Send {
            channel_name,
            value,
        } => ExprAst::ChannelSend {
            channel_name,
            value: Box::new(lower_expr_ast(*value)),
        },
        ast::Expr::Recv { channel_name } => ExprAst::ChannelRecv { channel_name },
        ast::Expr::ChannelCreate { capacity } => ExprAst::ChannelCreate {
            capacity: Box::new(lower_expr_ast(*capacity)),
        },
        // ─── Phase 3: Backpressure + Scheduler (A4) ───
        ast::Expr::TrySend {
            channel_name,
            value,
        } => ExprAst::ChannelTrySend {
            channel_name,
            value: Box::new(lower_expr_ast(*value)),
        },
        ast::Expr::TryRecv { channel_name } => ExprAst::ChannelTryRecv { channel_name },
        ast::Expr::Yield => ExprAst::Call {
            callee: Box::new(ExprAst::Variable("logicodex_yield".to_string())),
            args: vec![],
            span: Span::unknown(),
            arg_spans: vec![],
        },
        ast::Expr::Sleep { duration_ms } => {
            let dur = lower_expr_ast(*duration_ms);
            ExprAst::Call {
                callee: Box::new(ExprAst::Variable("logicodex_sleep".to_string())),
                args: vec![dur],
                span: Span::unknown(),
                arg_spans: vec![Span::unknown()],
            }
        }
        ast::Expr::TimeoutRecv {
            channel_name,
            timeout_ms,
        } => {
            let to = lower_expr_ast(*timeout_ms);
            ExprAst::Call {
                callee: Box::new(ExprAst::Variable("logicodex_timeout_recv".to_string())),
                args: vec![ExprAst::Literal(LiteralAst::String(channel_name)), to],
                span: Span::unknown(),
                arg_spans: vec![Span::unknown(), Span::unknown()],
            }
        }
        ast::Expr::FieldAccess { base, field } => ExprAst::Field {
            base: Box::new(lower_expr_ast(*base)),
            field,
        },
        ast::Expr::Ok { value } => ExprAst::ResultOk {
            value: Box::new(lower_expr_ast(*value)),
        },
        ast::Expr::Err { value } => ExprAst::ResultErr {
            value: Box::new(lower_expr_ast(*value)),
        },
        ast::Expr::Some { value } => ExprAst::OptionSome {
            value: Box::new(lower_expr_ast(*value)),
        },
        ast::Expr::None => ExprAst::OptionNone,
        ast::Expr::EnumVariant { enum_name, variant } => {
            ExprAst::EnumVariant { enum_name, variant }
        }
        // Unary operators. The parser carries the operator as a string ("-" for
        // negation, "!" for logical not); map it to the typed UnaryOpAst here.
        // Previously this fell through to the `_` arm below and was silently
        // lowered to Unit, so `-5` compiled to 0 -- a correctness bug.
        ast::Expr::Unary { op, operand } => {
            let mapped = match op.as_str() {
                "-" => UnaryOpAst::Negate,
                "!" => UnaryOpAst::LogicalNot,
                // Unknown unary operator: preserve old behaviour (Unit) rather
                // than guess. Parser only ever emits "-" or "!" today.
                _ => return ExprAst::Literal(LiteralAst::Unit),
            };
            ExprAst::Unary {
                op: mapped,
                expr: Box::new(lower_expr_ast(*operand)),
            }
        }
        _ => ExprAst::Literal(LiteralAst::Unit),
    }
}

fn lower_binary_op(op: ast::BinaryOp) -> BinaryOpAst {
    match op {
        ast::BinaryOp::Add => BinaryOpAst::Add,
        ast::BinaryOp::Subtract => BinaryOpAst::Sub,
        ast::BinaryOp::Multiply => BinaryOpAst::Mul,
        ast::BinaryOp::Divide => BinaryOpAst::Div,
        ast::BinaryOp::Modulo => BinaryOpAst::Mod,
        ast::BinaryOp::Greater => BinaryOpAst::Gt,
        ast::BinaryOp::GreaterEqual => BinaryOpAst::Gte,
        ast::BinaryOp::Less => BinaryOpAst::Lt,
        ast::BinaryOp::LessEqual => BinaryOpAst::Lte,
        ast::BinaryOp::Equal => BinaryOpAst::Eq,
        ast::BinaryOp::NotEqual => BinaryOpAst::NotEq,
        ast::BinaryOp::And => BinaryOpAst::LogicalAnd,
        ast::BinaryOp::Or => BinaryOpAst::LogicalOr,
        ast::BinaryOp::BitAnd => BinaryOpAst::BitAnd,
        ast::BinaryOp::BitOr => BinaryOpAst::BitOr,
        ast::BinaryOp::BitXor => BinaryOpAst::BitXor,
        ast::BinaryOp::ShiftLeft => BinaryOpAst::ShiftLeft,
        ast::BinaryOp::ShiftRight => BinaryOpAst::ShiftRight,
    }
}

// =========================================================================
// Stage B generics: monomorphization (RFC-B-GEN GN-4, GN-6).
//
// Runs at the start of HIR lowering. Every distinct (generic, concrete type
// arguments) pair becomes one ordinary AST item named `generic<Arg,...>`; the
// name cannot be spelled in source, so it never collides with user items.
// Generic enum instances become structs `{ tag, one field per payload
// variant }`; construction and `match` are rewritten onto those structs. No
// generic item survives this pass, so lowering, `semantic_gate` and codegen
// only ever see concrete items, and `semantic_gate` checks each instance.
// =========================================================================

/// GN-6: at most this many distinct instances per program.
const GENERIC_INSTANCE_LIMIT: usize = 256;

struct GenericFnDef {
    type_params: Vec<String>,
    params: Vec<ast::Param>,
    return_type: Option<ast::Type>,
    body: Vec<ast::Stmt>,
    span: Span,
}

struct GenericEnumDef {
    type_params: Vec<String>,
    variants: Vec<ast::GenericVariant>,
}

#[derive(Clone)]
struct EnumInstance {
    generic: String,
    args: Vec<ast::Type>,
    /// Concrete payload type of each variant, in declaration order.
    payloads: Vec<Option<ast::Type>>,
}

type Bindings = HashMap<String, ast::Type>;

struct Monomorphizer {
    fns: HashMap<String, GenericFnDef>,
    enums: HashMap<String, GenericEnumDef>,
    signatures: HashMap<String, (Vec<ast::Type>, Option<ast::Type>)>,
    structs: std::collections::HashSet<String>,
    /// Declared field types of every struct, for expected-type propagation.
    struct_fields: HashMap<String, Vec<(String, ast::Type)>>,
    /// Unit-only enums (user declared and the built-in `IoError`) with their
    /// variants, used to default unselected payload slots.
    plain_enums: HashMap<String, Vec<String>>,
    /// The built-in `IoError` is emitted only when the program names it.
    io_error_used: bool,
    /// Set while walking a direct argument of a module-qualified call, whose
    /// parameter types the monomorphizer cannot see: an untyped `None` then
    /// keeps its scalar-ABI form for `semantic_gate` to check, as before PR-12.
    scalar_fallback: bool,
    instances: std::collections::HashSet<String>,
    enum_instances: HashMap<String, EnumInstance>,
    enum_items: Vec<ast::Stmt>,
    fn_items: Vec<ast::Stmt>,
    queue: std::collections::VecDeque<(String, String, Bindings)>,
    subst: Bindings,
    scopes: Vec<HashMap<String, ast::Type>>,
    return_type: Option<ast::Type>,
    span: Span,
    temp_counter: usize,
    limit_reported: bool,
    diagnostics: Vec<Diagnostic>,
}

/// Expand every generic function and enum of `program` into concrete items.
/// A program without generic declarations is returned unchanged.
pub fn monomorphize(program: ast::Program) -> Result<ast::Program, Vec<Diagnostic>> {
    use ast::Stmt;
    let mut mono = Monomorphizer {
        fns: HashMap::new(),
        enums: builtin_generic_enums(),
        signatures: HashMap::new(),
        structs: Default::default(),
        struct_fields: HashMap::new(),
        plain_enums: HashMap::new(),
        io_error_used: false,
        scalar_fallback: false,
        instances: Default::default(),
        enum_instances: HashMap::new(),
        enum_items: Vec::new(),
        fn_items: Vec::new(),
        queue: Default::default(),
        subst: HashMap::new(),
        scopes: vec![HashMap::new()],
        return_type: None,
        span: Span::unknown(),
        temp_counter: 0,
        limit_reported: false,
        diagnostics: Vec::new(),
    };
    let mut kept = Vec::new();
    for stmt in program.statements {
        match stmt {
            Stmt::GenericFunction {
                name,
                type_params,
                params,
                return_type,
                body,
                span,
            } => {
                mono.reject_builtin_redeclaration(&name, span);
                mono.fns.insert(
                    name,
                    GenericFnDef {
                        type_params,
                        params,
                        return_type,
                        body,
                        span,
                    },
                );
            }
            Stmt::GenericEnumDecl {
                name,
                type_params,
                variants,
                span,
            } => {
                if mono.reject_builtin_redeclaration(&name, span) {
                    continue;
                }
                mono.enums.insert(
                    name,
                    GenericEnumDef {
                        type_params,
                        variants,
                    },
                );
            }
            other => {
                match &other {
                    Stmt::Function {
                        name,
                        params,
                        return_type,
                        span,
                        ..
                    } => {
                        mono.reject_builtin_redeclaration(name, *span);
                        mono.signatures.insert(
                            name.clone(),
                            (
                                params.iter().map(|p| p.ty.clone()).collect(),
                                return_type.clone(),
                            ),
                        );
                    }
                    Stmt::StructDecl { name, fields, .. } => {
                        mono.reject_builtin_redeclaration(name, Span::unknown());
                        mono.structs.insert(name.clone());
                        mono.struct_fields.insert(
                            name.clone(),
                            fields
                                .iter()
                                .map(|f| (f.name.clone(), f.ty.clone()))
                                .collect(),
                        );
                    }
                    Stmt::EnumDecl { name, variants } => {
                        mono.reject_builtin_redeclaration(name, Span::unknown());
                        mono.plain_enums.insert(name.clone(), variants.clone());
                    }
                    _ => {}
                }
                kept.push(other);
            }
        }
    }
    mono.check_generic_declarations();
    mono.walk_stmts(&mut kept);
    while let Some((instance, generic, bindings)) = mono.queue.pop_front() {
        mono.instantiate_function(instance, &generic, bindings);
    }
    if !mono.diagnostics.is_empty() {
        return Err(mono.diagnostics);
    }
    let mut statements = Vec::new();
    if mono.io_error_used {
        statements.push(ast::Stmt::EnumDecl {
            name: IO_ERROR.to_string(),
            variants: IO_ERROR_VARIANTS.iter().map(|v| v.to_string()).collect(),
        });
    }
    statements.extend(mono.enum_items);
    statements.extend(kept);
    statements.extend(mono.fn_items);
    Ok(ast::Program::new(statements))
}

/// The existing reserved-prefix diagnostic (`__ldx_`), shared by functions
/// (module lowering) and by locals, parameters and match bindings (A12-2.3).
fn reserved_prefix_diagnostic(name: &str, span: Span) -> Diagnostic {
    catalog_diagnostic(
        DiagnosticCode::ParserUnsupportedFeature,
        span,
        "hir.reserved_prefix",
        &[("name", name.to_string())],
    )
}

/// An error diagnostic whose bilingual message comes from the NR-3 catalog.
fn catalog_diagnostic(
    code: DiagnosticCode,
    span: Span,
    id: &'static str,
    fields: &[(&'static str, String)],
) -> Diagnostic {
    Diagnostic::from_catalog(code, Severity::Error, id, fields.to_vec(), span)
}

/// Representation rule (A12-1.1): only these two forms keep the transitional
/// 8-byte scalar ABI; every other instantiation becomes an enum instance.
fn is_scalar_abi_option(some: &ast::Type) -> bool {
    matches!(some, ast::Type::I64)
}

fn is_scalar_abi_result(ok: &ast::Type, err: &ast::Type) -> bool {
    matches!((ok, err), (ast::Type::I64, ast::Type::I64))
}

fn instance_name(generic: &str, args: &[ast::Type]) -> String {
    let rendered: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    format!("{generic}<{}>", rendered.join(","))
}

impl Monomorphizer {
    fn error(&mut self, code: DiagnosticCode, id: &'static str, fields: &[(&'static str, String)]) {
        self.diagnostics.push(Diagnostic::from_catalog(
            code,
            Severity::Error,
            id,
            fields.to_vec(),
            self.span,
        ));
    }

    /// A12-1.1/A12-1.3: `Option`, `Result` and `IoError` belong to the
    /// compiler. `true` when `name` is one of them (and an error was raised).
    fn reject_builtin_redeclaration(&mut self, name: &str, span: Span) -> bool {
        if !is_builtin_name(name) {
            return false;
        }
        self.span = span;
        self.error(
            DiagnosticCode::DuplicateDefinition,
            "hir.builtin_redeclared",
            &[("name", name.to_string())],
        );
        true
    }

    /// Value used to fill a payload slot the constructed variant does not use.
    fn default_value(&mut self, ty: &ast::Type, depth: usize) -> Option<ast::Expr> {
        use ast::Type;
        match ty {
            Type::I8
            | Type::I16
            | Type::I32
            | Type::I64
            | Type::U8
            | Type::U16
            | Type::U32
            | Type::U64 => Some(ast::Expr::Integer(0)),
            Type::Bool => Some(ast::Expr::Boolean(false)),
            Type::OwnedText { .. } => Some(ast::Expr::StringLiteral(String::new())),
            Type::Option { .. } => Some(ast::Expr::None),
            Type::Result { .. } => Some(ast::Expr::Ok {
                value: Box::new(ast::Expr::Integer(0)),
            }),
            Type::Named(name) if depth < 16 => {
                if let Some(variant) = self.plain_enums.get(name).and_then(|v| v.first()) {
                    return Some(ast::Expr::EnumVariant {
                        enum_name: name.clone(),
                        variant: variant.clone(),
                    });
                }
                if name == IO_ERROR {
                    self.io_error_used = true;
                    return Some(ast::Expr::EnumVariant {
                        enum_name: name.clone(),
                        variant: IO_ERROR_VARIANTS[0].to_string(),
                    });
                }
                let payloads = self.enum_instances.get(name)?.payloads.clone();
                let mut args = vec![ast::Expr::Integer(0)];
                for payload in payloads.iter().flatten() {
                    args.push(self.default_value(payload, depth + 1)?);
                }
                let arg_spans = vec![self.span; args.len()];
                Some(ast::Expr::Call {
                    callee: Box::new(ast::Expr::Variable(name.clone())),
                    args,
                    span: self.span,
                    arg_spans,
                })
            }
            _ => None,
        }
    }

    fn lookup(&self, name: &str) -> Option<ast::Type> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).cloned())
    }

    /// A12-2.3: user locals, parameters and match bindings may not use the
    /// reserved `__ldx_` prefix (generated temporaries are never walked here).
    fn reject_reserved_name(&mut self, name: &str) {
        if crate::module_loader::is_reserved_symbol(name) {
            self.diagnostics
                .push(reserved_prefix_diagnostic(name, self.span));
        }
    }

    fn define(&mut self, name: &str, ty: Option<ast::Type>) {
        if let (Some(ty), Some(scope)) = (ty, self.scopes.last_mut()) {
            scope.insert(name.to_string(), ty);
        }
    }

    // ----- declarations --------------------------------------------------

    /// GN-1: capacities are never parameters. A generic declaration that is
    /// never instantiated is otherwise unchecked, so its signature types are
    /// validated here: every `STR[N]` needs a literal capacity.
    fn check_generic_declarations(&mut self) {
        fn has_bad_capacity(ty: &ast::Type) -> bool {
            use ast::Type;
            match ty {
                Type::OwnedText { capacity } => *capacity == 0,
                Type::Pointer(t) => has_bad_capacity(t),
                Type::Slice { element }
                | Type::Array { element, .. }
                | Type::Buffer { element } => has_bad_capacity(element),
                Type::Option { some } => has_bad_capacity(some),
                Type::Result { ok, err } => has_bad_capacity(ok) || has_bad_capacity(err),
                Type::Generic { args, .. } => args.iter().any(has_bad_capacity),
                _ => false,
            }
        }
        let mut bad: Vec<(Span, String)> = Vec::new();
        for (name, def) in &self.fns {
            let in_params = def.params.iter().any(|p| has_bad_capacity(&p.ty));
            let in_return = def.return_type.as_ref().is_some_and(has_bad_capacity);
            if in_params || in_return {
                bad.push((def.span, name.clone()));
            }
        }
        for (name, def) in &self.enums {
            let in_payload = def
                .variants
                .iter()
                .any(|v| v.payload.as_ref().is_some_and(has_bad_capacity));
            if in_payload {
                bad.push((Span::unknown(), name.clone()));
            }
        }
        bad.sort_by(|a, b| a.1.cmp(&b.1));
        for (span, generic) in bad {
            self.span = span;
            self.error(
                DiagnosticCode::TextCapacityInvalid,
                "hir.generic_capacity_parameter",
                &[("generic", generic)],
            );
        }
    }

    // ----- types ---------------------------------------------------------

    fn resolve_type(&mut self, ty: &ast::Type) -> ast::Type {
        let bindings = self.subst.clone();
        self.resolve_with(ty, &bindings)
    }

    /// Replace type parameters by `bindings` and generic applications by
    /// their concrete instance names.
    fn resolve_with(&mut self, ty: &ast::Type, bindings: &Bindings) -> ast::Type {
        use ast::Type;
        let mut inner = |this: &mut Self, t: &Type| Box::new(this.resolve_with(t, bindings));
        match ty {
            Type::Named(name) => {
                if name == IO_ERROR {
                    self.io_error_used = true;
                }
                bindings
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| Type::Named(name.clone()))
            }
            Type::Generic { name, args } => {
                let args: Vec<Type> = args
                    .iter()
                    .map(|a| self.resolve_with(a, bindings))
                    .collect();
                match self.request_enum(name, &args) {
                    Some(instance) => Type::Named(instance),
                    None => Type::Named(instance_name(name, &args)),
                }
            }
            Type::Pointer(t) => Type::Pointer(inner(self, t)),
            Type::Slice { element } => Type::Slice {
                element: inner(self, element),
            },
            Type::Array { element, len } => Type::Array {
                element: inner(self, element),
                len: *len,
            },
            Type::Buffer { element } => Type::Buffer {
                element: inner(self, element),
            },
            Type::Result { ok, err } => {
                let ok = self.resolve_with(ok, bindings);
                let err = self.resolve_with(err, bindings);
                if is_scalar_abi_result(&ok, &err) {
                    return Type::Result {
                        ok: Box::new(ok),
                        err: Box::new(err),
                    };
                }
                self.builtin_instance_type("Result", vec![ok, err])
            }
            Type::Option { some } => {
                let some = self.resolve_with(some, bindings);
                if is_scalar_abi_option(&some) {
                    return Type::Option {
                        some: Box::new(some),
                    };
                }
                self.builtin_instance_type("Option", vec![some])
            }
            other => other.clone(),
        }
    }

    /// A17-1/AUD-1 monomorphizer extension: a call of an I/O intrinsic forces
    /// the built-in `Result<I64, IoError>` instance (and the `IoError` enum) so
    /// the unannotated `match`/call forms work, without any scalar-ABI, codegen,
    /// types or layout change. `file_exists` returns `Bool`. A user function of
    /// the same name is not an intrinsic call.
    fn io_intrinsic_return(&mut self, name: &str) -> Option<ast::Type> {
        if self.signatures.contains_key(name) || self.structs.contains(name) {
            return None;
        }
        if name == "file_exists" {
            return Some(ast::Type::Bool);
        }
        if !IO_RESULT_INTRINSICS.contains(&name) {
            return None;
        }
        self.io_error_used = true;
        Some(self.builtin_instance_type(
            "Result",
            vec![ast::Type::I64, ast::Type::Named(IO_ERROR.to_string())],
        ))
    }

    /// The concrete instance type of a built-in generic enum.
    fn builtin_instance_type(&mut self, generic: &str, args: Vec<ast::Type>) -> ast::Type {
        let name = match self.request_enum(generic, &args) {
            Some(instance) => instance,
            None => instance_name(generic, &args),
        };
        ast::Type::Named(name)
    }

    /// The generic (`Option` or `Result`) an instance type belongs to.
    fn builtin_generic_of(&self, ty: Option<&ast::Type>) -> Option<(String, Vec<ast::Type>)> {
        let Some(ast::Type::Named(name)) = ty else {
            return None;
        };
        let info = self.enum_instances.get(name)?;
        matches!(info.generic.as_str(), "Option" | "Result")
            .then(|| (info.generic.clone(), info.args.clone()))
    }

    /// Bind type parameters by matching a parameter type against an argument
    /// type. `Err` carries (parameter, first, second) on a conflict.
    fn unify(
        &self,
        pattern: &ast::Type,
        actual: &ast::Type,
        params: &[String],
        bindings: &mut Bindings,
    ) -> Result<(), (String, String, String)> {
        use ast::Type;
        match (pattern, actual) {
            (Type::Named(name), _) if params.contains(name) => match bindings.get(name) {
                Some(bound) if bound != actual => {
                    Err((name.clone(), bound.to_string(), actual.to_string()))
                }
                Some(_) => Ok(()),
                None => {
                    bindings.insert(name.clone(), actual.clone());
                    Ok(())
                }
            },
            (Type::Generic { name, args }, Type::Named(instance)) => {
                if let Some(info) = self.enum_instances.get(instance) {
                    if &info.generic == name && info.args.len() == args.len() {
                        for (p, a) in args.iter().zip(&info.args) {
                            self.unify(p, a, params, bindings)?;
                        }
                    }
                }
                Ok(())
            }
            (Type::Option { some: p }, Type::Named(instance)) => {
                if let Some(info) = self.enum_instances.get(instance) {
                    if info.generic == "Option" && info.args.len() == 1 {
                        self.unify(p, &info.args[0], params, bindings)?;
                    }
                }
                Ok(())
            }
            (Type::Result { ok, err }, Type::Named(instance)) => {
                if let Some(info) = self.enum_instances.get(instance) {
                    if info.generic == "Result" && info.args.len() == 2 {
                        self.unify(ok, &info.args[0], params, bindings)?;
                        self.unify(err, &info.args[1], params, bindings)?;
                    }
                }
                Ok(())
            }
            (Type::Pointer(p), Type::Pointer(a))
            | (Type::Slice { element: p }, Type::Slice { element: a })
            | (Type::Array { element: p, .. }, Type::Array { element: a, .. })
            | (Type::Buffer { element: p }, Type::Buffer { element: a })
            | (Type::Option { some: p }, Type::Option { some: a }) => {
                self.unify(p, a, params, bindings)
            }
            (Type::Result { ok: po, err: pe }, Type::Result { ok: ao, err: ae }) => {
                self.unify(po, ao, params, bindings)?;
                self.unify(pe, ae, params, bindings)
            }
            _ => Ok(()),
        }
    }

    // ----- instances -----------------------------------------------------

    /// Reserve an instance name. `false` means the GN-6 limit was hit and the
    /// instance must not be created.
    fn reserve_instance(&mut self, name: &str) -> bool {
        if self.instances.contains(name) {
            return true;
        }
        if self.instances.len() >= GENERIC_INSTANCE_LIMIT {
            if !self.limit_reported {
                self.limit_reported = true;
                self.error(
                    DiagnosticCode::GenericInstanceLimit,
                    "hir.generic_instance_limit",
                    &[
                        ("instance", name.to_string()),
                        ("limit", GENERIC_INSTANCE_LIMIT.to_string()),
                    ],
                );
            }
            return false;
        }
        self.instances.insert(name.to_string());
        true
    }

    fn request_function(&mut self, generic: &str, args: Vec<ast::Type>) -> String {
        let name = instance_name(generic, &args);
        if self.instances.contains(&name) {
            return name;
        }
        if self.reserve_instance(&name) {
            let params = self.fns[generic].type_params.clone();
            let bindings: Bindings = params.into_iter().zip(args).collect();
            self.queue
                .push_back((name.clone(), generic.to_string(), bindings));
        }
        name
    }

    fn request_enum(&mut self, generic: &str, args: &[ast::Type]) -> Option<String> {
        let Some(def) = self.enums.get(generic) else {
            self.error(
                DiagnosticCode::UnknownType,
                "hir.generic_not_generic",
                &[("name", generic.to_string())],
            );
            return None;
        };
        let type_params = def.type_params.clone();
        let variants = def.variants.clone();
        if type_params.len() != args.len() {
            let expected = type_params.len();
            self.error(
                DiagnosticCode::TypeMismatch,
                "hir.generic_type_argument_count",
                &[
                    ("generic", generic.to_string()),
                    ("expected", expected.to_string()),
                    ("found", args.len().to_string()),
                ],
            );
            return None;
        }
        let name = instance_name(generic, args);
        if self.instances.contains(&name) {
            return Some(name);
        }
        if !self.reserve_instance(&name) {
            return Some(name);
        }
        let bindings: Bindings = type_params
            .iter()
            .cloned()
            .zip(args.iter().cloned())
            .collect();
        // Registered before payload resolution so a self-referential enum
        // cannot recurse forever.
        self.enum_instances.insert(
            name.clone(),
            EnumInstance {
                generic: generic.to_string(),
                args: args.to_vec(),
                payloads: Vec::new(),
            },
        );
        let payloads: Vec<Option<ast::Type>> = variants
            .iter()
            .map(|v| v.payload.as_ref().map(|t| self.resolve_with(t, &bindings)))
            .collect();
        let mut fields = vec![ast::Param {
            name: "tag".to_string(),
            ty: ast::Type::I64,
            mode: ast::ParamMode::Let,
        }];
        for (index, payload) in payloads.iter().enumerate() {
            if let Some(ty) = payload {
                fields.push(ast::Param {
                    name: payload_field(index),
                    ty: ty.clone(),
                    mode: ast::ParamMode::Let,
                });
            }
        }
        if let Some(info) = self.enum_instances.get_mut(&name) {
            info.payloads = payloads;
        }
        self.structs.insert(name.clone());
        self.enum_items.push(ast::Stmt::StructDecl {
            name: name.clone(),
            fields,
            span: Span::unknown(),
        });
        Some(name)
    }

    fn instantiate_function(&mut self, instance: String, generic: &str, bindings: Bindings) {
        let (params, return_type, mut body, span) = {
            let def = &self.fns[generic];
            (
                def.params.clone(),
                def.return_type.clone(),
                def.body.clone(),
                def.span,
            )
        };
        self.subst = bindings;
        self.span = span;
        let mut params = params;
        for param in &mut params {
            param.ty = self.resolve_type(&param.ty);
        }
        let return_type = return_type.map(|t| self.resolve_type(&t));
        let mut scope = HashMap::new();
        for param in &params {
            self.reject_reserved_name(&param.name);
            scope.insert(param.name.clone(), param.ty.clone());
        }
        self.scopes = vec![scope];
        self.return_type = return_type.clone();
        self.walk_stmts(&mut body);
        self.scopes = vec![HashMap::new()];
        self.return_type = None;
        self.subst = HashMap::new();
        self.fn_items.push(ast::Stmt::Function {
            name: instance,
            params,
            return_type,
            body,
            span,
            is_public: false,
        });
    }

    // ----- statements ----------------------------------------------------

    fn walk_block(&mut self, stmts: &mut Vec<ast::Stmt>) {
        self.scopes.push(HashMap::new());
        self.walk_stmts(stmts);
        self.scopes.pop();
    }

    fn walk_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let mut index = 0;
        while index < stmts.len() {
            match self.walk_stmt(&mut stmts[index]) {
                Some(replacement) => {
                    let count = replacement.len();
                    stmts.splice(index..=index, replacement);
                    index += count;
                }
                None => index += 1,
            }
        }
    }

    fn walk_function(
        &mut self,
        params: &mut [ast::Param],
        return_type: &mut Option<ast::Type>,
        body: &mut Vec<ast::Stmt>,
    ) {
        let mut scope = HashMap::new();
        for param in params.iter_mut() {
            param.ty = self.resolve_type(&param.ty);
            self.reject_reserved_name(&param.name);
            scope.insert(param.name.clone(), param.ty.clone());
        }
        if let Some(ty) = return_type.as_mut() {
            *ty = self.resolve_type(ty);
        }
        let saved_return = std::mem::replace(&mut self.return_type, return_type.clone());
        self.scopes.push(scope);
        self.walk_stmts(body);
        self.scopes.pop();
        self.return_type = saved_return;
    }

    /// Walk one statement. `Some(stmts)` replaces it with those statements.
    fn walk_stmt(&mut self, stmt: &mut ast::Stmt) -> Option<Vec<ast::Stmt>> {
        use ast::Stmt;
        match stmt {
            Stmt::Let {
                name,
                declared_type,
                value,
                span,
                ..
            } => {
                self.span = *span;
                let expected = declared_type.as_ref().map(|t| self.resolve_type(t));
                if expected.is_some() {
                    *declared_type = expected.clone();
                }
                let inferred = self.walk_expr(value, expected.as_ref());
                let name = name.clone();
                self.reject_reserved_name(&name);
                self.define(&name, expected.or(inferred));
            }
            Stmt::Print { value, .. } | Stmt::ExprStmt { value } => {
                self.walk_expr(value, None);
            }
            Stmt::Return { value, span } => {
                self.span = *span;
                let expected = self.return_type.clone();
                self.walk_expr(value, expected.as_ref());
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                self.walk_expr(condition, None);
                self.walk_block(then_branch);
                self.walk_block(else_branch);
            }
            Stmt::While { condition, body } => {
                self.walk_expr(condition, None);
                self.walk_block(body);
            }
            Stmt::Loop { body } | Stmt::UnsafeBlock { body } | Stmt::HardwareZone { body } => {
                self.walk_block(body)
            }
            Stmt::Block(body) => self.walk_block(body),
            Stmt::For {
                variable,
                iterable,
                body,
            } => {
                self.walk_expr(iterable, None);
                self.scopes.push(HashMap::new());
                let variable = variable.clone();
                self.reject_reserved_name(&variable);
                self.define(&variable, Some(ast::Type::I64));
                self.walk_stmts(body);
                self.scopes.pop();
            }
            Stmt::Function {
                name,
                params,
                return_type,
                body,
                span,
                ..
            } => {
                self.span = *span;
                let _ = name;
                self.walk_function(params, return_type, body);
            }
            Stmt::Actor { params, body, .. } => {
                let mut none = None;
                self.walk_function(params, &mut none, body);
            }
            Stmt::StructDecl { fields, .. } => {
                for field in fields.iter_mut() {
                    field.ty = self.resolve_type(&field.ty);
                }
            }
            Stmt::Assign {
                target,
                value,
                span,
                ..
            } => {
                self.span = *span;
                let expected = self.walk_expr(target, None);
                self.walk_expr(value, expected.as_ref());
            }
            Stmt::IndexAssign { index, value, .. } => {
                self.walk_expr(index, None);
                self.walk_expr(value, None);
            }
            Stmt::Match { value, arms } => return self.walk_match(value, arms),
            Stmt::Use { .. }
            | Stmt::HardwareDecl { .. }
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::EnumDecl { .. }
            | Stmt::ExternBlock { .. }
            | Stmt::Service { .. }
            | Stmt::TestFunction { .. }
            | Stmt::GenericFunction { .. }
            | Stmt::GenericEnumDecl { .. } => {}
        }
        None
    }

    fn walk_match(
        &mut self,
        value: &mut ast::Expr,
        arms: &mut Vec<ast::MatchArm>,
    ) -> Option<Vec<ast::Stmt>> {
        use ast::{MatchPattern, Stmt};
        let scrutinee = self.walk_expr(value, None);
        // On an enum instance the built-in patterns are ordinary variants.
        if self.builtin_generic_of(scrutinee.as_ref()).is_some() {
            for arm in arms.iter_mut() {
                let (enum_name, variant, binding) = match &arm.pattern {
                    MatchPattern::Some { binding } => ("Option", "Some", Some(binding.clone())),
                    MatchPattern::None => ("Option", "None", None),
                    MatchPattern::Ok { binding } => ("Result", "Ok", Some(binding.clone())),
                    MatchPattern::Err { binding } => ("Result", "Err", Some(binding.clone())),
                    _ => continue,
                };
                arm.pattern = MatchPattern::Variant {
                    enum_name: enum_name.to_string(),
                    variant: variant.to_string(),
                    binding,
                };
            }
        }
        // Variant patterns of non-generic enums keep their existing lowering.
        let variant_enum = arms.iter().find_map(|arm| match &arm.pattern {
            MatchPattern::Variant { enum_name, .. } if self.enums.contains_key(enum_name) => {
                Some(enum_name.clone())
            }
            _ => None,
        });
        let Some(enum_name) = variant_enum else {
            for arm in arms.iter_mut() {
                self.scopes.push(HashMap::new());
                if let MatchPattern::Ok { binding }
                | MatchPattern::Err { binding }
                | MatchPattern::Some { binding } = &arm.pattern
                {
                    let binding = binding.clone();
                    self.reject_reserved_name(&binding);
                    self.define(&binding, Some(ast::Type::I64));
                }
                self.walk_stmts(&mut arm.body);
                self.scopes.pop();
            }
            return None;
        };
        let instance = match &scrutinee {
            Some(ast::Type::Named(name)) if self.enum_instances.contains_key(name) => name.clone(),
            _ => {
                self.error(
                    DiagnosticCode::GenericTypeNotInferred,
                    "hir.generic_type_not_inferred",
                    &[("generic", enum_name), ("parameter", "match".to_string())],
                );
                return None;
            }
        };
        let info = self.enum_instances[&instance].clone();
        let variants = self.enums[&info.generic].variants.clone();
        let tmp = format!("{MATCH_TEMP_PREFIX}{}", self.temp_counter);
        self.temp_counter += 1;
        let tmp_expr = || Box::new(ast::Expr::Variable(tmp.clone()));
        let field = |name: String| ast::Expr::FieldAccess {
            base: tmp_expr(),
            field: name,
        };

        let mut conditions: Vec<(ast::Expr, Vec<Stmt>)> = Vec::new();
        let mut otherwise: Option<Vec<Stmt>> = None;
        let mut covered = std::collections::HashSet::new();
        for arm in std::mem::take(arms) {
            let mut body = arm.body;
            match arm.pattern {
                MatchPattern::Variant {
                    enum_name,
                    variant,
                    binding,
                } if enum_name == info.generic => {
                    let Some(index) = variants.iter().position(|v| v.name == variant) else {
                        self.error(
                            DiagnosticCode::UnknownEnumVariant,
                            "hir.generic_unknown_variant",
                            &[("enum_name", enum_name), ("variant", variant)],
                        );
                        continue;
                    };
                    covered.insert(index);
                    self.scopes.push(HashMap::new());
                    let mut bound = Vec::new();
                    match (&binding, &info.payloads[index]) {
                        (Some(name), Some(ty)) => {
                            self.reject_reserved_name(name);
                            self.define(name, Some(ty.clone()));
                            bound.push(Stmt::Let {
                                name: name.clone(),
                                declared_type: Some(ty.clone()),
                                value: field(payload_field(index)),
                                span: self.span,
                                initializer_span: self.span,
                            });
                        }
                        (None, None) => {}
                        (found, expected) => {
                            self.error(
                                DiagnosticCode::TypeMismatch,
                                "hir.generic_variant_payload_arity",
                                &[
                                    ("enum_name", enum_name),
                                    ("variant", variant),
                                    ("expected", usize::from(expected.is_some()).to_string()),
                                    ("found", usize::from(found.is_some()).to_string()),
                                ],
                            );
                        }
                    }
                    self.walk_stmts(&mut body);
                    self.scopes.pop();
                    bound.extend(body);
                    let condition = ast::Expr::Binary {
                        left: Box::new(field("tag".to_string())),
                        op: ast::BinaryOp::Equal,
                        right: Box::new(ast::Expr::Integer(index as i64)),
                    };
                    conditions.push((condition, bound));
                }
                MatchPattern::Wildcard => {
                    self.walk_block(&mut body);
                    otherwise = Some(body);
                }
                _ => self.error(
                    DiagnosticCode::ParserUnsupportedFeature,
                    "hir.generic_pattern_unsupported",
                    &[("enum_name", info.generic.clone())],
                ),
            }
        }
        // A match covering every variant ends in a plain `else`, so flow
        // analysis sees every path through it.
        if otherwise.is_none() && covered.len() == variants.len() {
            otherwise = conditions.pop().map(|(_, body)| body);
        }
        let mut chain = otherwise.unwrap_or_default();
        for (condition, body) in conditions.into_iter().rev() {
            chain = vec![Stmt::If {
                condition,
                condition_span: Span::unknown(),
                then_branch: body,
                else_branch: chain,
            }];
        }
        let mut replacement = vec![Stmt::Let {
            name: tmp.clone(),
            declared_type: Some(ast::Type::Named(instance)),
            value: std::mem::replace(value, ast::Expr::None),
            span: self.span,
            initializer_span: self.span,
        }];
        replacement.extend(chain);
        Some(replacement)
    }

    // ----- expressions ---------------------------------------------------

    fn walk_exprs(&mut self, exprs: &mut [ast::Expr]) {
        for expr in exprs {
            self.walk_expr(expr, None);
        }
    }

    /// Walk and rewrite one expression, returning its concrete type when it
    /// can be determined from the arguments alone (GN-3).
    fn walk_expr(
        &mut self,
        expr: &mut ast::Expr,
        expected: Option<&ast::Type>,
    ) -> Option<ast::Type> {
        use ast::{BinaryOp, Expr, Type};
        match expr {
            Expr::Integer(_) => Some(Type::I64),
            Expr::TypedInteger { ty, .. } | Expr::Float { ty, .. } => Some(ty.clone()),
            Expr::Cast { expr, target } => {
                self.walk_expr(expr, None);
                Some(target.clone())
            }
            Expr::Boolean(_) => Some(Type::Bool),
            Expr::Variable(name) => self.lookup(name),
            Expr::Grouped(inner) => self.walk_expr(inner, expected),
            Expr::Call {
                callee, args, span, ..
            } => {
                self.span = *span;
                let name = match &**callee {
                    Expr::Variable(name) => Some(name.clone()),
                    _ => None,
                };
                if let Some(name) = name {
                    if self.fns.contains_key(&name) {
                        let types: Vec<Option<Type>> =
                            args.iter_mut().map(|a| self.walk_expr(a, None)).collect();
                        self.span = *span;
                        return self.instantiate_call(&name, &types, callee);
                    }
                    if let Some(result) = self.io_intrinsic_return(&name) {
                        self.scalar_fallback = false;
                        self.walk_exprs(args);
                        return Some(result);
                    }
                    let signature = self.signatures.get(&name).cloned().or_else(|| {
                        self.struct_fields
                            .get(&name)
                            .map(|fields| (fields.iter().map(|f| f.1.clone()).collect(), None))
                    });
                    for (index, arg) in args.iter_mut().enumerate() {
                        let expected = signature
                            .as_ref()
                            .and_then(|(params, _)| params.get(index).cloned())
                            .map(|t| self.resolve_type(&t));
                        self.walk_expr(arg, expected.as_ref());
                    }
                    if let Some((_, ret)) = signature {
                        return ret.map(|t| self.resolve_type(&t));
                    }
                    return self.structs.contains(&name).then(|| Type::Named(name));
                }
                self.walk_expr(callee, None);
                self.walk_exprs(args);
                None
            }
            Expr::EnumConstruct { .. } | Expr::EnumVariant { .. } => {
                let (enum_name, variant, mut args, span) = match std::mem::replace(expr, Expr::None)
                {
                    Expr::EnumConstruct {
                        enum_name,
                        variant,
                        args,
                        span,
                    } => (enum_name, variant, args, span),
                    Expr::EnumVariant { enum_name, variant } => {
                        (enum_name, variant, Vec::new(), self.span)
                    }
                    _ => unreachable!("matched above"),
                };
                if !self.enums.contains_key(&enum_name) {
                    if enum_name == IO_ERROR {
                        self.io_error_used = true;
                    }
                    *expr = if args.is_empty() {
                        Expr::EnumVariant {
                            enum_name: enum_name.clone(),
                            variant,
                        }
                    } else {
                        Expr::EnumConstruct {
                            enum_name: enum_name.clone(),
                            variant,
                            args,
                            span,
                        }
                    };
                    return Some(Type::Named(enum_name));
                }
                let (built, ty) =
                    self.construct(&enum_name, &variant, &mut args, expected, span, None)?;
                *expr = built;
                Some(ty)
            }
            Expr::Binary { left, op, right } => {
                let left_ty = self.walk_expr(left, None);
                self.walk_expr(right, left_ty.as_ref());
                match op {
                    BinaryOp::Greater
                    | BinaryOp::GreaterEqual
                    | BinaryOp::Less
                    | BinaryOp::LessEqual
                    | BinaryOp::Equal
                    | BinaryOp::NotEqual
                    | BinaryOp::And
                    | BinaryOp::Or => Some(Type::Bool),
                    _ => left_ty,
                }
            }
            Expr::Unary { operand, .. } => self.walk_expr(operand, None),
            Expr::Index { base, index } => {
                self.walk_expr(base, None);
                self.walk_expr(index, None);
                None
            }
            Expr::FieldAccess { base, field } => {
                let base_ty = self.walk_expr(base, None);
                let Some(Type::Named(owner)) = base_ty else {
                    return None;
                };
                let ty = self
                    .struct_fields
                    .get(&owner)?
                    .iter()
                    .find(|(name, _)| name == field)?
                    .1
                    .clone();
                Some(self.resolve_type(&ty))
            }
            Expr::QualifiedCall { args, .. } => {
                for arg in args.iter_mut() {
                    self.scalar_fallback = true;
                    self.walk_expr(arg, None);
                    self.scalar_fallback = false;
                }
                None
            }
            Expr::ArrayLiteral { elements: args, .. }
            | Expr::MethodCall { args, .. }
            | Expr::Spawn { args, .. } => {
                self.walk_exprs(args);
                None
            }
            Expr::Ok { .. } | Expr::Err { .. } | Expr::Some { .. } | Expr::None => {
                self.walk_builtin_constructor(expr, expected)
            }
            Expr::Send { value, .. } | Expr::TrySend { value, .. } => {
                self.walk_expr(value, None);
                None
            }
            Expr::ChannelCreate { capacity } => {
                self.walk_expr(capacity, None);
                None
            }
            Expr::Sleep { duration_ms } => {
                self.walk_expr(duration_ms, None);
                None
            }
            Expr::TimeoutRecv { timeout_ms, .. } => {
                self.walk_expr(timeout_ms, None);
                None
            }
            Expr::StringLiteral(_)
            | Expr::AddressOfLiteral(_)
            | Expr::Recv { .. }
            | Expr::Join { .. }
            | Expr::TryRecv { .. }
            | Expr::Yield => None,
        }
    }

    /// `Some(x)`, `None`, `Ok(x)` and `Err(e)` (A12-1.1). The expected type
    /// picks the representation: the scalar ABI forms are left untouched,
    /// every other instance is built through the generic enum machinery.
    fn walk_builtin_constructor(
        &mut self,
        expr: &mut ast::Expr,
        expected: Option<&ast::Type>,
    ) -> Option<ast::Type> {
        use ast::{Expr, Type};
        let span = self.span;
        let scalar_fallback = std::mem::take(&mut self.scalar_fallback);
        let (generic, variant, payload) = match std::mem::replace(expr, Expr::None) {
            Expr::Some { value } => ("Option", "Some", Some(*value)),
            Expr::Ok { value } => ("Result", "Ok", Some(*value)),
            Expr::Err { value } => ("Result", "Err", Some(*value)),
            _ => ("Option", "None", None),
        };
        let restore = |payload: Option<Expr>| match (variant, payload) {
            ("Some", Some(value)) => Expr::Some {
                value: Box::new(value),
            },
            ("Ok", Some(value)) => Expr::Ok {
                value: Box::new(value),
            },
            ("Err", Some(value)) => Expr::Err {
                value: Box::new(value),
            },
            _ => Expr::None,
        };
        let mut payload = payload;
        let scalar_slot = Type::I64;

        let instance_args = match self.builtin_generic_of(expected) {
            Some((found, args)) if found == generic => Some(args),
            _ => None,
        };
        let type_args = if let Some(args) = instance_args {
            args
        } else if matches!(expected, Some(Type::Option { .. } | Type::Result { .. })) {
            if let Some(value) = payload.as_mut() {
                self.walk_expr(value, Some(&scalar_slot));
            }
            *expr = restore(payload);
            return expected.cloned();
        } else if expected.is_some() {
            if let Some(value) = payload.as_mut() {
                self.walk_expr(value, None);
            }
            *expr = restore(payload);
            return None;
        } else {
            self.span = span;
            let inferred = match payload.as_mut() {
                Some(value) => self.walk_expr(value, None),
                None => None,
            };
            let missing = match (variant, &inferred) {
                ("None", _) if scalar_fallback => None,
                ("None", _) => Some("T"),
                ("Ok", Some(ty)) if !is_scalar_abi_option(ty) => Some("E"),
                ("Err", Some(ty)) if !is_scalar_abi_option(ty) => Some("T"),
                _ => None,
            };
            if let Some(parameter) = missing {
                self.span = span;
                self.error(
                    DiagnosticCode::GenericTypeNotInferred,
                    "hir.generic_type_not_inferred",
                    &[
                        ("generic", generic.to_string()),
                        ("parameter", parameter.to_string()),
                    ],
                );
                *expr = restore(payload);
                return None;
            }
            match inferred {
                // Unknown payload types and `I64` keep the scalar ABI form.
                Some(ty) if variant == "Some" && !is_scalar_abi_option(&ty) => {
                    let args = vec![ty.clone()];
                    let instance = self.builtin_instance_type(generic, args);
                    let mut values: Vec<Expr> = payload.take().into_iter().collect();
                    let built = self.construct(
                        generic,
                        variant,
                        &mut values,
                        Some(&instance),
                        span,
                        Some(vec![Some(ty)]),
                    );
                    return match built {
                        Some((built, ty)) => {
                            *expr = built;
                            Some(ty)
                        }
                        None => None,
                    };
                }
                Some(ty) if variant == "Some" => {
                    *expr = restore(payload);
                    return Some(Type::Option { some: Box::new(ty) });
                }
                _ => {
                    *expr = restore(payload);
                    return None;
                }
            }
        };

        let instance = self.builtin_instance_type(generic, type_args);
        let mut values: Vec<Expr> = payload.into_iter().collect();
        let (built, ty) =
            self.construct(generic, variant, &mut values, Some(&instance), span, None)?;
        *expr = built;
        Some(ty)
    }

    /// Infer the type arguments of a generic function call from its argument
    /// types only (GN-3), rewrite the callee to the instance name and return
    /// the instance's concrete return type.
    fn instantiate_call(
        &mut self,
        name: &str,
        arg_types: &[Option<ast::Type>],
        callee: &mut ast::Expr,
    ) -> Option<ast::Type> {
        let (type_params, params, return_type) = {
            let def = &self.fns[name];
            (
                def.type_params.clone(),
                def.params.iter().map(|p| p.ty.clone()).collect::<Vec<_>>(),
                def.return_type.clone(),
            )
        };
        let mut bindings = Bindings::new();
        for (param, actual) in params.iter().zip(arg_types) {
            let Some(actual) = actual else { continue };
            if let Err((parameter, first, second)) =
                self.unify(param, actual, &type_params, &mut bindings)
            {
                self.error(
                    DiagnosticCode::TypeMismatch,
                    "hir.generic_type_mismatch",
                    &[
                        ("generic", name.to_string()),
                        ("parameter", parameter),
                        ("first", first),
                        ("second", second),
                    ],
                );
                return None;
            }
        }
        let mut args = Vec::new();
        for parameter in &type_params {
            match bindings.get(parameter) {
                Some(ty) => args.push(ty.clone()),
                None => {
                    self.error(
                        DiagnosticCode::GenericTypeNotInferred,
                        "hir.generic_type_not_inferred",
                        &[
                            ("generic", name.to_string()),
                            ("parameter", parameter.clone()),
                        ],
                    );
                    return None;
                }
            }
        }
        let instance = self.request_function(name, args);
        *callee = ast::Expr::Variable(instance);
        return_type.map(|t| self.resolve_with(&t, &bindings))
    }

    /// Build the instance-struct constructor call for `Enum::Variant(args)`.
    fn construct(
        &mut self,
        enum_name: &str,
        variant: &str,
        args: &mut Vec<ast::Expr>,
        expected: Option<&ast::Type>,
        span: Span,
        walked: Option<Vec<Option<ast::Type>>>,
    ) -> Option<(ast::Expr, ast::Type)> {
        let (type_params, variants) = {
            let def = &self.enums[enum_name];
            (def.type_params.clone(), def.variants.clone())
        };
        self.span = span;
        let Some(index) = variants.iter().position(|v| v.name == variant) else {
            self.error(
                DiagnosticCode::UnknownEnumVariant,
                "hir.generic_unknown_variant",
                &[
                    ("enum_name", enum_name.to_string()),
                    ("variant", variant.to_string()),
                ],
            );
            return None;
        };
        let payload = variants[index].payload.clone();
        if args.len() != usize::from(payload.is_some()) {
            self.error(
                DiagnosticCode::TypeMismatch,
                "hir.generic_variant_payload_arity",
                &[
                    ("enum_name", enum_name.to_string()),
                    ("variant", variant.to_string()),
                    ("expected", usize::from(payload.is_some()).to_string()),
                    ("found", args.len().to_string()),
                ],
            );
            return None;
        }
        let annotated = match expected {
            Some(ast::Type::Named(name)) => self
                .enum_instances
                .get(name)
                .filter(|info| info.generic == enum_name)
                .map(|info| info.args.clone()),
            _ => None,
        };
        // The annotation also types the payload, so `Some(None)` and
        // `Ok(Err(..))` resolve their inner constructors.
        let payload_expected = match (&payload, &annotated) {
            (Some(pattern), Some(type_args)) => {
                let bindings: Bindings = type_params
                    .iter()
                    .cloned()
                    .zip(type_args.iter().cloned())
                    .collect();
                Some(self.resolve_with(pattern, &bindings))
            }
            _ => None,
        };
        let arg_types: Vec<Option<ast::Type>> = match walked {
            Some(types) => types,
            None => args
                .iter_mut()
                .map(|a| self.walk_expr(a, payload_expected.as_ref()))
                .collect(),
        };
        self.span = span;
        let type_args = match annotated {
            Some(type_args) => type_args,
            None => {
                let mut bindings = Bindings::new();
                if let (Some(pattern), Some(Some(actual))) = (&payload, arg_types.first()) {
                    if let Err((parameter, first, second)) =
                        self.unify(pattern, actual, &type_params, &mut bindings)
                    {
                        self.error(
                            DiagnosticCode::TypeMismatch,
                            "hir.generic_type_mismatch",
                            &[
                                ("generic", enum_name.to_string()),
                                ("parameter", parameter),
                                ("first", first),
                                ("second", second),
                            ],
                        );
                        return None;
                    }
                }
                let mut resolved = Vec::new();
                for parameter in &type_params {
                    match bindings.get(parameter) {
                        Some(ty) => resolved.push(ty.clone()),
                        None => {
                            self.error(
                                DiagnosticCode::GenericTypeNotInferred,
                                "hir.generic_type_not_inferred",
                                &[
                                    ("generic", enum_name.to_string()),
                                    ("parameter", parameter.clone()),
                                ],
                            );
                            return None;
                        }
                    }
                }
                resolved
            }
        };
        let instance = self.request_enum(enum_name, &type_args)?;
        let payloads = self.enum_instances.get(&instance)?.payloads.clone();
        let mut call_args = vec![ast::Expr::Integer(index as i64)];
        let mut supplied = std::mem::take(args).into_iter();
        for (position, slot) in payloads.iter().enumerate() {
            let Some(ty) = slot else { continue };
            if position == index {
                call_args.extend(supplied.next());
            } else if let Some(default) = self.default_value(ty, 0) {
                call_args.push(default);
            } else {
                self.error(
                    DiagnosticCode::ParserUnsupportedFeature,
                    "hir.generic_payload_unsupported",
                    &[
                        ("enum_name", enum_name.to_string()),
                        ("variant", variants[position].name.clone()),
                    ],
                );
                return None;
            }
        }
        let arg_spans = vec![span; call_args.len()];
        Some((
            ast::Expr::Call {
                callee: Box::new(ast::Expr::Variable(instance.clone())),
                args: call_args,
                span,
                arg_spans,
            },
            ast::Type::Named(instance),
        ))
    }
}

#[cfg(test)]
mod tests;
