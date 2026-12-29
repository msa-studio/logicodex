//! Module graph lowering: lowers every loaded module on one LoweringContext and merges the artifacts. Orchestration only; per-module rules belong in module.rs.
use super::generics::Monomorphizer;
use super::names;
use crate::hir::builtins::IO_RESULT_INTRINSICS;
use crate::hir::model::*;
use crate::hir::LoweringContext;
use crate::module_loader::ModuleGraph;
use crate::span::{Diagnostic, Spanned};

#[non_exhaustive]
#[derive(Debug)]
pub enum GraphLoweringError {
    /// `module` is empty for the root.
    Diagnostics {
        module: String,
        diagnostics: Vec<Diagnostic>,
    },
    /// Conflicting callable or builtin metadata; the existing driver text.
    Internal(String),
}

impl<'a> LoweringContext<'a> {
    /// Lower a loaded graph to one merged `LoweredModule`. The loader's order
    /// (dependencies first, root last) keeps imported symbols resolvable. One
    /// shared SymbolTable gives one CallableId space, so a repeated identity
    /// must carry an identical signature.
    pub fn lower_module_graph(
        &mut self,
        graph: ModuleGraph,
        selection: TestSelection,
    ) -> Result<LoweredModule, GraphLoweringError> {
        let mut merged: Vec<Spanned<HirItem>> = Vec::new();
        let mut callable_signatures = std::collections::HashMap::new();
        let mut builtin_provenance = std::collections::HashMap::new();
        let mut tests = Vec::new();
        self.symbols.graph_modules = graph
            .modules
            .iter()
            .filter(|m| !m.name.is_empty())
            .map(|m| m.name.clone())
            .collect();
        let graph_types: names::GraphTypes = graph
            .modules
            .iter()
            .map(|m| (m.name.clone(), names::declared_types(&m.program)))
            .collect();
        let mut mono = Monomorphizer::new();
        mono.part_spans = self.symbols.part_spans.parts.clone();
        for mut module in graph.modules {
            // A module may name another module only if it imports it itself.
            let imports: std::collections::HashSet<String> =
                crate::module_loader::imports_of(&module.program)
                    .into_iter()
                    .collect();
            let diagnostics = names::resolve_names(
                &module.name,
                &mut module.program,
                &imports,
                &graph_types,
                &self.symbols.graph_modules,
            );
            self.symbols.file_imports = Some(imports);
            if !diagnostics.is_empty() {
                self.symbols.file_imports = None;
                return Err(GraphLoweringError::Diagnostics {
                    module: module.name,
                    diagnostics,
                });
            }
            let lowered = if module.name.is_empty() {
                // Root: keep the main-wrap so top-level statements run.
                self.lower_root(module.program, selection, &mut mono)
            } else {
                // Imported module: function-only, mangled, no main-wrap.
                let known = mono.enums.keys().cloned().collect();
                self.lower_imported(&module.name, module.program, known, &mut mono)
            }
            .map_err(|diagnostics| {
                self.symbols.file_imports = None;
                GraphLoweringError::Diagnostics {
                    module: module.name.clone(),
                    diagnostics,
                }
            })?;
            merged.extend(lowered.module.items);
            // Only the root module's tests are executable (A23-2).
            if module.name.is_empty() {
                tests = lowered.tests;
            }
            for (callable, signature) in lowered.callable_signatures {
                if let Some(previous) = callable_signatures.insert(callable, signature.clone()) {
                    // Snapshots are cumulative: an I/O intrinsic keeps a
                    // placeholder until a file interns its `Result` instance.
                    let io = signature.kind == HirCallableKind::Builtin
                        && IO_RESULT_INTRINSICS.contains(&signature.name.as_str());
                    if previous != signature && !io {
                        return Err(GraphLoweringError::Internal(format!(
                            "HIR lowering failed: conflicting frozen callable metadata for {callable:?}"
                        )));
                    }
                }
            }
            for (name, callable) in lowered.builtin_provenance {
                if let Some(previous) = builtin_provenance.insert(name.clone(), callable) {
                    if previous != callable {
                        return Err(GraphLoweringError::Internal(format!(
                            "HIR lowering failed: conflicting builtin provenance for `{name}`"
                        )));
                    }
                }
            }
        }
        self.symbols.file_imports = None;
        Ok(LoweredModule {
            module: HirModule { items: merged },
            callable_signatures,
            builtin_provenance,
            tests,
        })
    }
}
