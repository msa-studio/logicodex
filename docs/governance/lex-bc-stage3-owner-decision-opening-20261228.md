# Owner decision: LEX-BC Stage 2 accepted, Stage 3 opens with P0-4

**Decision ID:** `OD-LEX-BC-STAGE3-01`
**Date:** 2026-12-28
**Addressed to:** the card planner and reviewer, and the implementation agent (Awang)
**Base checked:** `5e210f3` (`main` after PR #277)
**Extends:** `OD-LEX-BC-RFC-APPROVAL-01` section 4, `OD-LEX-BC-CARD-01` and `OD-LEX-BC-STAGE2-01`
**Commit this file verbatim as:** `docs/governance/lex-bc-stage3-owner-decision-opening-20261228.md`, in the first commit of card 1

## Owner approval

| Item | Owner entry |
|---|---|
| Section 1: Stage 2 and its report | **ACCEPT**. Stage 2 is **CLOSED** |
| Section 2: Stage 3 opens with P0-4 | **OPEN**, by `OD-LEX-BC-RFC-APPROVAL-01` section 4, because the Stage 2 report is accepted |
| Sections 3 to 5: open findings, cards and rules | Directions prepared at the Owner's request. In force when the Owner gives this file to the agent |
| P0-5 | **NOT AUTHORIZED**. It needs its own yes after card 7 |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-28, by the drafting assistant, on the Owner's written approval of Stage 2 given at 18:01 MYT (UTC+08:00) |
| Scope of signature | Stage 2 acceptance. It does not merge any PR and does not authorize P0-5, a query slice, NCL-BC, Stage C or a release. LEX-BC is not closed |

---

## 1. Stage 2 is accepted

The evidence was checked before this decision:

| Check | Result |
|---|---|
| Technical candidate | `c462386` (PR #274). Later merges change documents, examples and tests only |
| Performance record | SHA-256 of `lex-bc-stage2-final-20261228.json` equals the value in the report |
| Five ignored tests | None is a waived LEX-BC test: three wait for crt0 (`tests/freestanding_gaps.rs`), two are maintenance commands (`update_allowed_edges`, `mod_bc_capture`) |
| MOD-01 baseline | The digest agrees with its files, and `verify` passes on the content of `5e210f3` |
| Full suite on the content of `5e210f3` | 2,110 passed, 0 failed |

`compile_generics` is 2.3% slower than `a25cafad`. That is 0.3 points above the fixed 2% limit of RFC section 8.4; it is recorded here under `OD-MOD-BC-PERF-PRACTICAL-01` and does not hold the acceptance. Card 7 measures it again.

---

## 2. What P0-4 contains

P0-4 is the whole of RFC section 4, "P0-4", not only `replace` and `swap`:

1. writing to a field or element through a chain;
2. `replace` and `swap`;
3. generic structs;
4. integer parameters, `const N: I64`;
5. array fill, `[v; N]`.

Writing through a chain is part of it: the RFC example `v.items[v.len] = x;` needs it. No separate decision is required.

---

## 3. Open findings

Each was reproduced on `5e210f3`.

| Finding | Decision |
|---|---|
| `None?` is rejected in the root file and accepted in an imported module | Card 1. Accept in both, like `Err(3)?`, which works in both today |
| Verification scripts use `target/...` when `CARGO_TARGET_DIR` points elsewhere | Card 1 |
| `s.f(8)`, `m.giv()(9)` and `gf(k)?(4)` need a local first | Card 1b. `gk()(4)` already works |
| `struct S begin f: FN(S) -> I64; end` is rejected | Card 1b |
| `LDX-0207` marks the whole statement; `sleep(true)` has no position; `spawn W(...)` shows internal text | Card 1b |
| `let a: [Option<I64>; 3] = [None, None, None];` is rejected with `LDX-0012` (new finding) | Card 6. `[None; N]` needs the same repair |
| `let x: F32 = 1.5` is rejected | No change. `1.5f32` is correct |
| `import`, `const` and `extern` need `;` | No change. The line-ending list in the RFC does not contain them. Keep it in the handbook |
| A struct must be declared before another struct uses it | No change |
| `STR` without a size | No change. Decided with P0-5 |

---

## 4. Cards

The form and rules are those of `OD-LEX-BC-CARD-01`. The agent has no line limit and decides the design. Every example is tested in the root file and in an imported module, in English and in Malay, unless the card says otherwise. Expected output is the acceptance test.

| Card | Result | Main risk |
|---|---|---|
| 1 | Activation, `None?`, build paths | low |
| 1b | Calls through a field; self reference in `FN`; messages | low |
| 2 | Writing through a chain | medium: address and bounds |
| 3 | `replace` and `swap` | **high: ownership** |
| 4 | Generic structs | **high: layout and modules** |
| 5 | Integer parameters | medium: type identity |
| 6 | Array fill | medium: Affine values |
| 7 | Two proof programs, Stage 3 interim report, P0-5 decision packet, then **STOP** | — |

The order is 1, 2, 3, 4, 5, 6, 7. Card 1b is independent and may be done at any time before card 7. The estimate is 8 PRs.

### Card 1: activation, `None?` and build paths

- **Activation:** update `docs/architecture/current-authority.md`: Stage 2 closed, Stage 3 active for P0-4 under this decision, P0-5 not authorized. Move its status notes below the title.
- **`None?`:** returns `None` at once in a function that returns `Option<_>`, in the root file and in a module. With or without a type on the `let`, the result is the same as for `Err(3)?`.
- **Build paths:** a script uses the binary that its own build made. Today these use a fixed path: `freestanding/build.sh` (`K=target/...`), `scripts/dev/verify_stdlib_stage0.sh` (`BIN=`), `scripts/dev/verify_full_integrity.sh` (`contract_cases`) and the contract target in `Makefile`. A fixed path can also test an old binary without saying so.
- **Proof:** `make integrity` passes with an empty `CARGO_TARGET_DIR` outside the repository, and also without that variable.
- **Also:** the keyword list in `extensions/vscode-logicodex/syntaxes` follows `dict/core_map.json`; `SHA256SUMS` in `LEX-DOC-DRIFT-PR276` lists `successor.json`.
- **Baseline:** none.

### Card 1b: calls, self reference and messages

| Program | Result |
|---|---|
| `s.f(8)` with `f: FN(I64) -> I64` | calls the function in the field |
| `m.giv()(9)`, `gf(k)?(4)` | work without a local |
| `s.f(8)` when `f` is not a function | one error that names the field and its type, not a module |
| `struct S begin f: FN(S) -> I64; end` | accepted; the size of `S` does not change |
| `struct S begin n: S; end` | still `LDX-0096` |
| `sleep(true)` | `LDX-0069` with its position |
| `spawn W(...)` with a wrong argument | shows the source types, not `CallableId(..)` |

- **Fixed points:** the reference is evaluated once, before the arguments. A module call that compiles today keeps its meaning. If `FN(S)` needs more than name resolution, do not widen the card: record the restriction and say so in the PR.
- **Baseline:** `check` text only.

### Card 2: writing through a chain

```text
struct P begin v: [I64; 3]; end
function bump(INOUT p: P) -> I64 begin
    p.v[1] += 5;
    return p.v[1];
end
let v: [I64; 3] = [1, 2, 3];
let p: P = P(v);
p.v[0] = 9;
```

- **Result:** `p.v[1] = 9`, `a[1].x = 9`, `m[1][0] = 9` and longer chains, for `=` and for every compound operator. `p.x.z = 9`, `a[0] = v` and `a.i = b` already work and do not change.

| Case | Result |
|---|---|
| Each form above, then read back | the new value; every neighbouring slot is unchanged |
| `m[i()][j()] = v()` | `v`, then `i`, then `j`, each once: the order of `a[i()] = v()` today |
| `m[i()][j()] += v()` | the order that `a[i()] += v()` has today; `i` and `j` run once |
| A wrong index at any level | runtime 1001, or a compile error when it is constant; nothing is written |
| Through an `INOUT` parameter | the caller sees the change |
| Through a default parameter or a constant | rejected with today's diagnostics |
| An Affine value into an element, `a[i].name = n` | accepted; `n` is moved |
| A chain that starts at a call, `f().x = 1` | rejected |

- **Starting places:** the target grammar in `src/parser/statements.rs`; the place code of card 7 of Stage 2 for reads. Read and write must use the same address calculation.
- **Baseline:** none for existing programs.

### Card 3: `replace` and `swap`

```text
struct Name begin text: STR[8]; end
let a: [Name; 2] = [Name("ab"), Name("cd")];
let old: Name = replace(a[0], Name("zz"));
print old.text;
swap(a[0], a[1]);
print a[0].text;
```

Prints `ab`, then `cd`. In Malay the names are `ganti` and `tukar`.

- **Place:** a local, a field, an element or a chain of card 2, also through `INOUT`.

| Case | Result |
|---|---|
| `T` is Copy, a struct with `STR[N]`, `Option` of that struct, an array | the old value comes out complete; the new value is complete |
| `replace(a[i()], v())` | `i`, the bounds check, then `v`: the order of the call `g(a[i()], v())` today |
| `swap(a[i()], a[j()])` | `i`, then `j`; both are checked before any byte moves |
| `swap(a[i], a[j])` with `i == j` at run time | nothing changes |
| `replace(a, h(a))` where `a` is Affine | rejected: `a` was moved |
| `replace(a[0], g(a))` where `g` changes `a` through `INOUT` | accepted, as `h(a, g(a))` is today: `g` runs first, and `replace` returns the value that is in the slot just before the exchange |
| `replace(a[0], a[1])` with an Affine element | rejected: partial move |
| Different types; a value that is not a place, such as `swap(f(), x)` | rejected; both types are shown |
| Through a default parameter or a constant | rejected with today's diagnostics |

- **Why no overlap check is needed:** a type cannot contain itself by value (`LDX-0096`), so two places of one type are the same place or do not overlap.
- **Names:** `replace`, `swap`, `ganti` and `tukar` are ordinary names today, and a user function with one of these names compiles. It keeps its meaning, as a user function named `text_len` does.
- **Rule:** at every point each slot holds one valid value. No heap and no new runtime ID.
- **Baseline:** none for existing programs.

### Card 4: generic structs

```text
struct Pair<A, B> begin
    first: A;
    second: B;
end
function flip<A, B>(p: Pair<A, B>) -> Pair<B, A> begin
    return Pair(p.second, p.first);
end
```

- **Result:** a generic struct can be declared, exported, imported, constructed, passed, returned and stored in a field, array, enum payload, `Option` and `Result`. Malay uses `BENTUK`.

| Case | Result |
|---|---|
| `let b: Box<I64> = Box(5);` and `let b = Box(5);` | the type comes from the annotation or from the value; both work |
| `Box<U8>` with an `I64` field after it | size and offsets from `LayoutEngine` |
| `Box<Name>` with owned text | `Box` is Affine; `Box<I64>` is Copy |
| `geo.Box<I64>` made in one module and used in another | the same type |
| Two modules that each declare `Box` | two different types |
| `Box<I64>` where `Box<U8>` is expected | rejected; both are shown in source form |
| Wrong number of type arguments; a type that cannot be inferred | rejected |
| `struct N<T> begin n: N<T>; end`, also through another generic | rejected, and the compiler ends |
| A field `FN(T) -> T` | works |

- **Fixed points:** `flip` above is valid only for Copy fields; for an Affine field it is rejected at the instance, and the message names the generic and its arguments (D13).
- **Baseline:** new members only.

### Card 5: integer parameters

```text
struct FixedVec<T, const N: I64> begin
    items: [T; N];
    len: I64;
end
function push<T, const N: I64>(INOUT v: FixedVec<T, N>, SINK x: T) -> Bool begin
    if v.len == N begin return false; end
    v.items[v.len] = x;
    v.len += 1;
    return true;
end
```

- **Result:** `const N: I64` (`TETAP N: I64`) on a struct and on a function, for `[T; N]` and for `STR[N]`. Inside the body `N` is an `I64` constant.

| Case | Result |
|---|---|
| `FixedVec<I64, 4>` and `FixedVec<I64, 5>` | two different types |
| `FixedVec<I64, MAX>` and `FixedVec<I64, geo.MAX>` with the value 4 | the same type as `FixedVec<I64, 4>` |
| `N` found from an argument `[I64; 6]` | 6 |
| Two arguments that give different values for `N` | rejected; both values are shown |
| Length 0, 1, the largest allowed and one above | the limits of ordinary arrays and text |
| A negative value, a `Bool`, a local variable, a type in place of `N` | rejected |
| `[T; N + 1]`, `const N: U8` | rejected, as in the RFC |

- **Baseline:** new members only.

### Card 6: array fill

```text
let a: [I64; 4] = [0; 4];
let items: [Option<T>; N] = [None; N];
```

- **Result:** `[v; N]` as the RFC describes it. `[None, None]` also takes its type from the annotation.

| Case | Result |
|---|---|
| `[f(); 3]` | `f` runs once |
| `[None; 3]` with `Option<Name>` | three separate slots; a change to one does not change another |
| An owned value, `[Name("a"); 2]` or `[Some(n); 2]` | rejected: one value cannot fill two places |
| `[0; 0]`, the largest length and one above | as ordinary arrays; `f()` in `[f(); 0]` runs once |
| A large fill | no unrolled code: the size of the IR does not grow with `N` |
| `FixedVec<STR[8], 4>` | rejected with `semantic_gate.text_array_element_unsupported` |

- **Baseline:** none for existing programs.

### Card 7: proof programs, interim report and P0-5 packet, then STOP

**Two exit workloads of RFC section 5.5 that need only P0-4:**

1. generic sort and search with a comparator, on unsigned values above 2^63 and on a user struct;
2. a fixed-capacity vector and map with owned text held in a struct: insert, find, replace, remove, full and empty.

Each is a small library module and a program that imports it, in both languages, with wrong programs that must be rejected. Expected results come from an independent model in the Rust test (RFC section 8.7). They are reference programs, not library APIs.

**Interim report, at most two pages:** cards done, defects, baseline records, and performance against `a25cafad` and `c462386` with the same inputs. The runner builds each revision that it compares, so that cold-build time is available this time.

**P0-5 packet, at most three pages. No P0-5 code.** It contains:

- the contract from the RFC: where a view may appear, how long it is valid, and what checks each index;
- three choices: **A** all of P0-5; **B** read-only views `[]T` and `STR[]`, without `UBAH`; **C** defer;
- for each choice, which of the other four exit workloads can be proved, and what happens to `STR` without a size;
- measured cost today: time and stack for passing arrays of 64, 1,024 and 16,384 bytes by value and by `INOUT`;
- the cards, risks and frozen items for A and B.

Then stop for the Owner's decision.

---

## 5. Rules for all cards

- The stop conditions of `OD-LEX-BC-RFC-APPROVAL-01` section 5 stay. No second frozen-API break, no new runtime ID, no ninth capability and no change to a memory rule.
- `semantic_gate` decides meaning, `LayoutEngine` decides size and offset. Code generation decides neither.
- Tests for cards 2 to 6 include values next to the changed slot, so that a write to a wrong address is seen.
- Cards 3 and 4 stay in draft until the reviewer has checked them.
- Every PR runs `verify`, also a documentation PR, because some `.md` files are in the corpus.
- An example here that conflicts with the RFC is reported, not worked around. The RFC gives the meaning; this file gives the order and the tests.
- Each new diagnostic has its English and Malay text; new Malay texts go to the Owner as one file.

**Not authorized:** P0-5, a text view, a query slice, documentation and governance optimization (it waits for LEX-BC closure), NCL-BC, Stage C or a release.

*End of decision.*
