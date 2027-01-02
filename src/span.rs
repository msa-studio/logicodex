#![allow(dead_code)]
#![allow(unused_variables)]

// =========================================================================
// Source spans and diagnostics.
//
// Carries source locations through the pipeline for error reporting.
// =========================================================================

use crate::messages::Fields;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    pub file_id: FileId,
    pub start_line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

impl Span {
    pub const fn new(
        file_id: FileId,
        start_line: u32,
        start_col: u32,
        end_line: u32,
        end_col: u32,
    ) -> Self {
        Self {
            file_id,
            start_line,
            start_col,
            end_line,
            end_col,
        }
    }

    pub const fn unknown() -> Self {
        Self {
            file_id: FileId(0),
            start_line: 0,
            start_col: 0,
            end_line: 0,
            end_col: 0,
        }
    }
}

/// Positions the AST has no field for.
#[derive(Debug, Clone, Default)]
pub(crate) struct PartSpans {
    /// Spans of the parts of the construct at the key.
    pub(crate) parts: std::collections::HashMap<Span, Vec<Span>>,
    /// Where each name, field chain, element or module call is written.
    pub(crate) values: std::collections::HashMap<String, Vec<Span>>,
}

impl PartSpans {
    pub(crate) fn extend(&mut self, other: PartSpans) {
        self.parts.extend(other.parts);
        for (written, spans) in other.values {
            self.values.entry(written).or_default().extend(spans);
        }
    }

    /// A dotted `module.name` is also found by the name lowering gives it.
    pub(crate) fn alias_dotted(&mut self, generated: impl Fn(&str, &str) -> String) {
        let aliases: Vec<_> = self
            .values
            .iter()
            .filter_map(|(written, spans)| {
                let (path, last) = written.rsplit_once('.')?;
                Some((generated(path, last), spans.clone()))
            })
            .collect();
        for (written, spans) in aliases {
            self.values.entry(written).or_default().extend(spans);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spanned<T> {
    pub node: T,
    pub span: Span,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub severity: Severity,
    template: &'static str,
    fields: Fields,
    pub primary_span: Span,
    pub notes: Vec<DiagnosticNote>,
}

/// `Debug` shows data only; the front makes the text.
impl std::fmt::Debug for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Diagnostic")
            .field("code", &self.code)
            .field("severity", &self.severity)
            .field("key", &self.template)
            .field("fields", &self.fields)
            .field("primary_span", &self.primary_span)
            .field("notes", &self.notes)
            .finish()
    }
}

impl std::fmt::Debug for DiagnosticNote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiagnosticNote")
            .field("span", &self.span)
            .field("key", &self.template)
            .field("fields", &self.fields)
            .finish()
    }
}

impl Diagnostic {
    /// Build a diagnostic from a catalog key and its named fields.
    pub fn from_catalog(
        code: DiagnosticCode,
        severity: Severity,
        key: &'static str,
        fields: Fields,
        primary_span: Span,
    ) -> Self {
        Self {
            code,
            severity,
            template: key,
            fields,
            primary_span,
            notes: Vec::new(),
        }
    }

    /// Rewrite every field value of the diagnostic and its notes, for display.
    pub(crate) fn map_fields(&mut self, show: impl Fn(&str) -> String) {
        let notes = self.notes.iter_mut().flat_map(|note| &mut note.fields);
        for (_, value) in self.fields.iter_mut().chain(notes) {
            *value = show(value);
        }
    }

    pub fn with_note(mut self, note: DiagnosticNote) -> Self {
        self.notes.push(note);
        self
    }

