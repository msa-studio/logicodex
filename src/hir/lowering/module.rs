//! Module lowering entry points: programs, modules, items, tests and type resolution into HIR. Orchestrates sibling children; add new top-level item kinds here.
use super::expressions::{lower_expr_ast, retype_block_returns, unit_ref};
use super::generics::{
    catalog_diagnostic, is_instance_symbol, reserved_prefix_diagnostic, Monomorphizer,
};
use super::statements::{
    ast_stmt_span, channel_message_type_diagnostics, lower_spanned_stmt, lower_stmt_ast,
    unlowered_form, unsupported_form_diagnostics,
};
use crate::abi::SafetyContext;
use crate::ast;
use crate::hir::model::*;
use crate::hir::{LoweringContext, SymbolId};
use crate::span::{Diagnostic, DiagnosticCode, Span, Spanned};
use crate::types::{
    CallableId, Mutability, PrimitiveType, TypeId, TypeKind, TypeRef, TypeRegistry,
};
use std::collections::HashMap;

impl<'a> LoweringContext<'a> {
    /// Convert an AST Program to HIR ModuleAst and lower it.
    pub fn lower_program(&mut self, program: ast::Program) -> Result<HirModule, Vec<Diagnostic>> {
        self.lower_program_with_metadata(program)
            .map(|artifact| artifact.module)
    }

    pub fn lower_program_with_metadata(
        &mut self,
        program: ast::Program,
    ) -> Result<LoweredModule, Vec<Diagnostic>> {
        self.lower_program_with_tests(program, TestSelection::All)
    }

    /// Root-program lowering with an explicit test selection (PR-23 TF-1).
    pub fn lower_program_with_tests(
        &mut self,
        program: ast::Program,
        selection: TestSelection,
    ) -> Result<LoweredModule, Vec<Diagnostic>> {
        let mut mono = Monomorphizer::new();
        mono.part_spans = self.symbols.part_spans.parts.clone();
        self.lower_root(program, selection, &mut mono)
    }

    pub(in crate::hir) fn lower_root(
        &mut self,
        program: ast::Program,
        selection: TestSelection,
        mono: &mut Monomorphizer,
    ) -> Result<LoweredModule, Vec<Diagnostic>> {
        use ast::Stmt;
        let known = mono.enums.keys().cloned().collect();
        let unsupported = pre_lowering_diagnostics(&program.statements, false, "", known);
        if !unsupported.is_empty() {
            return Err(unsupported);
        }
        let (program, test_sources, generated) = self.prepare_tests(program, selection)?;
        self.evaluate_integer_arguments(&program, mono);
        let program = mono
            .file("", program)
            .map_err(|errors| self.constant_cause(errors))?;
        self.symbols
            .match_scrutinees
            .extend(std::mem::take(&mut mono.match_scrutinees));
        self.register_tagged_variants(mono);
        self.diagnostics
            .extend(channel_message_type_diagnostics(&program.statements));
        self.register_builtin_callables();
        let mut functions: Vec<Spanned<ItemAst>> = Vec::new();
        let mut top_level_stmts: Vec<Spanned<StmtAst>> = Vec::new();

        for stmt in program.statements {
            match stmt {
                Stmt::Function {
                    name,
                    params,
                    return_type,
                    body,
                    span,
                    is_public,
                } => {
                    functions.push(Spanned {
                        node: ItemAst::Function(FunctionAst {
                            name,
                            params: params
                                .into_iter()
                                .map(|p| ParamAst {
                                    name: p.name,
                                    ty: lower_type_ast(p.ty),
                                    mode: p.mode,
                                })
                                .collect(),
                            return_type: return_type.map(lower_type_ast),
                            body: BlockAst {
                                statements: body.into_iter().map(lower_spanned_stmt).collect(),
                            },
                            is_unsafe: false,
                            is_public,
                        }),
                        span,
                    });
                }
                Stmt::Const {
                    name,
                    ty,
                    value,
                    is_public,
                    span,
                } => functions.push(const_item(name, ty, value, is_public, span)),
                Stmt::StructDecl {
                    name, fields, span, ..
                } => functions.push(struct_item(name, fields, span)),
                Stmt::EnumDecl {
                    name,
                    variants,
                    span,
                    ..
                } => functions.push(enum_item(name, variants, span)),
                Stmt::ExternBlock {
                    abi,
                    functions: decls,
                    span,
                } => {
                    functions.push(Spanned {
                        node: ItemAst::ExternBlock(ExternBlockAst {
                            abi: calling_convention(&abi),
                            functions: decls
                                .into_iter()
                                .map(|f| ExternFnAst {
                                    name: f.name,
                                    params: f
                                        .params
                                        .into_iter()
                                        .map(|p| ParamAst {
                                            name: p.name,
                                            ty: lower_type_ast(p.ty),
                                            mode: p.mode,
                                        })
                                        .collect(),
                                    return_type: f
                                        .return_type
                                        .map(lower_type_ast)
                                        .unwrap_or(TypeAst::Unit),
                                    is_variadic: false,
                                })
                                .collect(),
                        }),
                        span,
                    });
                }
                // Actor declaration: lower the body into a callable function named
                // `__actor_<name>`. The actor's body becomes an ordinary HIR
                // function (no params, unit return) so it exists as real,
                // type-checked, code-generated code. Spawning/threading is a
                // separate concern handled by the runtime; the *semantics* of
                // the actor (ownership, capability, lifetime) remain
                // Logicodex-owned and are layered on top of this lowering.
                Stmt::Actor {
                    name,
                    params,
                    body,
                    span,
                } => {
                    self.symbols
                        .actor_spans
                        .insert(format!("__actor_{name}"), span);
                    functions.push(Spanned {
                        node: ItemAst::Function(FunctionAst {
                            name: format!("__actor_{name}"),
                            // B.1b: captured parameters become real function
                            // params, so `ch` is in the actor body's scope and
                            // resolves to a local (the cross-actor guard no
                            // longer fires; send/recv find the handle).
                            params: params
                                .into_iter()
                                .map(|p| ParamAst {
                                    name: p.name,
                                    ty: lower_type_ast(p.ty),
                                    mode: p.mode,
                                })
                                .collect(),
                            return_type: Some(TypeAst::Unit),
                            body: BlockAst {
                                statements: body.into_iter().map(lower_spanned_stmt).collect(),
                            },
                            is_unsafe: false,
                            is_public: false,
                        }),
                        span: Span::unknown(),
                    });
                }
                Stmt::Use { .. } => {}
                // OD-LEX-HF3-FORMS-01 2.1: a top-level service has no lowering;
                // `check` accepts it and the driver rejects `compile`.
                Stmt::Service { .. } => {}
                other => {
                    let span = ast_stmt_span(&other);
                    top_level_stmts.push(Spanned {
                        node: lower_stmt_ast(other),
                        span,
                    });
                }
            }
        }
        // Wrap remaining top-level statements into a main function
        if !top_level_stmts.is_empty() {
            functions.push(Spanned {
                node: ItemAst::Function(FunctionAst {
                    name: "main".to_string(),
                    params: Vec::new(),
                    return_type: Some(TypeAst::Unit),
                    body: BlockAst {
                        statements: top_level_stmts,
                    },
                    is_unsafe: false,
                    is_public: false,
                }),
                span: Span::unknown(),
            });
        }

        for name in &generated {
            self.symbols.mark_generated_callable(name.clone());
        }
        let lowered = self.lower_module_with_metadata(ModuleAst { items: functions });
        self.symbols.clear_generated_callables();
        let mut lowered = lowered?;
        for (source_name, callable_name, source_span) in test_sources {
            if let Some(callable) = self.symbols.lookup_callable(&callable_name) {
                lowered.tests.push(HirTestRecord {
                    source_name,
                    synthesized_callable: callable,
                    source_span,
                    root_module: true,
                });
            }
        }
        Ok(lowered)
    }

