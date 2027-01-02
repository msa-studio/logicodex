//! SymbolTable: scopes, locals, callable signatures and visibility during lowering. Storage and lookup only; never decide semantics. Extend with new symbol kinds here.
use super::*;

#[derive(Debug, Clone, Default)]
pub struct SymbolTable {
    pub(super) next_symbol: u32,
    pub(super) next_local: u32,
    pub(super) symbols: HashMap<String, SymbolId>,
    /// Root constants, kept apart from `symbols` so imported code cannot see them.
    pub(super) constants: HashMap<String, (SymbolId, TypeRef)>,
    pub(super) locals: Vec<HashMap<String, LocalBinding>>,
    pub(super) callables: HashMap<String, CallableId>,
    pub(super) callable_returns: HashMap<CallableId, TypeId>,
    pub(super) callable_params: HashMap<CallableId, Vec<TypeId>>,
    pub(super) callable_return_enums: HashMap<CallableId, Option<String>>,
    pub(super) callable_param_enums: HashMap<CallableId, Vec<Option<String>>>,
    pub(super) callable_param_modes: HashMap<CallableId, Vec<ast::ParamMode>>,
    pub(super) callable_policies: HashMap<CallableId, (HirCallableKind, bool, HirCallableValueUse)>,
    /// Mangled names of callables declared `public`. A qualified cross-module
    /// call is permitted only if its resolved (mangled) target is in this set.
    pub(super) public_callables: std::collections::HashSet<String>,
    /// One-shot provenance tokens for callables created by lowering itself
    /// (PR-23 test callables). A token is minted by root lowering immediately
    /// before the compiler-created items are lowered, is consumed by the first
    /// matching item and is cleared afterwards; it is never a standing
    /// name-based exemption.
    pub(super) generated_callables: std::collections::HashSet<String>,
    /// Modules named by `import` in the file being lowered; `None` outside
    /// graph lowering, where no import rule applies.
    pub(super) file_imports: Option<std::collections::HashSet<String>>,
    /// Every module of the loaded graph (root is not listed).
    pub(super) graph_modules: std::collections::HashSet<String>,
    /// Generated function name -> (module, item) that first defined it.
    pub(super) generated_names: HashMap<String, (String, String)>,
    /// `Parser::take_part_spans` of every parsed file.
    pub(crate) part_spans: crate::span::PartSpans,
    /// How often each position of a repeated name was handed out.
    pub(super) value_turns: HashMap<(crate::span::Span, String), usize>,
    /// What the monomorphizer knows of each matched value, by the position of
    /// its `match`. A position seen with two answers stays unknown.
    pub(crate) match_scrutinees: HashMap<Span, super::HirMatchScrutinee>,
    /// First declaration of each `STR[N]` type, for `semantic_gate` to report.
    pub(crate) text_type_spans: HashMap<TypeId, Span>,
    /// Last declaration of each actor function, whose HIR item has no position.
    pub(crate) actor_spans: HashMap<String, Span>,
    /// Values and failures prepared by the one HIR constant evaluator for
    /// constants already declared in the shared module graph.
    pub(super) constant_literals: HashMap<SymbolId, LiteralAst>,
    pub(super) constant_errors: HashMap<SymbolId, crate::hir::const_eval::ConstErrorKind>,
    pub(super) constant_error_spans: HashMap<SymbolId, Span>,
    pub(super) constant_spans: HashMap<SymbolId, Span>,
    /// Errors of the constants being prepared, reported by lowering only when a
    /// failed constant is needed as an array length.
    pub(super) constant_failures: Vec<crate::hir::const_eval::ConstError>,
    pub(super) reported_array_length_errors: std::collections::HashSet<SymbolId>,
    pub(super) array_length_use_span: Option<Span>,
    pub(super) reported_array_length_unknown: std::collections::HashSet<String>,
    /// `for` variables found by `semantic_gate`. Kept here because
    /// `SemanticContext` is built with struct literals outside the crate.
    pub(crate) read_only_locals: std::collections::HashSet<LocalId>,
    /// Source name of each parameter, for diagnostics.
    pub(crate) param_names: HashMap<LocalId, String>,
    /// Mode-less parameters of the functions `semantic_gate` has checked.
    pub(crate) read_only_params: std::collections::HashSet<LocalId>,
    /// The gate is checking the statements written at the top level of the
    /// file, which lowering gathers into a function with no position of its own.
    pub(crate) in_top_level: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LocalBinding {
    id: LocalId,
    ty: TypeRef,
}

impl SymbolTable {
    /// Grant one-shot provenance for a callable that lowering itself is about to
    /// create (PR-23 test callables).
    pub(super) fn mark_generated_callable(&mut self, name: String) {
        self.generated_callables.insert(name);
    }

