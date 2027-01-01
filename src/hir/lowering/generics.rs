//! Generic instantiation rules: Monomorphizer state, type unification, instance naming and catalog diagnostics. Traversal lives in walk.rs; keep type decisions here.
use crate::ast;
use crate::hir::builtins::*;
use crate::hir::lowering::module::literal_length_text;
use crate::hir::LiteralAst;
use crate::span::{Diagnostic, DiagnosticCode, Severity, Span};
use std::collections::HashMap;
/// GN-6: at most this many distinct instances per program.
const GENERIC_INSTANCE_LIMIT: usize = 256;

pub(in crate::hir) struct GenericFnDef {
    pub(in crate::hir) type_params: Vec<String>,
    /// The `const N: I64` members of `type_params`.
    pub(in crate::hir) const_params: Vec<String>,
    pub(in crate::hir) params: Vec<ast::Param>,
    pub(in crate::hir) return_type: Option<ast::Type>,
    pub(in crate::hir) body: Vec<ast::Stmt>,
    pub(in crate::hir) span: Span,
}

pub(in crate::hir) struct GenericEnumDef {
    pub(in crate::hir) type_params: Vec<String>,
    pub(in crate::hir) variants: Vec<ast::GenericVariant>,
    pub(in crate::hir) span: Span,
}

pub(in crate::hir) struct GenericStructDef {
    pub(in crate::hir) type_params: Vec<String>,
    pub(in crate::hir) const_params: Vec<String>,
    pub(in crate::hir) fields: Vec<ast::Param>,
    pub(in crate::hir) span: Span,
}

#[derive(Clone)]
pub(in crate::hir) struct EnumInstance {
    pub(in crate::hir) generic: String,
    pub(in crate::hir) args: Vec<ast::Type>,
    /// Concrete payload types of each variant, in declaration order.
    pub(in crate::hir) payloads: Vec<Vec<ast::Type>>,
}

type Bindings = HashMap<String, ast::Type>;

pub(in crate::hir) struct Monomorphizer {
    /// `SymbolTable::part_spans`: where the value of a `match` stands.
    pub(in crate::hir) part_spans: HashMap<Span, Vec<Span>>,
    /// Declared types of the root constants, for generic argument inference.
    pub(in crate::hir) consts: HashMap<String, ast::Type>,
    /// Values of the constants of the files lowered so far, for integer
    /// arguments. Filled only when the program has integer parameters.
    pub(in crate::hir) const_values: HashMap<String, LiteralAst>,
    pub(in crate::hir) fns: HashMap<String, GenericFnDef>,
    pub(in crate::hir) enums: HashMap<String, GenericEnumDef>,
    pub(in crate::hir) signatures: HashMap<String, (Vec<ast::Type>, Option<ast::Type>)>,
    /// The `FN(...)` type of every function that has no type parameters.
    pub(in crate::hir) function_refs: HashMap<String, ast::Type>,
    pub(in crate::hir) structs: std::collections::HashSet<String>,
    /// Declared field types of every struct, for expected-type propagation.
    pub(in crate::hir) struct_fields: HashMap<String, Vec<(String, ast::Type)>>,
    /// Unit-only enums (user declared and the built-in `IoError`) with their
    /// variants, used to default unselected payload slots.
    pub(in crate::hir) plain_enums: HashMap<String, Vec<String>>,
    /// The built-in `IoError` is emitted only when the program names it.
    pub(in crate::hir) io_error_used: bool,
    pub(in crate::hir) io_error_emitted: bool,
    /// Set while walking a direct argument of a module-qualified call, whose
    /// parameter types the monomorphizer cannot see: an untyped `None` is then
    /// `Option<I64>`, so the call's own diagnostic is the one reported.
    pub(in crate::hir) opaque_param: bool,
    pub(in crate::hir) instances: std::collections::HashSet<String>,
    pub(in crate::hir) enum_instances: HashMap<String, EnumInstance>,
    pub(in crate::hir) generic_structs: HashMap<String, GenericStructDef>,
    /// Instance name -> (generic struct, type arguments).
    pub(in crate::hir) struct_instances: HashMap<String, (String, Vec<ast::Type>)>,
    /// Instance items of enums and generic structs, dependencies first.
    pub(in crate::hir) enum_items: Vec<ast::Stmt>,
    pub(in crate::hir) fn_items: Vec<ast::Stmt>,
    pub(in crate::hir) queue: std::collections::VecDeque<(String, String, Bindings)>,
    pub(in crate::hir) subst: Bindings,
    pub(in crate::hir) scopes: Vec<HashMap<String, ast::Type>>,
    pub(in crate::hir) return_type: Option<ast::Type>,
    pub(in crate::hir) span: Span,
    pub(in crate::hir) temp_counter: usize,
    /// What each `match` matches, by the position of the `match`.
    pub(in crate::hir) match_scrutinees: HashMap<Span, crate::hir::HirMatchScrutinee>,
    /// Walking an imported module, which keeps the checks it has today.
    pub(in crate::hir) imported: bool,
    pub(in crate::hir) limit_reported: bool,
    pub(in crate::hir) diagnostics: Vec<Diagnostic>,
    pub(in crate::hir) unknown_bindings: HashMap<String, (UnknownExpr, Span)>,
    /// Names whose initializer is deliberately deferred to the downstream
    /// lowering/semantic diagnostic. Do not replace that diagnostic with a
    /// generic inference error when the name is matched later.
    pub(in crate::hir) rejected_bindings: std::collections::HashSet<String>,
    /// Names that are hardware variables somewhere in the program.
    pub(in crate::hir) hardware_names: std::collections::HashSet<String>,
}

