# RFC: Stage B Generics

Status: `DECIDED_DOCS_ONLY` — written by plan card PR-02 from baseline `8c767a8`
(PR-01 merged). The decisions below are fixed by section 4.3 and D13 of
[`../governance/stage-b-master-decisions-and-pr-plan.md`](../governance/stage-b-master-decisions-and-pr-plan.md)
(owner `adyabd79` signed `ACCEPT` with no amendments on 2026-12-02; machine-readable
in [`../governance/stage-b-decisions-final.json`](../governance/stage-b-decisions-final.json)).
This document restates them and adds no new decision. Nothing here is
implemented: implementation is authorized only through plan cards PR-11 and
PR-12. Stage B / CPB-2L and MEM-B closure: NOT recorded.

Document ID: `RFC-B-GEN`. Gate: Stage B docs-only RFC gate.

## 1. Scope

This RFC contains exactly the decisions GN-1..GN-6 and D13. Any other decision
(for example traits, bounds, generic structs, capacity parameters) is outside
this RFC and goes to the future register (plan section 10, FUT-10). A change to
any decision below requires amending the plan first (PR-02 stop condition).

Current state at the baseline: no generics. `Option<I64>` and `Result<I64, I64>`
are the only generic-looking forms.

## 2. Decisions

| ID | Decision |
|---|---|
| GN-1 | Generic **enums** and **functions** only. No generic structs, traits, bounds, associated types, const generics, or capacity parameters |
| GN-2 | Syntax: `enum Option<T> begin Some(T), None end`; `function first<T>(a: T, b: T) -> T begin … end`. Type parameter names are identifiers |
| GN-3 | Type arguments are inferred from argument types only. If a parameter or return type cannot be inferred (e.g. `None`), the binding must carry a type annotation; otherwise compile error `GenericTypeNotInferred` |
| GN-4 | Monomorphization happens in HIR lowering; every instance is a concrete HIR item named deterministically; `semantic_gate` checks every instance (D13). No generic code reaches codegen |
| GN-5 | `Option<T>` and `Result<T, E>` become generic enums in `core.option` / `core.result`; existing `Option<I64>` / `Result<I64, I64>` programs keep working unchanged |
| GN-6 | Instance limit: at most 256 distinct instances per program; exceeding it is a compile error (prevents unbounded expansion) |
| D13 | `ownership_class` is computed per monomorphized instance (`Option<STR[8]>` Affine, `Option<I64>` Copy). Generic definitions carry no ownership bounds. A generic body that copies `T` is rejected at the Affine instance with a diagnostic naming the instance and the generic |

## 3. Syntax (GN-1, GN-2)

```
enum Option<T> begin Some(T), None end

function first<T>(a: T, b: T) -> T begin
    …
end
```

- Only `enum` and `function` declarations accept a type-parameter list.
- Type parameter names are identifiers. The list syntax beyond the two forms
  above (for example more than one parameter, as `Result<T, E>` needs) follows the
  same `<` identifier `,` identifier `>` shape; PR-11 must not add other
  constructs.
- A type argument is any concrete type, including an Affine one such as
  `STR[8]`. `STR[8]` here is an ordinary concrete type argument; the capacity is
  not a parameter (GN-1 excludes capacity and const generics).
- Malay aliases for any new keyword, if one is needed, are entries in
  `dict/core_map.json` and nothing else (plan section 7 rule). No new keyword is
  decided by this RFC.

## 4. Inference (GN-3)

- Type arguments come from the types of the call arguments only. There is no
  inference from expected type, return position, or later use.
- When a type parameter appears in neither the argument types nor an
  annotation (for example a bare `None`), the binding must carry a type
  annotation. Otherwise the compiler reports `GenericTypeNotInferred`.
- No default type arguments and no explicit type-argument call syntax are
  decided here; annotation on the binding is the only escape.

## 5. Ownership and affine instance semantics (D13)

- A generic definition has no ownership class and carries no ownership bounds.
  There is no `Copy`/`Affine` constraint syntax.
- `ownership_class` is computed per monomorphized instance using the D5 rule
  (Affine = storage-owning types and aggregates containing them; everything
  else Copy). Examples: `Option<STR[8]>` is Affine; `Option<I64>` is Copy.