    /// Rewrite the root program's test functions into ordinary private
    /// functions before callable resolution (A23-2 H1/R1).
    ///
    /// Source test names are unique across all root top-level function and test
    /// names, enforced here with the existing duplicate-definition condition.
    /// User names (including test names) are checked against the reserved
    /// prefix before any generated name exists; generated callables are exempt
    /// only because this lowering creates them, and are returned so the module
    /// pass can recognise them by provenance rather than by name pattern.
    #[allow(clippy::type_complexity)]
    fn prepare_tests(
        &mut self,
        program: ast::Program,
        selection: TestSelection,
    ) -> Result<(ast::Program, Vec<(String, String, Span)>, Vec<String>), Vec<Diagnostic>> {
        use ast::Stmt;
        if !program
            .statements
            .iter()
            .any(|stmt| matches!(stmt, Stmt::TestFunction { .. }))
        {
            return Ok((program, Vec::new(), Vec::new()));
        }
        let mut errors = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for stmt in &program.statements {
            let (name, span) = match stmt {
                Stmt::Function { name, span, .. }
                | Stmt::GenericFunction { name, span, .. }
                | Stmt::TestFunction { name, span, .. } => (name, *span),
                _ => continue,
            };
            if crate::module_loader::is_reserved_symbol(name) {
                errors.push(reserved_prefix_diagnostic(name, span));
            }
            if !seen.insert(name.clone()) {
                errors.push(catalog_diagnostic(
                    DiagnosticCode::DuplicateDefinition,
                    span,
                    "semantic_gate.duplicate_function_definition",
                    &[("name", name.clone())],
                ));
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let mut statements = Vec::new();
        let mut sources = Vec::new();
        let mut generated = Vec::new();
        let mut entry_callable = None;
        for stmt in program.statements {
            let Stmt::TestFunction { name, body, span } = stmt else {
                // The module loader already resolved the import graph. A loose
                // `Use` would otherwise be wrapped into a second `main`, which a
                // test file (tests plus helpers, optionally `main`) cannot have.
                if !matches!(stmt, Stmt::Use { .. }) {
                    statements.push(stmt);
                }
                continue;
            };
            let index = sources.len();
            let callable = format!("{TEST_CALLABLE_PREFIX}{}", index + 1);
            sources.push((name, callable.clone(), span));
            if matches!(selection, TestSelection::Entry(wanted) if wanted != index) {
                // Dropped from this artifact; still counted for numbering.
                continue;
            }
            generated.push(callable.clone());
            entry_callable = Some(callable.clone());
            statements.push(Stmt::Function {
                name: callable,
                params: Vec::new(),
                return_type: Some(ast::Type::I64),
                body,
                span,
                is_public: false,
            });
        }
        if let (TestSelection::Entry(_), Some(callable)) = (selection, entry_callable) {
            statements.push(test_entry_main(&callable));
            sources.retain(|(_, name, _)| *name == callable);
        }
        Ok((ast::Program::new(statements), sources, generated))
    }

    /// Lower an IMPORTED module's AST (a non-root module loaded by the module
    /// loader) under its module name. Unlike lower_program, this does NOT wrap
    /// loose statements into a `main` -- an imported module is a library of
    /// function definitions, not an entry point, and only the root program may
    /// own `main`.
    ///
    /// An imported module may contain `function`, `struct` and plain `enum`
    /// definitions and `import` statements (the latter are a no-op here -- the
    /// loader already resolved the graph). Any other top-level construct is
    /// rejected with a bilingual diagnostic.
    pub fn lower_module_program(
        &mut self,
        module_name: &str,
        program: ast::Program,
    ) -> Result<HirModule, Vec<Diagnostic>> {
        self.lower_module_program_with_metadata(module_name, program)
            .map(|artifact| artifact.module)
    }

    pub fn lower_module_program_with_metadata(
        &mut self,
        module_name: &str,
        program: ast::Program,
    ) -> Result<LoweredModule, Vec<Diagnostic>> {
        // A lone module has no graph, so no other file's enum names are known.
        let mut mono = Monomorphizer::new();
        mono.part_spans = self.symbols.part_spans.parts.clone();
        self.lower_imported(module_name, program, Default::default(), &mut mono)
    }

    /// `mono` is the graph's monomorphizer; a lone module brings its own.
    pub(in crate::hir) fn lower_imported(
        &mut self,
        module_name: &str,
        mut program: ast::Program,
        known: std::collections::HashSet<String>,
        mono: &mut Monomorphizer,
    ) -> Result<LoweredModule, Vec<Diagnostic>> {
        use ast::Stmt;
        let prefix = crate::module_loader::mangle_symbol(module_name, "");
        let unsupported = pre_lowering_diagnostics(&program.statements, true, &prefix, known);
        if !unsupported.is_empty() {
            return Err(unsupported);
        }
        self.claim_generic_names(module_name, &program)?;
        self.evaluate_integer_arguments(&program, mono);
        program = mono
            .file(module_name, program)
            .map_err(|errors| self.constant_cause(errors))?;
        self.symbols
            .match_scrutinees
            .extend(std::mem::take(&mut mono.match_scrutinees));
        self.register_tagged_variants(mono);
        self.register_builtin_callables();
        let mut functions: Vec<Spanned<ItemAst>> = Vec::new();
        let mut errors: Vec<Diagnostic> = channel_message_type_diagnostics(&program.statements);
        for stmt in program.statements {
            match stmt {
                Stmt::Function {
                    name,
                    params,
                    return_type,
                    body,
                    span,
                    is_public,
                } => {
                    functions.push(Spanned {
                        node: ItemAst::Function(FunctionAst {
                            name,
                            params: params
                                .into_iter()
                                .map(|p| ParamAst {
                                    name: p.name,
                                    ty: lower_type_ast(p.ty),
                                    mode: p.mode,
                                })
                                .collect(),
                            return_type: return_type.map(lower_type_ast),
                            body: BlockAst {
                                statements: body.into_iter().map(lower_spanned_stmt).collect(),
                            },
                            is_unsafe: false,
                            is_public,
                        }),
                        span,
                    });
                }
                Stmt::Const {
                    name,
                    ty,
                    value,
                    is_public,
                    span,
                } => functions.push(const_item(name, ty, value, is_public, span)),
                Stmt::StructDecl {
                    name, fields, span, ..
                } => functions.push(struct_item(name, fields, span)),
                Stmt::EnumDecl {
                    name,
                    variants,
                    span,
                    ..
                } => functions.push(enum_item(name, variants, span)),
                // The loader already walked the import graph; a nested import in
                // a library module is just a no-op at lowering time.
                Stmt::Use { .. } => {}
                // PR-23 TF-1: tests of imported modules are not executable.
                Stmt::TestFunction { .. } => {}
                // Everything else is not part of Stage 0's cross-module surface.
                other => {
                    errors.push(catalog_diagnostic(
                        DiagnosticCode::ParserUnsupportedFeature,
                        ast_stmt_span(&other),
                        "hir.module_unsupported_construct",
                        &[("module_name", module_name.to_string())],
                    ));
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        self.lower_module_as_with_metadata(module_name, ModuleAst { items: functions })
    }

    /// Lower a module's AST under a given module name. The name sets the
    /// mangling context: "" leaves symbols raw (root / single-file), a dotted
    /// name like "math" mangles this module's Logicodex functions into the
    /// reserved namespace. Restores the previous module name afterwards so a
    /// shared LoweringContext can lower several modules in sequence.
    fn lower_module_as(
        &mut self,
        module_name: &str,
        module: ModuleAst,
    ) -> Result<HirModule, Vec<Diagnostic>> {
        self.lower_module_as_with_metadata(module_name, module)
            .map(|artifact| artifact.module)
    }

    pub fn lower_module_as_with_metadata(
        &mut self,
        module_name: &str,
        module: ModuleAst,
    ) -> Result<LoweredModule, Vec<Diagnostic>> {
        let previous = std::mem::replace(&mut self.current_module, module_name.to_string());
        let result = self.lower_module_with_metadata(module);
        self.current_module = previous;
        result
    }

    pub fn lower_module(&mut self, module: ModuleAst) -> Result<HirModule, Vec<Diagnostic>> {
        self.lower_module_with_metadata(module)
            .map(|artifact| artifact.module)
    }

    pub fn lower_module_with_metadata(
        &mut self,
        module: ModuleAst,
    ) -> Result<LoweredModule, Vec<Diagnostic>> {
        self.prepare_constants(&module);
        self.predeclare_instances(&module);
        for item in &module.items {
            self.symbols.array_length_use_span = Some(item.span);
            match &item.node {
                ItemAst::Function(function) => {
                    // Reserved-namespace guard: user source may not define a
                    // symbol in the mangling namespace, which is what keeps a
                    // user name and a mangled module name from ever colliding.
                    if crate::module_loader::is_reserved_symbol(&function.name)
                        && !is_instance_symbol(&function.name)
                        && !self.symbols.take_generated_callable(&function.name)
                    {
                        self.diagnostics
                            .push(reserved_prefix_diagnostic(&function.name, item.span));
                    }
                    // Define the function under its module-mangled name (root
                    // modules mangle to the raw name, so this is a no-op there).
                    let defined = self.module_fn_name(&function.name);
                    self.claim_generated_name(&defined, &function.name, item.span);
                    self.symbols.define_symbol(defined.clone());
                    // Record exported visibility so a qualified cross-module
                    // call can be denied when the target is not `public`.
                    if function.is_public {
                        self.symbols.mark_public(defined.clone());
                    }
                    self.symbols.define_callable(defined);
                }
                // Typed in the second pre-pass.
                ItemAst::Const(decl) => {
                    if crate::module_loader::is_reserved_symbol(&decl.name)
                        && self.current_module.is_empty()
                    {
                        self.diagnostics
                            .push(reserved_prefix_diagnostic(&decl.name, item.span));
                    }
                    let source = decl
                        .name
                        .strip_prefix(&crate::module_loader::mangle_symbol(
                            &self.current_module,
                            "",
                        ))
                        .unwrap_or(&decl.name);
                    self.claim_generated_name(&decl.name, source, item.span);
                }
                ItemAst::Struct(decl) => {
                    self.claim_type_name(&decl.name, item.span);
                    self.symbols.define_symbol(decl.name.clone());
                    self.symbols.define_callable(decl.name.clone());
                    // Intern a struct layout so the name resolves as a type and
                    // find_struct_by_name works for construction + field access.
                    // A field `FN(S)` names its owner, so only that struct takes
                    // its id before its fields; the others keep their id order.
                    if self.types.find_struct_by_name(&decl.name).is_none()
                        && decl
                            .fields
                            .iter()
                            .any(|f| names_in_function_type(&f.ty, &decl.name, false))
                    {
                        self.types.intern_struct(crate::types::StructLayout {
                            name: decl.name.clone(),
                            fields: Vec::new(),
                            total_size_bytes: 0,
                            alignment_bytes: 8,
                            is_packed: false,
                        });
                    }
                    let mut field_layouts = Vec::new();
                    for f in &decl.fields {
                        let ty = self.lower_type(f.ty.clone()).id;
                        field_layouts.push(crate::types::StructFieldLayout {
                            name: f.name.clone(),
                            ty,
                            offset_bytes: 0,
                            size_bytes: 8,
                            alignment_bytes: 8,
                        });
                    }
                    let field_count = field_layouts.len();
                    let layout = crate::types::StructLayout {
                        name: decl.name.clone(),
                        fields: field_layouts,
                        total_size_bytes: field_count * 8,
                        alignment_bytes: 8,
                        is_packed: false,
                    };
                    match self.types.find_struct_by_name(&decl.name) {
                        None => {
                            self.types.intern_struct(layout);
                        }
                        // A predeclared struct has no fields yet.
                        Some((id, found)) if found.fields.is_empty() => {
                            self.types.set_struct_layout(id, layout);
                        }
                        Some(_) => {}
                    }
                }
                ItemAst::Enum(decl) => {
                    self.claim_type_name(&decl.name, item.span);
                    self.symbols.define_symbol(decl.name.clone());
                    let variant_names: Vec<String> =
                        decl.variants.iter().map(|v| v.name.clone()).collect();
                    // An enum with values is a tagged instance, not a scalar.
                    if self.types.tagged_variants(&decl.name).is_none() {
                        self.types.register_enum_variants(&decl.name, variant_names);
                    }
                }
                ItemAst::ExternBlock(block) => {
                    for function in &block.functions {
                        self.symbols.define_callable(function.name.clone());
                    }
                }
            }
        }

        // Two items under one name would corrupt the metadata built below.
        if self
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::DuplicateDefinition)
        {
            return Err(std::mem::take(&mut self.diagnostics));
        }

        self.resolve_struct_sizes(&module);

        // Second pre-pass: all types interned + callables defined; resolve each
        // callable's return type so Call expressions can be typed precisely.
        for item in &module.items {
            self.symbols.array_length_use_span = Some(item.span);
            match &item.node {
                ItemAst::Function(function) => {
                    let defined = self.module_fn_name(&function.name);
                    if let Some(cid) = self.symbols.lookup_callable(&defined) {
                        let params = function
                            .params
                            .iter()
                            .map(|p| self.lower_type(p.ty.clone()).id)
                            .collect();
                        let param_enums = function
                            .params
                            .iter()
                            .map(|p| self.enum_annotation_name(&p.ty))
                            .collect();
                        let return_enum = function
                            .return_type
                            .as_ref()
                            .and_then(|ty| self.enum_annotation_name(ty));
                        let ret = match function.return_type.clone() {
                            Some(t) => self.lower_type(t).id,
                            None => self.types.primitive(PrimitiveType::Unit),
                        };
                        let param_modes = function.params.iter().map(|p| p.mode).collect();
                        self.symbols.set_callable_params(cid, params);
                        self.symbols.set_callable_param_enums(cid, param_enums);
                        self.symbols.set_callable_param_modes(cid, param_modes);
                        self.symbols.set_callable_return(cid, ret);
                        self.symbols.set_callable_return_enum(cid, return_enum);
                        let value_use = if ret == self.types.primitive(PrimitiveType::Unit) {
                            HirCallableValueUse::StatementOnly
                        } else {
                            HirCallableValueUse::Value
                        };
                        self.symbols.set_callable_policy(
                            cid,
                            HirCallableKind::Function,
                            false,
                            value_use,
                        );
                    }
                }
                ItemAst::Struct(decl) => {
                    if let Some(cid) = self.symbols.lookup_callable(&decl.name) {
                        let ty = named_type_id(self.types, &decl.name);
                        let reported = self.diagnostics.len();
                        let params = decl
                            .fields
                            .iter()
                            .map(|field| self.lower_type(field.ty.clone()).id)
                            .collect();
                        self.drop_repeated_diagnostics(reported);
                        let param_enums = decl
                            .fields
                            .iter()
                            .map(|field| self.enum_annotation_name(&field.ty))
                            .collect();
                        self.symbols.set_callable_params(cid, params);
                        self.symbols.set_callable_param_enums(cid, param_enums);
                        self.symbols.set_callable_return(cid, ty);
                        self.symbols.set_callable_return_enum(cid, None);
                        self.symbols.set_callable_policy(
                            cid,
                            HirCallableKind::Constructor,
                            false,
                            HirCallableValueUse::Value,
                        );
                    }
                }
                ItemAst::ExternBlock(block) => {
                    for function in &block.functions {
                        if let Some(cid) = self.symbols.lookup_callable(&function.name) {
                            let params = function
                                .params
                                .iter()
                                .map(|p| self.lower_type(p.ty.clone()).id)
                                .collect();
                            let param_enums = function
                                .params
                                .iter()
                                .map(|p| self.enum_annotation_name(&p.ty))
                                .collect();
                            let return_enum = self.enum_annotation_name(&function.return_type);
                            let ret = self.lower_type(function.return_type.clone()).id;
                            self.symbols.set_callable_params(cid, params);
                            self.symbols.set_callable_param_enums(cid, param_enums);
                            self.symbols.set_callable_return(cid, ret);
                            self.symbols.set_callable_return_enum(cid, return_enum);
                            let value_use = if ret == self.types.primitive(PrimitiveType::Unit) {
                                HirCallableValueUse::StatementOnly
                            } else {
                                HirCallableValueUse::Value
                            };
                            self.symbols.set_callable_policy(
                                cid,
                                HirCallableKind::UserExtern,
                                function.is_variadic,
                                value_use,
                            );
                        }
                    }
                }
                ItemAst::Const(decl) => {
                    let ty = self.lower_type(decl.ty.clone());
                    self.symbols.define_constant(
                        if crate::module_loader::is_reserved_symbol(&decl.name) {
                            decl.name.clone()
                        } else {
                            crate::module_loader::mangle_symbol(&self.current_module, &decl.name)
                        },
                        ty,
                    );
                }
                ItemAst::Enum(_) => {}
            }
        }

        self.set_io_result_returns();

        let mut items = Vec::with_capacity(module.items.len());
        for item in module.items {
            let span = item.span;
            match item.node {
                ItemAst::ExternBlock(block) => {
                    for function in block.functions {
                        let single = Spanned {
                            node: ItemAst::ExternBlock(ExternBlockAst {
                                abi: block.abi,
                                functions: vec![function],
                            }),
                            span,
                        };
                        if let Some(lowered) = self.lower_item(single) {
                            items.push(lowered);
                        }
                    }
                }
                node => {
                    if let Some(lowered) = self.lower_item(Spanned { node, span }) {
                        items.push(lowered);
                    }
                }
            }
        }

        if !self.diagnostics.is_empty() {
            return Err(std::mem::take(&mut self.diagnostics));
        }

        let callable_signatures = match self.symbols.callable_signatures_snapshot() {
            Ok(signatures) => signatures,
            Err(details) => {
                self.diagnostics.push(catalog_diagnostic(
                    DiagnosticCode::TypeMismatch,
                    Span::unknown(),
                    "hir.callable_metadata_incomplete",
                    &[("details", details)],
                ));
                return Err(std::mem::take(&mut self.diagnostics));
            }
        };
        let builtin_provenance = callable_signatures
            .values()
            .filter(|signature| signature.kind == HirCallableKind::Builtin)
            .map(|signature| (signature.name.clone(), signature.callable))
            .collect();
        Ok(LoweredModule {
            module: HirModule { items },
            callable_signatures,
            builtin_provenance,
            tests: Vec::new(),
        })
    }

    fn register_tagged_variants(&mut self, mono: &Monomorphizer) {
        for (instance, info) in &mono.enum_instances {
            let variants = mono.enums[&info.generic].variants.iter();
            self.types.register_tagged_variants(
                instance,
                info.generic.clone(),
                variants.map(|v| v.name.clone()).collect(),
                info.payloads.iter().map(Vec::len).collect(),
                info.args.iter().map(ToString::to_string).collect(),
            );
        }
    }

    /// An instance stands after the types it stores, but a struct declared
    /// before them may already name it (`Option<Pt>`, `Pt` declared later).
    /// An instance on a cycle stays unknown there, as any such struct does.
    fn predeclare_instances(&mut self, module: &ModuleAst) {
        let structs: HashMap<&str, &StructDeclAst> = module
            .items
            .iter()
            .filter_map(|item| match &item.node {
                ItemAst::Struct(decl) => Some((decl.name.as_str(), decl)),
                _ => None,
            })
            .collect();
        for item in &module.items {
            let ItemAst::Struct(decl) = &item.node else {
                continue;
            };
            let instance =
                decl.name.contains('<') || self.types.tagged_variants(&decl.name).is_some();
            if instance
                && self.types.find_struct_by_name(&decl.name).is_none()
                && is_acyclic(
                    &decl.name,
                    &structs,
                    &mut Vec::new(),
                    &mut Default::default(),
                )
            {
                self.types.intern_struct(crate::types::StructLayout {
                    name: decl.name.clone(),
                    fields: Vec::new(),
                    total_size_bytes: 0,
                    alignment_bytes: 8,
                    is_packed: false,
                });
            }
        }
    }

    /// Replace the pre-pass sizes by `LayoutEngine`'s once every member type is
    /// known. A type without a layout keeps them; its use is rejected later.
    fn resolve_struct_sizes(&mut self, module: &ModuleAst) {
        for item in &module.items {
            let ItemAst::Struct(decl) = &item.node else {
                continue;
            };
            let Some((id, layout)) = self.types.find_struct_by_name(&decl.name) else {
                continue;
            };
            if let Ok(layout) =
                crate::types::layout::LayoutEngine::native(self.types).resolved(layout)
            {
                self.types.set_struct_layout(id, layout);
            }
        }
    }

    /// Generic declarations never reach the item pre-pass, so their generated
    /// names are claimed here, before the shared monomorphizer merges them.
    fn claim_generic_names(
        &mut self,
        module_name: &str,
        program: &ast::Program,
    ) -> Result<(), Vec<Diagnostic>> {
        let previous = std::mem::replace(&mut self.current_module, module_name.to_string());
        for stmt in &program.statements {
            if let ast::Stmt::GenericFunction { name, span, .. }
            | ast::Stmt::GenericStructDecl { name, span, .. }
            | ast::Stmt::GenericEnumDecl { name, span, .. } = stmt
            {
                self.claim_type_name(name, *span);
            }
        }
        self.current_module = previous;
        match self.diagnostics.is_empty() {
            true => Ok(()),
            false => Err(std::mem::take(&mut self.diagnostics)),
        }
    }

    /// An imported struct or enum already carries its generated name.
    fn claim_type_name(&mut self, name: &str, span: Span) {
        // An instance (source cannot spell `<`) is one item whichever file emits it.
        if name.contains('<') {
            return;
        }
        let prefix = crate::module_loader::mangle_symbol(&self.current_module, "");
        let source = name.strip_prefix(&prefix).unwrap_or(name);
        self.claim_generated_name(name, source, span);
    }

    /// OD-LEX-BC-P02-01 section 6: one generated name, one source item.
    fn claim_generated_name(&mut self, defined: &str, item: &str, span: Span) {
        let identity = (self.current_module.clone(), item.to_string());
        let first = self
            .symbols
            .generated_names
            .entry(defined.to_string())
            .or_insert_with(|| identity.clone());
        if *first != identity {
            let show = |(module, item): &(String, String)| {
                if module.is_empty() {
                    item.clone()
                } else {
                    format!("{module}.{item}")
                }
            };
            let fields = [("first", show(first)), ("second", show(&identity))];
            self.diagnostics.push(catalog_diagnostic(
                DiagnosticCode::DuplicateDefinition,
                span,
                "hir.generated_name_collision",
                &fields,
            ));
        }
    }

    fn lower_item(&mut self, item: Spanned<ItemAst>) -> Option<Spanned<HirItem>> {
        let span = item.span;
        self.symbols.array_length_use_span = Some(span);
        let node = match item.node {
            ItemAst::Function(function) => {
                // Copy the exact CallableId the pre-pass assigned to this
                // function's module-mangled name; never allocate one here.
                let name = self.module_fn_name(&function.name);
                let callable = self.symbols.lookup_callable(&name).unwrap_or_else(|| {
                    self.push_lowering_diagnostic(
                        DiagnosticCode::CallableMetadataIntegrity,
                        span,
                        "hir.callable_prepass_identity_missing",
                        &[("name", name.clone())],
                    );
                    CallableId(u32::MAX)
                });
                let symbol = self.symbols.define_symbol(function.name.clone());
                self.symbols.enter_scope();
                let return_type_ast = function.return_type.clone();
                // Declaration-side enum annotations, read straight from the AST
                // before `lower_type` erases enums.
                let declaration_param_enums: Vec<Option<String>> = function
                    .params
                    .iter()
                    .map(|param| self.enum_annotation_name(&param.ty))
                    .collect();
                let declaration_return_enum = return_type_ast
                    .as_ref()
                    .and_then(|ty| self.enum_annotation_name(ty));
                let params = function
                    .params
                    .into_iter()
                    .map(|param| {
                        let ty = self.lower_type(param.ty);
                        let local = self.symbols.define_local(param.name.clone(), ty);
                        self.symbols.param_names.insert(local, param.name);
                        HirParam {
                            local,
                            ty,
                            mode: param.mode,
                        }
                    })
                    .collect();
                let previous_return_enum = self.current_return_enum.clone();
                self.current_return_enum = return_type_ast
                    .as_ref()
                    .and_then(|ty| self.enum_annotation_name(ty));
                let mut body = self.lower_block(function.body);
                self.current_return_enum = previous_return_enum;
                self.symbols.exit_scope();
                let return_type = return_type_ast
                    .map(|ty| self.lower_type(ty))
                    .unwrap_or_else(|| unit_ref(self.types));
                retype_block_returns(self.types, &mut body, return_type.id);
                HirItem::Function(HirFunction {
                    callable,
                    name,
                    symbol,
                    params,
                    return_type,
                    body,
                    safety: if function.is_unsafe {
                        SafetyContext::Unsafe
                    } else {
                        SafetyContext::Safe
                    },
                    declaration_param_enums,
                    declaration_return_enum,
                })
            }
            ItemAst::Const(decl) => {
                let ty = self.lower_type(decl.ty);
                let value = self.lower_expr(decl.value, span);
                let symbol = self
                    .symbols
                    .constants
                    .get(&decl.name)
                    .map_or(SymbolId(u32::MAX), |constant| constant.0);
                HirItem::Const(HirConst {
                    symbol,
                    name: decl.name,
                    ty,
                    value,
                    is_public: decl.is_public,
                })
            }
            ItemAst::Struct(decl) => {
                // Declaration-side enum annotations, read straight from the
                // AST before `lower_type` erases enums.
                let declaration_field_enums: Vec<Option<String>> = decl
                    .fields
                    .iter()
                    .map(|field| self.enum_annotation_name(&field.ty))
                    .collect();
                let reported = self.diagnostics.len();
                let item = HirItem::Struct(HirStructDecl {
                    name: decl.name.clone(),
                    symbol: self.symbols.define_symbol(decl.name),
                    fields: decl
                        .fields
                        .into_iter()
                        .map(|field| HirField {
                            name: field.name,
                            ty: self.lower_type(field.ty),
                        })
                        .collect(),
                    declaration_field_enums,
                });
                self.drop_repeated_diagnostics(reported);
                item
            }
            ItemAst::Enum(decl) => HirItem::Enum(HirEnumDecl {
                symbol: self.symbols.define_symbol(decl.name),
                variants: decl
                    .variants
                    .into_iter()
                    .map(|variant| HirEnumVariant {
                        name: variant.name,
                        payload: lower_enum_payload(self, variant.payload),
                    })
                    .collect(),
            }),
            ItemAst::ExternBlock(block) => {
                let mut extern_items = Vec::new();
                for function in block.functions {
                    // Capture the extern's real signature BEFORE moving fields.
                    let name = function.name.clone();
                    let params: Vec<crate::types::TypeId> = function
                        .params
                        .into_iter()
                        .map(|p| self.lower_type(p.ty).id)
                        .collect();
                    let return_type = self.lower_type(function.return_type).id;
                    let is_variadic = function.is_variadic;
                    let callable = self.symbols.define_callable(name.clone());
                    extern_items.push(HirItem::ExternFunction(HirExternFunction {
                        callable,
                        name,
                        params,
                        return_type,
                        is_variadic,
                    }));
                }
                // Return first item; remaining items are stored in a side vector
                // This preserves all extern function declarations in the HIR
                extern_items.into_iter().next()?
            }
        };
        Some(Spanned { node, span })
    }

    /// A declaration's field types are lowered in several passes. Keeps the
    /// diagnostics added since `from` that no earlier pass already reported.
    fn drop_repeated_diagnostics(&mut self, from: usize) {
        let added = self.diagnostics.split_off(from);
        for diagnostic in added {
            if !self.diagnostics.contains(&diagnostic) {
                self.diagnostics.push(diagnostic);
            }
        }
    }

    pub(in crate::hir) fn lower_type(&mut self, ty: TypeAst) -> TypeRef {
        let id = match ty {
            TypeAst::Named(name) => {
                if name == "Unit" {
                    unit_ref(self.types).id
                } else if self.types.has_enum(&name) {
                    // A plain enum is its own type; it is stored as the `I64` tag.
                    self.types.enum_type(&name)
                } else {
                    let lowered_id = named_type_id(self.types, &name);
                    // The type of a name no pattern gives a value to is unknown by design.
                    if name != crate::hir::builtins::INVALID_BINDING_TYPE
                        && matches!(
                            self.types.resolve(lowered_id),
                            crate::types::TypeKind::Unknown
                        )
                    {
                        self.diagnostics.push(catalog_diagnostic(
                            DiagnosticCode::UnknownType,
                            // A generated name is not in the source to be found.
                            self.symbols
                                .array_length_use_span
                                .filter(|_| crate::module_loader::is_reserved_symbol(&name))
                                .unwrap_or_else(Span::unknown),
                            "hir.type_not_found",
                            &[("name", name.to_string())],
                        ));
                    }
                    lowered_id
                }
            }
            TypeAst::FunctionRef {
                params,
                return_type,
            } => {
                let params = params
                    .into_iter()
                    .map(|(mode, ty)| (pass_mode(mode), self.lower_type(ty).id))
                    .collect();
                let return_type = match return_type {
                    Some(ty) => self.lower_type(*ty).id,
                    None => unit_ref(self.types).id,
                };
                self.types.intern(TypeKind::FunctionRef {
                    params,
                    return_type,
                })
            }
            TypeAst::Pointer(inner) => {
                let pointee = self.lower_type(*inner);
                self.types.intern(TypeKind::Pointer {
                    pointee: pointee.id,
                    mutability: Mutability::Immutable,
                })
            }
            TypeAst::Array { element, len } => {
                let elem = self.lower_type(*element);
                if len > u32::MAX as usize {
                    self.report_array_length_use_error(
                        DiagnosticCode::LiteralOutOfRange,
                        len.to_string(),
                    );
                }
                self.types.intern(TypeKind::Array {
                    element: elem.id,
                    len: if len > u32::MAX as usize { 0 } else { len },
                })
            }
            TypeAst::ArrayNamed {
                element,
                module,
                name,
            } => {
                let elem = self.lower_type(*element);
                let source_name = module
                    .as_ref()
                    .map(|module| format!("{module}.{name}"))
                    .unwrap_or_else(|| name.clone());
                let resolved = self.symbols.constants.get(&name).and_then(|(symbol, _)| {
                    self.symbols
                        .constant_literals
                        .get(symbol)
                        .map(|literal| (*symbol, literal))
                });
                let length = match resolved {
                    Some((symbol, literal)) => {
                        match crate::hir::const_eval::array_length(literal) {
                            Ok(length) => length,
                            Err(
                                crate::hir::const_eval::ConstErrorKind::ArrayLengthOutOfRange {
                                    value,
                                },
                            ) => {
                                self.report_array_length_error(
                                    symbol,
                                    DiagnosticCode::LiteralOutOfRange,
                                    format!("{source_name} = {value}"),
                                );
                                0
                            }
                            Err(crate::hir::const_eval::ConstErrorKind::ArrayLengthNotInteger) => {
                                self.report_array_length_error(
                                    symbol,
                                    DiagnosticCode::TypeMismatch,
                                    format!("{source_name} = {}", literal_length_text(literal)),
                                );
                                0
                            }
                            Err(_) => 0,
                        }
                    }
                    None if self.symbols.constants.contains_key(&name) => {
                        self.report_constant_failures();
                        if self.diagnostics.is_empty() {
                            // A constant of a declared type, such as an enum.
                            self.report_array_length_use_error(DiagnosticCode::TypeMismatch, name);
                        }
                        0
                    }
                    None => {
                        let already_reported = self.diagnostics.iter().any(|diagnostic| {
                            diagnostic.code == DiagnosticCode::UnknownName
                                && diagnostic.field("name") == Some(name.as_str())
                        });
                        let unknown_key = format!("{}::{name}", self.current_module);
                        if !already_reported
                            && self
                                .symbols
                                .reported_array_length_unknown
                                .insert(unknown_key)
                        {
                            self.diagnostics.push(catalog_diagnostic(
                                DiagnosticCode::UnknownName,
                                self.symbols
                                    .array_length_use_span
                                    .unwrap_or_else(Span::unknown),
                                "hir.name_not_found",
                                &[("name", name.clone())],
                            ));
                        }
                        0
                    }
                };
                self.types.intern(TypeKind::Array {
                    element: elem.id,
                    len: length,
                })
            }
            TypeAst::Slice { element } => {
                let element = self.lower_type(*element).id;
                self.types.intern(TypeKind::Slice { element })
            }
            TypeAst::TextView => self.types.intern(TypeKind::TextView),
            TypeAst::OwnedText { capacity } => {
                let id = self.types.intern(TypeKind::OwnedText { capacity });
                if let Some(span) = self.symbols.array_length_use_span {
                    self.symbols.text_type_spans.entry(id).or_insert(span);
                }
                id
            }
            TypeAst::Result { ok, err } => {
                let ok = self.lower_type(*ok);
                let err = self.lower_type(*err);
                self.types.intern(TypeKind::Result {
                    ok: ok.id,
                    err: err.id,
                })
            }
            TypeAst::Option { some } => {
                let some = self.lower_type(*some);
                self.types.intern(TypeKind::Option { some: some.id })
            }
            TypeAst::Unit => self.types.primitive(PrimitiveType::Unit),
        };
        TypeRef { id }
    }

    fn report_array_length_error(
        &mut self,
        symbol: SymbolId,
        code: DiagnosticCode,
        length: String,
    ) {
        if !self.symbols.reported_array_length_errors.insert(symbol) {
            return;
        }
        let span = self
            .symbols
            .constant_error_spans
            .get(&symbol)
            .or_else(|| self.symbols.constant_spans.get(&symbol))
            .copied()
            .unwrap_or_else(Span::unknown);
        self.diagnostics.push(catalog_diagnostic(
            code,
            self.symbols.array_length_use_span.unwrap_or(span),
            "hir.array_length_invalid",
            &[("length", length)],
        ));
    }

    /// A failed constant is needed as a length: say why it failed, once.
    pub(super) fn report_constant_failures(&mut self) {
        use crate::hir::const_eval::ConstErrorKind;
        for error in std::mem::take(&mut self.symbols.constant_failures) {
            let (code, key) = match error.kind {
                ConstErrorKind::Cycle => {
                    (DiagnosticCode::TypeMismatch, "semantic_gate.constant_cycle")
                }
                ConstErrorKind::DivisionByZero => (
                    DiagnosticCode::DivisionByZero,
                    "semantic_gate.division_by_zero",
                ),
                ConstErrorKind::Overflow => (
                    DiagnosticCode::LiteralOutOfRange,
                    "semantic_gate.constant_overflow",
                ),
                _ => (
                    DiagnosticCode::UnsupportedConstruct,
                    "semantic_gate.constant_expression_invalid",
                ),
            };
            self.diagnostics
                .push(catalog_diagnostic(code, error.span, key, &[]));
        }
    }

    fn report_array_length_use_error(&mut self, code: DiagnosticCode, length: String) {
        // Signatures and struct fields are lowered in more than one pass.
        let key = format!("{:?}::{length}", self.symbols.array_length_use_span);
        if !self.symbols.reported_array_length_unknown.insert(key) {
            return;
        }
        self.diagnostics.push(catalog_diagnostic(
            code,
            self.symbols
                .array_length_use_span
                .unwrap_or_else(Span::unknown),
            "hir.array_length_invalid",
            &[("length", length)],
        ));
    }

    /// Integer arguments are compared by value, so the file's constants are
    /// folded before monomorphization. The ordinary pre-pass reports them.
    fn evaluate_integer_arguments(&mut self, program: &ast::Program, mono: &mut Monomorphizer) {
        if !mono.uses_integer_parameters(program) {
            return;
        }
        let items = program.statements.iter().filter_map(|stmt| match stmt {
            ast::Stmt::Const {
                name,
                ty,
                value,
                is_public,
                span,
            } => Some(const_item(
                name.clone(),
                ty.clone(),
                value.clone(),
                *is_public,
                *span,
            )),
            _ => None,
        });
        // The ordinary pre-pass must find no trace of this one, or it would
        // treat its diagnostics as already reported.
        let saved = crate::hir::SymbolTable::clone(self.symbols);
        self.prepare_constants(&ModuleAst {
            items: items.collect(),
        });
        for (name, (symbol, _)) in &self.symbols.constants {
            if let Some(literal) = self.symbols.constant_literals.get(symbol) {
                mono.const_values.insert(name.clone(), literal.clone());
            }
        }
        let failures = std::mem::take(&mut self.symbols.constant_failures);
        *self.symbols = saved;
        // Kept for `constant_cause`; the ordinary pre-pass replaces them.
        self.symbols.constant_failures = failures;
    }

    /// A constant that failed to fold is why an integer argument was rejected,
    /// so its own diagnostic replaces those of monomorphization.
    fn constant_cause(&mut self, errors: Vec<Diagnostic>) -> Vec<Diagnostic> {
        let reported = self.diagnostics.len();
        self.report_constant_failures();
        if self.diagnostics.len() == reported {
            return errors;
        }
        self.diagnostics.split_off(reported)
    }

    fn prepare_constants(&mut self, module: &ModuleAst) {
        let mut declarations = Vec::new();
        for item in &module.items {
            self.symbols.array_length_use_span = Some(item.span);
            let ItemAst::Const(decl) = &item.node else {
                continue;
            };
            // A type declared later (an enum or a struct) is not known yet and is
            // never a length; the ordinary pre-pass defines and checks it.
            let reported = self.diagnostics.len();
            let ty = self.lower_type(decl.ty.clone());
            if self.diagnostics.len() > reported {
                self.diagnostics.truncate(reported);
                continue;
            }
            let symbol = self.symbols.define_constant(
                if crate::module_loader::is_reserved_symbol(&decl.name) {
                    decl.name.clone()
                } else {
                    crate::module_loader::mangle_symbol(&self.current_module, &decl.name)
                },
                ty,
            );
            self.symbols.constant_spans.insert(symbol, item.span);
            declarations.push((symbol, decl, item.span, ty));
        }
        let diagnostics_len = self.diagnostics.len();
        let ordered: Vec<HirConst> = declarations
            .iter()
            .map(|(symbol, decl, span, ty)| HirConst {
                symbol: *symbol,
                name: decl.name.clone(),
                ty: *ty,
                value: self.lower_expr(decl.value.clone(), *span),
                is_public: decl.is_public,
            })
            .collect();
        self.diagnostics.truncate(diagnostics_len);
        let ordered_refs: Vec<(&HirConst, Span)> = ordered
            .iter()
            .zip(declarations.iter().map(|(_, _, span, _)| *span))
            .collect();
        let (literals, errors) = crate::hir::const_eval::evaluate_constants(
            self.types,
            &ordered_refs,
            &self.symbols.constant_literals,
        );
        self.symbols.constant_literals.extend(literals);
        self.symbols.constant_failures = errors.clone();
        for error in errors {
            if let Some((symbol, _, span, _)) = declarations
                .iter()
                .find(|(_, _, item_span, _)| *item_span == error.span)
            {
                self.symbols
                    .constant_errors
                    .entry(*symbol)
                    .or_insert(error.kind);
                self.symbols
                    .constant_error_spans
                    .entry(*symbol)
                    .or_insert(*span);
            }
        }
    }
}

pub(in crate::hir) fn literal_length_text(literal: &LiteralAst) -> String {
    match literal {
        LiteralAst::Boolean(value) => value.to_string(),
        LiteralAst::String(value) => value.clone(),
        LiteralAst::Unit => "unit".to_string(),
        LiteralAst::Float { bits, ty } => match ty {
            PrimitiveType::F32 => f32::from_bits(*bits as u32).to_string(),
            PrimitiveType::F64 => f64::from_bits(*bits).to_string(),
            _ => "float".to_string(),
        },
        LiteralAst::Integer(value) => value.to_string(),
        LiteralAst::TypedInteger { value, .. } => value.to_string(),
    }
}

/// Whether the struct `name` never stores itself, directly or through others.
fn is_acyclic<'a>(
    name: &'a str,
    structs: &HashMap<&'a str, &'a StructDeclAst>,
    path: &mut Vec<&'a str>,
    done: &mut std::collections::HashSet<&'a str>,
) -> bool {
    fn named(ty: &TypeAst) -> Option<&str> {
        match ty {
            TypeAst::Named(name) => Some(name),
            TypeAst::Array { element, .. } | TypeAst::ArrayNamed { element, .. } => named(element),
            _ => None,
        }
    }
    if done.contains(name) {
        return true;
    }
    if path.contains(&name) {
        return false;
    }
    let Some(decl) = structs.get(name) else {
        return true;
    };
    path.push(name);
    let acyclic = decl
        .fields
        .iter()
        .filter_map(|field| named(&field.ty))
        .all(|next| is_acyclic(next, structs, path, done));
    path.pop();
    if acyclic {
        done.insert(name);
    }
    acyclic
}

fn lower_enum_payload(ctx: &mut LoweringContext<'_>, payload: EnumPayloadAst) -> Vec<TypeRef> {
    match payload {
        EnumPayloadAst::Unit => Vec::new(),
        EnumPayloadAst::Tuple(types) => types.into_iter().map(|ty| ctx.lower_type(ty)).collect(),
        EnumPayloadAst::Struct(fields) => fields
            .into_iter()
            .map(|field| ctx.lower_type(field.ty))
            .collect(),
    }
}

fn named_type_id(registry: &mut TypeRegistry, name: &str) -> TypeId {
    match name {
        "bool" | "Boolean" | "BooleanAst" => registry.primitive(PrimitiveType::Bool),
        "i8" | "I8" => registry.primitive(PrimitiveType::I8),
        "i16" | "I16" => registry.primitive(PrimitiveType::I16),
        "i32" | "I32" => registry.primitive(PrimitiveType::I32),
        "i64" | "I64" | "int" => registry.primitive(PrimitiveType::I64),
        "u8" | "U8" => registry.primitive(PrimitiveType::U8),
        "u16" | "U16" => registry.primitive(PrimitiveType::U16),
        "u32" | "U32" => registry.primitive(PrimitiveType::U32),
        "u64" | "U64" => registry.primitive(PrimitiveType::U64),
        "f32" => registry.primitive(PrimitiveType::F32),
        "f64" | "float" => registry.primitive(PrimitiveType::F64),
        "string" | "String" => registry.primitive(PrimitiveType::String),
        "unit" | "()" => registry.primitive(PrimitiveType::Unit),
        _ => {
            // User-defined struct, interned during the lowering pre-pass.
            let layout_id = registry.find_struct_by_name(name).map(|(id, _)| id);
            match layout_id {
                Some(lid) => registry.intern(crate::types::TypeKind::Struct(lid)),
                None => registry.unknown(),
            }
        }
    }
}

fn const_item(
    name: String,
    ty: ast::Type,
    value: ast::Expr,
    is_public: bool,
    span: Span,
) -> Spanned<ItemAst> {
    Spanned {
        node: ItemAst::Const(ConstDeclAst {
            name,
            ty: lower_type_ast(ty),
            value: lower_expr_ast(value),
            is_public,
        }),
        span,
    }
}

fn struct_item(name: String, fields: Vec<ast::Param>, span: Span) -> Spanned<ItemAst> {
    Spanned {
        node: ItemAst::Struct(StructDeclAst {
            name,
            fields: fields
                .into_iter()
                .map(|p| FieldAst {
                    name: p.name,
                    ty: lower_type_ast(p.ty),
                    visibility: VisibilityAst::Private,
                })
                .collect(),
            attributes: Vec::new(),
        }),
        span,
    }
}

fn enum_item(name: String, variants: Vec<ast::GenericVariant>, span: Span) -> Spanned<ItemAst> {
    Spanned {
        node: ItemAst::Enum(EnumDeclAst {
            name,
            variants: variants
                .into_iter()
                .map(|v| EnumVariantAst {
                    name: v.name,
                    payload: EnumPayloadAst::Unit,
                })
                .collect(),
            repr: None,
        }),
        span,
    }
}

pub(in crate::hir) fn lower_type_ast(ty: ast::Type) -> TypeAst {
    match ty {
        ast::Type::I32 => TypeAst::Named("i32".to_string()),
        ast::Type::I64 => TypeAst::Named("i64".to_string()),
        ast::Type::U16 => TypeAst::Named("u16".to_string()),
        ast::Type::U32 => TypeAst::Named("u32".to_string()),
        ast::Type::I8 => TypeAst::Named("i8".to_string()),
        ast::Type::I16 => TypeAst::Named("i16".to_string()),
        ast::Type::U8 => TypeAst::Named("u8".to_string()),
        ast::Type::U64 => TypeAst::Named("u64".to_string()),
        ast::Type::F32 => TypeAst::Named("f32".to_string()),
        ast::Type::F64 => TypeAst::Named("f64".to_string()),
        ast::Type::Bool => TypeAst::Named("bool".to_string()),
        ast::Type::Pointer(inner) => TypeAst::Pointer(Box::new(lower_type_ast(*inner))),
        ast::Type::String => TypeAst::Named("String".to_string()),
        ast::Type::Named(n) => TypeAst::Named(n),
        // Resolved to the defining module's name before lowering; one that
        // survives names no loaded module, so it stays an unknown type.
        qualified @ ast::Type::Qualified { .. } => TypeAst::Named(qualified.to_string()),
        // Preserve semantic Result identity for diagnostics and future
        // match destructuring. Codegen currently maps this to scalar i64 ABI.
        ast::Type::OwnedText { capacity } => TypeAst::OwnedText { capacity },
        ast::Type::TextView => TypeAst::TextView,
        ast::Type::Array { element, len } => TypeAst::Array {
            element: Box::new(lower_type_ast(*element)),
            len,
        },
        ast::Type::ArrayNamed {
            element,
            module,
            name,
        } => TypeAst::ArrayNamed {
            element: Box::new(lower_type_ast(*element)),
            module,
            name,
        },
        ast::Type::Result { ok, err } => TypeAst::Result {
            ok: Box::new(lower_type_ast(*ok)),
            err: Box::new(lower_type_ast(*err)),
        },
        ast::Type::Option { some } => TypeAst::Option {
            some: Box::new(lower_type_ast(*some)),
        },
        // A Channel<From, To, Msg> handle is an i64 (ABI-1 by-handle). As an
        // actor capture parameter type it lowers to i64 so the param matches the
        // handle value flowing through ctx. The From/To/Msg type-level metadata
        // is not represented at this layer yet (B.1b captures the handle only).
        ast::Type::Channel { .. } => TypeAst::Named("i64".to_string()),
        // Monomorphization replaces every generic application; one that
        // survives names no declared generic, so it stays an unknown type.
        generic @ (ast::Type::Generic { .. } | ast::Type::QualifiedGeneric { .. }) => {
            TypeAst::Named(generic.to_string())
        }
        ast::Type::FunctionRef {
            params,
            return_type,
        } => TypeAst::FunctionRef {
            params: params
                .into_iter()
                .map(|(mode, ty)| (mode, lower_type_ast(ty)))
                .collect(),
            return_type: return_type.map(|ty| Box::new(lower_type_ast(*ty))),
        },
        // Only a generic template has these, and no template is lowered.
        symbolic @ (ast::Type::ArrayParam { .. }
        | ast::Type::OwnedTextParam { .. }
        | ast::Type::ConstArg { .. }) => TypeAst::Named(symbolic.to_string()),
        // The position check leaves only view parameters.
        ast::Type::Slice { element } => TypeAst::Slice {
            element: Box::new(lower_type_ast(*element)),
        },
        ast::Type::Buffer { .. } | ast::Type::Opaque { .. } => unlowered_form("unsupported type"),
    }
}

/// The synthesized per-test entry (A23-2 R1): computes the full `I64` result
/// of the test callable and returns literal `0` or `1` through a branch.
fn test_entry_main(callable: &str) -> ast::Stmt {
    use ast::{BinaryOp, Expr, Stmt, Type};
    let span = Span::unknown();
    Stmt::Function {
        name: "main".to_string(),
        params: Vec::new(),
        return_type: Some(Type::I64),
        body: vec![Stmt::If {
            condition: Expr::Binary {
                left: Box::new(Expr::Call {
                    callee: Box::new(Expr::Variable(callable.to_string())),
                    args: Vec::new(),
                    span,
                    arg_spans: Vec::new(),
                }),
                op: BinaryOp::Equal,
                right: Box::new(Expr::Integer(0)),
            },
            condition_span: span,
            then_branch: vec![Stmt::Return {
                value: Expr::Integer(0),
                span,
            }],
            else_branch: vec![Stmt::Return {
                value: Expr::Integer(1),
                span,
            }],
        }],
        span,
        is_public: false,
    }
}

fn calling_convention(abi: &str) -> crate::abi::CallingConvention {
    use crate::abi::CallingConvention;
    match abi {
        "stdcall" | "StdCall" => CallingConvention::StdCall,
        "syscall" | "SysCall" => CallingConvention::SysCall,
        "fastcall" | "FastCall" => CallingConvention::FastCall,
        _ => CallingConvention::C,
    }
}

/// Source checks on one module's AST, run before monomorphization.
fn pre_lowering_diagnostics(
    statements: &[ast::Stmt],
    imported: bool,
    prefix: &str,
    known_generics: std::collections::HashSet<String>,
) -> Vec<Diagnostic> {
    let unsupported = unsupported_form_diagnostics(statements, imported, known_generics);
    if !unsupported.is_empty() {
        return unsupported;
    }
    duplicate_diagnostics(statements, imported, prefix)
}

#[derive(Clone, Copy)]
enum CallableDecl<'a> {
    Function,
    Const,
    Generic,
    /// A struct name is also its constructor.
    Struct,
    Extern(&'a str, &'a ast::ExternFnDecl),
}

/// OD-LEX-BC-P02-01 section 5: every second declaration of a name in one module.
/// `prefix` is what graph name resolution put on an imported module's types.
fn duplicate_diagnostics(
    statements: &[ast::Stmt],
    imported: bool,
    prefix: &str,
) -> Vec<Diagnostic> {
    use ast::Stmt;
    let mut found = Vec::new();
    let mut types = std::collections::HashSet::new();
    let mut callables = std::collections::HashMap::new();
    for stmt in statements {
        match stmt {
            Stmt::Function {
                name, params, span, ..
            } => {
                repeated_params(params, &mut found);
                let decl = CallableDecl::Function;
                repeated_callable(&mut callables, name, decl, *span, imported, &mut found);
            }
            Stmt::GenericFunction {
                name,
                type_params,
                params,
                span,
                ..
            } => {
                let name = name.strip_prefix(prefix).unwrap_or(name);
                repeated(type_params.iter().map(|p| (&p.name, p.span)), &mut found);
                repeated_params(params, &mut found);
                let decl = CallableDecl::Generic;
                repeated_callable(&mut callables, name, decl, *span, imported, &mut found);
            }
            Stmt::Actor { params, .. } => repeated_params(params, &mut found),
            Stmt::ExternBlock {
                abi,
                functions,
                span,
            } => {
                for function in functions {
                    repeated_params(&function.params, &mut found);
                    let decl = CallableDecl::Extern(abi, function);
                    let name = &function.name;
                    repeated_callable(&mut callables, name, decl, *span, imported, &mut found);
                }
            }
            Stmt::StructDecl { name, span, .. } => {
                let name = name.strip_prefix(prefix).unwrap_or(name);
                if !types.insert(name) {
                    found.push(duplicate_diagnostic(name, *span));
                } else {
                    let decl = CallableDecl::Struct;
                    repeated_callable(&mut callables, name, decl, *span, imported, &mut found);
                }
            }
            Stmt::GenericStructDecl {
                name,
                params: type_params,
                span,
                ..
            } => {
                let name = name.strip_prefix(prefix).unwrap_or(name);
                repeated(type_params.iter().map(|p| (&p.name, p.span)), &mut found);
                if !types.insert(name) {
                    found.push(duplicate_diagnostic(name, *span));
                } else {
                    let decl = CallableDecl::Struct;
                    repeated_callable(&mut callables, name, decl, *span, imported, &mut found);
                }
            }
            Stmt::Const { name, span, .. } => {
                repeated_callable(
                    &mut callables,
                    name,
                    CallableDecl::Const,
                    *span,
                    imported,
                    &mut found,
                );
            }
            Stmt::EnumDecl {
                name,
                variants,
                span,
                ..
            } => {
                let name = name.strip_prefix(prefix).unwrap_or(name);
                if !types.insert(name) {
                    found.push(duplicate_diagnostic(name, *span));
                }
                repeated(variants.iter().map(|v| (&v.name, v.span)), &mut found);
            }
            Stmt::GenericEnumDecl {
                name,
                type_params,
                variants,
                span,
                ..
            } => {
                let name = name.strip_prefix(prefix).unwrap_or(name);
                if !types.insert(name) {
                    found.push(duplicate_diagnostic(name, *span));
                }
                repeated(type_params.iter().map(|p| (&p.name, p.span)), &mut found);
                repeated(variants.iter().map(|v| (&v.name, v.span)), &mut found);
            }
            _ => {}
        }
    }
    found
}

fn repeated_params(params: &[ast::Param], found: &mut Vec<Diagnostic>) {
    repeated(params.iter().map(|p| (&p.name, p.span)), found);
}

fn repeated<'a>(names: impl Iterator<Item = (&'a String, Span)>, found: &mut Vec<Diagnostic>) {
    let mut seen = std::collections::HashSet::new();
    for (name, span) in names {
        if !seen.insert(name) {
            found.push(duplicate_diagnostic(name, span));
        }
    }
}

