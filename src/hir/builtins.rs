//! Built-in names: IO error variants, match temp prefixes and builtin generic enum catalog. Constants and lookups only; no lowering logic. Add new builtins here.
use super::*;

/// Whether a name with no user declaration means `swap` (`true`) or `replace`.
pub(super) fn exchange_intrinsic(name: &str) -> Option<bool> {
    match name {
        "replace" | "ganti" => Some(false),
        "swap" | "tukar" => Some(true),
        _ => None,
    }
}

/// The written name and `swap` flag of a lazily defined exchange builtin,
/// `replace#<type>`; `#` cannot be spelled in source.
pub(crate) fn exchange_callable(name: &str) -> Option<(&str, bool)> {
    let (written, _) = name.split_once('#')?;
    exchange_intrinsic(written).map(|swap| (written, swap))
}

/// A12-1.3: the IO-2 variants, in declaration order.
pub(super) const IO_ERROR: &str = "IoError";
/// Instance name of the built-in `Result<I64, IoError>` (see `instance_name`).
pub(crate) const IO_RESULT_INSTANCE: &str = "Result<I64,IoError>";
/// I/O intrinsics that return `Result<I64, IoError>` (`file_exists` returns `Bool`).
pub(super) const IO_RESULT_INTRINSICS: [&str; 6] = [
    "file_read_text",
    "file_read_at",
    "file_write_text",
    "stdin_read_line",
    "stdout_write",
    "stderr_write",
];
pub(super) const IO_ERROR_VARIANTS: [&str; 7] = [
    "NotFound",
    "PermissionDenied",
    "TooLarge",
    "InvalidUtf8",
    "EndOfInput",
    "Interrupted",
    "Other",
];

/// A12-1.1: the compiler-provided generic enums, registered before user items.
pub(super) fn builtin_generic_enums() -> HashMap<String, GenericEnumDef> {
    let param = || vec![ast::Type::Named("T".to_string())];
    let variant = |name: &str, payload: Vec<ast::Type>| ast::GenericVariant {
        name: name.to_string(),
        payload,
        span: Span::unknown(),
    };
    HashMap::from([
        (
            "Option".to_string(),
            GenericEnumDef {
                span: crate::span::Span::unknown(),
                type_params: vec!["T".to_string()],
                variants: vec![variant("Some", param()), variant("None", vec![])],
            },
        ),
        (
            "Result".to_string(),
            GenericEnumDef {
                span: crate::span::Span::unknown(),
                type_params: vec!["T".to_string(), "E".to_string()],
                variants: vec![
                    variant("Ok", param()),
                    variant("Err", vec![ast::Type::Named("E".to_string())]),
                ],
            },
        ),
    ])
}

/// Payload field of an enum instance. HIR locals carry no names, so the
/// reserved `__ldx_match_` prefix of the generated match temporary (A12-2.3) is
/// carried by the payload field it is extracted through. The `#` cannot be
/// spelled in source and user names with the `__ldx_` prefix are rejected, so
/// only generated code can name it: `semantic_gate` reads a payload extraction
/// from a local as the whole-value move of a `match` temporary (A12-1.2).
pub(super) fn payload_field(variant: usize, value: usize) -> String {
    match value {
        0 => format!("{MATCH_PAYLOAD_PREFIX}{variant}"),
        _ => format!("{MATCH_PAYLOAD_PREFIX}{variant}_{value}"),
    }
}

pub(crate) use crate::types::MATCH_PAYLOAD_PREFIX;

/// Name prefix of the monomorphizer's generated `match` temporaries.
pub(super) const MATCH_TEMP_PREFIX: &str = "__ldx_match_";

/// Name prefix of the monomorphizer's generated `?` temporaries.
pub(super) const TRY_TEMP_PREFIX: &str = "__ldx_try_";

/// Type of a name an arm binds that its pattern does not give a value to. It
/// is unknown on purpose: the arm is reported once, and nothing is judged of it.
pub(super) const INVALID_BINDING_TYPE: &str = "__ldx_invalid_binding";

pub(super) fn is_builtin_name(name: &str) -> bool {
    matches!(name, "Option" | "Result" | IO_ERROR)
}
