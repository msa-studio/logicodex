//! Callable signature data owned by the type layer.
//! Crate-private; ffi re-exports it. Holds data only, no checks; semantic_gate decides meaning. Add new signature fields here.

use crate::abi::{CallableSafety, CallingConvention};
use crate::types::TypeId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallableSignature {
    pub name: String,
    pub params: Vec<TypeId>,
    pub return_type: TypeId,
    pub abi: CallingConvention,
    pub safety: CallableSafety,
    pub is_extern: bool,
    pub is_variadic: bool,
}