    /// Consume the provenance token for `name`. It is valid for exactly one
    /// item: the compiler-created one. A second item with the same spelling
    /// (user-origin, in this or any later module) finds no token and is rejected.
    pub(super) fn take_generated_callable(&mut self, name: &str) -> bool {
        self.generated_callables.remove(name)
    }

    /// Drop every unconsumed token once the module that owned them is lowered.
    pub(super) fn clear_generated_callables(&mut self) {
        self.generated_callables.clear();
    }

    pub(super) fn enter_scope(&mut self) {
        self.locals.push(HashMap::new());
    }

    pub(super) fn exit_scope(&mut self) {
        self.locals.pop();
    }

    pub(super) fn define_symbol(&mut self, name: impl Into<String>) -> SymbolId {
        let name = name.into();
        if let Some(existing) = self.symbols.get(&name) {
            return *existing;
        }
        let id = SymbolId(self.next_symbol);
        self.next_symbol += 1;
        self.symbols.insert(name, id);
        id
    }

    pub(super) fn define_constant(&mut self, name: String, ty: TypeRef) -> SymbolId {
        if let Some((id, _)) = self.constants.get(&name) {
            return *id;
        }
        let id = SymbolId(self.next_symbol);
        self.next_symbol += 1;
        self.constants.insert(name, (id, ty));
        id
    }

    pub fn lookup_symbol(&self, name: &str) -> Option<SymbolId> {
        self.symbols.get(name).copied()
    }

    pub(super) fn define_local(&mut self, name: impl Into<String>, ty: TypeRef) -> LocalId {
        if self.locals.is_empty() {
            self.enter_scope();
        }
        let id = LocalId(self.next_local);
        self.next_local += 1;
        if let Some(scope) = self.locals.last_mut() {
            scope.insert(name.into(), LocalBinding { id, ty });
        }
        id
    }

