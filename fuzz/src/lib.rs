//! Fuzz harness pipeline composition.
//!
//! The fuzz pipeline intentionally diverges from the CLI pipeline in four
//! D24-5.3 ways:
//!
//! 1. No module loading or filesystem access from fuzz input.
//! 2. No `validate_capabilities`; that check is CLI-level and AST-only.
//! 3. No manifest discovery.
//! 4. Default `IoGate` with no `--grant`.
//!
//! This duplicated composition is MOD-BC input: it is to be replaced by the
//! single library entry point. `pub mod pipeline;` remains the only
//! implementation item.

pub mod pipeline;
