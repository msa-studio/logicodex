//! Expression lowering: AST expressions become typed HIR expressions. Reports lowering diagnostics only; meaning checks belong to semantic_gate. New expression forms are added here.
use super::module::lower_type_ast;
use super::statements::unlowered_form;
use crate::ast;
use crate::hir::builtins::exchange_intrinsic;
use crate::hir::const_eval::ConstErrorKind;
use crate::hir::model::*;
use crate::hir::{LoweringContext, SymbolId};
use crate::span::{DiagnosticCode, Span};
use crate::types::{
    CallableId, Mutability, PrimitiveType, TypeId, TypeKind, TypeRef, TypeRegistry,
};

impl<'a> LoweringContext<'a> {
    pub(in crate::hir) fn lower_expr(&mut self, expr: ExprAst, span: Span) -> HirExpr {
        let written = written_value(&expr);
        let mut lowered = self.lower_expr_at(expr, span);
        if let Some(written) = written {
            if matches!(
                self.types.resolve(lowered.ty.id),
                TypeKind::FunctionRef { .. }
            ) {
                lowered.span = self.written_at(lowered.span, &written);
            }
        }
        lowered
    }

    /// The place of `written` inside `span`, which may be the whole statement.
    fn written_at(&mut self, span: Span, written: &str) -> Span {
        let own = crate::module_loader::mangle_symbol(&self.current_module, "");
        let values = &self.symbols.part_spans.values;
        let Some(all) = values
            .get(written)
            .or_else(|| values.get(written.strip_prefix(&own)?))
        else {
            return span;
        };
        let start = (span.start_line, span.start_col);
        let end = (span.end_line, span.end_col);
        let inside: Vec<Span> = all
            .iter()
            .filter(|at| {
                at.file_id == span.file_id
                    && (at.start_line, at.start_col) >= start
                    && (at.end_line, at.end_col) <= end
            })
            .copied()
            .collect();
        if inside.is_empty() {
            return span;
        }
        // Operands are lowered in source order, so a repeated name takes turns.
        let turn = self
            .symbols
            .value_turns
            .entry((span, written.to_string()))
            .or_default();
        let at = inside[*turn % inside.len()];
        *turn += 1;
        at
    }

