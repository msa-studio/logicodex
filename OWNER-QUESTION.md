# Owner question — LEX-HF-6: one NR-2 site disappears with the required change

**Answers to:** `OD-LEX-HF5-STORAGE-01` sections 2.2 and 2.4
**Branch:** `fix/lex-hf6-loop-storage-20261222`. Source checkpoint `6156b925f4e0b52dbc8ca9aab4edb22661ba74a1`.

## Question

May LEX-HF-6 remove one entry from `docs/governance/nr2-message-classification.json`?

Section 2.2 requires `recv_out` to use `create_entry_alloca`. That helper returns no `Result`, so the class `I` message `"alloc recv out"` no longer exists in the source. Section 2.4 allows line repoints only.

| Choice | Effect |
|---|---|
| **A (recommended)** | Remove the `"alloc recv out"` entry in `emit_hir_channel_recv`; `counts.total` 530 to 529, `counts.I` 425 to 424, `per_file["src/codegen/expressions.rs"].I` 61 to 60. No other text or class changes. |
| B | Keep the entry. This needs a different allocation method than section 2.2 names, or a changed helper signature. Name which. |

## Evidence

| Check | Result |
|---|---|
| `lex_hf6_loop_storage` before the change (RED commit `bc5556f`) | 11 failed (killed by signal), 2 guards passed |
| `lex_hf6_loop_storage` after the change | 13 passed |
| Full `cargo test --locked` before any repoint | 1445 passed, 3 failed (line checks), 5 ignored |
| Three NR-2/NR-3 targets with line repoints only (committed state) | 3 failed |
| Same targets with choice A also applied | all passed |
| `make quick`, `make integrity` with choice A applied, then reverted | PASS, `full_integrity=PASS`, 1453 enumerated test entries |
| `mod_bc_baseline.sh verify`, twice | FAIL, `records.jsonl differs from baseline` (no successor yet) |
| Direct capture, twice | identical, 659 records, none added or removed, same order |

`records.jsonl` SHA-256 of the captures: `db623b9eb28b4759d1f08f9ec266d32c0eac370a8436b2b2266693433efeceef`.

Changed records, all lane `ir`, variant `default`, field `stdout` only:

| Path | Target |
|---|---|
| `examples/freestanding/showcase.ldx` | `freestanding` |
| `examples/freestanding/showcase.ldx` | `native` |
| `tests/fixtures/stage_b_integration/p02_text_fixed_arrays_struct_copy.ldx` | `native` |
| `tests/fixtures/stage_b_integration/p07_std_path_text.ldx` | `native` |

No `run`, `check`, `ast`, `hir` or `tokens` record changed.

## Remaining after the answer

1. Apply the choice.
2. Record the `ir`-only successor baseline by the LEX-HF-1R procedure (not yet written).
3. Add the `CHANGELOG.md` entry.
4. Measure what `SPAWN` in a loop does today, for the PR body (not yet measured). `__ctx_` and `__handle_` allocas were not moved.
5. Run `mod_bc_baseline.sh verify`, `make quick` and `make integrity` on the final commit.

Nothing was pushed. No PR was opened.