fn repeated_callable<'a>(
    seen: &mut std::collections::HashMap<&'a str, CallableDecl<'a>>,
    name: &'a str,
    decl: CallableDecl<'a>,
    span: Span,
    imported: bool,
    found: &mut Vec<Diagnostic>,
) {
    use CallableDecl::{Extern, Function};
    let Some(first) = seen.get(name) else {
        seen.insert(name, decl);
        return;
    };
    let accepted = match (*first, decl) {
        // In the root module `semantic_gate` already rejects this pair.
        (Function, Function) => !imported,
        (Extern(abi, a), Extern(other_abi, b)) => {
            calling_convention(abi) == calling_convention(other_abi)
                && a.return_type == b.return_type
                && a.params
                    .iter()
                    .map(|p| (&p.ty, p.mode))
                    .eq(b.params.iter().map(|p| (&p.ty, p.mode)))
        }
        _ => false,
    };
    if !accepted {
        found.push(duplicate_diagnostic(name, span));
    }
}

fn duplicate_diagnostic(name: &str, span: Span) -> Diagnostic {
    catalog_diagnostic(
        DiagnosticCode::DuplicateDefinition,
        span,
        "hir.duplicate_definition",
        &[("name", name.to_string())],
    )
}

/// Whether `ty` names `target` inside a function type, at any depth.
fn names_in_function_type(ty: &TypeAst, target: &str, inside: bool) -> bool {
    let inner = |ty: &TypeAst| names_in_function_type(ty, target, inside);
    match ty {
        TypeAst::Named(name) => inside && name == target,
        TypeAst::Pointer(ty)
        | TypeAst::Array { element: ty, .. }
        | TypeAst::ArrayNamed { element: ty, .. }
        | TypeAst::Slice { element: ty }
        | TypeAst::Option { some: ty } => inner(ty),
        TypeAst::Result { ok, err } => inner(ok) || inner(err),
        TypeAst::FunctionRef {
            params,
            return_type,
        } => params
            .iter()
            .map(|(_, ty)| ty)
            .chain(return_type.as_deref())
            .any(|ty| names_in_function_type(ty, target, true)),
        TypeAst::OwnedText { .. } | TypeAst::TextView | TypeAst::Unit => false,
    }
}