    fn lower_expr_at(&mut self, expr: ExprAst, span: Span) -> HirExpr {
        match expr {
            ExprAst::Literal(literal) => HirExpr {
                ty: literal_type(self.types, &literal),
                kind: HirExprKind::Literal(literal),
                span,
            },
            ExprAst::Variable(name) => self.lower_variable_expr(name, span),
            ExprAst::Binary { left, op, right } => self.lower_binary_expr(left, op, right, span),
            ExprAst::Unary { op, expr } => self.lower_unary_expr(op, expr, span),
            ExprAst::Call {
                callee,
                args,
                span: call_span,
                mut arg_spans,
            } => {
                // `sleep` is not written as a call: its argument takes the statement.
                if matches!(&*callee, ExprAst::Variable(name) if name == "logicodex_sleep") {
                    arg_spans = vec![span];
                }
                self.lower_call_expr(callee, args, call_span, arg_spans)
            }
            ExprAst::QualifiedCall {
                module,
                function,
                args,
            } => self.lower_qualified_call_expr(module, function, args, span),
            ExprAst::Index { base, index } => self.lower_index_expr(base, index, span),
            ExprAst::Part {
                base,
                start,
                end,
                inclusive,
            } => self.lower_part_expr(base, start, end, inclusive, span),
            ExprAst::ArrayLiteral {
                elements,
                element_spans,
            } => self.lower_array_literal_expr(elements, element_spans, span),
            ExprAst::ArrayFill {
                value,
                len,
                span: fill,
            } => self.lower_array_fill_expr(*value, *len, fill, span),
            ExprAst::EnumVariant { enum_name, variant } => {
                self.lower_enum_variant_expr(enum_name, variant, span)
            }
            ExprAst::ResultOk { value } => self.lower_result_ok_expr(value, span),
            ExprAst::ResultErr { value } => self.lower_result_err_expr(value, span),
            ExprAst::OptionSome { value } => self.lower_option_some_expr(value, span),
            ExprAst::Try {
                value,
                plan,
                operand,
                returned,
                span: try_span,
            } => self.lower_try_expr(*value, plan, operand, returned, try_span),
            ExprAst::OptionNone => HirExpr {
                kind: HirExprKind::OptionNone,
                ty: i64_ref(self.types),
                span,
            },
            ExprAst::Field { base, field } => self.lower_field_expr(base, field, span),
            ExprAst::Cast { expr, target } => self.lower_cast_expr(expr, target, span),
            // ─── Threading (A3) — lowered to HIR ───
            ExprAst::Spawn { actor_name, args } => self.lower_spawn_expr(actor_name, args, span),
            ExprAst::Join { actor_name } => HirExpr {
                kind: self.lower_join(actor_name, span),
                ty: unit_ref(self.types),
                span,
            },
            ExprAst::ChannelCreate { capacity } => self.lower_channel_create_expr(capacity, span),
            ExprAst::ChannelSend {
                channel_name,
                value,
            } => self.lower_channel_send_expr(channel_name, value, span),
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
            } => self.lower_channel_try_send_expr(channel_name, value, span),
            ExprAst::ChannelTryRecv { channel_name } => HirExpr {
                kind: HirExprKind::ChannelTryRecv { channel_name },
                ty: i64_ref(self.types), // Option<T> represented as i64 (0=None, else=Some)
                span,
            },
        }
    }

    fn lower_variable_expr(&mut self, name: String, span: Span) -> HirExpr {
        if let Some((local, ty)) = self.symbols.lookup_local(&name) {
            HirExpr {
                kind: HirExprKind::Local(local),
                ty,
                span,
            }
        } else if let Some(&(symbol, ty)) = self.symbols.constants.get(&name) {
            HirExpr {
                kind: HirExprKind::Global(symbol),
                ty,
                span,
            }
        } else if let Some(callable) = self
            .resolve_unqualified_callable(&name)
            .filter(|callable| self.is_function_value(*callable))
        {
            self.function_ref_expr(callable, span)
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

    /// Whether a callable may be named as a value: a user function or `extern`
    /// (the gate rejects the latter). Built-ins and constructors are not values.
    fn is_function_value(&self, callable: CallableId) -> bool {
        matches!(
            self.symbols.callable_policies.get(&callable),
            Some((
                HirCallableKind::Function | HirCallableKind::UserExtern,
                _,
                _
            ))
        )
    }

    /// The function-reference type of a callable's signature, when it is complete.
    fn function_ref_type(&mut self, callable: CallableId) -> Option<TypeRef> {
        let params = self.symbols.callable_params(callable)?.to_vec();
        let modes = self.symbols.callable_param_modes.get(&callable);
        let params = params
            .into_iter()
            .enumerate()
            .map(|(index, ty)| {
                let mode = modes.and_then(|modes| modes.get(index)).copied();
                (pass_mode(mode.unwrap_or_default()), ty)
            })
            .collect();
        let return_type = self.symbols.callable_return(callable)?;
        Some(TypeRef {
            id: self.types.intern(TypeKind::FunctionRef {
                params,
                return_type,
            }),
        })
    }

    pub(in crate::hir) fn function_ref_expr(
        &mut self,
        callable: CallableId,
        span: Span,
    ) -> HirExpr {
        let ty = self
            .function_ref_type(callable)
            .unwrap_or_else(|| unknown_ref(self.types));
        HirExpr {
            kind: HirExprKind::FunctionRef { callable },
            ty,
            span,
        }
    }

    fn lower_binary_expr(
        &mut self,
        left: Box<ExprAst>,
        op: BinaryOpAst,
        right: Box<ExprAst>,
        span: Span,
    ) -> HirExpr {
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

    /// `left op right` whose left side is lowered at its own span, so an error in
    /// it is reported where it is written, not where the comparison is.
    pub(in crate::hir) fn lower_comparison(
        &mut self,
        left: ExprAst,
        left_span: Span,
        op: BinaryOpAst,
        right: ExprAst,
        span: Span,
    ) -> HirExpr {
        let mut left = self.lower_expr(left, left_span);
        let mut right = self.lower_expr(right, span);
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

    fn lower_unary_expr(&mut self, op: UnaryOpAst, expr: Box<ExprAst>, span: Span) -> HirExpr {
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

    fn lower_call_expr(
        &mut self,
        callee: Box<ExprAst>,
        args: Vec<ExprAst>,
        call_span: Span,
        arg_spans: Vec<Span>,
    ) -> HirExpr {
        let raw_args = args.clone();
        let mut lowered_args: Vec<_> = args
            .into_iter()
            .enumerate()
            .map(|(index, arg)| {
                self.lower_expr(arg, arg_spans.get(index).copied().unwrap_or(call_span))
            })
            .collect();
        let callee = match *callee {
            ExprAst::Variable(name) if self.is_function_ref_local(&name) => ExprAst::Variable(name),
            ExprAst::Variable(name) => {
                return self.lower_named_call(name, lowered_args, raw_args, call_span)
            }
            other => other,
        };
        let name = written_callee(&callee);
        let callee = self.lower_expr(callee, call_span);
        if let TypeKind::FunctionRef {
            params,
            return_type,
        } = self.types.resolve(callee.ty.id).clone()
        {
            for (arg, (_, param)) in lowered_args.iter_mut().zip(&params) {
                retype_to_expected(self.types, arg, *param);
            }
            return HirExpr {
                kind: HirExprKind::CallRef {
                    name,
                    callee: Box::new(callee),
                    args: lowered_args,
                },
                ty: TypeRef { id: return_type },
                span: call_span,
            };
        }
        // A known field that holds no function is `semantic_gate`'s to report.
        if matches!(callee.kind, HirExprKind::Field { .. }) && callee.ty != unknown_ref(self.types)
        {
            return HirExpr {
                kind: HirExprKind::CallRef {
                    name,
                    callee: Box::new(callee),
                    args: lowered_args,
                },
                ty: unknown_ref(self.types),
                span: call_span,
            };
        }
        self.push_lowering_error(call_span, "hir.dynamic_callee_unsupported", &[]);
        HirExpr {
            kind: HirExprKind::Call {
                callee: CallableId(u32::MAX),
                args: lowered_args,
            },
            ty: unknown_ref(self.types),
            span: call_span,
        }
    }

    /// Whether `name` is a local that holds a function reference.
    fn is_function_ref_local(&self, name: &str) -> bool {
        self.symbols.lookup_local(name).is_some_and(|(_, ty)| {
            matches!(self.types.resolve(ty.id), TypeKind::FunctionRef { .. })
        })
    }

    fn lower_named_call(
        &mut self,
        name: String,
        mut lowered_args: Vec<HirExpr>,
        raw_args: Vec<ExprAst>,
        call_span: Span,
    ) -> HirExpr {
        let resolved = self.resolve_unqualified_callable(&name);
        if let (None, Some(swap)) = (resolved, exchange_intrinsic(&name)) {
            return self.lower_exchange(name, swap, lowered_args, call_span);
        }
        let callee_id = resolved.unwrap_or_else(|| {
            self.push_lowering_diagnostic(
                DiagnosticCode::UnknownFunction,
                call_span,
                "hir.function_not_found",
                &[("name", name.to_string())],
            );
            CallableId(u32::MAX)
        });
        // A tagged value lists the fields of every variant, so an argument does not
        // stand at the place of its own field; `semantic_gate` judges it by its variant.
        if self.types.tagged_variants(&name).is_none() {
            self.check_call_argument_enum_qualifiers(callee_id, &raw_args, call_span);
        }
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

    /// One builtin per spelling and result type, defined on first use so that
    /// no other `CallableId` moves. `semantic_gate` checks the arguments.
    fn lower_exchange(
        &mut self,
        name: String,
        swap: bool,
        mut args: Vec<HirExpr>,
        span: Span,
    ) -> HirExpr {
        if let [place, value] = args.as_mut_slice() {
            if !swap {
                retype_to_expected(self.types, value, place.ty.id);
            }
        }
        let (return_type, value_use) = if swap {
            let unit = self.types.primitive(PrimitiveType::Unit);
            (unit, HirCallableValueUse::StatementOnly)
        } else {
            let place = args.first().map(|a| a.ty.id);
            let mut ty = place.unwrap_or_else(|| self.types.primitive(PrimitiveType::I64));
            // `semantic_gate` rejects replacing a text view; typing the result
            // as the new value adds no second mismatch.
            if let (Some(TypeKind::TextView), Some(value)) = (self.types.get(ty), args.get(1)) {
                ty = value.ty.id;
            }
            (ty, HirCallableValueUse::Value)
        };
        let callee = self
            .symbols
            .define_callable(format!("{name}#{}", return_type.0));
        self.symbols.set_callable_params(callee, Vec::new());
        self.symbols.set_callable_param_enums(callee, Vec::new());
        self.symbols.set_callable_return(callee, return_type);
        self.symbols.set_callable_return_enum(callee, None);
        self.symbols
            .set_callable_policy(callee, HirCallableKind::Builtin, true, value_use);
        HirExpr {
            kind: HirExprKind::Call { callee, args },
            ty: TypeRef { id: return_type },
            span,
        }
    }

    /// `s.f(..)` with a local `s` is no module call: the message for the first name
    /// on the way that is no field. A channel keeps the message about functions.
    fn field_problem(
        &self,
        path: &str,
        last: &str,
    ) -> Option<(&'static str, Vec<(&'static str, String)>)> {
        let mut names = path.split('.');
        let (_, local) = self.symbols.lookup_local(names.next()?)?;
        let mut ty = local.id;
        for name in names.chain([last]) {
            let base = self.types.display_name(ty);
            let layout = match self.types.resolve(ty) {
                TypeKind::Struct(layout) => layout,
                TypeKind::Channel => return None,
                _ if ty == unknown_ref(self.types).id => return None,
                _ => {
                    return Some((
                        "semantic_gate.field_access_base_not_struct",
                        vec![("base", base)],
                    ))
                }
            };
            let fields = &self.types.get_struct_layout(*layout)?.fields;
            match fields.iter().find(|field| field.name == name) {
                Some(field) => ty = field.ty,
                None => {
                    return Some((
                        "semantic_gate.struct_field_not_found",
                        vec![("field", name.to_string()), ("base", base)],
                    ))
                }
            }
        }
        None
    }

    fn lower_qualified_call_expr(
        &mut self,
        module: String,
        function: String,
        args: Vec<ExprAst>,
        span: Span,
    ) -> HirExpr {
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
        let looked_up = self.symbols.lookup_callable(&mangled);
        let not_imported = self
            .symbols
            .file_imports
            .as_ref()
            .is_some_and(|imports| !imports.contains(&module))
            && (looked_up.is_some() || self.symbols.graph_modules.contains(&module));
        if not_imported {
            self.push_lowering_diagnostic(
                DiagnosticCode::UnknownName,
                span,
                "hir.module_not_imported",
                &[("module", module.to_string())],
            );
            return HirExpr {
                kind: HirExprKind::Call {
                    callee: CallableId(u32::MAX),
                    args: lowered_args,
                },
                ty: unknown_ref(self.types),
                span,
            };
        }
        let callee_id = looked_up.unwrap_or_else(|| {
            if let Some((key, fields)) = self.field_problem(&module, &function) {
                self.push_lowering_diagnostic(DiagnosticCode::UnknownFunction, span, key, &fields);
                return CallableId(u32::MAX);
            }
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
            self.push_lowering_diagnostic(
                DiagnosticCode::PrivateItemAccess,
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

    fn lower_index_expr(&mut self, base: Box<ExprAst>, index: Box<ExprAst>, span: Span) -> HirExpr {
        let base = self.lower_expr(*base, span);
        let index = self.lower_expr(*index, span);
        let element_ty = match self.types.resolve(base.ty.id) {
            TypeKind::Array { element, .. } | TypeKind::Slice { element } => {
                TypeRef { id: *element }
            }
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

    fn lower_part_expr(
        &mut self,
        base: Box<ExprAst>,
        start: Box<ExprAst>,
        end: Box<ExprAst>,
        inclusive: bool,
        span: Span,
    ) -> HirExpr {
        let root = root_name(&base);
        let base = self.lower_expr(*base, span);
        let start = self.lower_expr(*start, span);
        let end = self.lower_expr(*end, span);
        let ty = match *self.types.resolve(base.ty.id) {
            TypeKind::Array { element, .. } | TypeKind::Slice { element } => TypeRef {
                id: self.types.intern(TypeKind::Slice { element }),
            },
            TypeKind::OwnedText { .. } | TypeKind::TextView => TypeRef {
                id: self.types.intern(TypeKind::TextView),
            },
            _ => unknown_ref(self.types),
        };
        HirExpr {
            kind: HirExprKind::Part {
                base: Box::new(base),
                start: Box::new(start),
                end: Box::new(end),
                inclusive,
                root,
            },
            ty,
            span,
        }
    }

    fn lower_array_literal_expr(
        &mut self,
        elements: Vec<ExprAst>,
        element_spans: Vec<Span>,
        span: Span,
    ) -> HirExpr {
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

    fn lower_array_fill_expr(
        &mut self,
        value: ExprAst,
        len: ExprAst,
        fill: Span,
        span: Span,
    ) -> HirExpr {
        let (value_span, len_span) = match self.symbols.part_spans.parts.get(&fill) {
            Some(parts) if parts.len() == 2 => (parts[0], parts[1]),
            _ => (span, span),
        };
        let value = self.lower_expr(value, value_span);
        let len = self.fill_length(len, len_span);
        let array_id = self.types.intern(TypeKind::Array {
            element: value.ty.id,
            len,
        });
        HirExpr {
            kind: HirExprKind::ArrayFill {
                value: Box::new(value),
            },
            ty: TypeRef { id: array_id },
            span,
        }
    }

    /// The `N` of `[v; N]`: a constant integer expression. 0 after an error.
    fn fill_length(&mut self, length: ExprAst, span: Span) -> usize {
        let shown = match &length {
            ExprAst::Variable(name) => name.clone(),
            _ => "...".to_string(),
        };
        let reported = self.diagnostics.len();
        let value = self.lower_expr(length, span);
        if self.diagnostics.len() > reported {
            return 0;
        }
        let constant = HirConst {
            symbol: SymbolId(u32::MAX),
            name: String::new(),
            ty: value.ty,
            value,
            is_public: false,
        };
        let (literals, errors) = crate::hir::const_eval::evaluate_constants(
            self.types,
            &[(&constant, span)],
            &self.symbols.constant_literals,
        );
        let (code, shown) = match literals.get(&constant.symbol) {
            Some(literal) if errors.is_empty() => {
                match crate::hir::const_eval::array_length(literal) {
                    Ok(len) => return len,
                    Err(ConstErrorKind::ArrayLengthOutOfRange { value }) => {
                        (DiagnosticCode::LiteralOutOfRange, value.to_string())
                    }
                    Err(_) => (DiagnosticCode::TypeMismatch, shown),
                }
            }
            _ => (DiagnosticCode::TypeMismatch, shown),
        };
        // A constant that failed to fold is the cause, and has its own diagnostic.
        self.report_constant_failures();
        if self.diagnostics.len() == reported {
            self.push_lowering_diagnostic(
                code,
                span,
                "hir.array_length_invalid",
                &[("length", shown)],
            );
        }
        0
    }

    fn lower_enum_variant_expr(
        &mut self,
        enum_name: String,
        variant: String,
        span: Span,
    ) -> HirExpr {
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

        let ty = if self.types.has_enum(&enum_name) {
            self.types.enum_type(&enum_name)
        } else {
            self.types.primitive(PrimitiveType::I64)
        };
        HirExpr {
            kind: HirExprKind::Literal(LiteralAst::Integer(tag)),
            ty: TypeRef { id: ty },
            span,
        }
    }

    fn lower_result_ok_expr(&mut self, value: Box<ExprAst>, span: Span) -> HirExpr {
        let value = self.lower_expr(*value, span);
        HirExpr {
            kind: HirExprKind::ResultOk {
                value: Box::new(value),
            },
            ty: i64_ref(self.types),
            span,
        }
    }

    fn lower_result_err_expr(&mut self, value: Box<ExprAst>, span: Span) -> HirExpr {
        let value = self.lower_expr(*value, span);
        HirExpr {
            kind: HirExprKind::ResultErr {
                value: Box::new(value),
            },
            ty: i64_ref(self.types),
            span,
        }
    }

    fn lower_option_some_expr(&mut self, value: Box<ExprAst>, span: Span) -> HirExpr {
        let value = self.lower_expr(*value, span);
        HirExpr {
            kind: HirExprKind::OptionSome {
                value: Box::new(value),
            },
            ty: i64_ref(self.types),
            span,
        }
    }

    fn lower_field_expr(&mut self, base: Box<ExprAst>, field: String, span: Span) -> HirExpr {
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

    fn lower_cast_expr(&mut self, expr: Box<ExprAst>, target: TypeAst, span: Span) -> HirExpr {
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

    fn resolve_actor(&mut self, actor_name: &str, span: Span) -> CallableId {
        self.resolve_unqualified_callable(&format!("__actor_{actor_name}"))
            .unwrap_or_else(|| {
                self.push_lowering_diagnostic(
                    DiagnosticCode::UnknownFunction,
                    span,
                    "hir.actor_not_defined",
                    &[("actor_name", actor_name.to_string())],
                );
                CallableId(u32::MAX)
            })
    }

    fn lower_spawn_expr(&mut self, actor_name: String, args: Vec<ExprAst>, span: Span) -> HirExpr {
        // Copy the exact CallableId the pre-pass assigned to the actor's
        // lowered function `__actor_<name>`; never allocate one here.
        let actor_callable = self.resolve_actor(&actor_name, span);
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

    /// `join` of a name that is no actor has nothing to wait for: an error.
    fn lower_join(&mut self, actor_name: String, span: Span) -> HirExprKind {
        self.resolve_actor(&actor_name, span);
        HirExprKind::Join { actor_name }
    }

    fn lower_channel_create_expr(&mut self, capacity: Box<ExprAst>, span: Span) -> HirExpr {
        let lowered = self.lower_expr(*capacity, span);
        HirExpr {
            kind: HirExprKind::ChannelCreate {
                capacity: Box::new(lowered),
            },
            ty: TypeRef {
                id: self.types.intern(TypeKind::Channel),
            },
            span,
        }
    }

    fn lower_channel_send_expr(
        &mut self,
        channel_name: String,
        value: Box<ExprAst>,
        span: Span,
    ) -> HirExpr {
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

    fn lower_channel_try_send_expr(
        &mut self,
        channel_name: String,
        value: Box<ExprAst>,
        span: Span,
    ) -> HirExpr {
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
pub(super) fn retype_lpe_operand(registry: &TypeRegistry, left: &mut HirExpr, right: &mut HirExpr) {
    match (is_lpe(registry, left), is_lpe(registry, right)) {
        (true, false) if is_integer_ty(registry, right.ty.id) => retype_lpe(left, right.ty.id),
        (false, true) if is_integer_ty(registry, left.ty.id) => retype_lpe(right, left.ty.id),
        _ => {}
    }
}

/// Rule A item 1: an LPE flowing into a place of integer type takes that type.
/// Array elements and `Some`/`Ok`/`Err` payloads are reached through the
/// expected aggregate type.
pub(in crate::hir) fn retype_to_expected(
    registry: &TypeRegistry,
    expr: &mut HirExpr,
    expected: TypeId,
) {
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
        (HirExprKind::ArrayFill { value }, TypeKind::Array { element, len }) if matches!(registry.resolve(expr.ty.id), TypeKind::Array { len: found, .. } if found == len) =>
        {
            let element = *element;
            retype_to_expected(registry, value, element);
            if value.ty.id == element {
                expr.ty = TypeRef { id: expected };
            }
        }
        _ => {}
    }
}

/// `return` values flow into the function's declared return type.
pub(in crate::hir) fn retype_block_returns(
    registry: &TypeRegistry,
    block: &mut HirBlock,
    expected: TypeId,
) {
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
pub(in crate::hir) fn unit_ref(registry: &TypeRegistry) -> TypeRef {
    TypeRef {
        id: registry.primitive(PrimitiveType::Unit),
    }
}
pub(in crate::hir) fn i64_ref(registry: &TypeRegistry) -> TypeRef {
    TypeRef {
        id: registry.primitive(PrimitiveType::I64),
    }
}
pub(in crate::hir) fn unknown_ref(registry: &TypeRegistry) -> TypeRef {
    TypeRef {
        id: registry.unknown(),
    }
}

pub(in crate::hir) fn lower_expr_ast(expr: ast::Expr) -> ExprAst {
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
        ast::Expr::Index { base, index } => {
            let base = Box::new(lower_expr_ast(*base));
            match *index {
                ast::Expr::Range {
                    start,
                    end,
                    inclusive,
                } => ExprAst::Part {
                    inclusive,
                    base,
                    start: Box::new(lower_expr_ast(*start)),
                    end: Box::new(lower_expr_ast(*end)),
                },
                index => ExprAst::Index {
                    base,
                    index: Box::new(lower_expr_ast(index)),
                },
            }
        }
        ast::Expr::ArrayLiteral {
            elements,
            element_spans,
        } => ExprAst::ArrayLiteral {
            elements: elements.into_iter().map(lower_expr_ast).collect(),
            element_spans,
        },
        ast::Expr::ArrayFill { value, len, span } => ExprAst::ArrayFill {
            value: Box::new(lower_expr_ast(*value)),
            len: Box::new(lower_expr_ast(*len)),
            span,
        },
        ast::Expr::Grouped(inner) => lower_expr_ast(*inner),
        ast::Expr::Try { value, span } => ExprAst::Try {
            value: Box::new(lower_expr_ast(*value)),
            plan: None,
            operand: None,
            returned: None,
            span,
        },
        ast::Expr::TryTyped {
            value,
            plan,
            operand,
            returned,
            span,
        } => ExprAst::Try {
            value: Box::new(lower_expr_ast(*value)),
            plan: plan.map(|plan| {
                Box::new(TryPlanAst {
                    hold: plan.hold,
                    test: lower_expr_ast(plan.test),
                    failure: plan.failure.map(lower_expr_ast),
                    payload: lower_expr_ast(plan.payload),
                })
            }),
            operand,
            returned,
            span,
        },
        ast::Expr::Range { .. } => super::statements::unlowered_form("range outside `for`"),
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
                _ => unlowered_form("unknown unary operator"),
            };
            ExprAst::Unary {
                op: mapped,
                expr: Box::new(lower_expr_ast(*operand)),
            }
        }
        // Plain-enum payloads are rejected before lowering.
        ast::Expr::EnumConstruct {
            enum_name,
            variant,
            args,
            ..
        } if args.is_empty() => ExprAst::EnumVariant { enum_name, variant },
        ast::Expr::EnumConstruct { .. } => ExprAst::Literal(LiteralAst::Unit),
        ast::Expr::QualifiedEnumConstruct { .. } => {
            unlowered_form("unresolved qualified enum value")
        }
        // The parser never builds a method call.
        ast::Expr::MethodCall { .. } => unlowered_form("method call"),
    }
}

pub(in crate::hir) fn lower_binary_op(op: ast::BinaryOp) -> BinaryOpAst {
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

/// The variable a place starts from, as written.
fn root_name(expr: &ExprAst) -> String {
    match expr {
        ExprAst::Variable(name) => name.clone(),
        ExprAst::Field { base, .. } | ExprAst::Index { base, .. } | ExprAst::Part { base, .. } => {
            root_name(base)
        }
        _ => String::new(),
    }
}

/// The name a call through a value is written with: `op` in `op(1)`, `table`
/// in `table[i](1)`. The result of another call has none.
fn written_callee(callee: &ExprAst) -> Option<String> {
    match callee {
        ExprAst::Variable(name) => Some(name.clone()),
        ExprAst::Index { base, .. } => written_callee(base),
        ExprAst::Field { base, field } => Some(format!("{}.{field}", written_callee(base)?)),
        _ => None,
    }
}

/// The key under which the parser recorded where `expr` stands.
fn written_value(expr: &ExprAst) -> Option<String> {
    match expr {
        ExprAst::Variable(name) => Some(name.clone()),
        ExprAst::Field { .. } => written_callee(expr),
        ExprAst::Index { base, .. } => Some(format!("{}[]", written_callee(base)?)),
        ExprAst::QualifiedCall {
            module, function, ..
        } => Some(format!("{module}.{function}()")),
        _ => None,
    }
}
