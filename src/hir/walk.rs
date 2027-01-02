//! Monomorphization walk: monomorphize() entry and traversal of AST items. Instantiation rules live in lowering/generics.rs; keep this traversal free of type decisions.
use super::lowering::generics::{
    defer_builtin_arms, GenericEnumDef, GenericFnDef, GenericStructDef, Monomorphizer,
};
use crate::ast;
use crate::hir::builtins::*;
use crate::hir::HirMatchScrutinee;
use crate::span::{Diagnostic, DiagnosticCode, Span};
use std::collections::HashMap;
impl Monomorphizer {
    fn walk_block(&mut self, stmts: &mut Vec<ast::Stmt>) {
        self.scopes.push(HashMap::new());
        self.walk_stmts(stmts);
        self.scopes.pop();
    }

    pub(in crate::hir) fn walk_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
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
        // An error inside the statement is reported there, not at an earlier one.
        let at = match &*stmt {
            Stmt::If { condition_span, .. } => *condition_span,
            other => crate::hir::lowering::statements::ast_stmt_span(other),
        };
        if at != Span::unknown() {
            self.span = at;
        }
        match stmt {
            Stmt::Const { .. } => {}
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
                let downstream_rejected = self.rejected_downstream(value);
                let inferred = self.walk_expr(value, expected.as_ref());
                let name = name.clone();
                self.reject_reserved_name(&name);
                self.record_unknown_binding(&name, value, inferred.is_none());
                if inferred.is_none() && downstream_rejected {
                    self.rejected_bindings.insert(name.clone());
                }
                // A local of unknown type still hides an integer parameter.
                let hides = self.subst.contains_key(&name);
                let ty = expected
                    .or(inferred)
                    .or_else(|| hides.then(invalid_binding_type));
                self.define(&name, ty);
            }
            Stmt::Print { value, .. } | Stmt::ExprStmt { value, .. } => {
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
            Stmt::While {
                condition, body, ..
            } => {
                self.walk_expr(condition, None);
                self.walk_block(body);
            }
            Stmt::Loop { body, .. }
            | Stmt::UnsafeBlock { body, .. }
            | Stmt::HardwareZone { body, .. } => self.walk_block(body),
            Stmt::Block { body, .. } => self.walk_block(body),
            Stmt::For {
                variable,
                iterable,
                body,
                ..
            } => {
                let ty = self.walk_expr(iterable, None);
                self.scopes.push(HashMap::new());
                let variable = variable.clone();
                self.reject_reserved_name(&variable);
                self.define(&variable, ty.or(Some(ast::Type::I64)));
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
            }
            | Stmt::CompoundAssign {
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
            Stmt::Match { value, arms, span } => return self.walk_match(value, arms, *span),
            // A hardware variable is a local like any other to the code after it.
            Stmt::HardwareDecl { name, ty, span, .. } => {
                self.span = *span;
                *ty = self.resolve_type(ty);
                self.reject_reserved_name(name);
                self.define(name, Some(ty.clone()));
                self.hardware_names.insert(name.clone());
            }
            Stmt::Use { .. }
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::EnumDecl { .. }
            | Stmt::ExternBlock { .. }
            | Stmt::Service { .. }
            | Stmt::TestFunction { .. }
            | Stmt::GenericFunction { .. }
            | Stmt::GenericStructDecl { .. }
            | Stmt::GenericEnumDecl { .. } => {}
        }
        None
    }

    /// A hardware variable or one of its elements. By name: where another local
    /// hides it, a kept value is only one copy more.
    fn is_hardware(&self, place: &ast::Expr) -> bool {
        match place {
            ast::Expr::Variable(name) => {
                self.hardware_names.contains(name)
                    && self.lookup(name).is_some_and(|ty| is_integer(&ty))
            }
            ast::Expr::Index { base, .. } => {
                matches!(&**base, ast::Expr::Variable(name) if self.hardware_names.contains(name)
                    && matches!(self.lookup(name), Some(ast::Type::Array { element, .. }) if is_integer(&element)))
            }
            _ => false,
        }
    }