    /// Catalog key this diagnostic renders from.
    pub fn template(&self) -> &'static str {
        self.template
    }

    pub fn fields(&self) -> &[(&'static str, String)] {
        &self.fields
    }

    /// User source text a name-resolution diagnostic reports, taken from its
    /// structured fields (DG-5). `None` for every other diagnostic.
    pub fn source_needle(&self) -> Option<String> {
        let variant = || {
            Some(format!(
                "{}::{}",
                self.field("enum_name")?,
                self.field("variant")?
            ))
        };
        match (self.code, self.template) {
            (DiagnosticCode::UnknownName, "hir.name_not_found")
            | (DiagnosticCode::UnknownFunction, "hir.function_not_found")
            | (DiagnosticCode::UnknownType, "hir.type_not_found") => {
                self.field("name").map(str::to_string)
            }
            (DiagnosticCode::UnknownFunction, "hir.qualified_function_not_found") => Some(format!(
                "{}.{}",
                self.field("module")?,
                self.field("function")?
            )),
            (DiagnosticCode::UnknownEnumVariant, "hir.enum_variant_not_found")
            | (DiagnosticCode::EnumTypeMismatch, "hir.enum_variant_mismatch") => variant(),
            (DiagnosticCode::EnumTypeMismatch, "hir.call_returns_wrong_enum") => {
                self.field("actual").map(str::to_string)
            }
            _ => None,
        }
    }

    /// Value of the named catalog field, if the diagnostic carries it.
    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(field, _)| *field == name)
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagnosticCode {
    ParserUnsupportedFeature,
    UnknownName,
    UnknownFunction,
    UnknownType,
    UnknownEnumVariant,
    EnumTypeMismatch,
    TypeMismatch,
    UnsafeBoundaryViolation,
    FfiBoundaryViolation,
    LayoutError,
    DuplicateDefinition,
    DivisionByZero,
    /// Frozen HIR callable metadata is missing, inconsistent, or corrupt.
    CallableMetadataIntegrity,
    /// Fixed-array index outside `[0, len)`: rejected at compile time for
    /// constant indices and by the runtime guard (D1 failure action) otherwise.
    IndexOutOfBounds,
    /// M13 Stage 1 affine: aggregate local read after it was moved.
    UseAfterMove,
    /// M13 Stage 1 affine: aggregate local read after a move on only some paths.
    MoveFromMaybeMovedValue,
    /// M13 D7: an `inout` argument is not a whole, owned local.
    InoutArgumentNotLocal,
    /// M13 D7: one local is passed to several parameters and one is `inout`.
    InoutAliasConflict,
    /// M13 D7: a `let`/`inout` parameter of affine type is moved out,
    /// returned, reassigned (`let`) or passed to a `sink`/`inout` parameter.
    MoveOutOfBorrowedParam,
    /// Stage B D16: an affine field or element is moved out of an aggregate.
    PartialMoveNotSupported,
    /// M13 D8: owned text capacity `N` outside `1..=4096` or not a literal.
    TextCapacityInvalid,
    /// M13 D8: string literal longer than the `STR[N]` capacity.
    TextLiteralExceedsCapacity,
    /// M13 D8: runtime `text_append` overflow (D1 failure action).
    TextCapacityExceeded,
    /// Stage B TX-2: runtime text range violation (D1 failure action).
    TextRangeOutOfBounds,
    /// Stage B TX-2: runtime slice not on a UTF-8 scalar boundary.
    TextScalarBoundary,
    /// Stage B TX-7: runtime `text_push_byte` of a non-ASCII byte.
    TextInvalidByte,
    /// Stage B GN-3: a generic type parameter has no argument type to infer from.
    GenericTypeNotInferred,
    /// Stage B GN-6: more than 256 distinct generic instances in one program.
    GenericInstanceLimit,
    /// Stage B D13: a generic body copies `T` at an affine instance.
    GenericAffineCopy,
    /// Stage B A17-1: an I/O intrinsic is called on a target other than
    /// hosted Linux x86_64.
    IoUnavailableOnTarget,
    /// Stage B A17-1: an I/O intrinsic is called without its capability grant.
    IoCapabilityDenied,
    /// Stage B D14: a value that is not a scalar passed by value crosses an
    /// actor/thread boundary (channel send, try-send or spawn argument).
    AffineAcrossActorBoundary,
    /// Stage B A26b1-1 Q5: an integer or float literal does not fit its type.
    /// Previously reported as `TypeMismatch` with the same catalog keys.
    LiteralOutOfRange,
    /// Stage B A26b1-1 Q5: a cast between types that the language does not
    /// allow. Previously reported as `TypeMismatch` with the same catalog key.
    InvalidCast,
    /// Stage B A26b2-1 Q26B2-5: a source form that has no Stage B lowering
    /// (array literal position, affine array by value, declaration used as a
    /// value, owned-text array, reserved struct name, Color constructor form).
    UnsupportedConstruct,
    /// Stage B A26b2-1 Q26B2-8: an operation needs a runtime failure action
    /// that the selected target class does not define (LG-006).
    RuntimeFailureUnavailableOnTarget,
    /// LEX-HF-2 S-2: runtime integer `/` or `%` by zero.
    IntegerDivideByZero,
    /// LEX-HF-2 S-4: runtime shift by a negative count.
    ShiftCountNegative,
    /// LEX-BC P0-2 (`OD-LEX-BC-P02-02` section 6): an item of another module
    /// is named from outside although it is not declared `public`.
    PrivateItemAccess,
    /// LEX-BC P0-3 (DF-6): a `match` leaves a variant, or the values of its
    /// type, uncovered.
    NonExhaustiveMatch,
    /// LEX-BC P0-3 (DF-6): a `match` arm can never run: it follows `_` or
    /// repeats an earlier arm.
    UnreachableMatchArm,
    /// LEX-BC P0-5: a `[]T` view written where only a function parameter may be.
    ViewPositionForbidden,
    /// The actor runtime could not start an actor, wait for one or create, fill
    /// or empty a channel. The program stops instead of using a wrong value.
    ActorRuntimeFailed,
    /// F-09: the stack of the main program or of an actor is full.
    StackExhausted,
}

