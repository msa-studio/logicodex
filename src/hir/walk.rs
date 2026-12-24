//! Monomorphization walk: monomorphize() entry and traversal of AST items. Instantiation rules live in lowering/generics.rs; keep this traversal free of type decisions.
use super::lowering::generics::{
    is_scalar_abi_option, GenericEnumDef, GenericFnDef, Monomorphizer,
};
use crate::ast;
use crate::hir::builtins::*;
use crate::span::{Diagnostic, DiagnosticCode, Span};
use std::collections::HashMap;

impl Monomorphizer {
    // ----- statements ----------------------------------------------------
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
                let inferred = self.walk_expr(value, expected.as_ref());
                let name = name.clone();
                self.reject_reserved_name(&name);
                self.define(&name, expected.or(inferred));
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
            Stmt::Match { value, arms, .. } => return self.walk_match(value, arms),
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
                    bindings: binding.into_iter().collect(),
                };
            }
        }
        // A plain enum match has already been checked against the declared
        // variant set here. Replacing its final covered arm with `_` preserves
        // the arm order and makes the lowered chain carry the same guaranteed
        // return information as Option/Result matches.
        if let Some(ast::Type::Named(enum_name)) = scrutinee.as_ref() {
            if let Some(variants) = self.plain_enums.get(enum_name) {
                let covered: std::collections::HashSet<&str> = arms
                    .iter()
                    .filter_map(|arm| match &arm.pattern {
                        MatchPattern::Variant {
                            enum_name: arm_enum,
                            variant,
                            bindings,
                        } if arm_enum == enum_name && bindings.is_empty() => Some(variant.as_str()),
                        _ => None,
                    })
                    .collect();
                if covered.len() == variants.len()
                    && variants
                        .iter()
                        .all(|variant| covered.contains(variant.as_str()))
                    && arms.iter().all(|arm| {
                        matches!(&arm.pattern, MatchPattern::Variant { bindings, .. } if bindings.is_empty())
                    })
                {
                    if let Some(last) = arms.last_mut() {
                        last.pattern = MatchPattern::Wildcard;
                    }
                }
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
                    bindings,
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
                    match (bindings.first(), &info.payloads[index]) {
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
        // With no test left, a `_` arm keeps the body a scope.
        if conditions.is_empty() {
            chain = vec![Stmt::Match {
                value: *tmp_expr(),
                arms: vec![ast::MatchArm {
                    pattern: MatchPattern::Wildcard,
                    body: chain,
                    span: Span::unknown(),
                }],
                span: Span::unknown(),
            }];
        }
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
                // Exported types are already resolved: never resolve them again.
                let signature = self.signatures.get(&format!("{module}.{function}"));
                let (params, ret) = signature.cloned().unzip();
                for (index, arg) in args.iter_mut().enumerate() {
                    let expected = params.as_ref().and_then(|p: &Vec<Type>| p.get(index));
                    self.scalar_fallback = params.is_none();
                    self.walk_expr(arg, expected);
                    self.scalar_fallback = false;
                }
                ret.flatten()
            }
            Expr::ArrayLiteral { elements: args, .. }
            | Expr::MethodCall { args, .. }
            | Expr::Spawn { args, .. }
            | Expr::QualifiedEnumConstruct { args, .. } => {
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
                _ if self.imported => None,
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
}

/// Expand every generic function and enum of `program` into concrete items.
/// A program without generic declarations is returned unchanged.
pub fn monomorphize(program: ast::Program) -> Result<ast::Program, Vec<Diagnostic>> {
    Monomorphizer::new().file("", program)
}

impl Monomorphizer {
    pub(in crate::hir) fn new() -> Self {
        Monomorphizer {
            consts: HashMap::new(),
            fns: HashMap::new(),
            enums: builtin_generic_enums(),
            signatures: HashMap::new(),
            structs: Default::default(),
            struct_fields: HashMap::new(),
            plain_enums: HashMap::new(),
            io_error_used: false,
            io_error_emitted: false,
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
            imported: false,
            limit_reported: false,
            diagnostics: Vec::new(),
        }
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
                    ..
                } => {
                    self.reject_builtin_redeclaration(&name, span);
                    self.fns.insert(
                        name,
                        GenericFnDef {
                            type_params: type_params.into_iter().map(|p| p.name).collect(),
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
                        },
                    );
                }
                other => {
                    match &other {
                        Stmt::Const { name, ty, .. } if !self.imported => {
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
                            let params = params.iter().map(|p| p.ty.clone()).collect();
                            let signature: (Vec<ast::Type>, _) = (params, return_type.clone());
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
                        Stmt::EnumDecl { name, variants, .. } => {
                            self.reject_builtin_redeclaration(name, Span::unknown());
                            self.plain_enums.insert(
                                name.clone(),
                                variants.iter().map(|v| v.name.clone()).collect(),
                            );
                        }
                        _ => {}
                    }
                    kept.push(other);
                }
            }
        }
        self.check_generic_declarations();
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
            place_instances(&mut kept, instances);
            statements.extend(kept);
        } else {
            statements.extend(instances);
            statements.extend(kept);
        }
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

/// An imported module keeps its declaration order, and lowering needs a type
/// before its use: put each instance after the last type it names.
fn place_instances(kept: &mut Vec<ast::Stmt>, instances: Vec<ast::Stmt>) {
    use ast::Stmt;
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
        kept.insert(after.map_or(0, |i| i + 1), instance);
    }
}

fn named_types<'a>(ty: &'a ast::Type, found: &mut Vec<&'a str>) {
    use ast::Type;
    match ty {
        Type::Named(name) => found.push(name),
        Type::Pointer(inner)
        | Type::Slice { element: inner }
        | Type::Array { element: inner, .. }
        | Type::Buffer { element: inner }
        | Type::Option { some: inner } => named_types(inner, found),
        Type::Result { ok, err } => {
            named_types(ok, found);
            named_types(err, found);
        }
        _ => {}
    }
}