    pub(super) fn lookup_local(&self, name: &str) -> Option<(LocalId, TypeRef)> {
        self.locals
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).map(|binding| (binding.id, binding.ty)))
    }

    pub fn define_callable(&mut self, name: impl Into<String>) -> CallableId {
        let name = name.into();
        if let Some(existing) = self.callables.get(&name) {
            return *existing;
        }
        let id = CallableId(self.callables.len() as u32);
        self.callables.insert(name, id);
        id
    }

    pub fn lookup_callable(&self, name: &str) -> Option<CallableId> {
        self.callables.get(name).copied()
    }

    /// Record that the (mangled) callable name is exported `public`.
    pub(super) fn mark_public(&mut self, name: impl Into<String>) {
        self.public_callables.insert(name.into());
    }

    /// Whether the (mangled) callable name was declared `public`.
    pub(super) fn is_public_callable(&self, name: &str) -> bool {
        self.public_callables.contains(name)
    }

    /// Reverse lookup: find the name a CallableId was defined under.
    pub(super) fn callable_name(&self, id: CallableId) -> Option<&str> {
        self.callables
            .iter()
            .find(|(_, cid)| **cid == id)
            .map(|(name, _)| name.as_str())
    }

    /// Snapshot of all callables as an id->name map (for codegen routing).
    fn callables_map(&self) -> HashMap<u32, String> {
        self.callables
            .iter()
            .map(|(name, id)| (id.0, name.clone()))
            .collect()
    }

    pub(super) fn set_callable_return(&mut self, id: CallableId, ty: TypeId) {
        self.callable_returns.insert(id, ty);
    }

    pub(super) fn callable_return(&self, id: CallableId) -> Option<TypeId> {
        self.callable_returns.get(&id).copied()
    }

    pub fn set_callable_params(&mut self, id: CallableId, params: Vec<TypeId>) {
        self.callable_params.insert(id, params);
    }

    pub fn callable_params(&self, id: CallableId) -> Option<&[TypeId]> {
        // PR 1.1 freezes complete builtin metadata for the richer lowering
        // artifact, but legacy semantic consumers interpret `Some(params)` as
        // exact arity. Preserve their pre-artifact behavior for variadic
        // builtins until PR 1.2 consumes `HirCallableSignature::is_variadic`.
        if matches!(
            self.callable_policies.get(&id),
            Some((HirCallableKind::Builtin, true, _))
        ) {
            return None;
        }
        self.callable_params.get(&id).map(Vec::as_slice)
    }

    pub(super) fn set_callable_policy(
        &mut self,
        id: CallableId,
        kind: HirCallableKind,
        is_variadic: bool,
        value_use: HirCallableValueUse,
    ) {
        self.callable_policies
            .insert(id, (kind, is_variadic, value_use));
    }

    pub(super) fn callable_signatures_snapshot(
        &self,
    ) -> Result<HashMap<CallableId, HirCallableSignature>, String> {
        let mut signatures = HashMap::with_capacity(self.callables.len());
        for (name, callable) in &self.callables {
            let missing = |field: &str| {
                format!(
                    "incomplete internal callable metadata for `{name}` ({callable:?}): missing {field}"
                )
            };
            let params = self
                .callable_params
                .get(callable)
                .cloned()
                .ok_or_else(|| missing("parameter types"))?;
            let param_enums = self
                .callable_param_enums
                .get(callable)
                .cloned()
                .ok_or_else(|| missing("parameter enum annotations"))?;
            if params.len() != param_enums.len() {
                return Err(format!(
                    "incomplete internal callable metadata for `{name}` ({callable:?}): {} parameter types but {} enum annotations",
                    params.len(),
                    param_enums.len()
                ));
            }
            // Only user functions record modes; every other callable is `Let`.
            let param_modes = self
                .callable_param_modes
                .get(callable)
                .cloned()
                .unwrap_or_else(|| vec![ast::ParamMode::Let; params.len()]);
            let return_type = self
                .callable_returns
                .get(callable)
                .copied()
                .ok_or_else(|| missing("return type"))?;
            let return_enum = self
                .callable_return_enums
                .get(callable)
                .cloned()
                .ok_or_else(|| missing("return enum annotation"))?;
            let (kind, is_variadic, value_use) = self
                .callable_policies
                .get(callable)
                .copied()
                .ok_or_else(|| missing("callable policy"))?;
            if signatures
                .insert(
                    *callable,
                    HirCallableSignature {
                        callable: *callable,
                        name: name.clone(),
                        kind,
                        params,
                        param_enums,
                        param_modes,
                        return_type,
                        return_enum,
                        is_variadic,
                        value_use,
                    },
                )
                .is_some()
            {
                return Err(format!(
                    "incomplete internal callable metadata: duplicate identity {callable:?}"
                ));
            }
        }
        Ok(signatures)
    }

    pub(super) fn set_callable_return_enum(&mut self, id: CallableId, enum_name: Option<String>) {
        self.callable_return_enums.insert(id, enum_name);
    }

    pub(super) fn callable_return_enum(&self, id: CallableId) -> Option<&str> {
        self.callable_return_enums
            .get(&id)
            .and_then(|name| name.as_deref())
    }

    pub(super) fn set_callable_param_enums(&mut self, id: CallableId, params: Vec<Option<String>>) {
        self.callable_param_enums.insert(id, params);
    }

    pub(super) fn set_callable_param_modes(&mut self, id: CallableId, modes: Vec<ast::ParamMode>) {
        self.callable_param_modes.insert(id, modes);
    }

    pub(super) fn callable_param_enums(&self, id: CallableId) -> Option<&[Option<String>]> {
        self.callable_param_enums.get(&id).map(Vec::as_slice)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SymbolId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LocalId(pub u32);

/// Module provenance of generated names, to show them as `module.item`.
pub(crate) struct SourceNames {
    items: HashMap<String, (String, String)>,
    modules: Vec<String>,
}

impl SymbolTable {
    pub(crate) fn source_names(&self) -> SourceNames {
        let mut modules: Vec<String> = self.graph_modules.iter().cloned().collect();
        modules.sort_by_key(|module| (std::cmp::Reverse(module.len()), module.clone()));
        SourceNames {
            items: self.generated_names.clone(),
            modules,
        }
    }
}

impl SourceNames {
    /// `text` as the module that holds it writes it: `module.item` loses the
    /// module, also inside `Option<...>`.
    pub(crate) fn local(&self, text: &str, module: &str) -> String {
        self.show(text).replace(&format!("{module}."), "")
    }

    /// Replace every generated module name inside `text`.
    pub(crate) fn show(&self, text: &str) -> String {
        // Statements that are lowered into a call of a runtime function.
        match text {
            "logicodex_sleep" => return "sleep".to_string(),
            "logicodex_yield" => return "yield".to_string(),
            _ => {}
        }
        // An actor body is lowered into a function of this name.
        let text = text.strip_prefix("__actor_").unwrap_or(text);
        let prefix = format!("{}mod_", crate::module_loader::RESERVED_PREFIX);
        let mut shown = String::new();
        let mut rest = text;
        while let Some(start) = rest.find(&prefix) {
            shown.push_str(&rest[..start]);
            rest = &rest[start..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            let (symbol, tail) = rest.split_at(end);
            shown.push_str(&self.name(symbol));
            rest = tail;
        }
        shown.push_str(rest);
        shown
    }

    /// Constants are not in `items`; their module is the longest matching prefix.
    fn name(&self, symbol: &str) -> String {
        if let Some((module, item)) = self.items.get(symbol) {
            return format!("{module}.{item}");
        }
        self.modules
            .iter()
            .find_map(|module| {
                let prefix = crate::module_loader::mangle_symbol(module, "");
                let item = symbol.strip_prefix(&prefix)?;
                Some(format!("{module}.{item}"))
            })
            .unwrap_or_else(|| symbol.to_string())
    }
}