    fn walk_match(
        &mut self,
        value: &mut ast::Expr,
        arms: &mut Vec<ast::MatchArm>,
        match_span: Span,
    ) -> Option<Vec<ast::Stmt>> {
        use ast::{MatchPattern, Stmt};
        let value_span = self
            .part_spans
            .get(&match_span)
            .and_then(|parts| parts.first().copied())
            .unwrap_or(match_span);
        self.span = value_span;
        // An imported module types a bare `None` as `Option<I64>`; matching it
        // has no type to infer there either, as in the root file.
        if self.imported && matches!(value, ast::Expr::None) {
            self.error(
                DiagnosticCode::GenericTypeNotInferred,
                "hir.generic_type_not_inferred",
                &[
                    ("generic", "Option".to_string()),
                    ("parameter", "T".to_string()),
                ],
            );
            return None;
        }
        let scrutinee = self.walk_expr(value, None).map(|ty| self.resolve_type(&ty));
        self.unknown_match_diagnostic(value, scrutinee.is_none());
        self.record_match_scrutinee(match_span, scrutinee.as_ref());
        // A `match` reads a device once. A variable is a place that each arm
        // tests again; a cast to its own type is a value, which is kept.
        if let Some(ty) = scrutinee.as_ref().filter(|_| self.is_hardware(value)) {
            let read = std::mem::replace(value, ast::Expr::None);
            *value = ast::Expr::Cast {
                expr: Box::new(read),
                target: ty.clone(),
            };
        }
        if self.rejected_downstream(value) {
            defer_builtin_arms(arms, scrutinee == Some(ast::Type::Bool));
            self.match_scrutinees
                .insert(match_span, HirMatchScrutinee::Rejected);
        } else if self.builtin_generic_of(scrutinee.as_ref()).is_some() {
            // On an enum instance the built-in patterns are ordinary variants.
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
                    bindings: binding.into_iter().collect(),
                };
            }
        } else if let Some(generic) = arms.iter().find_map(|arm| match &arm.pattern {
            MatchPattern::Some { .. } | MatchPattern::None => Some("Option"),
            MatchPattern::Ok { .. } | MatchPattern::Err { .. } => Some("Result"),
            _ => None,
        }) {
            if let ast::Expr::Variable(name) = value {
                if self.binding_rejected_downstream(name) {
                    defer_builtin_arms(arms, false);
                    self.match_scrutinees
                        .insert(match_span, HirMatchScrutinee::Rejected);
                    return None;
                }
            }
            // Built-in patterns exist only on instances: nothing converts to one.
            // Every arm stays, as written, for `semantic_gate` to judge.
            if scrutinee.is_some() {
                self.keep_arms(arms);
            } else if self.diagnostics.is_empty() {
                self.span = match_span;
                let parameter = if generic == "Option" { "T" } else { "T, E" };
                self.error(
                    DiagnosticCode::GenericTypeNotInferred,
                    "hir.generic_type_not_inferred",
                    &[
                        ("generic", generic.to_string()),
                        ("parameter", parameter.to_string()),
                    ],
                );
            }
            return None;
        }

        // Variant patterns of enums without values keep their existing lowering.
        let variant_enum = arms.iter().find_map(|arm| match &arm.pattern {
            MatchPattern::Variant { enum_name, .. } if self.enums.contains_key(enum_name) => {
                Some(enum_name.clone())
            }
            _ => None,
        });
        let Some(enum_name) = variant_enum else {
            // A plain enum holds no values: an arm that names some is the gate's to judge,
            // and its body still sees the names it wrote.
            self.keep_arms(arms);
            return None;
        };
        let instance = match &scrutinee {
            Some(ast::Type::Named(name)) if self.enum_instances.contains_key(name) => name.clone(),
            Some(_) => {
                // Not an instance: `semantic_gate` judges every arm.
                self.keep_arms(arms);
                return None;
            }
            None => {
                if self.diagnostics.is_empty() {
                    self.error(
                        DiagnosticCode::GenericTypeNotInferred,
                        "hir.generic_type_not_inferred",
                        &[("generic", enum_name), ("parameter", "match".to_string())],
                    );
                }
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

        // The arms stay arms: `semantic_gate` checks them, then branches are made.
        let mut kept: Vec<ast::MatchArm> = Vec::new();
        for arm in std::mem::take(arms) {
            let mut body = arm.body;
            match arm.pattern {
                MatchPattern::Variant {
                    enum_name,
                    variant,
                    bindings,
                } if enum_name == info.generic => {
                    let Some(index) = variants.iter().position(|v| v.name == variant) else {
                        // Not a variant of this enum: `semantic_gate` says so.
                        kept.push(self.keep_arm(ast::MatchArm {
                            pattern: MatchPattern::Variant {
                                enum_name,
                                variant,
                                bindings,
                            },
                            body,
                            span: arm.span,
                        }));
                        continue;
                    };
                    self.scopes.push(HashMap::new());
                    let mut bound = Vec::new();
                    let values = &info.payloads[index];
                    // A name the variant has no value for is still bound, to a type
                    // that is unknown; `semantic_gate` judges the number of names.
                    for (value, name) in bindings.iter().enumerate() {
                        self.reject_reserved_name(name);
                        let (ty, init) = match values.get(value) {
                            Some(ty) => (ty.clone(), field(payload_field(index, value))),
                            None => (invalid_binding_type(), ast::Expr::Integer(0)),
                        };
                        self.define(name, Some(ty.clone()));
                        bound.push(Stmt::Let {
                            name: name.clone(),
                            declared_type: Some(ty),
                            value: init,
                            span: self.span,
                            initializer_span: self.span,
                        });
                    }
                    self.walk_stmts(&mut body);
                    self.scopes.pop();
                    bound.extend(body);
                    kept.push(ast::MatchArm {
                        pattern: MatchPattern::Variant {
                            enum_name,
                            variant,
                            bindings,
                        },
                        body: bound,
                        span: arm.span,
                    });
                }
                MatchPattern::Wildcard => {
                    self.walk_block(&mut body);
                    kept.push(ast::MatchArm {
                        pattern: MatchPattern::Wildcard,
                        body,
                        span: arm.span,
                    });
                }
                // Another enum's arm: `semantic_gate` judges whether it fits.
                pattern @ MatchPattern::Variant { .. } => kept.push(self.keep_arm(ast::MatchArm {
                    pattern,
                    body,
                    span: arm.span,
                })),
                // Not a variant: `semantic_gate` judges whether it fits.
                MatchPattern::Literal(literal) => {
                    self.walk_block(&mut body);
                    kept.push(ast::MatchArm {
                        pattern: MatchPattern::Literal(literal),
                        body,
                        span: arm.span,
                    });
                }
                _ => self.error(
                    DiagnosticCode::ParserUnsupportedFeature,
                    "hir.generic_pattern_unsupported",
                    &[("enum_name", info.generic.clone())],
                ),
            }
        }
        let mut replacement = vec![Stmt::Let {
            name: tmp.clone(),
            declared_type: Some(ast::Type::Named(instance)),
            value: std::mem::replace(value, ast::Expr::None),
            span: match_span,
            initializer_span: value_span,
        }];
        replacement.push(Stmt::Match {
            value: *tmp_expr(),
            arms: kept,
            span: match_span,
        });
        Some(replacement)
    }

    /// Remembers what `match_span` matches. Two answers make it unknown, as in
    /// the instances of one generic function.
    fn record_match_scrutinee(&mut self, match_span: Span, scrutinee: Option<&ast::Type>) {
        let kind = match scrutinee {
            // `IoError` is declared after the program that names it.
            Some(ast::Type::Named(name))
                if self.plain_enums.contains_key(name) || name == IO_ERROR =>
            {
                HirMatchScrutinee::PlainEnum(name.clone())
            }
            Some(_) => HirMatchScrutinee::Other,
            None => HirMatchScrutinee::Unknown,
        };
        let known = self
            .match_scrutinees
            .entry(match_span)
            .or_insert(kind.clone());
        if *known != kind {
            *known = HirMatchScrutinee::Unknown;
        }
    }

    /// Every arm of a match whose value is not an instance of the enum it names.
    fn keep_arms(&mut self, arms: &mut Vec<ast::MatchArm>) {
        let owned = std::mem::take(arms);
        *arms = owned.into_iter().map(|arm| self.keep_arm(arm)).collect();
    }

    /// An arm kept whole for `semantic_gate`. A built-in pattern becomes the
    /// variant it names; a binding of an arm that may not fit gets an
    /// unknown type, so its body is still checked. Nothing here judges the arm.
    fn keep_arm(&mut self, mut arm: ast::MatchArm) -> ast::MatchArm {
        use ast::MatchPattern;
        let (enum_name, variant, bindings) = match &arm.pattern {
            MatchPattern::Some { binding } => ("Option", "Some", vec![binding.clone()]),
            MatchPattern::None => ("Option", "None", Vec::new()),
            MatchPattern::Ok { binding } => ("Result", "Ok", vec![binding.clone()]),
            MatchPattern::Err { binding } => ("Result", "Err", vec![binding.clone()]),
            MatchPattern::Variant {
                enum_name,
                variant,
                bindings,
            } => (enum_name.as_str(), variant.as_str(), bindings.clone()),
            _ => {
                self.walk_block(&mut arm.body);
                return arm;
            }
        };
        arm.pattern = MatchPattern::Variant {
            enum_name: enum_name.to_string(),
            variant: variant.to_string(),
            bindings: bindings.clone(),
        };
        for name in bindings.into_iter().rev() {
            arm.body.insert(
                0,
                ast::Stmt::Let {
                    name,
                    declared_type: Some(invalid_binding_type()),
                    value: ast::Expr::Integer(0),
                    span: Span::unknown(),
                    initializer_span: Span::unknown(),
                },
            );
        }
        self.walk_block(&mut arm.body);
        arm
    }

    // ----- expressions ---------------------------------------------------
    fn walk_exprs(&mut self, exprs: &mut [ast::Expr]) {
        for expr in exprs {
            self.walk_expr(expr, None);
        }
    }

    /// Walk and rewrite one expression, returning its concrete type when it
    /// can be determined from the arguments alone (GN-3).
    pub(in crate::hir) fn walk_expr(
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
                if matches!(target, Type::Option { .. } | Type::Result { .. }) {
                    *target = self.resolve_type(target);
                }
                Some(target.clone())
            }
            Expr::Boolean(_) => Some(Type::Bool),
            // An integer parameter that no local hides is an `I64` constant.
            Expr::Variable(name)
                if self.scopes.iter().all(|scope| !scope.contains_key(name))
                    && matches!(self.subst.get(name), Some(Type::ConstArg { .. })) =>
            {
                let Some(Type::ConstArg { value }) = self.subst.get(name) else {
                    return None;
                };
                *expr = Expr::TypedInteger {
                    value: i128::from(*value),
                    ty: Type::I64,
                };
                Some(Type::I64)
            }
            Expr::Variable(name) => {
                if self.lookup(name).is_none()
                    && self
                        .fns
                        .get(name.as_str())
                        .is_some_and(|def| !def.type_params.is_empty())
                {
                    let name = name.clone();
                    return self.instantiate_function_value(&name, expected, expr);
                }
                self.lookup(name).or_else(|| {
                    let ty = self.function_refs.get(name.as_str()).cloned()?;
                    Some(self.resolve_type(&ty))
                })
            }
            Expr::Grouped(inner) => self.walk_expr(inner, expected),
            Expr::Call {
                callee, args, span, ..
            } => {
                self.span = *span;
                let name = match &**callee {
                    Expr::Variable(name) => Some(name.clone()),
                    _ => None,
                };
                // A call through a value has the result of the value's type.
                let through = match &name {
                    Some(name) => self.lookup(name),
                    None => self.walk_expr(callee, None),
                };
                if let Some(Type::FunctionRef {
                    params,
                    return_type,
                }) = through
                {
                    for (index, arg) in args.iter_mut().enumerate() {
                        self.walk_expr(arg, params.get(index).map(|(_, ty)| ty));
                    }
                    self.span = *span;
                    return Some(return_type.map_or_else(unit_type, |ty| *ty));
                }
                if let Some(name) = name {
                    if self.generic_structs.contains_key(&name) {
                        let (instance, ty) =
                            self.construct(&name, "", args, expected, *span, None)?;
                        **callee = instance;
                        return Some(ty);
                    }
                    if self.fns.contains_key(&name) {
                        let types: Vec<Option<Type>> =
                            args.iter_mut().map(|a| self.walk_expr(a, None)).collect();
                        self.span = *span;
                        return self.instantiate_call(&name, &types, callee);
                    }
                    // Its values are stored under its name, which is no call.
                    if self.is_payload_enum(&name) {
                        self.walk_exprs(args);
                        self.error(
                            DiagnosticCode::UnknownFunction,
                            "hir.function_not_found",
                            &[("name", name)],
                        );
                        return None;
                    }
                    if let Some(swap) = self.exchange_call(&name) {
                        let mut first = None;
                        for arg in args.iter_mut() {
                            let ty = self.walk_expr(arg, first.as_ref());
                            first = first.or(ty);
                        }
                        return if swap { Some(unit_type()) } else { first };
                    }
                    if let Some(result) = self.builtin_return(&name) {
                        self.walk_exprs(args);
                        return Some(result);
                    }
                    let signature = self.signatures.get(&name).cloned();
                    let fields: Option<Vec<Type>> = self
                        .struct_fields
                        .get(&name)
                        .map(|fields| fields.iter().map(|f| f.1.clone()).collect());
                    let params = signature.as_ref().map(|s| &s.0).or(fields.as_ref());
                    for (index, arg) in args.iter_mut().enumerate() {
                        let expected = params
                            .and_then(|params| params.get(index))
                            .map(|t| self.resolve_type(t));
                        self.walk_expr(arg, expected.as_ref());
                    }
                    if let Some((_, ret)) = signature {
                        return Some(ret.map_or_else(unit_type, |t| self.resolve_type(&t)));
                    }
                    if fields.is_some() || self.structs.contains(&name) {
                        return Some(Type::Named(name));
                    }
                    return None;
                }
                self.walk_exprs(args);
                None
            }
            Expr::EnumConstruct { .. } | Expr::EnumVariant { .. } => {
                let (enum_name, variant, mut args, span) = match take_expr(expr) {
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
                    // An imported module gets `IoError` only through an I/O call.
                    if enum_name == IO_ERROR && !self.imported {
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
                let right_ty = self.walk_expr(right, left_ty.as_ref());
                match op {
                    BinaryOp::Greater
                    | BinaryOp::GreaterEqual
                    | BinaryOp::Less
                    | BinaryOp::LessEqual
                    | BinaryOp::Equal
                    | BinaryOp::NotEqual
                    | BinaryOp::And
                    | BinaryOp::Or => Some(Type::Bool),
                    // An untyped literal adapts to the other operand.
                    _ if is_untyped_literal(left) => right_ty,
                    _ => left_ty,
                }
            }
            Expr::Range { start, end, .. } => {
                let start_ty = self.walk_expr(start, None);
                let end_ty = self.walk_expr(end, start_ty.as_ref());
                if is_untyped_literal(start) {
                    end_ty
                } else {
                    start_ty
                }
            }
            Expr::Unary { operand, .. } => self.walk_expr(operand, None),
            Expr::Index { base, index } => {
                let base_ty = self.walk_expr(base, None);
                self.walk_expr(index, None);
                // A part has the kind of its base.
                if matches!(**index, Expr::Range { .. }) {
                    return base_ty;
                }
                match base_ty {
                    Some(
                        Type::Array { element, .. }
                        | Type::ArrayNamed { element, .. }
                        | Type::Slice { element }
                        | Type::Buffer { element }
                        | Type::Pointer(element),
                    ) => Some(self.resolve_type(&element)),
                    _ => None,
                }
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
                if crate::module_loader::is_reserved_symbol(&owner) {
                    return Some(ty);
                }
                Some(self.resolve_type(&ty))
            }
            Expr::QualifiedCall {
                module,
                function,
                args,
            } => {
                if let Some(callee) = self.field_callee(module, function) {
                    let args = std::mem::take(args);
                    *expr = Expr::Call {
                        callee: Box::new(callee),
                        arg_spans: vec![self.span; args.len()],
                        args,
                        span: self.span,
                    };
                    return self.walk_expr(expr, expected);
                }
                // Exported types are already resolved: never resolve them again.
                let signature = self.signatures.get(&format!("{module}.{function}"));
                let (params, ret) = signature.cloned().unzip();
                for (index, arg) in args.iter_mut().enumerate() {
                    let expected = params.as_ref().and_then(|p: &Vec<Type>| p.get(index));
                    self.opaque_param = params.is_none();
                    self.walk_expr(arg, expected);
                    self.opaque_param = false;
                }
                ret.map(|ret| ret.unwrap_or_else(unit_type))
            }
            Expr::ArrayLiteral { elements, .. } => {
                // Untyped literals adapt to the first element that has a type.
                let (mut typed, mut literal) = (None, None);
                // A generic function in an array of references is fixed by its type.
                let element_type = match expected {
                    Some(Type::Array { element, .. } | Type::ArrayNamed { element, .. })
                        if matches!(&**element, Type::FunctionRef { .. })
                            || matches!(&**element, Type::Named(name)
                                if self.struct_instances.contains_key(name)) =>
                    {
                        Some((**element).clone())
                    }
                    _ => None,
                };
                for element in elements.iter_mut() {
                    let own = self.annotated_element(element, expected);
                    let ty = self.walk_expr(element, element_type.as_ref().or(own.as_ref()));
                    if is_untyped_literal(element) {
                        literal = literal.or(ty);
                    } else {
                        typed = typed.or(ty);
                    }
                }
                typed.or(literal).map(|ty| Type::Array {
                    element: Box::new(ty),
                    len: elements.len(),
                })
            }
            Expr::ArrayFill { value, len, .. } => {
                let element_type = match expected {
                    Some(Type::Array { element, .. } | Type::ArrayNamed { element, .. })
                        if matches!(&**element, Type::FunctionRef { .. })
                            || matches!(&**element, Type::Named(name)
                                if self.struct_instances.contains_key(name)) =>
                    {
                        Some((**element).clone())
                    }
                    _ => self.annotated_element(value, expected),
                };
                let ty = self.walk_expr(value, element_type.as_ref());
                self.walk_expr(len, None);
                let element = Box::new(ty?);
                let len = match &**len {
                    Expr::Integer(len) => usize::try_from(*len).ok(),
                    Expr::TypedInteger { value, .. } => usize::try_from(*value).ok(),
                    Expr::Variable(name) => {
                        return Some(Type::ArrayNamed {
                            element,
                            module: None,
                            name: name.clone(),
                        })
                    }
                    _ => None,
                };
                len.map(|len| Type::Array { element, len })
            }
            Expr::MethodCall { args, .. }
            | Expr::Spawn { args, .. }
            | Expr::QualifiedEnumConstruct { args, .. } => {
                self.walk_exprs(args);
                None
            }
            Expr::Ok { .. } | Expr::Err { .. } | Expr::Some { .. } | Expr::None => {
                self.walk_builtin_constructor(expr, expected)
            }
            Expr::Try { .. } => self.walk_try(expr, expected),
            // Already typed: its operand was walked then.
            Expr::TryTyped { .. } => None,
            Expr::Send { value, .. } | Expr::TrySend { value, .. } => {
                self.walk_expr(value, None);
                Some(channel_result(expr))
            }
            Expr::ChannelCreate { capacity } => {
                self.walk_expr(capacity, None);
                Some(Type::Channel {
                    from: "Sender".to_string(),
                    to: "Receiver".to_string(),
                    message_type: "I64".to_string(),
                })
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
            | Expr::TryRecv { .. }
            | Expr::Yield => None,
            Expr::Recv { .. } => Some(Type::I64),
            Expr::Join { .. } => Some(unit_type()),
        }
    }

    /// The annotated element type, for an element that is `None` or holds one.
    fn annotated_element(
        &mut self,
        element: &ast::Expr,
        expected: Option<&ast::Type>,
    ) -> Option<ast::Type> {
        use ast::Type;
        if !holds_none(element) {
            return None;
        }
        let (Type::Array { element: ty, .. }
        | Type::ArrayNamed { element: ty, .. }
        | Type::ArrayParam { element: ty, .. }) = expected?
        else {
            return None;
        };
        let ty = self.resolve_type(ty);
        let fits = !matches!(element, ast::Expr::None)
            || matches!(self.builtin_generic_of(Some(&ty)), Some((found, _)) if found == "Option");
        fits.then_some(ty)
    }

    /// `s.f(..)` parses like a module call. It calls through a field when no
    /// module function has that name, `s` is a local and `f` is its field.
    fn field_callee(&mut self, path: &str, field: &str) -> Option<ast::Expr> {
        use ast::Expr;
        if self.signatures.contains_key(&format!("{path}.{field}")) {
            return None;
        }
        let mut parts = path.split('.').chain([field]);
        let root = parts.next()?;
        self.lookup(root)?;
        let callee = parts.fold(Expr::Variable(root.to_string()), |base, field| {
            Expr::FieldAccess {
                base: Box::new(base),
                field: field.to_string(),
            }
        });
        // Any existing field: `semantic_gate` judges whether it holds a function.
        self.walk_expr(&mut callee.clone(), None).map(|_| callee)
    }

    /// `value?`: walks the operand, then, when it is an instance of `Option` or
    /// `Result` in a function that returns the same one with the same error
    /// type, builds what `?` does. Any other `?` stays as written: no plan is
    /// made for it and `semantic_gate` reports it. The type is the success value's.
    fn walk_try(
        &mut self,
        expr: &mut ast::Expr,
        expected: Option<&ast::Type>,
    ) -> Option<ast::Type> {
        use ast::{BinaryOp, Expr, Type};
        let Expr::Try { mut value, span } = std::mem::replace(expr, Expr::None) else {
            return None;
        };
        let returned = self.return_type.clone();
        // A bare `None` has no payload to infer from. Its success type is the one
        // the context asks for, else `I64`, as for `Err(e)?`. It is not the type
        // in the function's result: `let b: Bool = None?` is valid in a function
        // that returns `Option<I64>`. Every other operand infers its own type.
        let returns_option = self
            .builtin_generic_of(returned.as_ref())
            .is_some_and(|(generic, _)| generic == "Option");
        let none_type = (matches!(*value, Expr::None) && returns_option).then(|| Type::Option {
            some: Box::new(expected.cloned().unwrap_or(Type::I64)),
        });
        let operand = self
            .walk_expr(&mut value, none_type.as_ref())
            .map(|ty| self.resolve_type(&ty));
        let instance = |this: &Self, ty: Option<&Type>| match ty {
            Some(Type::Named(name)) => this
                .enum_instances
                .get(name)
                .filter(|info| matches!(info.generic.as_str(), "Option" | "Result"))
                .map(|info| (name.clone(), info.clone())),
            _ => None,
        };
        let from = instance(self, operand.as_ref());
        // The function returns what a failure needs only when it returns the
        // same generic with the same error type.
        let to = instance(self, returned.as_ref()).filter(|(_, to)| {
            from.as_ref().is_some_and(|(_, from)| {
                from.generic == to.generic && from.args.get(1) == to.args.get(1)
            })
        });
        let mut typed = Expr::TryTyped {
            plan: None,
            operand: operand.as_ref().map(ToString::to_string),
            returned: returned.as_ref().map(ToString::to_string),
            value,
            span,
        };
        let Some((_, from)) = from else {
            *expr = typed;
            return None;
        };
        let (success, failure) = if from.generic == "Result" {
            ("Ok", "Err")
        } else {
            ("Some", "None")
        };
        let variants = &self.enums[&from.generic].variants;
        let at = |name: &str| variants.iter().position(|v| v.name == name);
        let (Some(ok), Some(fail)) = (at(success), at(failure)) else {
            *expr = typed;
            return None;
        };
        let hold = format!("{TRY_TEMP_PREFIX}{}", self.temp_counter);
        self.temp_counter += 1;
        let field = |name: String| Expr::FieldAccess {
            base: Box::new(Expr::Variable(hold.clone())),
            field: name,
        };
        let failure = to.map(|(target, _)| {
            let mut args = vec![Expr::Integer(fail as i64)];
            if from.payloads[fail].len() == 1 {
                args.push(field(payload_field(fail, 0)));
            }
            Expr::Call {
                callee: Box::new(Expr::Variable(target)),
                arg_spans: vec![span; args.len()],
                args,
                span,
            }
        });
        let ty = from.payloads[ok].first().cloned();
        if let Expr::TryTyped { plan, .. } = &mut typed {
            *plan = Some(Box::new(ast::TryPlan {
                test: Expr::Binary {
                    left: Box::new(field("tag".to_string())),
                    op: BinaryOp::Equal,
                    right: Box::new(Expr::Integer(ok as i64)),
                },
                failure,
                payload: field(payload_field(ok, 0)),
                hold: hold.clone(),
            }));
        }
        *expr = typed;
        ty
    }

    fn type_mismatch(&mut self, expected: String, actual: String) {
        self.error(
            DiagnosticCode::TypeMismatch,
            "semantic_gate.binding_type_mismatch",
            &[("expected", expected), ("actual", actual)],
        );
    }

    /// `Some(x)`, `None`, `Ok(x)` and `Err(e)` (A12-1.1), built through the
    /// generic enum machinery. An unannotated payload must have a known type.
    fn walk_builtin_constructor(
        &mut self,
        expr: &mut ast::Expr,
        expected: Option<&ast::Type>,
    ) -> Option<ast::Type> {
        use ast::{Expr, Type};
        let span = self.span;
        let opaque_param = std::mem::take(&mut self.opaque_param);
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
        let expected = expected.map(|ty| self.resolve_type(ty));
        let instance_args = match self.builtin_generic_of(expected.as_ref()) {
            Some((found, args)) if found == generic => Some(args),
            _ => None,
        };
        let mut walked = None;
        let type_args = if let Some(args) = instance_args {
            args
        } else if expected == Some(Type::I64) {
            // HIR types a bare constructor `i64`, so the gate cannot see this.
            self.span = span;
            self.type_mismatch(Type::I64.to_string(), generic.to_string());
            return None;
        } else if expected.is_some() {
            if let Some(value) = payload.as_mut() {
                self.walk_expr(value, None);
            }
            *expr = restore(payload);
            return None;
        } else {
            self.span = span;
            let reported = self.diagnostics.len();
            let inferred = payload
                .as_mut()
                .and_then(|value| self.walk_expr(value, None));
            let missing = match (variant, &inferred) {
                ("None", _) if opaque_param || self.imported => None,
                ("None", _) | ("Some" | "Ok", None) => Some("T"),
                ("Err", None) => Some("E"),
                ("Ok" | "Err", Some(_)) if self.imported => None,
                ("Ok", Some(ty)) if *ty != Type::I64 => Some("E"),
                ("Err", Some(ty)) if *ty != Type::I64 => Some("T"),
                _ => None,
            };
            if inferred.is_none() && self.diagnostics.len() > reported {
                *expr = restore(payload);
                return None;
            }
            if payload
                .as_ref()
                .is_some_and(|v| self.rejected_downstream(v))
            {
                *expr = restore(payload);
                return None;
            }
            if inferred.is_none() && self.unknown_payload(expr, variant, &mut payload) {
                return None;
            }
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
            // Only an opaque or imported `None` is left without a type.
            let ty = inferred.unwrap_or(Type::I64);
            walked = Some(payload.iter().map(|_| Some(ty.clone())).collect());
            match variant {
                "Ok" => vec![ty, Type::I64],
                "Err" => vec![Type::I64, ty],
                _ => vec![ty],
            }
        };

        let instance = self.builtin_instance_type(generic, type_args);
        let mut values: Vec<Expr> = payload.into_iter().collect();
        let (built, ty) =
            self.construct(generic, variant, &mut values, Some(&instance), span, walked)?;
        *expr = built;
        Some(ty)
    }
}

fn take_expr(expr: &mut ast::Expr) -> ast::Expr {
    std::mem::replace(expr, ast::Expr::None)
}

fn channel_result(expr: &ast::Expr) -> ast::Type {
    if matches!(expr, ast::Expr::Send { .. }) {
        unit_type()
    } else {
        ast::Type::Bool
    }
}

/// The source spelling `Unit`, the type of a function without a return type.
fn unit_type() -> ast::Type {
    ast::Type::Named("Unit".to_string())
}

/// The names of the `const N: I64` parameters.
fn integer_params(params: &[ast::GenericParam]) -> Vec<String> {
    params
        .iter()
        .filter(|p| p.kind == ast::GenericParamKind::ConstI64)
        .map(|p| p.name.clone())
        .collect()
}

fn holds_none(expr: &ast::Expr) -> bool {
    match expr {
        ast::Expr::None => true,
        ast::Expr::ArrayLiteral { elements, .. } => elements.iter().any(holds_none),
        ast::Expr::ArrayFill { value, .. } => holds_none(value),
        _ => false,
    }
}

/// An integer expression with no type of its own, such as `1` or `-(2 * 3)`.
fn is_untyped_literal(expr: &ast::Expr) -> bool {
    use ast::Expr;
    match expr {
        Expr::Integer(_) => true,
        Expr::Grouped(inner) => is_untyped_literal(inner),
        Expr::Unary { operand, .. } => is_untyped_literal(operand),
        Expr::Binary { left, right, .. } => is_untyped_literal(left) && is_untyped_literal(right),
        _ => false,
    }
}

/// Expand every generic function and enum of `program` into concrete items.
/// A program without generic declarations is returned unchanged.
pub fn monomorphize(program: ast::Program) -> Result<ast::Program, Vec<Diagnostic>> {
    Monomorphizer::new().file("", program)
}

impl Monomorphizer {
    pub(in crate::hir) fn new() -> Self {
        Monomorphizer {
            part_spans: HashMap::new(),
            consts: HashMap::new(),
            const_values: HashMap::new(),
            fns: HashMap::new(),
            enums: builtin_generic_enums(),
            signatures: HashMap::new(),
            function_refs: HashMap::new(),
            structs: Default::default(),
            struct_fields: HashMap::new(),
            plain_enums: HashMap::new(),
            io_error_used: false,
            io_error_emitted: false,
            opaque_param: false,
            instances: Default::default(),
            enum_instances: HashMap::new(),
            generic_structs: HashMap::new(),
            struct_instances: HashMap::new(),
            enum_items: Vec::new(),
            fn_items: Vec::new(),
            queue: Default::default(),
            subst: HashMap::new(),
            scopes: vec![HashMap::new()],
            return_type: None,
            span: Span::unknown(),
            temp_counter: 0,
            match_scrutinees: HashMap::new(),
            imported: false,
            limit_reported: false,
            diagnostics: Vec::new(),
            unknown_bindings: HashMap::new(),
            rejected_bindings: std::collections::HashSet::new(),
            hardware_names: std::collections::HashSet::new(),
        }
    }

    /// Whether integer arguments, and so constant values, are needed for
    /// `program` or for a generic of an earlier file.
    pub(in crate::hir) fn uses_integer_parameters(&self, program: &ast::Program) -> bool {
        self.generic_structs
            .values()
            .any(|def| !def.const_params.is_empty())
            || self.fns.values().any(|def| !def.const_params.is_empty())
            || program.statements.iter().any(|stmt| match stmt {
                ast::Stmt::GenericStructDecl { params, .. }
                | ast::Stmt::GenericFunction {
                    type_params: params,
                    ..
                } => !integer_params(params).is_empty(),
                _ => false,
            })
    }

    /// One file of a module graph, dependencies first and the root (`module`
    /// empty) last. Instances and their limit are shared by the whole graph.
    pub(in crate::hir) fn file(
        &mut self,
        module: &str,
        program: ast::Program,
    ) -> Result<ast::Program, Vec<Diagnostic>> {
        use ast::Stmt;
        self.imported = !module.is_empty();
        // Keep what later files can name: `module.function` and generated names.
        self.signatures
            .retain(|name, _| name.contains('.') || crate::module_loader::is_reserved_symbol(name));
        self.function_refs
            .retain(|name, _| crate::module_loader::is_reserved_symbol(name));
        let mut kept = Vec::new();
        let mut declared_enums = Vec::new();
        self.check_enum_recursion(&program.statements);
        if !self.diagnostics.is_empty() {
            return Err(std::mem::take(&mut self.diagnostics));
        }
        for stmt in program.statements {
            match stmt {
                Stmt::GenericFunction {
                    name,
                    type_params,
                    params,
                    return_type,
                    body,
                    span,
                    ..
                } => {
                    self.reject_builtin_redeclaration(&name, span);
                    self.fns.insert(
                        name,
                        GenericFnDef {
                            const_params: integer_params(&type_params),
                            type_params: type_params.into_iter().map(|p| p.name).collect(),
                            params,
                            return_type,
                            body,
                            span,
                        },
                    );
                }
                Stmt::GenericStructDecl {
                    name,
                    params: type_params,
                    fields,
                    span,
                    ..
                } => {
                    if self.reject_builtin_redeclaration(&name, span) {
                        continue;
                    }
                    self.generic_structs.insert(
                        name,
                        GenericStructDef {
                            const_params: integer_params(&type_params),
                            type_params: type_params.into_iter().map(|p| p.name).collect(),
                            fields,
                            span,
                        },
                    );
                }
                Stmt::GenericEnumDecl {
                    name,
                    type_params,
                    variants,
                    span,
                    ..
                } => {
                    if self.reject_builtin_redeclaration(&name, span) {
                        continue;
                    }
                    self.enums.insert(
                        name,
                        GenericEnumDef {
                            type_params: type_params.into_iter().map(|p| p.name).collect(),
                            variants,
                            span,
                        },
                    );
                }
                other => {
                    match &other {
                        Stmt::ExternBlock { functions, .. } => {
                            for f in functions {
                                let params = f.params.iter().map(|p| p.ty.clone()).collect();
                                let signature = (params, f.return_type.clone());
                                self.signatures.insert(f.name.clone(), signature);
                            }
                        }
                        Stmt::Const { name, ty, .. } => {
                            self.consts.insert(name.clone(), ty.clone());
                        }
                        Stmt::Function {
                            name,
                            params,
                            return_type,
                            span,
                            ..
                        } => {
                            self.reject_builtin_redeclaration(name, *span);
                            let reference = ast::Type::FunctionRef {
                                params: params.iter().map(|p| (p.mode, p.ty.clone())).collect(),
                                return_type: return_type.clone().map(Box::new),
                            };
                            let params = params.iter().map(|p| p.ty.clone()).collect();
                            let signature: (Vec<ast::Type>, _) = (params, return_type.clone());
                            let full = crate::module_loader::mangle_symbol(module, name);
                            self.function_refs.insert(full, reference.clone());
                            self.function_refs.insert(name.clone(), reference);
                            // A generic body names its module's functions in full.
                            if self.imported {
                                let full = crate::module_loader::mangle_symbol(module, name);
                                self.signatures.insert(full, signature.clone());
                            }
                            self.signatures.insert(name.clone(), signature);
                        }
                        Stmt::StructDecl { name, fields, .. } => {
                            self.reject_builtin_redeclaration(name, Span::unknown());
                            self.structs.insert(name.clone());
                            self.struct_fields.insert(
                                name.clone(),
                                fields
                                    .iter()
                                    .map(|f| (f.name.clone(), f.ty.clone()))
                                    .collect(),
                            );
                        }
                        Stmt::EnumDecl {
                            name,
                            variants,
                            span,
                            ..
                        } => {
                            self.reject_builtin_redeclaration(name, Span::unknown());
                            if variants.iter().all(|v| v.payload.is_empty()) {
                                self.plain_enums.insert(
                                    name.clone(),
                                    variants.iter().map(|v| v.name.clone()).collect(),
                                );
                            } else {
                                declared_enums.push((name.clone(), *span));
                                self.enums.insert(
                                    name.clone(),
                                    GenericEnumDef {
                                        type_params: Vec::new(),
                                        variants: variants.clone(),
                                        span: *span,
                                    },
                                );
                            }
                        }
                        _ => {}
                    }
                    kept.push(other);
                }
            }
        }
        self.check_generic_declarations();
        for (name, span) in declared_enums {
            self.span = span;
            self.builtin_instance_type(&name, Vec::new());
        }
        self.walk_stmts(&mut kept);
        while let Some((instance, generic, bindings)) = self.queue.pop_front() {
            self.instantiate_function(instance, &generic, bindings);
        }
        if !self.diagnostics.is_empty() {
            return Err(std::mem::take(&mut self.diagnostics));
        }
        let instances = std::mem::take(&mut self.enum_items);
        let mut statements = Vec::new();
        // Once per program, in the first file that needs it.
        if self.io_error_used && !self.io_error_emitted {
            self.io_error_emitted = true;
            statements.push(ast::Stmt::EnumDecl {
                name: IO_ERROR.to_string(),
                variants: IO_ERROR_VARIANTS
                    .iter()
                    .map(|v| ast::GenericVariant {
                        name: v.to_string(),
                        payload: vec![],
                        span: Span::unknown(),
                    })
                    .collect(),
                is_public: false,
                span: Span::unknown(),
            });
        }
        if self.imported {
            self.export(module, &kept);
        }
        place_instances(&mut kept, instances);
        statements.extend(kept);
        statements.extend(std::mem::take(&mut self.fn_items));
        Ok(ast::Program::new(statements))
    }

    /// What later files may see of an imported module, after its walk.
    fn export(&mut self, module: &str, kept: &[ast::Stmt]) {
        for stmt in kept {
            match stmt {
                ast::Stmt::Function {
                    name,
                    params,
                    return_type,
                    is_public: true,
                    ..
                } => {
                    let params = params.iter().map(|p| p.ty.clone()).collect();
                    let signature = (params, return_type.clone());
                    self.signatures
                        .insert(format!("{module}.{name}"), signature);
                }
                ast::Stmt::StructDecl { name, fields, .. } => {
                    let fields = fields.iter().map(|f| (f.name.clone(), f.ty.clone()));
                    self.struct_fields.insert(name.clone(), fields.collect());
                }
                _ => {}
            }
        }
    }
}

/// A file keeps its declaration order, and lowering needs a type before its
/// use: put each instance after the last type it names.
fn place_instances(kept: &mut Vec<ast::Stmt>, instances: Vec<ast::Stmt>) {
    use ast::Stmt;
    // Instances that name no later type stay at the front, in request order.
    let mut front = 0;
    for instance in instances {
        let mut names = Vec::new();
        if let Stmt::StructDecl { fields, .. } = &instance {
            for field in fields {
                named_types(&field.ty, &mut names);
            }
        }
        let after = kept.iter().rposition(|s| {
            matches!(s, Stmt::StructDecl { name, .. } | Stmt::EnumDecl { name, .. }
                if names.contains(&name.as_str()))
        });
        let at = after.map_or(front, |i| i + 1);
        front += usize::from(at <= front);
        kept.insert(at, instance);
    }
}

fn named_types<'a>(ty: &'a ast::Type, found: &mut Vec<&'a str>) {
    use ast::Type;
    match ty {
        Type::Named(name) => found.push(name),
        Type::Pointer(inner)
        | Type::Slice { element: inner }
        | Type::Array { element: inner, .. }
        | Type::ArrayNamed { element: inner, .. }
        | Type::Buffer { element: inner }
        | Type::Option { some: inner } => named_types(inner, found),
        Type::Result { ok, err } => {
            named_types(ok, found);
            named_types(err, found);
        }
        _ => {}
    }
}

fn invalid_binding_type() -> ast::Type {
    ast::Type::Named(INVALID_BINDING_TYPE.to_string())
}

fn is_integer(ty: &ast::Type) -> bool {
    use ast::Type::{I16, I32, I64, I8, U16, U32, U64, U8};
    matches!(ty, I8 | I16 | I32 | I64 | U8 | U16 | U32 | U64)
}