- `semantic_gate` checks every instance as a concrete item with the existing
  affine engine (D6: Owned / Moved / MaybeMoved) and the passing modes of D7.
  Moves, `let`, `INOUT`/`UBAH` and `SINK`/`AMBIL`/`CONSUME` inside an instance
  follow the instance's computed class.
- A generic body that copies `T` (uses a `T` value more than once without a
  move) is valid at a Copy instance and rejected at an Affine instance. The
  diagnostic is `GenericAffineCopy` and names both the instance (for example
  `first<STR[8]>`) and the generic (`first`).
- The same generic can therefore succeed for `I64` and fail for `STR[8]`; this
  is by design and is the reason checking is per instance.
- D16 applies unchanged inside instances: no partial moves out of Affine
  fields or elements.
- D14 applies unchanged: Affine instances (including generic enum instances
  that are Affine) may not be sent on channels or captured by actors.

## 6. Monomorphization (GN-4)

- Performed in HIR lowering. Each distinct (generic, concrete type arguments)
  pair becomes one concrete HIR item.
- Instance names are deterministic: the same program yields the same names in
  the same order on every run. The exact spelling is chosen in PR-11 and must
  be unique per instance, stable, and free of host-dependent input (addresses,
  hash iteration order, time).
- `semantic_gate` (Meaning Authority) checks every instance. Canonical HIR and
  `semantic_gate` authority are preserved; no legacy path is reactivated.
- No generic (uninstantiated) item reaches codegen. Codegen sees only concrete
  items.
- The V2 twin (plan V2-1) must pass for instantiated programs.

## 7. Instance limit (GN-6)

- At most 256 distinct instances per program, counted across all generics.
  Identical (generic, type arguments) pairs count once.
- The 257th distinct instance is a compile error, `GenericInstanceLimit`.
- The limit prevents unbounded expansion (for example polymorphic recursion
  that grows the type argument each call).

## 8. Core `Option` and `Result` (GN-5)

- `core.option` defines `Option<T>` and `core.result` defines `Result<T, E>`
  as generic enums.
- Every existing `Option<I64>` and `Result<I64, I64>` program, library and test
  keeps working unchanged and passing. The only permitted edits to existing
  tests are SR-1 mechanical fixture changes.
- `Option<STR[8]>` is an Affine instance; `Result<I64, IoError>` becomes usable
  once `IoError` exists (PR-17).
- The existing `*_i64` helpers in `lib/core/option.ldx` are not removed by this
  RFC.

## 9. New diagnostic codes

| Code | Raised when | PR |
|---|---|---|
| `GenericTypeNotInferred` | A type parameter cannot be inferred and no annotation is present (GN-3) | PR-11 |
| `GenericInstanceLimit` | The 257th distinct instance is requested (GN-6) | PR-11 |
| `GenericAffineCopy` | A generic body copies `T` at an Affine instance (D13) | PR-11 / PR-12 |

Message text lives in `dict/messages.json` (NR-2). The codes join the D17
identity registry in PR-22 and are never renamed, reused or removed.

## 10. Tests required from PR-11 and PR-12

PR-11 (`tests/generics_core.rs`, new):

1. Generic function on `I64` and on `STR[8]`.
2. Generic enum construction and `match`.
3. Inference failure (for example bare `None`) → `GenericTypeNotInferred`;
   the same binding with an annotation compiles.
4. 257th distinct instance → `GenericInstanceLimit`; 256 instances compile.
5. Generic body copying `T` at an Affine instance → `GenericAffineCopy` naming
   instance and generic; the same generic at an `I64` instance passes.
6. Deterministic instance names (two compilations produce identical names and
   order).
7. V2 twin passes.
8. Rejections: generic struct, trait, bound, and capacity parameter are
   syntax or semantic errors (GN-1).

PR-12 (`tests/generic_option_result.rs`, new):

1. All existing `Option<I64>` / `Result<I64, I64>` tests unchanged and passing
   (`tests/stdlib_core_result_option.rs` only with SR-1 mechanical edits).
2. `Option<STR[8]>` is Affine (move and use-after-move rejection); `Option<I64>`
   is Copy.
