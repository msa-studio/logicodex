# Stage B integration suite fixtures (A28-2 §4)

12 programs (p01-p12), each combining at least 2 of the required A28-2 §4
areas; p03, p06, p08, p12 use Malay spelling (BINA/PAPAR/FUNGSI/BENTUK/
SEBAGAI/PULANG/MULA/TAMAT). Every program is also discovered by the B-Q1
corpus walk (`tests/b_q1_check_implies_compile.rs`, source `2-fixtures`) and
compiled/checked on all 3 targets automatically; no change to that test file
was needed (see below). `tests/stage_b_integration.rs` compiles and runs
each program individually with its documented flags and checks its golden
stdout (`goldens/*.out`) and exit code against a real run of the compiled
binary.

## Two compiler quirks found and avoided (not fixed -- out of scope)

While building this suite two reproducible defects turned up in the areas
A28-2 §4 asks the suite to cover. Both have a documented, already-used-
elsewhere workaround, so neither forced an A28-2 §7 stop; they are recorded
here for visibility.

1. **Reading an array-typed struct field panics codegen.** Given
   `struct Rec begin vals: [I64; 3]; end`, `let v: [I64; 3] = r.vals;`
   (copying the field out to a local, the only way to read it -- the parser
   does not accept `r.vals[0]` chained indexing at all) panics with
   `thread 'main' panicked at src/codegen.rs:2083:48: Found ArrayValue(...)
   but expected the IntValue variant`. Writing a plain array literal into
   the field, or passing a *local* array (not a struct field) by value to a
   function, both work fine (`tests/fixtures/stage_b_integration/p02_*.ldx`
   and `p09_*.ldx` demonstrate the latter). The suite's "structs with STR[N]
   fields and Copy arrays by value" requirement is satisfied by combining a
   struct with STR[N] fields and a *separate* local Copy-array-by-value
   demonstration in the same program (p02, p03, p08), never by reading an
   array back out of a struct field.

2. **`import X;` + an explicit `function main` in the same file reports
   `DuplicateDefinition` for `main`.** The multi-module lowering path
   (`src/main.rs`'s `compile_v130_pipeline` module loop) always lowers the
   root module with `lower_program_with_tests` ("keep the main-wrap so
   top-level statements run"), which double-registers `main` when the file
   already defines it explicitly. The single-file fast path (no imports) has
   no such issue. The existing codebase already has the workaround in daily
   use: write the program as top-level statements (no `function main`),
   which the compiler synthesizes into a `main` -- exactly the style
   `tests/std_path_stage_b.rs` and the fixed `examples/poc/03-native/
   hello_native.ldx` (F-ENTRY-001) use. `p07_std_path_text.ldx` follows that
   style.

Neither finding required touching `src/**` (out of file scope for this PR
per A28-2 §6); both are simply avoided in the 12 programs above.

## Why no change to `tests/b_q1_check_implies_compile.rs` was needed

- `logicodex check` (the first step of the corpus walk's per-unit loop)
  itself enforces I/O capability grants and target-class I/O availability,
  *before* any class-specific compile call. The walk never passes
  `--grant storage.read` or reads from stdin, so `p05_file_read_at_errors.ldx`
  (file I/O) and `p06_stdin_read_line_numeric_ms.ldx` (stdin) simply fail
  `check` on every target and are tallied as ordinary "rejected" units --
  not a mismatch, and not subject to the non-vacuity assertions (those only
  apply to sources `1-examples`, `4-stdlib`, `5-generated`, never
  `2-fixtures`).
- The channel/actor programs (`p04`, `p12`) are handled by `run_unit`'s
  existing generic ACTOR-PROGRAM retry (`Class::Program` branch): the first
  compile attempt fails with exactly `cli.actor_runtime_unavailable` on every
  target (native, freestanding and wasm all parse/type-check channel ops
  fine), the retry with `--profile actor` succeeds on every target (verified
  by hand for native/freestanding/wasm before committing these fixtures),
  so they classify as `actor-program` cleanly with no mismatch.
- The `test`-only file (`p09`) is handled by the existing `Class::TestFile`
  branch: `compile` fails with exactly `cli.compile_test_only_file` on every
  target (a permitted failure key), and `logicodex test` runs and passes on
  `native` while correctly failing with `cli.test_requires_hosted_linux` on
  `freestanding`/`wasm`.
- The freestanding- and wasm-designated programs (`p10`, `p11`) were checked
  by hand to compile cleanly on all 3 targets (they use only Option/Result,
  I64/I32 arithmetic and casts -- no text/STR printing, no I/O), so the
  walk's native/freestanding/wasm sweep accepts and compiles all of them
  without any per-file target restriction.

Net effect: all 12 programs can live as ordinary fixtures under this
directory with zero extensions to the corpus-walk test file's allowlists,
`compile_args`, or `run_unit`. `cargo test --locked --test
b_q1_check_implies_compile` was re-run after adding these fixtures and still
passes.

## Class counts after adding these 12 fixtures (source `2-fixtures`)

Re-run with `cargo test --locked --test b_q1_check_implies_compile
check_implies_compile_for_the_whole_corpus -- --nocapture`, on this branch,
at the commit that adds this directory:

| target | accepted | rejected |
|---|---|---|
| native | 22 | 19 |
| freestanding | 17 | 24 |
| wasm | 16 | 25 |

By accepted class (program / actor-program / library-unit / test-file):

| target | program | actor-program | library-unit | test-file |
|---|---|---|---|---|
| native | 14 | 2 | 5 | 1 |
| freestanding | 9 | 2 | 5 | 1 |
| wasm | 8 | 2 | 5 | 1 |

The `library-unit` count (5) and its `rejected` contribution are unchanged
from before this PR (A28-3 F-ENTRY-001 fixed `hello_native.ldx`, which was
never counted under `2-fixtures` — it lives under `examples/`, source
`1-examples`, whose counts are unaffected: 16 accepted / 5 rejected on every
target, unchanged). The 12 new programs account for the rest of the
`2-fixtures` increase: 9 (p01, p02, p03, p07, p08, p09, p10, p11, plus one
of p04/p12's native-target success) classify `program` or `actor-program`
and `accepted`; `p05` and `p06` are the deliberate, by-design `rejected`
pair described above (no grant/stdin available in the blind walk); `p09`
contributes the one `test-file` row; `p10`/`p11` are accepted on all 3
targets, not just their named one, per the hand-verification above.
