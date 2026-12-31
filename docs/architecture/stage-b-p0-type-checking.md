# Stage B P0 Type-Checking Evidence

Status: evidence record for PR-26b-2b (A26b2-1 Q26B2-16, A26b2-3 Q26B2B-1), updated by
PR-26b-3 (A26b3-1 Q26B3-7; A26b3-2 for the authorized HIR typing agreement).
Executable truth is `tests/p0_type_checking.rs`; this table is its index and the
meta-test in that file keeps the two aligned.

## Row contract

A row passes when its test passes. Each row has a row ID, an inline source
fixture, a command or path, an expected result and a test named
`p0_<row_id_lowercase>` (hyphens become underscores).

Expected results are one of:

- `REJECT <DiagnosticCode> <catalog key>`: read through the library API
  (`Diagnostic::code`, `Diagnostic::template()`); no English or Malay prose is
  matched. CLI rows additionally assert a non-zero exit and the `code:` identity
  line.
- `ACCEPT` with the exit code or stdout.
- `RUNTIME <id>` with exit 70 and the emergency record.

Native-run rows use the production CLI (`compile --emit-ir`, then run). The
`RUNTIME 1001` row runs only on Linux x86_64. No generated metadata and no
hashes; the per-check CI table is PR-30.

## Rows

| Row ID | Status | Source | Command / path | Expected | Test |
|---|---|---|---|---|---|
| P0-NUM-01 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch `semantic_gate.implicit_integer_conversion` | `p0_num_01` |
| P0-NUM-02 | ENFORCED | inline fixture in the test | check (lib) | REJECT LiteralOutOfRange `semantic_gate.literal_out_of_range` | `p0_num_02` |
| P0-NUM-03 | ENFORCED | inline fixture in the test | check (CLI + lib) | REJECT TypeMismatch `semantic_gate.binary_operand_types` | `p0_num_03` |
| P0-NUM-04 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch `semantic_gate.binary_operand_types` | `p0_num_04` |
| P0-NUM-D1 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch `semantic_gate.implicit_integer_conversion` (was DEFECT NU-3-D1: I32 variable to I64; inverted by PR-26b-3) | `p0_num_d1` |
| P0-NUM-D2 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch `semantic_gate.implicit_integer_conversion` (was DEFECT NU-3-D1: I64 variable to I32; inverted by PR-26b-3) | `p0_num_d2` |
| P0-NUM-D3 | ENFORCED | inline fixture in the test | check (lib) | REJECT LiteralOutOfRange `semantic_gate.literal_out_of_range` (was DEFECT NU-3-D1: unsuffixed out-of-range literal; inverted by PR-26b-3) | `p0_num_d3` |
| P0-NUM-D4 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch `semantic_gate.binary_operand_types` (mixed-width integer operands, including `I8 << I64`) | `p0_num_d4` |
| P0-NUM-D5 | ENFORCED | inline fixture in the test | check (lib) | ACCEPT `-128` into `I8`; REJECT LiteralOutOfRange `semantic_gate.literal_out_of_range` for `-129` into `I8` and `-1` into `U8` | `p0_num_d5` |
| P0-NUM-D6 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch `semantic_gate.implicit_integer_conversion` (`let n = 5; let a: I8 = n`, `n` is `I64`) | `p0_num_d6` |
| P0-FLT-01 | ENFORCED | inline fixture in the test | native run (F32) | ACCEPT, stdout `10 5 18 3`, exit 0 | `p0_flt_01` |
| P0-FLT-02 | ENFORCED | inline fixture in the test | native run (F64) | ACCEPT, stdout `10 5 18 3`, exit 0 | `p0_flt_02` |
| P0-FLT-03 | ENFORCED | inline fixture in the test | native run (F32) | ACCEPT, six comparisons, stdout `35 26`, exit 0 | `p0_flt_03` |
| P0-FLT-04 | ENFORCED | inline fixture in the test | native run (F64) | ACCEPT, six comparisons, stdout `35 26`, exit 0 | `p0_flt_04` |
| P0-FLT-05 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch `semantic_gate.binary_operand_types` | `p0_flt_05` |
| P0-FLT-06 | ENFORCED | inline fixture in the test | check (CLI + lib) | REJECT TypeMismatch `semantic_gate.float_operation_unsupported` | `p0_flt_06` |
| P0-FLT-07 | ENFORCED | inline fixture in the test | check (CLI + lib) | REJECT LiteralOutOfRange `semantic_gate.float_literal_out_of_range` | `p0_flt_07` |
| P0-STR-01 | ENFORCED | inline fixture in the test | check (CLI + lib) | REJECT TextLiteralExceedsCapacity `semantic_gate.text_literal_exceeds_capacity` | `p0_str_01` |
| P0-STR-02 | ENFORCED | inline fixture in the test | check (lib) | REJECT TextCapacityInvalid `semantic_gate.text_capacity_out_of_range` (span: unknown (pre-existing)) | `p0_str_02` |
| P0-STR-03 | ENFORCED | inline fixture in the test | check (lib) | REJECT TextCapacityInvalid `semantic_gate.text_capacity_out_of_range` (span: unknown (pre-existing)) | `p0_str_03` |
| P0-STR-04 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch `semantic_gate.text_intrinsic_argument_not_owned_text` | `p0_str_04` |
| P0-STR-05 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch semantic_gate.function_argument_type_mismatch | `p0_str_05` |
| P0-STR-06 | ENFORCED | inline fixture in the test | check (lib) | REJECT FfiBoundaryViolation `semantic_gate.extern_owned_text_type` | `p0_str_06` |
| P0-ARR-01 | ENFORCED | inline fixture in the test | check (CLI + lib) | REJECT TypeMismatch `semantic_gate.array_index_not_integer` | `p0_arr_01` |
| P0-ARR-02 | ENFORCED | inline fixture in the test | check (lib) | REJECT IndexOutOfBounds `semantic_gate.array_index_out_of_bounds` | `p0_arr_02` |
| P0-ARR-03 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch `semantic_gate.array_literal_element_mismatch` | `p0_arr_03` |
| P0-ARR-04 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch `semantic_gate.index_base_not_local_array` | `p0_arr_04` |
| P0-ARR-05 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch semantic_gate.function_argument_type_mismatch | `p0_arr_05` |
| P0-ARR-06 | ENFORCED | inline fixture in the test | check (lib) | REJECT UnsupportedConstruct `semantic_gate.text_array_element_unsupported` (LG-003) | `p0_arr_06` |
| P0-ARR-07 | ENFORCED | inline fixture in the test | native run | ACCEPT (LG-001 by-value array parameter and return), exit 3 | `p0_arr_07` |
| P0-CAST-01 | ENFORCED | inline fixture in the test | check (CLI + lib) | REJECT InvalidCast `semantic_gate.invalid_cast` | `p0_cast_01` |
| P0-CAST-02 | ENFORCED | inline fixture in the test | native run | ACCEPT (NU-3 explicit I32 -> I64 cast), exit 7 | `p0_cast_02` |
| P0-CHAN-01 | ENFORCED | inline fixture in the test | check (lib + CLI); lexer/parser (lib) | REJECT UnsupportedConstruct `hir.channel_message_type_unsupported` (`I32`/`F64`/`Bool` annotations; A26b4-1). `STR[8]`: REJECT by the parser, `ParseError::Expected` (no DiagnosticCode, pre-existing), `expected` `'>' after message type`, `found` `[`, span 2:42, catalog key `parser.expected_token` via `render_pair` (A26b4-3 §2, A26b4-4) | `p0_chan_01` |
| P0-CHAN-02 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch `semantic_gate.implicit_integer_conversion` (send of an `I32` value) | `p0_chan_02` |
| P0-CHAN-03 | ENFORCED | inline fixture in the test | check (lib) | REJECT TypeMismatch `semantic_gate.binding_type_mismatch` (send of an `F64` value) | `p0_chan_03` |
| P0-CHAN-04 | ENFORCED | inline fixture in the test | HIR lowering (lib) | REJECT UnknownFunction `hir.function_not_found` (`timeout_recv`; pre-existing HIR rejection, span `Span::unknown()`; F-CHAN-TIMEOUT-001; A26b4-3 §1, A26b4-4 §3) | `p0_chan_04` |
| P0-CHAN-05 | ENFORCED | inline fixture in the test | check (lib) | REJECT UnsupportedConstruct `semantic_gate.channel_operation_unavailable` (`try_send`) | `p0_chan_05` |
| P0-CHAN-06 | ENFORCED | inline fixture in the test | check (lib) | REJECT UnsupportedConstruct `semantic_gate.channel_operation_unavailable` (`try_recv`) | `p0_chan_06` |
| P0-CHAN-07 | ENFORCED | inline fixture in the test | native run (Linux x86_64, `--profile actor`) | ACCEPT, `I64::MIN` send and recv round-trip, stdout `-9223372036854775808` | `p0_chan_07` |
| P0-BND-01 | ENFORCED | inline fixture in the test | native run (Linux x86_64) | RUNTIME 1001, exit 70, stderr `logicodex-rt:1001` | `p0_bnd_01` |
| P0-BND-02 | ENFORCED | inline fixture in the test | check/compile --target wasm (CLI) | REJECT RuntimeFailureUnavailableOnTarget `semantic_gate.dynamic_index_unavailable_on_target` | `p0_bnd_02` |
| P0-BND-03 | ENFORCED | inline fixture in the test | check/compile --target wasm (CLI) | REJECT IoUnavailableOnTarget `semantic_gate.print_owned_text_unavailable_on_target` | `p0_bnd_03` |