impl DiagnosticCode {
    /// Stable numeric identity emitted by runtime failure paths (decimal
    /// ASCII in the emergency record). `None` for compile-time-only codes.
    pub const fn runtime_id(self) -> Option<u32> {
        match self {
            Self::IndexOutOfBounds => Some(Self::INDEX_OUT_OF_BOUNDS_RUNTIME_ID),
            Self::TextCapacityExceeded => Some(Self::TEXT_CAPACITY_EXCEEDED_RUNTIME_ID),
            Self::TextRangeOutOfBounds => Some(Self::TEXT_RANGE_OUT_OF_BOUNDS_RUNTIME_ID),
            Self::TextScalarBoundary => Some(Self::TEXT_SCALAR_BOUNDARY_RUNTIME_ID),
            Self::TextInvalidByte => Some(Self::TEXT_INVALID_BYTE_RUNTIME_ID),
            Self::IntegerDivideByZero => Some(Self::INTEGER_DIVIDE_BY_ZERO_RUNTIME_ID),
            Self::ShiftCountNegative => Some(Self::SHIFT_COUNT_NEGATIVE_RUNTIME_ID),
            Self::ActorRuntimeFailed => Some(Self::ACTOR_RUNTIME_FAILED_RUNTIME_ID),
            Self::StackExhausted => Some(Self::STACK_EXHAUSTED_RUNTIME_ID),
            _ => None,
        }
    }

    /// Reserved runtime identity for `IndexOutOfBounds`. Never reuse or renumber.
    pub const INDEX_OUT_OF_BOUNDS_RUNTIME_ID: u32 = 1001;

    /// Reserved runtime identity for `TextCapacityExceeded`. Never reuse or renumber.
    pub const TEXT_CAPACITY_EXCEEDED_RUNTIME_ID: u32 = 1002;

    /// Reserved runtime identity for `TextRangeOutOfBounds`. Never reuse or renumber.
    pub const TEXT_RANGE_OUT_OF_BOUNDS_RUNTIME_ID: u32 = 1003;

    /// Reserved runtime identity for `TextScalarBoundary`. Never reuse or renumber.
    pub const TEXT_SCALAR_BOUNDARY_RUNTIME_ID: u32 = 1004;

    /// Reserved runtime identity for `TextInvalidByte`. Never reuse or renumber.
    pub const TEXT_INVALID_BYTE_RUNTIME_ID: u32 = 1005;

    /// Reserved runtime identity for `IntegerDivideByZero`. Never reuse or renumber.
    pub const INTEGER_DIVIDE_BY_ZERO_RUNTIME_ID: u32 = 1006;

    /// Reserved runtime identity for `ShiftCountNegative`. Never reuse or renumber.
    pub const SHIFT_COUNT_NEGATIVE_RUNTIME_ID: u32 = 1007;

    /// Reserved runtime identity for `ActorRuntimeFailed`. Never reuse or renumber.
    pub const ACTOR_RUNTIME_FAILED_RUNTIME_ID: u32 = 1008;

    /// Reserved runtime identity for `StackExhausted`. Never reuse or renumber.
    /// The record is written by the runtime assembly, not by generated code.
    pub const STACK_EXHAUSTED_RUNTIME_ID: u32 = 1009;
}

#[derive(Clone, PartialEq, Eq)]
pub struct DiagnosticNote {
    pub span: Option<Span>,
    template: &'static str,
    fields: Fields,
}

impl DiagnosticNote {
    pub fn from_catalog(key: &'static str, fields: Fields, span: Option<Span>) -> Self {
        Self {
            span,
            template: key,
            fields,
        }
    }

    pub fn template(&self) -> &'static str {
        self.template
    }

    pub fn fields(&self) -> &[(&'static str, String)] {
        &self.fields
    }
}
