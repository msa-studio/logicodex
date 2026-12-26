# POC-01: Dual-Syntax Calculator

> **Current status:** `calc_expert.ldx` and `calc_malay.ldx` both use old
> syntax, including the `FUNGSI f(BINA n = 5)` form. They do **not** compile
> on the current compiler. They are retained as rejection examples for the
> MOD-BC baseline.

This directory preserves an earlier dual-syntax calculator POC for historical
context. It is not a current compiler demonstration, and this README makes no
current claim about calculator output or LLVM IR equivalence.

## Files

| File | Description |
|------|-------------|
| `calc_malay.ldx` | Historical calculator in old Malay syntax; rejection example |
| `calc_expert.ldx` | Historical calculator in old Expert syntax; rejection example |
| `compare.sh` | Historical comparison script; it is not a current compiler check |

## Current-syntax examples

These short programs use syntax accepted by the current compiler:

### English

```ldx
let value: I64 = 12;
print value;
```

### Malay

```ldx
BINA nilai: I64 = 12;
PAPAR nilai;
```

For the Card 3 English/Malay glossary twin, see
[`tests/lex_stage2_card3_glossary.rs`](../../../tests/lex_stage2_card3_glossary.rs).

## What It Tests

- **Variables**: `BINA` / `let` declarations with initialization
- **Arithmetic**: `+`, `-`, `*`, `/` on I32 values
- **Functions**: Parameter passing and return values
- **If/Else chains**: `JIKA/MAKA/MELAINKAN` / `if/else`
- **While loops**: Counting, condition-based iteration
- **Break**: `HENTI` / `break` for early loop exit
- **Nested blocks**: Inner scope variable visibility
- **Factorial calculation**: Historical while-loop example
- **Prime checking**: Algorithm using modulo and nested conditions

## Historical comparison

```bash
chmod +x compare.sh
./compare.sh
```

`compare.sh` is historical too. Its old compile, mock-IR, and identical-IR
messages describe the original POC, not behavior verified against the current
compiler. Do not use it as evidence that either calculator currently compiles
or that the two files produce identical LLVM IR.

The comments and expected values inside the calculator files are preserved as
historical context only; this document intentionally does not assert current
calculator output.
