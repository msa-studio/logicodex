use crate::ast;
use crate::hir::builtins::*;
use crate::span::{Diagnostic, DiagnosticCode, Severity, Span};
use std::collections::HashMap;

/// GN-6: at most this many distinct instances per program.
const GENERIC_INSTANCE_LIMIT: usize = 256;

pub(in crate::hir) struct GenericFnDef {
    type_params: Vec<String>,
    params: Vec<ast::Param>,
    return_type: Option<ast::Type>,
    body: Vec<ast::Stmt>,
    span: Span,
}

pub(in crate::hir) struct GenericEnumDef {
    pub(in crate::hir) type_params: Vec<String>,
    pub(in crate::hir) variants: Vec<ast::GenericVariant>,
}

#[derive(Clone)]
pub(in crate::hir) struct EnumInstance {
    pub(in crate::hir) generic: String,
    args: Vec<ast::Type>,
    /// Concrete payload type of each variant, in declaration order.
    pub(in crate::hir) payloads: Vec<Option<ast::Type>>,
}

type Bindings = HashMap<String, ast::Type>;

pub(in crate::hir) struct Monomorphizer {
    pub(in crate::hir) fns: HashMap<String, GenericFnDef>,
    pub(in crate::hir) enums: HashMap<String, GenericEnumDef>,
    pub(in crate::hir) signatures: HashMap<String, (Vec<ast::Type>, Option<ast::Type>)>,
    pub(in crate::hir) structs: std::collections::HashSet<String>,
    /// Declared field types of every struct, for expected-type propagation.
    pub(in crate::hir) struct_fields: HashMap<String, Vec<(String, ast::Type)>>,
    /// Unit-only enums (user declared and the built-in `IoError`) with their
    /// variants, used to default unselected payload slots.
    plain_enums: HashMap<String, Vec<String>>,
    /// The built-in `IoError` is emitted only when the program names it.
    pub(in crate::hir) io_error_used: bool,
    /// Set while walking a direct argument of a module-qualified call, whose
    /// parameter types the monomorphizer cannot see: an untyped `None` then
    /// keeps its scalar-ABI form for `semantic_gate` to check, as before PR-12.
    pub(in crate::hir) scalar_fallback: bool,
    instances: std::collections::HashSet<String>,
    pub(in crate::hir) enum_instances: HashMap<String, EnumInstance>,
    enum_items: Vec<ast::Stmt>,
    fn_items: Vec<ast::Stmt>,
    queue: std::collections::VecDeque<(String, String, Bindings)>,
    subst: Bindings,
    pub(in crate::hir) scopes: Vec<HashMap<String, ast::Type>>,
    pub(in crate::hir) return_type: Option<ast::Type>,
    pub(in crate::hir) span: Span,
    pub(in crate::hir) temp_counter: usize,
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

/// Representation rule (A12-1.1): only these two forms keep the transitional
/// 8-byte scalar ABI; every other instantiation becomes an enum instance.
pub(in crate::hir) fn is_scalar_abi_option(some: &ast::Type) -> bool {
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
    pub(in crate::hir) fn error(&mut self, code: DiagnosticCode, id: &'static str, fields: &[(&'static str, String)]) {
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

    pub(in crate::hir) fn lookup(&self, name: &str) -> Option<ast::Type> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).cloned())
    }

    /// A12-2.3: user locals, parameters and match bindings may not use the
    /// reserved `__ldx_` prefix (generated temporaries are never walked here).
    pub(in crate::hir) fn reject_reserved_name(&mut self, name: &str) {
        if crate::module_loader::is_reserved_symbol(name) {
            self.diagnostics
                .push(reserved_prefix_diagnostic(name, self.span));
        }
    }

    pub(in crate::hir) fn define(&mut self, name: &str, ty: Option<ast::Type>) {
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
    pub(in crate::hir) fn resolve_type(&mut self, ty: &ast::Type) -> ast::Type {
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
    pub(in crate::hir) fn io_intrinsic_return(&mut self, name: &str) -> Option<ast::Type> {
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
    pub(in crate::hir) fn builtin_instance_type(&mut self, generic: &str, args: Vec<ast::Type>) -> ast::Type {
        let name = match self.request_enum(generic, &args) {
            Some(instance) => instance,
            None => instance_name(generic, &args),
        };
        ast::Type::Named(name)
    }

    /// The generic (`Option` or `Result`) an instance type belongs to.
    pub(in crate::hir) fn builtin_generic_of(&self, ty: Option<&ast::Type>) -> Option<(String, Vec<ast::Type>)> {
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

    /// Infer the type arguments of a generic function call from its argument
    /// types only (GN-3), rewrite the callee to the instance name and return
    /// the instance's concrete return type.
    pub(in crate::hir) fn instantiate_call(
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
    pub(in crate::hir) fn construct(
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

/// The existing reserved-prefix diagnostic (`__ldx_`), shared by functions
/// (module lowering) and by locals, parameters and match bindings (A12-2.3).
pub(in crate::hir) fn reserved_prefix_diagnostic(name: &str, span: Span) -> Diagnostic {
    catalog_diagnostic(
        DiagnosticCode::ParserUnsupportedFeature,
        span,
        "hir.reserved_prefix",
        &[("name", name.to_string())],
    )
}

/// An error diagnostic whose bilingual message comes from the NR-3 catalog.
pub(in crate::hir) fn catalog_diagnostic(
    code: DiagnosticCode,
    span: Span,
    id: &'static str,
    fields: &[(&'static str, String)],
) -> Diagnostic {
    Diagnostic::from_catalog(code, Severity::Error, id, fields.to_vec(), span)
}