/// A generic instance of an imported module: a generated name with type
/// arguments, which source text cannot spell.
pub(in crate::hir) fn is_instance_symbol(name: &str) -> bool {
    crate::module_loader::is_reserved_symbol(name) && name.contains('<')
}

/// The name an item of `module` is defined under. A generic instance already
/// carries its defining module's name.
pub(in crate::hir) fn defined_name(module: &str, name: &str) -> String {
    if is_instance_symbol(name) {
        return name.to_string();
    }
    crate::module_loader::mangle_symbol(module, name)
}

fn instance_name(generic: &str, args: &[ast::Type]) -> String {
    let rendered: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    format!("{generic}<{}>", rendered.join(","))
}

impl Monomorphizer {
    pub(in crate::hir) fn error(
        &mut self,
        code: DiagnosticCode,
        id: &'static str,
        fields: &[(&'static str, String)],
    ) {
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
    pub(in crate::hir) fn reject_builtin_redeclaration(&mut self, name: &str, span: Span) -> bool {
        if self.imported || !is_builtin_name(name) {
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

    /// A plain enum with values: an instance with no type arguments, named as
    /// declared.
    pub(in crate::hir) fn is_payload_enum(&self, name: &str) -> bool {
        self.enums
            .get(name)
            .is_some_and(|def| def.type_params.is_empty())
    }

    pub(in crate::hir) fn lookup(&self, name: &str) -> Option<ast::Type> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).cloned())
            .or_else(|| {
                self.consts
                    .get(name)
                    .filter(|_| !self.imported || crate::module_loader::is_reserved_symbol(name))
                    .cloned()
            })
    }

    /// A12-2.3: user locals, parameters and match bindings may not use the
    /// reserved `__ldx_` prefix (generated temporaries are never walked here).
    pub(in crate::hir) fn reject_reserved_name(&mut self, name: &str) {
        if !self.imported && crate::module_loader::is_reserved_symbol(name) {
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
    pub(in crate::hir) fn check_generic_declarations(&mut self) {
        fn has_bad_capacity(ty: &ast::Type) -> bool {
            use ast::Type;
            match ty {
                Type::OwnedText { capacity } => *capacity == 0,
                Type::Pointer(t) => has_bad_capacity(t),
                Type::Slice { element }
                | Type::Array { element, .. }
                | Type::ArrayNamed { element, .. }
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
        for (name, def) in &self.generic_structs {
            if def.fields.iter().any(|f| has_bad_capacity(&f.ty)) {
                bad.push((def.span, name.clone()));
            }
        }
        for (name, def) in &self.enums {
            let in_payload = def
                .variants
                .iter()
                .any(|v| v.payload.iter().any(has_bad_capacity));
            if in_payload {
                bad.push((def.span, name.clone()));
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
                // Its instance must precede every instance that stores it.
                if self.is_payload_enum(name) {
                    self.request_enum(name, &[]);
                }
                if let Some(bound) = bindings.get(name) {
                    return bound.clone();
                }
                // Named without arguments: reported as a wrong argument count.
                if self.generic_structs.contains_key(name) {
                    self.request_enum(name, &[]);
                }
                Type::Named(name.clone())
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
            Type::ArrayParam { element, param } => {
                let element = inner(self, element);
                match bindings.get(param) {
                    Some(Type::ConstArg { value }) => Type::Array {
                        element,
                        len: *value as usize,
                    },
                    _ => Type::ArrayParam {
                        element,
                        param: param.clone(),
                    },
                }
            }
            Type::OwnedTextParam { param } => match bindings.get(param) {
                // Above `u32` stays above every text limit.
                Some(Type::ConstArg { value }) => Type::OwnedText {
                    capacity: u32::try_from(*value).unwrap_or(u32::MAX),
                },
                _ => ty.clone(),
            },
            Type::ArrayNamed {
                element,
                module,
                name,
            } => Type::ArrayNamed {
                element: inner(self, element),
                module: module.clone(),
                name: name.clone(),
            },
            Type::Buffer { element } => Type::Buffer {
                element: inner(self, element),
            },
            Type::Result { ok, err } => {
                let ok = self.resolve_with(ok, bindings);
                let err = self.resolve_with(err, bindings);
                self.builtin_instance_type("Result", vec![ok, err])
            }
            Type::Option { some } => {
                let some = self.resolve_with(some, bindings);
                self.builtin_instance_type("Option", vec![some])
            }
            Type::FunctionRef {
                params,
                return_type,
            } => Type::FunctionRef {
                params: params
                    .iter()
                    .map(|(mode, ty)| (*mode, self.resolve_with(ty, bindings)))
                    .collect(),
                return_type: return_type.as_ref().map(|ty| inner(self, ty)),
            },
            other => other.clone(),
        }
    }

    /// Result type of a value builtin. A call of an I/O intrinsic also forces
    /// the built-in `Result<I64, IoError>` instance (and the `IoError` enum) so
    /// the unannotated `match`/call forms work, without any codegen,
    /// types or layout change. `file_exists` returns `Bool`. A user function of
    /// the same name is not an intrinsic call.
    pub(in crate::hir) fn builtin_return(&mut self, name: &str) -> Option<ast::Type> {
        if self.signatures.contains_key(name) || self.structs.contains(name) {
            return None;
        }
        match name {
            "file_exists" | "text_eq" => return Some(ast::Type::Bool),
            "text_len" | "text_scalar_count" | "text_byte_at" | "array_len" => {
                return Some(ast::Type::I64)
            }
            _ => {}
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

    /// `replace` / `swap` as the intrinsic: no user declaration has the name.
    pub(in crate::hir) fn exchange_call(&self, name: &str) -> Option<bool> {
        if self.signatures.contains_key(name) || self.structs.contains(name) {
            return None;
        }
        exchange_intrinsic(name)
    }

    /// The concrete instance type of a built-in generic enum.
    pub(in crate::hir) fn builtin_instance_type(
        &mut self,
        generic: &str,
        args: Vec<ast::Type>,
    ) -> ast::Type {
        let name = match self.request_enum(generic, &args) {
            Some(instance) => instance,
            None => instance_name(generic, &args),
        };
        ast::Type::Named(name)
    }

    /// The generic (`Option` or `Result`) an instance type belongs to.
    pub(in crate::hir) fn builtin_generic_of(
        &self,
        ty: Option<&ast::Type>,
    ) -> Option<(String, Vec<ast::Type>)> {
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
                let found = self
                    .enum_instances
                    .get(instance)
                    .map(|info| (&info.generic, &info.args))
                    .or_else(|| {
                        let (generic, args) = self.struct_instances.get(instance)?;
                        Some((generic, args))
                    });
                if let Some((generic, actual)) = found {
                    if generic == name && actual.len() == args.len() {
                        for (p, a) in args.iter().zip(actual) {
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
            (Type::ArrayParam { element, param }, Type::Array { element: a, len }) => {
                let value = i64::try_from(*len).unwrap_or(i64::MAX);
                let length = Type::ConstArg { value };
                self.unify(&Type::Named(param.clone()), &length, params, bindings)?;
                self.unify(element, a, params, bindings)
            }
            (
                Type::ArrayParam { element, param },
                Type::ArrayNamed {
                    element: a, name, ..
                },
            ) => {
                if let Some(Ok(value)) = self.const_length(name) {
                    let length = Type::ConstArg { value };
                    self.unify(&Type::Named(param.clone()), &length, params, bindings)?;
                }
                self.unify(element, a, params, bindings)
            }
            (Type::OwnedTextParam { param }, Type::OwnedText { capacity }) => {
                let length = Type::ConstArg {
                    value: i64::from(*capacity),
                };
                self.unify(&Type::Named(param.clone()), &length, params, bindings)
            }
            // A view parameter takes a whole array.
            (
                Type::Slice { element: p },
                Type::Array { element: a, .. } | Type::ArrayNamed { element: a, .. },
            )
            | (Type::Pointer(p), Type::Pointer(a))
            | (Type::Slice { element: p }, Type::Slice { element: a })
            | (
                Type::Array { element: p, .. } | Type::ArrayNamed { element: p, .. },
                Type::Array { element: a, .. } | Type::ArrayNamed { element: a, .. },
            )
            | (Type::Buffer { element: p }, Type::Buffer { element: a }) => {
                self.unify(p, a, params, bindings)
            }
            (
                Type::FunctionRef {
                    params: pattern_params,
                    return_type: pattern_return,
                },
                Type::FunctionRef {
                    params: actual_params,
                    return_type: actual_return,
                },
            ) => {
                for ((_, p), (_, a)) in pattern_params.iter().zip(actual_params) {
                    self.unify(p, a, params, bindings)?;
                }
                match (pattern_return, actual_return) {
                    (Some(p), Some(a)) => self.unify(p, a, params, bindings),
                    _ => Ok(()),
                }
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

    /// A view is never a type argument, also when it is inferred.
    fn reject_view_arguments(&mut self, args: &[ast::Type]) -> bool {
        let Some(view) = args.iter().find_map(|arg| find_view(arg, None)) else {
            return false;
        };
        self.error(
            DiagnosticCode::ViewPositionForbidden,
            "semantic_gate.view_type_argument",
            &[("type", view.1.to_string())],
        );
        true
    }

    fn request_function(&mut self, generic: &str, args: Vec<ast::Type>) -> String {
        let name = instance_name(generic, &args);
        if self.reject_view_arguments(&args) {
            return name;
        }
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

    /// The instance of a generic enum or struct.
    fn request_enum(&mut self, generic: &str, args: &[ast::Type]) -> Option<String> {
        let structure = self
            .generic_structs
            .get(generic)
            .map(|def| &def.type_params);
        let Some(type_params) = structure
            .or_else(|| self.enums.get(generic).map(|def| &def.type_params))
            .cloned()
        else {
            self.error(
                DiagnosticCode::UnknownType,
                "hir.generic_not_generic",
                &[("name", generic.to_string())],
            );
            return None;
        };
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
        if self.reject_view_arguments(args) {
            return None;
        }
        let args = &self.argument_kinds(generic, &type_params, args)?;
        if self.generic_structs.contains_key(generic) {
            return Some(self.request_struct(generic, type_params, args));
        }
        let variants = self.enums[generic].variants.clone();
        let name = match args.as_slice() {
            [] => generic.to_string(),
            _ => instance_name(generic, args),
        };
        if self.instances.contains(&name) {
            return Some(name);
        }
        // A declared enum is no instantiation, so it never meets the limit.
        if args.is_empty() {
            self.instances.insert(name.clone());
        } else if !self.reserve_instance(&name) {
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
        let payloads: Vec<Vec<ast::Type>> = variants
            .iter()
            .map(|v| {
                v.payload
                    .iter()
                    .map(|t| self.resolve_with(t, &bindings))
                    .collect()
            })
            .collect();
        let mut fields = vec![ast::Param {
            name: "tag".to_string(),
            ty: ast::Type::I64,
            mode: ast::ParamMode::Let,
            span: Span::unknown(),
        }];
        for (index, values) in payloads.iter().enumerate() {
            for (value, ty) in values.iter().enumerate() {
                if is_view(ty) {
                    self.error(
                        DiagnosticCode::ParserUnsupportedFeature,
                        "hir.generic_payload_unsupported",
                        &[
                            ("enum_name", generic.to_string()),
                            ("variant", variants[index].name.clone()),
                        ],
                    );
                    return None;
                }
                fields.push(ast::Param {
                    name: payload_field(index, value),
                    ty: ty.clone(),
                    mode: ast::ParamMode::Let,
                    span: Span::unknown(),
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
            is_public: false,
        });
        Some(name)
    }

    /// Checks each argument against the kind of its parameter. An integer
    /// parameter takes a value, so that equal values make one instance.
    fn argument_kinds(
        &mut self,
        generic: &str,
        type_params: &[String],
        args: &[ast::Type],
    ) -> Option<Vec<ast::Type>> {
        let const_params = self
            .generic_structs
            .get(generic)
            .map_or_else(Vec::new, |def| def.const_params.clone());
        let mut checked = Vec::with_capacity(args.len());
        for (param, arg) in type_params.iter().zip(args) {
            if const_params.contains(param) {
                checked.push(self.integer_argument(arg)?);
            } else if matches!(arg, ast::Type::ConstArg { .. }) {
                self.error(
                    DiagnosticCode::UnknownType,
                    "hir.type_not_found",
                    &[("name", arg.to_string())],
                );
                return None;
            } else {
                checked.push(arg.clone());
            }
        }
        Some(checked)
    }

    /// The length a constant gives; `Err` is the text the diagnostic shows.
    fn const_length(&self, name: &str) -> Option<Result<i64, String>> {
        let literal = self.const_values.get(name)?;
        let shown = || format!("{name} = {}", literal_length_text(literal));
        Some(
            crate::hir::const_eval::array_length(literal)
                .map(|length| length as i64)
                .map_err(|_| shown()),
        )
    }

    /// Whether `name` is a declared constant or type.
    fn declares(&self, name: &str) -> bool {
        self.consts.contains_key(name)
            || self.structs.contains(name)
            || self.plain_enums.contains_key(name)
            || self.enums.contains_key(name)
            || self.generic_structs.contains_key(name)
    }

    fn integer_argument(&mut self, arg: &ast::Type) -> Option<ast::Type> {
        let found = match arg {
            ast::Type::ConstArg { value } => u32::try_from(*value)
                .map(|_| *value)
                .map_err(|_| value.to_string()),
            ast::Type::Named(name) if !self.declares(name) => {
                self.error(
                    DiagnosticCode::UnknownName,
                    "hir.name_not_found",
                    &[("name", name.clone())],
                );
                return None;
            }
            ast::Type::Named(name) => self
                .const_length(name)
                .unwrap_or_else(|| Err(arg.to_string())),
            _ => Err(arg.to_string()),
        };
        match found {
            Ok(value) => Some(ast::Type::ConstArg { value }),
            Err(length) => {
                self.error(
                    DiagnosticCode::LiteralOutOfRange,
                    "hir.array_length_invalid",
                    &[("length", length)],
                );
                None
            }
        }
    }

    /// The ordinary struct of one instance of a generic struct.
    fn request_struct(
        &mut self,
        generic: &str,
        type_params: Vec<String>,
        args: &[ast::Type],
    ) -> String {
        let name = instance_name(generic, args);
        if self.instances.contains(&name) || !self.reserve_instance(&name) {
            return name;
        }
        self.struct_instances
            .insert(name.clone(), (generic.to_string(), args.to_vec()));
        let bindings: Bindings = type_params.into_iter().zip(args.iter().cloned()).collect();
        let mut fields = self.generic_structs[generic].fields.clone();
        for field in &mut fields {
            field.ty = self.resolve_with(&field.ty, &bindings);
        }
        let typed = fields.iter().map(|f| (f.name.clone(), f.ty.clone()));
        self.struct_fields.insert(name.clone(), typed.collect());
        self.structs.insert(name.clone());
        self.enum_items.push(ast::Stmt::StructDecl {
            name: name.clone(),
            fields,
            span: Span::unknown(),
            is_public: false,
        });
        name
    }

    pub(in crate::hir) fn instantiate_function(
        &mut self,
        instance: String,
        generic: &str,
        bindings: Bindings,
    ) {
        let (params, return_type, mut body, span) = {
            let def = &self.fns[generic];
            (
                def.params.clone(),
                def.return_type.clone(),
                def.body.clone(),
                def.span,
            )
        };
        // A body of an imported generic keeps that module's checks.
        let imported = self.imported;
        self.imported = crate::module_loader::is_reserved_symbol(generic);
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
        self.imported = imported;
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
            // A `Unit` argument cannot be a generic value.
            let unit = ast::Type::Named("Unit".to_string());
            let Some(actual) = actual.as_ref().filter(|ty| **ty != unit) else {
                continue;
            };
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
        Some(match return_type {
            Some(ty) => self.resolve_with(&ty, &bindings),
            None => ast::Type::Named("Unit".to_string()),
        })
    }

    /// A generic function used as a value takes its type arguments from the
    /// function-reference type expected there (P0-6) and becomes the instance.
    pub(in crate::hir) fn instantiate_function_value(
        &mut self,
        name: &str,
        expected: Option<&ast::Type>,
        expr: &mut ast::Expr,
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
        if let Some(expected @ ast::Type::FunctionRef { .. }) = expected {
            let own = ast::Type::FunctionRef {
                params: params
                    .into_iter()
                    .map(|ty| (ast::ParamMode::Let, ty))
                    .collect(),
                return_type: return_type.map(Box::new),
            };
            if let Err((parameter, first, second)) =
                self.unify(&own, expected, &type_params, &mut bindings)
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
            let Some(ty) = bindings.get(parameter) else {
                self.error(
                    DiagnosticCode::GenericTypeNotInferred,
                    "hir.generic_type_not_inferred",
                    &[
                        ("generic", name.to_string()),
                        ("parameter", parameter.clone()),
                    ],
                );
                return None;
            };
            args.push(ty.clone());
        }
        let instance = self.request_function(name, args);
        *expr = ast::Expr::Variable(instance);
        expected.cloned()
    }

    /// Build the instance-struct constructor call for `Enum::Variant(args)`.
    /// For a generic struct `Name(args)` the values stay where they are and the
    /// returned expression is the callee, the instance.
    pub(in crate::hir) fn construct(
        &mut self,
        enum_name: &str,
        variant: &str,
        args: &mut Vec<ast::Expr>,
        expected: Option<&ast::Type>,
        span: Span,
        walked: Option<Vec<Option<ast::Type>>>,
    ) -> Option<(ast::Expr, ast::Type)> {
        self.span = span;
        let (type_params, payload, tag) = if let Some(def) = self.generic_structs.get(enum_name) {
            let fields = def.fields.iter().map(|f| f.ty.clone()).collect();
            (def.type_params.clone(), fields, None)
        } else {
            let (type_params, variants) = {
                let def = &self.enums[enum_name];
                (def.type_params.clone(), def.variants.clone())
            };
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
            if args.len() != payload.len() {
                self.error(
                    DiagnosticCode::TypeMismatch,
                    "hir.generic_variant_payload_arity",
                    &[
                        ("enum_name", enum_name.to_string()),
                        ("variant", variant.to_string()),
                        ("expected", payload.len().to_string()),
                        ("found", args.len().to_string()),
                    ],
                );
                return None;
            }
            (type_params, payload, Some(index))
        };
        let annotated = match expected {
            Some(ast::Type::Named(name)) => self
                .enum_instances
                .get(name)
                .map(|info| (&info.generic, &info.args))
                .or_else(|| {
                    let (generic, args) = self.struct_instances.get(name)?;
                    Some((generic, args))
                })
                .filter(|(generic, _)| *generic == enum_name)
                .map(|(_, args)| args.clone()),
            _ => None,
        }
        .or_else(|| type_params.is_empty().then(Vec::new));
        // The annotation also types the values, so `Some(None)` and
        // `Ok(Err(..))` resolve their inner constructors. A struct field that
        // names no type parameter types its value without one.
        let value_expected: Vec<Option<ast::Type>> = {
            let bindings: Bindings = type_params
                .iter()
                .cloned()
                .zip(annotated.iter().flatten().cloned())
                .collect();
            payload
                .iter()
                .map(|pattern| {
                    let known =
                        annotated.is_some() || (tag.is_none() && !mentions(pattern, &type_params));
                    known.then(|| self.resolve_with(pattern, &bindings))
                })
                .collect()
        };
        // A bare `None` in a `T` field gives nothing to infer `T` from: it is
        // typed once the other values have fixed `T`.
        let waits: Vec<bool> = payload
            .iter()
            .zip(args.iter())
            .map(|(pattern, arg)| {
                tag.is_none()
                    && annotated.is_none()
                    && matches!(arg, ast::Expr::None)
                    && matches!(pattern, ast::Type::Named(p) if type_params.contains(p))
            })
            .collect();
        let arg_types: Vec<Option<ast::Type>> = match walked {
            Some(types) => types,
            None => args
                .iter_mut()
                .enumerate()
                .map(|(i, a)| {
                    if waits.get(i) == Some(&true) {
                        return None;
                    }
                    self.walk_expr(a, value_expected.get(i).and_then(Option::as_ref))
                })
                .collect(),
        };
        self.span = span;
        let type_args = match annotated {
            Some(type_args) => type_args,
            None => {
                let mut bindings = Bindings::new();
                for (pattern, actual) in payload.iter().zip(&arg_types) {
                    let Some(actual) = actual else { continue };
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
        let Some(index) = tag else {
            let bindings: Bindings = type_params.into_iter().zip(type_args).collect();
            for ((arg, pattern), waits) in args.iter_mut().zip(&payload).zip(waits) {
                if waits {
                    let expected = self.resolve_with(pattern, &bindings);
                    self.walk_expr(arg, Some(&expected));
                }
            }
            return Some((
                ast::Expr::Variable(instance.clone()),
                ast::Type::Named(instance),
            ));
        };
        // Only the tag and the built variant's values: nothing else is evaluated.
        let mut call_args = vec![ast::Expr::Integer(index as i64)];
        call_args.append(args);
        let mut arg_spans = vec![span];
        match self.part_spans.get(&span) {
            Some(values) if values.len() + 1 == call_args.len() => arg_spans.extend(values),
            _ => arg_spans.resize(call_args.len(), span),
        }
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

/// The first view in `ty`, and the diagnostic key of the outermost type
/// around it; `None` as the key when `ty` is the view itself.
pub(in crate::hir) fn find_view<'a>(
    ty: &'a ast::Type,
    around: Option<&'static str>,
) -> Option<(Option<&'static str>, &'a ast::Type)> {
    use ast::Type;
    let within = |inner, key| find_view(inner, around.or(Some(key)));
    match ty {
        Type::Slice { .. } | Type::TextView => Some((around, ty)),
        Type::Array { element, .. }
        | Type::ArrayNamed { element, .. }
        | Type::ArrayParam { element, .. } => within(element, "semantic_gate.view_element"),
        Type::Option { some } => within(some, "semantic_gate.view_type_argument"),
        Type::Result { ok, err } => within(ok, "semantic_gate.view_type_argument")
            .or_else(|| within(err, "semantic_gate.view_type_argument")),
        Type::Generic { args, .. } | Type::QualifiedGeneric { args, .. } => args
            .iter()
            .find_map(|arg| within(arg, "semantic_gate.view_type_argument")),
        Type::FunctionRef {
            params,
            return_type,
        } => params
            .iter()
            .find_map(|(_, ty)| within(ty, "semantic_gate.view_function_value"))
            .or_else(|| {
                let ty = return_type.as_deref()?;
                within(ty, "semantic_gate.view_return")
            }),
        _ => None,
    }
}

/// Whether `ty` names one of `params` anywhere.
fn mentions(ty: &ast::Type, params: &[String]) -> bool {
    use ast::Type;
    let inner = |t: &Type| mentions(t, params);
    match ty {
        Type::Named(name) => params.contains(name),
        Type::ArrayParam { .. } | Type::OwnedTextParam { .. } => true,
        Type::Pointer(t)
        | Type::Slice { element: t }
        | Type::Array { element: t, .. }
        | Type::ArrayNamed { element: t, .. }
        | Type::Buffer { element: t }
        | Type::Option { some: t } => inner(t),
        Type::Result { ok, err } => inner(ok) || inner(err),
        Type::Generic { args, .. } => args.iter().any(inner),
        Type::FunctionRef {
            params: values,
            return_type,
        } => values.iter().any(|(_, t)| inner(t)) || return_type.as_deref().is_some_and(inner),
        _ => false,
    }
}

/// A view borrows its elements, so no variant may hold one.
fn is_view(ty: &ast::Type) -> bool {
    use ast::Type;
    match ty {
        Type::Slice { .. } | Type::TextView | Type::Buffer { .. } => true,
        Type::Array { element, .. }
        | Type::ArrayNamed { element, .. }
        | Type::ArrayParam { element, .. } => is_view(element),
        _ => false,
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

/// Built-in patterns never reach match lowering. For a rejected scrutinee they
/// become tag tests, so the arm bodies and bindings are still checked. A tag has
/// the scrutinee's type (`try_send` is `Bool`) so it adds no error of its own.
pub(in crate::hir) fn defer_builtin_arms(arms: &mut [ast::MatchArm], bool_scrutinee: bool) {
    use ast::MatchPattern;
    for arm in arms {
        let (tag, binding) = match &arm.pattern {
            MatchPattern::Some { binding } | MatchPattern::Ok { binding } => (1, Some(binding)),
            MatchPattern::Err { binding } => (0, Some(binding)),
            MatchPattern::None => (0, None),
            _ => continue,
        };
        if let Some(name) = binding.cloned() {
            let bind = ast::Stmt::Let {
                name,
                declared_type: Some(ast::Type::I64),
                value: ast::Expr::Integer(0),
                span: Span::unknown(),
                initializer_span: Span::unknown(),
            };
            arm.body.insert(0, bind);
        }
        arm.pattern = MatchPattern::Literal(if bool_scrutinee {
            ast::Expr::Boolean(tag == 1)
        } else {
            ast::Expr::Integer(tag)
        });
    }
}

type UnknownExpr = (DiagnosticCode, &'static str, String);

impl Monomorphizer {
    /// Lowering or `semantic_gate` is certain to reject `expr`, so no inference
    /// error may pre-empt that diagnostic.
    pub(in crate::hir) fn rejected_downstream(&self, expr: &ast::Expr) -> bool {
        use ast::Expr;
        match expr {
            Expr::QualifiedCall {
                module, function, ..
            } => !self
                .signatures
                .contains_key(&format!("{module}.{function}")),
            Expr::TrySend { .. } | Expr::TryRecv { .. } | Expr::TimeoutRecv { .. } => true,
            // A copy of a binding that is rejected is rejected with it.
            Expr::Variable(name) => self.rejected_bindings.contains(name),
            Expr::Some { value } | Expr::Ok { value } | Expr::Err { value } => {
                self.rejected_downstream(value)
            }
            _ => false,
        }
    }

    pub(in crate::hir) fn unknown_payload(
        &mut self,
        expr: &mut ast::Expr,
        variant: &str,
        payload: &mut Option<ast::Expr>,
    ) -> bool {
        let Some(value) = payload.as_ref().and_then(|value| self.unknown_expr(value)) else {
            return false;
        };
        self.error(value.0, value.1, &[("name", value.2)]);
        *expr = match (variant, payload.take()) {
            ("Some", Some(value)) => ast::Expr::Some {
                value: Box::new(value),
            },
            ("Ok", Some(value)) => ast::Expr::Ok {
                value: Box::new(value),
            },
            ("Err", Some(value)) => ast::Expr::Err {
                value: Box::new(value),
            },
            _ => ast::Expr::None,
        };
        true
    }

    pub(in crate::hir) fn unknown_expr(&mut self, expr: &ast::Expr) -> Option<UnknownExpr> {
        match expr {
            ast::Expr::Variable(name) if self.lookup(name).is_none() => Some((
                DiagnosticCode::UnknownName,
                "hir.name_not_found",
                name.clone(),
            )),
            ast::Expr::Call { callee, .. } => {
                let ast::Expr::Variable(name) = callee.as_ref() else {
                    return None;
                };
                if self.fns.contains_key(name)
                    || self.generic_structs.contains_key(name)
                    || self.builtin_return(name).is_some()
                    || self.exchange_call(name).is_some()
                    || self.signatures.contains_key(name)
                    || self.structs.contains(name)
                {
                    None
                } else {
                    Some((
                        DiagnosticCode::UnknownFunction,
                        "hir.function_not_found",
                        name.clone(),
                    ))
                }
            }
            _ => None,
        }
    }

    pub(in crate::hir) fn unknown_match_diagnostic(
        &mut self,
        value: &ast::Expr,
        scrutinee_unknown: bool,
    ) -> bool {
        if !scrutinee_unknown || !self.diagnostics.is_empty() {
            return false;
        }
        if let ast::Expr::Variable(name) = value {
            if self.binding_rejected_downstream(name) {
                return false;
            }
        }
        let unknown = match value {
            ast::Expr::Variable(name) => self
                .unknown_bindings
                .get(name)
                .cloned()
                .or_else(|| Some((self.unknown_expr(value)?, self.span))),
            _ => self.unknown_expr(value).map(|unknown| (unknown, self.span)),
        };
        if let Some((unknown, span)) = unknown {
            // An unknown value is reported where it was bound to the name.
            self.span = span;
            self.error(unknown.0, unknown.1, &[("name", unknown.2)]);
            true
        } else {
            false
        }
    }

    pub(in crate::hir) fn record_unknown_binding(
        &mut self,
        name: &str,
        value: &ast::Expr,
        inferred_unknown: bool,
    ) {
        if inferred_unknown {
            if self.rejected_downstream(value) {
                self.rejected_bindings.insert(name.to_string());
            }
            if let Some(unknown) = self.unknown_expr(value) {
                self.unknown_bindings
                    .insert(name.to_string(), (unknown, self.span));
            }
        }
    }

    pub(in crate::hir) fn binding_rejected_downstream(&self, name: &str) -> bool {
        self.rejected_bindings.contains(name)
    }
}
