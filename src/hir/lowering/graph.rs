//! Module graph lowering: lowers every loaded module on one LoweringContext and merges the artifacts. Orchestration only; per-module rules belong in module.rs.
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
        for module in graph.modules {
            let lowered = if module.name.is_empty() {
                // Root: keep the main-wrap so top-level statements run.
                self.lower_program_with_tests(module.program, selection)
            } else {
                // Imported module: function-only, mangled, no main-wrap.
                self.lower_module_program_with_metadata(&module.name, module.program)
            }
            .map_err(|diagnostics| GraphLoweringError::Diagnostics {
                module: module.name.clone(),
                diagnostics,
            })?;
            merged.extend(lowered.module.items);
            // Only the root module's tests are executable (A23-2).
            if module.name.is_empty() {
                tests = lowered.tests;
            }
            for (callable, signature) in lowered.callable_signatures {
                if let Some(previous) = callable_signatures.insert(callable, signature.clone()) {
                    if previous != signature {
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
        Ok(LoweredModule {
            module: HirModule { items: merged },
            callable_signatures,
            builtin_provenance,
            tests,
        })
    }
}