3. `Result<I64, IoError>` usable once `IoError` is available.
4. D13 instance-ownership tests: Copy vs Affine instance of the same generic
   enum; `ownership_class` per instance.

## 11. Stop conditions

An implementing agent stops and reports through the PR body when:

- traits, bounds, generic structs, associated types, const generics or
  capacity parameters turn out to be needed (PR-11 stop);
- any decision different from GN-1..GN-6 or D13 is needed (amend the plan
  first, PR-02 stop);
- an existing `Option<I64>` / `Result<I64, I64>` program would change
  behavior;
- generic code would have to reach codegen;
- a change outside the PR-11 / PR-12 file lists is required, or a `src/` or
  `tests/` change is attempted from this docs-only PR.

## 12. Explicit non-goals

- Traits, bounds, associated types, user-defined Copy/Affine (FUT-10).
- Generic structs.
- Const generics and capacity parameters (generic text wrappers; FUT-05).
- Ownership bounds on generic definitions.
- Inference beyond argument types; default type arguments.
- Regions (D9), references, borrowed views.
- Runtime generics, dynamic dispatch, or generic code in codegen.
- Any source, test, dictionary, research or workflow change in PR-02.
- Closing MEM-B, Stage B or CPB-2L; release or publication.

## 13. Traceability

| Item | Source |
|---|---|
| GN-1..GN-6 | Plan section 4.3; `stage-b-decisions-final.json` |
| D13 | Plan section 3.2; `stage-b-decisions-final.json` |
| D5, D6, D7, D14, D16 | Plan sections 3.1 and 3.2 |
| Implementation | PR-11 (GN-1..GN-4, GN-6), PR-12 (GN-5, D13 tests) |
| Risk | Plan section 11: generics interact badly with Affine |

## 14. Amendments A12-1 and A12-2 (PR-12)

Source: [`../governance/stage-b-pr12-amendment-a12-1.md`](../governance/stage-b-pr12-amendment-a12-1.md)
and [`../governance/stage-b-amendments-a12-2-a13-1.md`](../governance/stage-b-amendments-a12-2-a13-1.md)
(owner decisions). Implemented by PR-12; Stage B / CPB-2L and MEM-B closure are
not recorded.

- **A12-1.1 built-in generic enums.** The compiler registers `Option<T>`
  (`Some`, `None`) and `Result<T, E>` (`Ok`, `Err`) in the monomorphizer before
  user items; users cannot redeclare them (`DuplicateDefinition`). `Option<I64>`
  and `Result<I64, I64>` keep the transitional scalar ABI unchanged; every other
  instantiation lowers as a PR-11 generic enum instance (tag plus payload
  struct). A generic instance never coerces to or from `I64`. `None` needs an
  expected type (`GenericTypeNotInferred`).
- **A12-1.2 `match` consumes an Affine scrutinee.** The scrutinee is moved by the
  match; a payload binding takes ownership (not a partial move). `match` on a
  `let` or `UBAH` Affine parameter is `MoveOutOfBorrowedParam`.
- **A12-2.2 inline owned text in aggregates.** `STR[N]` inside a struct or enum
  instance is stored inline as `{ i32 len, [N x i8] }`, matching `LayoutEngine`.
  Construction, field write and return copies use the explicit byte loop (no
  `llvm.memcpy`, no allocator). Plain locals keep the "text value = storage
  address" model; text array elements stay rejected (FUT-29).
- **A12-2.3 reserved match temporaries.** Generated `match` temporaries are named
  `__ldx_match_<n>`. `semantic_gate` reads one payload extraction from such a
  temporary as the whole-value move; HIR locals carry no names, so the marker is
  the generated payload field `__ldx_match_v#<i>` (the `#` cannot be spelled in
  source). User locals, parameters and match bindings named `__ldx_*` are
  rejected with the existing reserved-prefix diagnostic.
- **A12-2.4 `>>` split.** In generic type-argument position (`Option<Option<I64>>`)
  a `>>` token closes two levels. Expressions are unchanged: `a >> 1` stays a shift.
- **A12-2.5 `IoError`.** A non-generic built-in enum matched like a user enum
  (i64 tag). Payload-less `Enum::Variant` match arms of plain enums lower to a
  tag comparison; previously such an arm was dropped without a diagnostic.
