//! Lowering children registry: sealed to hir, never imported from outside. Add a new lowering concern as one child file declared here.
pub(super) mod callables;
pub(super) mod expressions;
pub(super) mod generics;
pub(super) mod graph;
pub(super) mod matching;
pub(super) mod module;
pub(super) mod names;
pub(super) mod question;
pub(super) mod recursion;
pub(super) mod statements;
