//! Wasm codegen target policy.
//!
//! Wasm has no hosted runtime behaviour: failure actions fail closed in
//! `runtime_failure_action`, so there is nothing to emit here.
