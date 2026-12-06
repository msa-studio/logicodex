# Stage B P0 Type-Checking Evidence

Status: evidence record for PR-26b-2b (A26b2-1 Q26B2-16, A26b2-3 Q26B2B-1).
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
| P0-NUM-D1 | DEFECT | inline fixture in the test | check (lib) | ACCEPT today (DEFECT NU-3-D1: I32 variable to I64 must be rejected by NU-3) | `p0_num_d1` |
| P0-NUM-D2 | DEFECT | inline fixture in the test | check (lib) | ACCEPT today (DEFECT NU-3-D1: I64 variable to I32 must be rejected by NU-3) | `p0_num_d2` |
| P0-NUM-D3 | DEFECT | inline fixture in the test | check (lib) | ACCEPT today (DEFECT NU-3-D1: unsuffixed out-of-range literal must be a compile error under NU-2) | `p0_num_d3` |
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
| P0-BND-01 | ENFORCED | inline fixture in the test | native run (Linux x86_64) | RUNTIME 1001, exit 70, stderr `logicodex-rt:1001` | `p0_bnd_01` |
| P0-BND-02 | ENFORCED | inline fixture in the test | check/compile --target wasm (CLI) | REJECT RuntimeFailureUnavailableOnTarget `semantic_gate.dynamic_index_unavailable_on_target` | `p0_bnd_02` |
| P0-BND-03 | ENFORCED | inline fixture in the test | check/compile --target wasm (CLI) | REJECT IoUnavailableOnTarget `semantic_gate.print_owned_text_unavailable_on_target` | `p0_bnd_03` |

`ENFORCED` rows assert behaviour the compiler must keep. `DEFECT` rows are
defect pins, described below.

## Defects found by this pack

**NU-3-D1: integer width conversion and unsuffixed literal range are not
enforced.** `semantic_gate.rs` `value_type_against` raises
`implicit_integer_conversion` only when the value is a typed integer literal or
a `Cast`, and `check_integer_literal_fits` runs only for typed literals. So today:

- an `I32` variable flows into an `I64` binding or parameter (`P0-NUM-D1`), and
  an `I64` variable into an `I32` one (`P0-NUM-D2`), with no diagnostic;
- an unsuffixed out-of-range literal such as `let a: I8 = 300` or
  `let a: U8 = 256` is accepted and not range-checked (`P0-NUM-D3`).

This contradicts NU-2 (an out-of-range literal is a compile error) and NU-3 (no
implicit numeric conversions anywhere). It is a **defect, not an acceptable
behaviour and not a tracked residual**. PR-26b-2b makes no source change.

- Each `P0-NUM-D*` test asserts today's acceptance and carries a
  `DEFECT-PIN NU-3-D1` marker (SR-3): the fix PR inverts it to `REJECT`.
- Owner: **PR-26b-3** ("NU-2/NU-3 enforcement"), which needs its own amendment
  and must first settle whether an unsuffixed literal takes its type from
  context (with a range check) or is strictly `I64`, after a corpus impact survey
  of `lib/**`, `examples/**` and `tests/**`.
- **Stage B cannot close while P0 has `DEFECT` rows.** PR-26b-3 must land before
  PR-25's B-Q1 corpus freeze.

The authorized negative NUM rows stay enforced: `5u8` bound to `I64` is
`implicit_integer_conversion` (`P0-NUM-01`) and `256u8` is `LiteralOutOfRange`
(`P0-NUM-02`).

## Span disclosure

`P0-STR-02` and `P0-STR-03` (`TextCapacityInvalid`): span: unknown
(pre-existing). The diagnostic comes from the type scan in
`check_owned_text_declarations`, which reports `Span::unknown()`. The rows assert
the code and catalog key only, per Q26B2-16; no span repair is part of this PR.

## Non-claims

No source, dictionary or catalog change. This record does not close Stage B,
does not close the P0 category, and does not claim NU-2/NU-3 enforcement.
