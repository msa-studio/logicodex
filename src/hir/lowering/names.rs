//! Module-graph name resolution on the AST: replaces `module.Type` forms with the defining module's generated names and checks imports, privacy and public signatures. Runs before lowering; it decides no type rule.
use super::generics::catalog_diagnostic;
use crate::ast::{
    Expr, GenericParam, GenericParamKind, GenericVariant, MatchPattern, Param, Program, Stmt, Type,
};
use crate::module_loader::mangle_symbol;
use crate::span::{Diagnostic, DiagnosticCode, Span};
use std::collections::{HashMap, HashSet};

/// A struct or enum of one module. A struct has no `variants`.
pub(in crate::hir) struct TypeDecl {
    is_public: bool,
    /// Each variant with its payload count.
    variants: Option<Vec<(String, usize)>>,
}

/// A function of one module.
struct FnDecl {
    is_public: bool,
    generic: bool,
}

#[derive(Default)]
pub(in crate::hir) struct ModuleDecls {
    types: HashMap<String, TypeDecl>,
    fns: HashMap<String, FnDecl>,
    consts: HashMap<String, bool>,
}

/// The declarations of every file of the loaded graph; the root's name is empty.
pub(in crate::hir) type GraphTypes = HashMap<String, ModuleDecls>;

/// The type and function declarations of one program.
pub(in crate::hir) fn declared_types(program: &Program) -> ModuleDecls {
    let mut decls = ModuleDecls::default();
    let variants_of = |variants: &[GenericVariant]| {
        let pairs = variants.iter().map(|v| (v.name.clone(), v.payload.len()));
        Some(pairs.collect::<Vec<_>>())
    };
    for stmt in &program.statements {
        let (name, is_public, variants) = match stmt {
            Stmt::StructDecl {
                name, is_public, ..
            }
            | Stmt::GenericStructDecl {
                name, is_public, ..
            } => (name, *is_public, None),
            Stmt::EnumDecl {
                name,
                is_public,
                variants,
                ..
            } => (name, *is_public, variants_of(variants)),
            Stmt::GenericEnumDecl {
                name,
                is_public,
                variants,
                ..
            } => (name, *is_public, variants_of(variants)),
            Stmt::Function {
                name, is_public, ..
            }
            | Stmt::GenericFunction {
                name, is_public, ..
            } => {
                let declaration = FnDecl {
                    is_public: *is_public,
                    generic: matches!(stmt, Stmt::GenericFunction { .. }),
                };
                decls.fns.insert(name.clone(), declaration);
                continue;
            }
            Stmt::ExternBlock { functions, .. } => {
                for function in functions {
                    let declaration = FnDecl {
                        is_public: false,
                        generic: false,
                    };
                    decls.fns.insert(function.name.clone(), declaration);
                }
                continue;
            }
            _ => continue,
        };
        let declaration = TypeDecl {
            is_public,
            variants,
        };
        decls.types.insert(name.clone(), declaration);
    }
    for stmt in &program.statements {
        if let Stmt::Const {
            name, is_public, ..
        } = stmt
        {
            decls.consts.insert(name.clone(), *is_public);
        }
    }
    decls
}

pub(in crate::hir) struct Resolver<'a> {
    module: &'a str,
    imports: &'a HashSet<String>,
    graph: &'a GraphTypes,
    graph_modules: &'a HashSet<String>,
    /// Types of this file that get a generated name (imported modules only).
    local: HashSet<String>,
    /// Constants of this file that get a generated name.
    local_consts: HashSet<String>,
    /// The members of `local` that are not `public`.
    private: HashSet<String>,
    /// Inside a generic body of an imported module, its type parameters. That
    /// body is lowered wherever it is instantiated, so every name in it must
    /// already be the defining module's.
    generic_body: Option<HashSet<String>>,
    /// The `const N: I64` members of `generic_body`: the names that are values.
    integer_params: HashSet<String>,
    /// Local names in scope; a local wins over a constant or module name. The
    /// first entry is the top level, which function bodies do not see.
    scopes: Vec<HashSet<String>>,
    span: Span,
    out: Vec<Diagnostic>,
}