`ENFORCED` rows assert behaviour the compiler must keep. No row is a `DEFECT`
row any more.

## NU-3-D1 history and its closure

**NU-3-D1: integer width conversion and unsuffixed literal range were not
enforced.** PR-26b-2b recorded three `DEFECT` rows (`P0-NUM-D1..D3`) as SR-3
acceptance pins, because `semantic_gate.rs` accepted every integer-to-integer
flow, did not range-check unsuffixed literals and let binary operands of
different widths mix.

PR-26b-3 (owner amendments A26b3-1 and A26b3-2) fixes it. Enforcement and
meaning stay in `src/semantic_gate.rs`, which remains the sole Meaning
Authority; the authorized A26b3-2 `src/hir.rs` contextual-LPE typing repair only
makes canonical HIR execution typing agree with the gate's contextual integer
type and adds no semantic rule. `src/codegen.rs` is untouched. The gate rules:

- exact integer type equality at every value-flow site and every integer binary
  operator, shifts included (`implicit_integer_conversion` for value flow,
  `binary_operand_types` for operators);
- Rule A: a literal-polymorphic expression takes the expected integer type (or
  the other operand's type) and each literal is range-checked there, with
  negation folded first (`literal_out_of_range`);
- explicit casts and the `Unknown` wildcard are unchanged.

`P0-NUM-D1..D3` keep their original fixtures and now assert rejection; the test
bodies carry a `DEFECT-PIN-INVERTED NU-3-D1` marker (SR-3). `P0-NUM-D4..D6` are
new. Native evidence that accepted Rule A programs compute in the contextual
type is in `tests/numeric_contextual_width.rs`.

## Channel typing (A26b4-1)

Stage B channels carry `I64` messages only (runtime ABI is `int64`). F-CHAN-TYPE-001
is closed by `P0-CHAN-01..07`. Residual R-CHAN-1 (the handle was an untyped `I64`) was
accepted on the reason that a wrong value gives `INVALID_HANDLE`. The audit of
2026-12-31 (F-01) showed that this is false for a positive value, so the acceptance is
withdrawn. A channel now has its own `TypeKind`; `tests/aud_actor_runtime.rs` proves
that no integer becomes one.

| Operation | Rejecting layer | Key |
|---|---|---|
| `try_send` | `semantic_gate` | `semantic_gate.channel_operation_unavailable` |
| `try_recv` | `semantic_gate` | `semantic_gate.channel_operation_unavailable` |
| `timeout_recv` | HIR (pre-existing) | `hir.function_not_found` |

F-CHAN-TIMEOUT-001 (accepted residual, Stage C): `timeout_recv` lowers to a call of
the unregistered `logicodex_timeout_recv`, so the rejection message names an
internal symbol, its span may be unknown, and `HirExprKind::ChannelTimeoutRecv`
is unreachable from source (dead in the gate and codegen). The fix belongs with
the Stage C actor runtime. `Channel<_, _, STR[8]>` is rejected earlier by the
parser (A26b4-3 §2: an existing rejection with a real span fires first); actor-parameter
channel diagnostics use the whole `Stmt::Actor` span (A26b4-3 §3; per-parameter
span is FUT).

Unknown-send evidence (A26b4-2 Blocker 5): the send check follows the gate's
`Unknown`-skip convention (R-UNK-1). `tests/channel_typing.rs`
`send_of_unknown_value_is_rejected_upstream` shows an unresolved name and an
unregistered call as the send value are rejected by `check` upstream
(`UnknownName`, `UnknownFunction`). The accepted inline channel programs are corpus
source `7-inline-channel` (`tests/support/corpus.inc`), walked by
`tests/no_unknown_after_gate.rs`; HIR type-node counts 13, 22, 24, 13, no `Unknown`.

## Span disclosure

`P0-STR-02` and `P0-STR-03` (`TextCapacityInvalid`): span: unknown
(pre-existing). The diagnostic comes from the type scan in
`check_owned_text_declarations`, which reports `Span::unknown()`. The rows assert
the code and catalog key only, per Q26B2-16; no span repair is part of this PR.

## Non-claims

A26b4-1 adds exactly two catalog keys (`hir.channel_message_type_unsupported`, `semantic_gate.channel_operation_unavailable`) and no `DiagnosticCode`; PR-26b-3 and earlier added none. This record does
not close Stage B and does not close the P0 category. It claims NU-2/NU-3
enforcement only for the sites and operators listed in A26b3-1 Q26B3-2; the
residual `Unknown` integer flows are listed in the PR-26b-3 body.
