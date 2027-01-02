# Logicodex examples

These examples are the checked front door for the current compiler. Run them
from the repository root with:

```bash
logicodex check examples/00_sanity.ldx
logicodex check examples/01a_variables.ldx
logicodex check examples/05_comprehensive.ldx
```

The phase gate `shipped_examples_pass_semantic_check` checks every shipped
`examples/*.ldx` file. The examples cover variables, arithmetic, booleans,
control flow, functions, recursion, `match`, bit operations, hardware zones,
structs, enums, arrays, modules, and runtime-profile features.

## Current syntax matrix

| Feature | English | Malay | Status |
|---|---|---|---|
| Print | `print` | `PAPAR` | works |
| Variable declaration | `let` | `BINA` | works |
| Functions | `function ... begin ... end` | `FUNGSI ... MULA ... TAMAT` | works |
| If / while / loop | `if`, `while`, `loop` | `JIKA`, `SELAGI`, `ULANG` | works |
| `for` range | `for i in 1..<4` | `UNTUK i DALAM 1..<4` | works |
| Structs | `struct` | `BENTUK` | works |
| Enums | `enum` | `PILIHAN` | works |
| Match | `match` | `PADAN` | works |
| Function references | `FN(...) -> ...` | `FUNGSI(...) -> ...` | works |
| Fixed arrays | `[T; N]` | `[T; N]` | works |
| Actor profile | `spawn`, `join` | `SPAWN`, `JOIN` | works with `--profile actor` |

The historical grammar/debug matrix that used to be in this file described an
older parser and is no longer authoritative. Current language status is in
[`README.md`](../README.md), [`docs/HANDBOOK.md`](../docs/HANDBOOK.md), and
[`docs/CAPABILITY_MATRIX.md`](../docs/CAPABILITY_MATRIX.md).
