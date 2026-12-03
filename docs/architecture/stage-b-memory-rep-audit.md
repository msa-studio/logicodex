# Stage B Memory Soundness and F-REP-001 Audit (PR-06)

Status: Evidence record. Not an authority document; it does not change
[`current-authority.md`](current-authority.md) or the work sequence.

Baseline: `201c125`. Plan card: PR-06 in
[`../governance/stage-b-master-decisions-and-pr-plan.md`](../governance/stage-b-master-decisions-and-pr-plan.md).
Executable evidence: `tests/m13_soundness_sweep.rs`.

## Scope

Partial move (D16), uninitialized reads, aliasing, double free, and the
F-REP-001 integer representation audit. Out of scope and unchanged: PTR/FFI,
runtime IDs 1001/1002, references, regions, concurrency (including the plan's
D14 actor/channel rejection, which this task did not take), and codegen.

## Findings

| # | Area | Probe (pre-fix) | Result before | Disposition |
|---|------|-----------------|---------------|-------------|
| 1 | D16 | `let s: STR[8] = p.name;` | accepted, `p.name` still readable | **Fixed**: `PartialMoveNotSupported` |
| 2 | D16 | `AMBIL`/`SINK` argument `p.a`, `arr[0]` | accepted, source still readable | **Fixed** |
| 3 | D16 | `p.name = q.name;`, ctor arg `Person(p.name, 1)`, `o.p.name` | accepted | **Fixed** |
| 4 | D16 | `return p.name;` / `return arr[0];` (borrowed or owned) | accepted | **Fixed** |
| 5 | Move | `[a, b]` array literal with affine locals | accepted, `a` stayed readable | **Fixed**: literal moves its elements |
| 6 | Double move | `eat2(a, a)` (two `SINK`), `Pair(a, a)`, `[a, a]` | accepted | **Fixed**: second move is `UseAfterMove` |
| 7 | Uninit | `let s: STR[8];`, `let x: I64;` | parse error | Pinned, no change |
| 8 | Uninit | `let x = x;`, use before `let`, use outside scope | `UnknownName` in HIR | Pinned, no change |
| 9 | Uninit | short constructor, short array literal | `TypeMismatch` | Pinned, no change |
| 10 | Alias | `text_append(a, a)`, `two(SINK a, INOUT a)` | `InoutAliasConflict` | Pinned, no change |
| 11 | Alias | `INOUT` of moved / maybe-moved local, move in loop | `UseAfterMove` / `MoveFromMaybeMovedValue` | Pinned, no change |
| 12 | Alias | `text_append(a, pick(a))`, reinit after move | accepted, sound (inner call borrows and returns a fresh value) | Pinned as accepted |
| 13 | Double free | `free`/`drop`/`delete`/`dealloc`/`BEBAS` | no such callable; text has one owner via moves | Pinned |

## Why uninitialized reads cannot occur

Every local requires an initializer at parse time, HIR resolves names in
declaration order, constructors require every field, and array literals must
match the declared length. There is no zero-fill, declaration-only or
partially-built aggregate form, so rows 7-9 are structural, not tracked state.

## D16 mechanism

`consume_local_source` (`src/semantic_gate.rs`) now rejects an affine `Field` or
`Index` value in every move context: `let`/assignment right-hand side,
constructor argument, array-literal element, `SINK`/`AMBIL` argument and
`return`. No per-field move state exists, which is what D16 requires. Reading
through `let`, writing a new value into a field, and copy fields stay allowed
(see `d16_allowed_forms_stay_accepted`). `consume_sequential` makes the second
move of one local inside a single construct a `UseAfterMove`.

New identity: `DiagnosticCode::PartialMoveNotSupported`; catalog id
`semantic_gate.partial_move_not_supported` (ms/en in `dict/messages.json`).

## F-REP-001 audit

Observation: `LayoutEngine` (`src/layout.rs`) gives natural sizes and
alignments (`I8/U8` 1, `I16/U16` 2, `I32/U32` 4). Codegen does not honour them.

- Locals and temporaries are `i64` allocas (`src/codegen.rs` entry-block alloca).
- Integer literals are `i64` constants.
- Struct temporaries lower every field as `i64`.
- Only `type_id_to_llvm` returns `i32` for `I32`/`U32` (parameter types), and
  narrow arithmetic results are re-narrowed by a trunc/extend wrap
  (`wrap_width_int_type`), so values stay correct while storage does not.

Evidence: `struct Mix { a: I8; b: U16; z: I64 }` has `LayoutEngine` size 16 but
codegen emits `alloca { i64, i64, i64 }` (24 bytes). Any consumer that trusts the
`LayoutEngine` size (FFI, `STR[N]` layout, foreign structs) disagrees with the
emitted IR for narrow fields.

Disposition: **defect confirmed, not fixed here.** The fix is NU-1 in PR-13
(`stage-b-numeric-decisions.md`). `f_rep_001_integer_widths_still_collapse_to_i64_in_codegen`
pins the current lowering; PR-13 must invert its IR assertion. Changing
codegen is outside PR-06 scope.

## Stop conditions

None hit. D16 needed no partial-move tracking, references, regions or a
concurrency model.