/// Resolve one file in place. `module` is empty for the root.
pub(in crate::hir) fn resolve_names(
    module: &str,
    program: &mut Program,
    imports: &HashSet<String>,
    graph: &GraphTypes,
    graph_modules: &HashSet<String>,
) -> Vec<Diagnostic> {
    let mut declared = declared_types(program).types;
    if module.is_empty() {
        declared.clear();
    }
    let private = declared
        .iter()
        .filter(|(_, decl)| !decl.is_public)
        .map(|(name, _)| name.clone())
        .collect();
    let local = declared.into_keys().collect();
    let local_consts = graph
        .get(module)
        .map(|decls| decls.consts.keys().cloned().collect())
        .unwrap_or_default();
    let mut resolver = Resolver {
        module,
        imports,
        graph,
        graph_modules,
        local,
        local_consts,
        private,
        generic_body: None,
        integer_params: HashSet::new(),
        scopes: vec![HashSet::new()],
        span: Span::unknown(),
        out: Vec::new(),
    };
    for stmt in &mut program.statements {
        resolver.stmt(stmt);
    }
    resolver.out
}

impl Resolver<'_> {
    fn local_name(&self, name: &str) -> Option<String> {
        self.local
            .contains(name)
            .then(|| mangle_symbol(self.module, name))
    }

    fn is_bound(&self, name: &str) -> bool {
        self.scopes.iter().any(|scope| scope.contains(name))
    }

    fn bind(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string());
        }
    }

    fn scoped(&mut self, resolve: impl FnOnce(&mut Self)) {
        self.scopes.push(HashSet::new());
        resolve(self);
        self.scopes.pop();
    }

    /// Resolve a body that sees its parameters and no outer local.
    fn function_scope(&mut self, params: &[Param], resolve: impl FnOnce(&mut Self)) {
        let names = params.iter().map(|param| param.name.clone()).collect();
        let outer = std::mem::replace(&mut self.scopes, vec![names]);
        resolve(self);
        self.scopes = outer;
    }

    /// Whether a local holds the first part of `path`, so it names no module.
    fn is_shadowed(&self, path: &str) -> bool {
        self.is_bound(path.split('.').next().unwrap_or(path))
    }

    /// The generated constant for a dotted chain such as `m.geo.N`, when its
    /// first part is no local and the rest names a loaded module. `None` leaves
    /// the chain a field access.
    fn constant_path(&mut self, base: &Expr, name: &str) -> Option<String> {
        let module = self.module_path(base)?;
        if self
            .graph
            .get(module.as_str())
            .is_some_and(|d| d.fns.contains_key(name))
        {
            return self.qualified_function(&module, name);
        }
        self.qualified_constant(&module, name)
    }

    /// The loaded module a dotted chain such as `m.geo` names, when its first
    /// part is no local.
    fn module_path(&self, base: &Expr) -> Option<String> {
        let mut parts = Vec::new();
        let mut current = base;
        while let Expr::FieldAccess { base, field } = current {
            parts.push(field.as_str());
            current = base;
        }
        let Expr::Variable(first) = current else {
            return None;
        };
        if self.is_bound(first) {
            return None;
        }
        parts.push(first);
        parts.reverse();
        let module = parts.join(".");
        self.graph_modules.contains(&module).then_some(module)
    }

    /// `module.function` used as a value: the generated function name, or a
    /// diagnostic (not imported, private) and `None`.
    fn qualified_function(&mut self, module: &str, name: &str) -> Option<String> {
        let is_public = self.graph.get(module)?.fns.get(name)?.is_public;
        if !self.imports.contains(module) {
            let fields = [("module", module.to_string())];
            self.fail(
                DiagnosticCode::UnknownName,
                "hir.module_not_imported",
                &fields,
            );
            None
        } else if !is_public {
            let fields = [
                ("module", module.to_string()),
                ("function", name.to_string()),
            ];
            self.fail(
                DiagnosticCode::PrivateItemAccess,
                "hir.qualified_function_private",
                &fields,
            );
            None
        } else {
            Some(mangle_symbol(module, name))
        }
    }

    fn rename_local(&self, name: &mut String) {
        if let Some(generated) = self.local_name(name) {
            *name = generated;
        }
    }

    /// Whether some file declares `name`, so a generic body moved there could
    /// reach it. Such a name becomes this module's, and stays unresolved.
    fn leaks(&self, name: &str, found: impl Fn(&ModuleDecls, &str) -> bool) -> bool {
        self.generic_body.is_some() && self.graph.values().any(|decls| found(decls, name))
    }

    fn rename_type(&self, name: &mut String) {
        if let Some(params) = &self.generic_body {
            if params.contains(name) {
                return;
            }
        }
        if self.local.contains(name) || self.leaks(name, |d, n| d.types.contains_key(n)) {
            *name = mangle_symbol(self.module, name);
        }
    }

    /// The callee of a plain call: a struct constructor or a function. A plain
    /// function outside a generic body keeps its name for lowering to resolve.
    fn rename_callee(&self, name: &mut String) {
        // A parameter or local that holds a function hides every function.
        if self.is_bound(name) {
            return;
        }
        if self.local.contains(name) {
            return self.rename_local(name);
        }
        if self.module.is_empty() {
            return;
        }
        let own = self
            .graph
            .get(self.module)
            .and_then(|decls| decls.fns.get(name.as_str()));
        let renamed = match own {
            Some(function) => function.generic || self.generic_body.is_some(),
            None => self.leaks(name, |d, n| {
                d.fns.contains_key(n) || d.types.contains_key(n)
            }),
        };
        if renamed {
            *name = mangle_symbol(self.module, name);
        }
    }

    /// A function of this module named as a value that generic instantiation
    /// finds by its generated name: a generic function, or any function named
    /// inside a generic body.
    fn is_generic_function_value(&self, name: &str) -> bool {
        !self.module.is_empty()
            && self
                .graph
                .get(self.module)
                .and_then(|decls| decls.fns.get(name))
                .is_some_and(|function| function.generic || self.generic_body.is_some())
    }

    /// Resolve the body of a generic declaration with its type parameters.
    fn generic(&mut self, params: &[GenericParam], resolve: impl FnOnce(&mut Self)) {
        if !self.module.is_empty() {
            self.generic_body = Some(params.iter().map(|p| p.name.clone()).collect());
            self.integer_params = params
                .iter()
                .filter(|p| p.kind == GenericParamKind::ConstI64)
                .map(|p| p.name.clone())
                .collect();
        }
        resolve(self);
        self.generic_body = None;
        self.integer_params.clear();
    }

    /// `module.function` that must become a plain call of the generated name: a
    /// generic function, or any function named inside a generic body.
    fn qualified_call(&mut self, module: &str, function: &str) -> Option<String> {
        let decl = self.graph.get(module)?.fns.get(function)?;
        if !decl.generic && self.generic_body.is_none() {
            return None;
        }
        let is_public = decl.is_public;
        if !self.imports.contains(module) {
            let fields = [("module", module.to_string())];
            self.fail(
                DiagnosticCode::UnknownName,
                "hir.module_not_imported",
                &fields,
            );
            None
        } else if !is_public {
            let fields = [
                ("module", module.to_string()),
                ("function", function.to_string()),
            ];
            self.fail(
                DiagnosticCode::PrivateItemAccess,
                "hir.qualified_function_private",
                &fields,
            );
            None
        } else {
            Some(mangle_symbol(module, function))
        }
    }

    fn fail(&mut self, code: DiagnosticCode, key: &'static str, fields: &[(&'static str, String)]) {
        self.out
            .push(catalog_diagnostic(code, self.span, key, fields));
    }

    fn qualified_constant(&mut self, module: &str, name: &str) -> Option<String> {
        let fields = [("module", module.to_string()), ("name", name.to_string())];
        if !self.imports.contains(module) {
            if self.graph_modules.contains(module) {
                self.fail(
                    DiagnosticCode::UnknownName,
                    "hir.module_not_imported",
                    &[("module", module.to_string())],
                );
            } else {
                self.fail(
                    DiagnosticCode::UnknownName,
                    "hir.qualified_constant_not_found",
                    &fields,
                );
            }
            return None;
        }
        match self.graph.get(module).and_then(|d| d.consts.get(name)) {
            None => {
                self.fail(
                    DiagnosticCode::UnknownName,
                    "hir.qualified_constant_not_found",
                    &fields,
                );
                None
            }
            Some(false) => {
                self.fail(
                    DiagnosticCode::PrivateItemAccess,
                    "hir.qualified_constant_private",
                    &fields,
                );
                None
            }
            Some(true) => Some(mangle_symbol(module, name)),
        }
    }

    /// `module.name` as a generated type name, or a diagnostic and `None`.
    fn qualified(&mut self, module: &str, name: &str) -> Option<String> {
        let type_fields = [
            ("module", module.to_string()),
            ("type_name", name.to_string()),
        ];
        if !self.imports.contains(module) {
            if self.graph_modules.contains(module) {
                let fields = [("module", module.to_string())];
                self.fail(
                    DiagnosticCode::UnknownName,
                    "hir.module_not_imported",
                    &fields,
                );
            } else {
                self.fail(
                    DiagnosticCode::UnknownType,
                    "hir.qualified_type_not_found",
                    &type_fields,
                );
            }
            return None;
        }
        let declaration = self.graph.get(module).and_then(|d| d.types.get(name));
        match declaration.map(|decl| decl.is_public) {
            None => {
                self.fail(
                    DiagnosticCode::UnknownType,
                    "hir.qualified_type_not_found",
                    &type_fields,
                );
                None
            }
            Some(false) => {
                self.fail(
                    DiagnosticCode::PrivateItemAccess,
                    "hir.qualified_type_private",
                    &type_fields,
                );
                None
            }
            Some(true) => Some(mangle_symbol(module, name)),
        }
    }

    /// Variant and arity of an enum of module `module`; `false` after a diagnostic.
    fn variant(&mut self, module: &str, name: &str, variant: &str, found: usize) -> bool {
        let declared = self.declared_arity(module, name, variant);
        if declared == Some(found) {
            return true;
        }
        let mut fields = vec![
            ("enum_name", format!("{module}.{name}")),
            ("variant", variant.to_string()),
        ];
        if let Some(expected) = declared {
            fields.push(("expected", expected.to_string()));
            fields.push(("found", found.to_string()));
            let key = "hir.generic_variant_payload_arity";
            self.fail(DiagnosticCode::TypeMismatch, key, &fields);
        } else {
            let key = "hir.enum_variant_not_found";
            self.fail(DiagnosticCode::UnknownEnumVariant, key, &fields);
        }
        false
    }

    /// Number of values the declared variant holds.
    fn declared_arity(&self, module: &str, name: &str, variant: &str) -> Option<usize> {
        self.graph
            .get(module)
            .and_then(|d| d.types.get(name))
            .and_then(|decl| decl.variants.as_ref())
            .and_then(|variants| variants.iter().find(|v| v.0 == variant))
            .map(|v| v.1)
    }

    /// The same check and rename for this file's own enum (imported modules only).
    /// `found` is `None` for a `match` arm: `semantic_gate` judges its variant
    /// and its values, so only the rename is done here.
    fn local_variant(&mut self, enum_name: &mut String, variant: &str, found: Option<usize>) {
        let is_enum =
            |d: &ModuleDecls, n: &str| d.types.get(n).is_some_and(|t| t.variants.is_some());
        if self.local.contains(enum_name) {
            if self
                .graph
                .get(self.module)
                .is_some_and(|d| is_enum(d, enum_name))
            {
                let module = self.module;
                if let Some(found) = found {
                    self.variant(module, enum_name, variant, found);
                }
                self.rename_local(enum_name);
            }
        } else if self.leaks(enum_name, is_enum) {
            let fields = [
                ("enum_name", enum_name.clone()),
                ("variant", variant.to_string()),
            ];
            let code = DiagnosticCode::UnknownEnumVariant;
            self.fail(code, "hir.enum_variant_not_found", &fields);
        }
    }

    /// OD-LEX-BC-P02-01 section 2: a public item of an imported module must not
    /// expose a private type. `private` is empty for the root, which is exempt.
    fn check_exposed<'t>(&mut self, item: &str, types: impl Iterator<Item = &'t Type>) {
        let mut found = Vec::new();
        types.for_each(|ty| self.private_in(ty, &mut found));
        for type_name in found {
            let fields = [
                ("module", self.module.to_string()),
                ("item", item.to_string()),
                ("type_name", type_name),
            ];
            self.fail(
                DiagnosticCode::PrivateItemAccess,
                "hir.private_type_in_public_item",
                &fields,
            );
        }
    }

    /// Private types named anywhere inside `ty`, each once.
    fn private_in(&self, ty: &Type, found: &mut Vec<String>) {
        match ty {
            Type::Named(name) => self.private_name(name, found),
            Type::Pointer(inner)
            | Type::Slice { element: inner }
            | Type::Array { element: inner, .. }
            | Type::ArrayNamed { element: inner, .. }
            | Type::ArrayParam { element: inner, .. }
            | Type::Buffer { element: inner }
            | Type::Option { some: inner } => self.private_in(inner, found),
            Type::Result { ok, err } => {
                self.private_in(ok, found);
                self.private_in(err, found);
            }
            Type::Generic { name, args } => {
                self.private_name(name, found);
                args.iter().for_each(|arg| self.private_in(arg, found));
            }
            Type::QualifiedGeneric { args, .. } => {
                args.iter().for_each(|arg| self.private_in(arg, found))
            }
            Type::FunctionRef {
                params,
                return_type,
            } => {
                params.iter().for_each(|(_, ty)| self.private_in(ty, found));
                if let Some(ty) = return_type {
                    self.private_in(ty, found);
                }
            }
            _ => {}
        }
    }

    fn private_name(&self, name: &String, found: &mut Vec<String>) {
        let parameter = self.generic_body.as_ref().is_some_and(|p| p.contains(name));
        if !parameter && self.private.contains(name) && !found.contains(name) {
            found.push(name.clone());
        }
    }

    fn ty(&mut self, ty: &mut Type) {
        match ty {
            Type::Named(name) => self.rename_type(name),
            Type::QualifiedGeneric { module, name, args } => {
                args.iter_mut().for_each(|arg| self.type_argument(arg));
                if let Some(generated) = self.qualified(module, name) {
                    *ty = Type::Generic {
                        name: generated,
                        args: std::mem::take(args),
                    };
                }
            }
            Type::Qualified { module, name } => {
                if let Some(generated) = self.qualified(module, name) {
                    *ty = Type::Named(generated);
                }
            }
            Type::Pointer(inner) => self.ty(inner),
            Type::Slice { element } | Type::Array { element, .. } | Type::Buffer { element } => {
                self.ty(element)
            }
            Type::ArrayNamed {
                element,
                module,
                name,
            } => {
                self.ty(element);
                let generated = match module {
                    Some(module) => self.qualified_constant(module, name),
                    None if self.local_consts.contains(name) => {
                        Some(mangle_symbol(self.module, name))
                    }
                    None => {
                        self.fail(
                            DiagnosticCode::UnknownName,
                            "hir.name_not_found",
                            &[("name", name.clone())],
                        );
                        None
                    }
                };
                if let Some(generated) = generated {
                    *name = generated;
                    *module = None;
                }
            }
            Type::Option { some } => self.ty(some),
            Type::Result { ok, err } => {
                self.ty(ok);
                self.ty(err);
            }
            Type::FunctionRef {
                params,
                return_type,
            } => {
                params.iter_mut().for_each(|(_, ty)| self.ty(ty));
                if let Some(ty) = return_type {
                    self.ty(ty);
                }
            }
            Type::Generic { name, args } => {
                self.rename_type(name);
                args.iter_mut().for_each(|arg| self.type_argument(arg));
            }
            Type::ArrayParam { element, .. } => self.ty(element),
            Type::OwnedTextParam { .. } | Type::ConstArg { .. } | Type::TextView => {}
            Type::I32
            | Type::I64
            | Type::U16
            | Type::U32
            | Type::I8
            | Type::I16
            | Type::U8
            | Type::U64
            | Type::F32
            | Type::F64
            | Type::Bool
            | Type::String
            | Type::OwnedText { .. }
            | Type::Opaque { .. }
            | Type::Channel { .. } => {}
        }
    }

    /// A type argument may name a constant, for an integer parameter.
    fn type_argument(&mut self, arg: &mut Type) {
        let declares = |module: &str, name: &str| {
            self.graph
                .get(module)
                .is_some_and(|decls| decls.consts.contains_key(name))
        };
        match arg {
            Type::Qualified { module, name } if declares(module, name) => {
                if let Some(generated) = self.qualified_constant(module, name) {
                    *arg = Type::Named(generated);
                }
            }
            Type::Named(name) if self.local_consts.contains(name) && !self.local.contains(name) => {
                if !self.generic_body.as_ref().is_some_and(|p| p.contains(name)) {
                    *name = mangle_symbol(self.module, name);
                }
            }
            _ => self.ty(arg),
        }
    }

    fn params(&mut self, params: &mut [Param]) {
        for param in params {
            self.ty(&mut param.ty);
        }
    }

    fn block(&mut self, body: &mut [Stmt]) {
        self.scoped(|this| body.iter_mut().for_each(|stmt| this.stmt(stmt)));
    }

    fn stmt(&mut self, stmt: &mut Stmt) {
        match stmt {
            Stmt::Use { .. }
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::Service { .. } => {}
            Stmt::Const {
                name,
                ty,
                value,
                span,
                is_public,
            } => {
                self.span = *span;
                if *is_public && !self.module.is_empty() {
                    self.check_exposed(name, std::iter::once(&*ty));
                }
                self.ty(ty);
                self.expr(value);
                if self.local_consts.contains(name) {
                    *name = mangle_symbol(self.module, name);
                }
            }
            Stmt::HardwareDecl {
                name,
                ty,
                address,
                span,
            } => {
                self.span = *span;
                self.ty(ty);
                self.expr(address);
                self.bind(name);
            }
            Stmt::Loop { body, .. }
            | Stmt::Block { body, .. }
            | Stmt::UnsafeBlock { body, .. }
            | Stmt::HardwareZone { body, .. } => self.block(body),
            Stmt::TestFunction { body, .. } => {
                if self.module.is_empty() {
                    self.function_scope(&[], |this| this.block(body));
                }
            }
            Stmt::Function {
                name,
                params,
                return_type,
                body,
                span,
                is_public,
            } => {
                self.span = *span;
                if *is_public {
                    let types = params.iter().map(|p| &p.ty).chain(return_type.iter());
                    self.check_exposed(name, types);
                }
                self.params(params);
                if let Some(ty) = return_type {
                    self.ty(ty);
                }
                self.function_scope(params, |this| this.block(body));
            }
            Stmt::GenericFunction {
                name,
                type_params,
                params,
                return_type,
                body,
                span,
                is_public,
            } => {
                self.span = *span;
                self.generic(type_params, |this| {
                    if *is_public {
                        let types = params.iter().map(|p| &p.ty).chain(return_type.iter());
                        this.check_exposed(name, types);
                    }
                    this.params(params);
                    if let Some(ty) = return_type {
                        this.ty(ty);
                    }
                    this.function_scope(params, |this| this.block(body));
                });
                if !self.module.is_empty() {
                    *name = mangle_symbol(self.module, name);
                }
            }
            Stmt::Let {
                name,
                declared_type,
                value,
                span,
                ..
            } => {
                self.span = *span;
                if let Some(ty) = declared_type {
                    self.ty(ty);
                }
                self.expr(value);
                self.bind(name);
            }
            Stmt::Print { value, span }
            | Stmt::Return { value, span }
            | Stmt::ExprStmt { value, span } => {
                self.span = *span;
                self.expr(value);
            }
            Stmt::If {
                condition,
                condition_span,
                then_branch,
                else_branch,
                ..
            } => {
                self.span = *condition_span;
                self.expr(condition);
                self.block(then_branch);
                self.block(else_branch);
            }
            Stmt::While {
                condition,
                body,
                span,
                ..
            } => {
                self.span = *span;
                self.expr(condition);
                self.block(body);
            }
            Stmt::For {
                variable,
                iterable,
                body,
                span,
                ..
            } => {
                self.span = *span;
                self.expr(iterable);
                self.scoped(|this| {
                    this.bind(variable);
                    this.block(body);
                });
            }
            Stmt::StructDecl {
                name,
                fields,
                span,
                is_public,
                ..
            } => {
                self.span = *span;
                if *is_public {
                    self.check_exposed(name, fields.iter().map(|p| &p.ty));
                }
                self.rename_local(name);
                self.params(fields);
            }
            Stmt::GenericStructDecl {
                name,
                params,
                fields,
                span,
                is_public,
            } => {
                self.span = *span;
                self.generic(params, |this| {
                    if *is_public {
                        this.check_exposed(name, fields.iter().map(|p| &p.ty));
                    }
                    this.params(fields);
                });
                self.rename_local(name);
            }
            Stmt::EnumDecl {
                name,
                variants,
                span,
                is_public,
            } => {
                self.span = *span;
                if *is_public {
                    self.check_exposed(name, variants.iter().flat_map(|v| &v.payload));
                }
                self.rename_local(name);
                for variant in variants {
                    variant.payload.iter_mut().for_each(|ty| self.ty(ty));
                }
            }
            Stmt::GenericEnumDecl {
                name,
                type_params,
                variants,
                span,
                is_public,
            } => {
                self.span = *span;
                self.generic(type_params, |this| {
                    if *is_public {
                        this.check_exposed(name, variants.iter().flat_map(|v| &v.payload));
                    }
                    for variant in variants {
                        variant.payload.iter_mut().for_each(|ty| this.ty(ty));
                    }
                });
                self.rename_local(name);
            }
            Stmt::ExternBlock {
                functions, span, ..
            } => {
                self.span = *span;
                for function in functions {
                    self.params(&mut function.params);
                    if let Some(ty) = &mut function.return_type {
                        self.ty(ty);
                    }
                }
            }
            Stmt::Match { value, arms, span } => {
                self.span = *span;
                self.expr(value);
                for arm in arms {
                    self.span = arm.span;
                    self.pattern(&mut arm.pattern);
                    self.scoped(|this| {
                        this.pattern_bindings(&arm.pattern);
                        this.block(&mut arm.body);
                    });
                }
            }
            Stmt::Actor {
                params, body, span, ..
            } => {
                self.span = *span;
                self.params(params);
                self.function_scope(params, |this| this.block(body));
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
                self.expr(target);
                self.expr(value);
            }
            Stmt::IndexAssign {
                index, value, span, ..
            } => {
                self.span = *span;
                self.expr(index);
                self.expr(value);
            }
        }
    }

    fn pattern(&mut self, pattern: &mut MatchPattern) {
        match pattern {
            MatchPattern::Literal(value) => self.expr(value),
            MatchPattern::Tuple(items) => items.iter_mut().for_each(|item| self.pattern(item)),
            MatchPattern::Variant {
                enum_name, variant, ..
            } => self.local_variant(enum_name, variant, None),
            MatchPattern::QualifiedVariant {
                module,
                enum_name,
                variant,
                bindings,
            } => {
                // Module and visibility are resolved here; the variant and the
                // number of values of the arm are `semantic_gate`'s to judge.
                if let Some(generated) = self.qualified(module, enum_name) {
                    *pattern = MatchPattern::Variant {
                        enum_name: generated,
                        variant: std::mem::take(variant),
                        bindings: std::mem::take(bindings),
                    };
                }
            }
            _ => {}
        }
    }

    /// An `Identifier` arm names a variant to compare with; it binds nothing.
    fn pattern_bindings(&mut self, pattern: &MatchPattern) {
        match pattern {
            MatchPattern::Ok { binding }
            | MatchPattern::Err { binding }
            | MatchPattern::Some { binding } => self.bind(binding),
            MatchPattern::Tuple(items) => items.iter().for_each(|item| self.pattern_bindings(item)),
            MatchPattern::Variant { bindings, .. }
            | MatchPattern::QualifiedVariant { bindings, .. } => {
                bindings.iter().for_each(|binding| self.bind(binding));
            }
            MatchPattern::Identifier(_)
            | MatchPattern::None
            | MatchPattern::Wildcard
            | MatchPattern::Literal(_) => {}
        }
    }

    fn exprs(&mut self, exprs: &mut [Expr]) {
        exprs.iter_mut().for_each(|expr| self.expr(expr));
    }

    fn expr(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Integer(_)
            | Expr::TypedInteger { .. }
            | Expr::Float { .. }
            | Expr::Boolean(_)
            | Expr::StringLiteral(_)
            | Expr::AddressOfLiteral(_)
            | Expr::None
            | Expr::Recv { .. }
            | Expr::Join { .. }
            | Expr::TryRecv { .. }
            | Expr::Yield => {}
            Expr::Variable(name) => {
                // A type parameter is no value, so its name may be a constant.
                if self.is_bound(name) || self.integer_params.contains(name) {
                } else if self.local_consts.contains(name) {
                    *name = mangle_symbol(self.module, name);
                } else if self.leaks(name, |d, n| d.consts.contains_key(n)) {
                    let fields = [("name", name.clone())];
                    self.fail(DiagnosticCode::UnknownName, "hir.name_not_found", &fields);
                } else if self.is_generic_function_value(name) {
                    *name = mangle_symbol(self.module, name);
                }
            }
            Expr::Cast { expr, target } => {
                self.expr(expr);
                self.ty(target);
            }
            Expr::Unary { operand: inner, .. }
            | Expr::Try { value: inner, .. }
            | Expr::TryTyped { value: inner, .. }
            | Expr::Ok { value: inner }
            | Expr::Err { value: inner }
            | Expr::Some { value: inner }
            | Expr::ChannelCreate { capacity: inner }
            | Expr::Send { value: inner, .. }
            | Expr::TrySend { value: inner, .. }
            | Expr::Sleep { duration_ms: inner }
            | Expr::TimeoutRecv {
                timeout_ms: inner, ..
            }
            | Expr::Grouped(inner) => self.expr(inner),
            Expr::FieldAccess { base, field } => match self.constant_path(base, field) {
                Some(generated) => *expr = Expr::Variable(generated),
                None => self.expr(base),
            },
            Expr::Call {
                callee, args, span, ..
            } => {
                self.span = *span;
                // A struct name is also its constructor.
                if let Expr::Variable(name) = callee.as_mut() {
                    self.rename_callee(name);
                } else {
                    self.expr(callee);
                }
                self.exprs(args);
            }
            Expr::QualifiedCall {
                module,
                function,
                args,
            } => {
                self.exprs(args);
                let is_struct = self
                    .graph
                    .get(module.as_str())
                    .and_then(|d| d.types.get(function.as_str()))
                    .is_some_and(|decl| decl.variants.is_none());
                let target = if is_struct {
                    self.qualified(module, function)
                } else {
                    self.qualified_call(module, function)
                };
                if let Some(generated) = target {
                    let args = std::mem::take(args);
                    let arg_spans = vec![self.span; args.len()];
                    *expr = Expr::Call {
                        callee: Box::new(Expr::Variable(generated)),
                        args,
                        span: self.span,
                        arg_spans,
                    };
                }
            }
            Expr::Binary { left, right, .. }
            | Expr::Range {
                start: left,
                end: right,
                ..
            } => {
                self.expr(left);
                self.expr(right);
            }
            Expr::Index { base, index } => {
                self.expr(base);
                self.expr(index);
            }
            Expr::ArrayLiteral { elements, .. } => self.exprs(elements),
            Expr::ArrayFill { value, len, .. } => {
                self.expr(value);
                self.expr(len);
            }
            Expr::MethodCall { args, .. } | Expr::Spawn { args, .. } => self.exprs(args),
            Expr::EnumVariant { enum_name, variant } => {
                self.local_variant(enum_name, variant, Some(0))
            }
            Expr::EnumConstruct {
                enum_name,
                variant,
                args,
                span,
            } => {
                self.span = *span;
                self.exprs(args);
                self.local_variant(enum_name, variant, Some(args.len()));
            }
            Expr::QualifiedEnumConstruct {
                module,
                enum_name,
                variant,
                args,
                span,
            } => {
                self.exprs(args);
                self.span = *span;
                if let Some(generated) = self.qualified(module, enum_name) {
                    if self.variant(module, enum_name, variant, args.len()) {
                        *expr = Expr::EnumConstruct {
                            enum_name: generated,
                            variant: std::mem::take(variant),
                            args: std::mem::take(args),
                            span: *span,
                        };
                    }
                }
            }
        }
    }
}
