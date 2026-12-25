# RFC: LEX-BC — Language Expressiveness

Status: **APPROVED, STAGED — Stage 1 only.** RFC approval: `OD-LEX-BC-RFC-APPROVAL-01` (2026-12-23). Stage 1 is authorized only after PR #236 merges and the performance base is merged; Stages 2 and 3, P0-5, and all LEX-BC implementation beyond Stage 1 remain NOT AUTHORIZED.
Base: `main` at `82c64bc8b900b621b12cee5b0144d3bc77f1583b` (LEX-HF-7, PR #237), hosted Linux x86_64.
Authority: `OD-LEX-BC-01`, `OD-LEX-BC-02`, `OD-LEX-00-01` (wins where records differ),
`OD-LEX-BC-03`, `OD-LEX-HF5-STORAGE-01`, `OD-LEX-HF5-CHECK-01`, `OD-LEX-HF7-01`.
Owner review: [`OD-LEX-BC-RFC-R1`](../governance/lex-bc-rfc-owner-review-01-20261223.md) (changes requested; this revision answers it).
Inventory: [`lex-00-report-20261222.md`](../governance/lex-00-report-20261222.md).

Forms marked **illustrative** do not compile today. Forms marked **compiles** were
built with a debug compiler on the base commit.

## 1. Motivation and principle

> **Write like pseudocode. Compile with engineering precision.**

A person should write a small program the way they would explain it, and the
compiler should still give it one exact meaning. This restores Progressive
Disclosure (`SPECIFICATION.md` section 1.2). Today libraries cannot export
types, constants or generic functions, cannot carry data in enum variants,
cannot accept an array or text of any capacity, and cannot take a comparator.

Rules that bind every capability (`OD-LEX-BC-03` section 4):

1. **One language.** Ordinary and advanced code use the same grammar, compiler
   and meaning. There is no beginner mode.
2. **Shorter code never hides** a copy, an allocation, a mutation, a failure or
   a repeated evaluation.
3. Every new form expands to an existing canonical meaning, or this RFC states
   the new meaning in full.
4. Malay reserved words stay uppercase. A new spelling needs an owner-approved
   glossary entry. Synonyms are added only when an existing program or document
   uses them, or the owner asks.
5. A diagnostic uses the user's own words, says what was expected and points to
   the right line (precision: section 6.5). For an unknown word at the start of a
   statement it suggests the nearest reserved word when the match is clear.

Progressive disclosure: function signatures keep types (a signature is a
contract), local types stay inferred, and there is no general type inference.
`const`, generics, views, modes and function references are needed only by
programs that use them.

## 2. Architecture alignment

- [x] **Static topology:** no new shard, gate or capability; all instances,
  layouts and call targets except function references are known at compile time,
  and every function reference names a top-level function.
- [x] **Explicit ownership:** no reference types; views are parameter-only;
  partial moves stay rejected.
- [x] **Shard isolation:** views and function references cannot be sent on a
  channel or captured by an actor.
- [x] **Deterministic behaviour:** one monomorphization with deterministic
  names; evaluation order is written down.

Unchanged invariants: canonical path source → AST → HIR → `semantic_gate` →
LLVM; `semantic_gate` is the sole Meaning Authority; `LayoutEngine` owns layout;
`semantic.rs::Analyzer` stays `LegacyReferenceOnly`; LLVM is the only backend.

Security: no new `unsafe` source construct, FFI surface, taint or backpressure
change. New risk is memory safety of views, union payloads and indirect calls;
each has negative tests in section 9.

## 3. Scope: exactly eight capabilities

The P0 set is these eight and no other. A ninth enters only if one leaves, by
owner decision.

| # | Capability | Contents (`OD-LEX-00-01` section 4, `OD-LEX-BC-03` section 6) |
|---|---|---|
| P0-1 | Integrity completion | DF-9, DF-7 |
| P0-2 | Module completeness and `const` | exported types, constants, generic functions; one monomorphization (FUT-27) |
| P0-3 | Tagged data | multi-field variants, `LayoutEngine` tagged union, exhaustive `match`, `?`, DF-4, DF-6 |
| P0-4 | Generic structs and element places | integer parameters, element places (FUT-07), `replace`, `swap` |
| P0-5 | Parameter-only views | arrays and text |
| P0-6 | Function references | no capture; modes are part of the type |
| P0-7 | Small surface set | `else if`, compound assignment, `for i in a..b`, literals, postfix index chains, line endings |
| P0-8 | One dictionary and Malay spellings | contextual keywords, `LET` description |

Assessment blocks use the seven questions of `OD-LEX-BC-03` section 5. There is
no score and no threshold.

**Evaluation order (all capabilities).** S-6 stands: operands, call arguments,
constructors and array literals run left to right; in `xs[i] = v`, `v` runs
before `i`; a matched expression runs once, before its arms.

## 4. Capabilities

### P0-1 — Integrity completion

**Syntax and AST.** No new source form and no new AST node.

**Meaning.** `Option<I64>` and `Result<I64, I64>` use the generic tagged
representation that exists today for types such as `Option<U64>`, so the payload
keeps all 64 bits. Neither converts to or from `I64`, implicitly or with `as`.
The scalar forms `(payload << 1) | tag` are removed. FUT-26 is closed by this.

**Layout and order.** Today's representation is a struct with an `I64` tag and
one field per payload variant, stored inline (`OD-LEX-HF7-01`). P0-3 replaces it
with a tag plus the largest payload, so it changes again: `Result<I64, I64>`
goes from 24 to 16 bytes. `Option<I64>` stays 16 bytes, but its IR may still
change with the new field access. With DF-9 before P0-3 (the signed order, and
the proposed order of section 8.2) these records change twice:

| Record | Lane | Because of |
|---|---|---|
| `stage_b_integration/p01_option_result_numeric_f64` | `ir` native | `Result<I64, I64>`, `Option<I64>` |
| `stage_b_integration/p11_wasm_result_generics` | `ir` native, wasm | `Result<I64, I64>` |
| `stage_b_integration/p10_freestanding_option_numeric` | `ir` freestanding, native | `Option<I64>`, only if single-payload IR changes |
| `tests/generic_option_result.rs` representation pins | test | both types |

**Accepted cost.** Section 8.2 keeps DF-9 before P0-3, so the 63-bit truncation
is closed early and does not wait for the union layout. Each record above changes
once in the DF-9 card and again in P0-3, and each card declares it. Moving DF-9
after P0-3 would avoid the second change but leave the defect open longer; it is
not proposed.

Diagnostics (DF-7) must not show internal names (`StructLayoutId(0)`,
`Primitive(F64)`, `__ldx_mod_…`), debug dumps or a `0:0` position. A raw line
break is never printed as the found token.

**Malay/English twin.** Every new or changed message has both catalog entries.
**Failures.** `TypeMismatch` for any `Option`/`Result` ↔ `I64` use.
**Stays rejected.** Every conversion above.
**Order (section 8.2).** DF-9 lands after P0-2, because imported modules do not
take part in monomorphization today, and before P0-3, on today's representation.
DF-7 lands after DF-9, beside P0-7 and P0-8; until then the DF-9 `TypeMismatch`
text can still show internal type names.

| Question | Answer |
|---|---|
| Readability | `Some(n)` returns `n`; errors name the user's types. |
| Ceremony | None added. |
| Progressive complexity | Nothing new to learn. |
| Composability | `Option<I64>` behaves like every other `Option<T>`. |
| Diagnostic clarity | The main purpose of DF-7. |
| Semantic transparency | Removes silent truncation and silent conversion. |
| Cost and impact | ABI change for two types; programs that relied on the conversion break (section 7). |

### P0-2 — Module completeness and `const`

**Syntax** (illustrative):

```text
public struct Point begin x: I64; y: I64; end
public enum Colour begin Red; Green; end
public const MAX_PATH: I64 = 4096;
public function max<T>(a: T, b: T) -> T begin ... end
let p: geometry.Point = geometry.Point(1, 2);
```

**Twin.** `public` = `AWAM` (already in the lexicon), `const` = `TETAP` (proposal).

**AST.** `Stmt::Const { name, ty, value, is_public, span }` (additive).
`is_public` on `StructDecl`, `EnumDecl`, `GenericEnumDecl` and `GenericFunction`
(LEX-D8). Qualified names, all additive variants with a separate `module` field
holding the full dotted path (`OD-LEX-BC-P02-01` section 3):
`Type::Qualified { module, name }`,
`Type::QualifiedGeneric { module, name, args }`,
`MatchPattern::QualifiedVariant { module, enum_name, variant, bindings }` and
`Expr::QualifiedEnumConstruct`, also for a variant without payload. No dotted
name is stored in an existing `name` or `enum_name` field, and existing variants
gain no fields. Type identity is the defining module plus the name. Qualified
calls and constructors reuse `Expr::QualifiedCall`. HIR: `ItemAst::Const`
(additive).

**Typing and ownership.** A type keeps one identity across the module graph.
Monomorphization runs once over the graph; an instance's name depends only on
its defining module and type arguments. Ownership class is computed per instance
(D13). A constant has an explicit type and a **bounded constant expression**:
literals, other constants, unary minus, `+ - * / %` on integers. It is
evaluated by one evaluator in `hir`. `semantic_gate` checks every constant and
reports its errors. Lowering reports an error only when the value is needed as
an array length; overflow, division by zero and cycles are compile errors. A
constant is immutable and may be used wherever a literal of its type may,
including array lengths and integer generic arguments.

**Failures.** Private access, unknown export, duplicate name, constant cycle.
**Stays rejected.** Function calls in constants, mutable globals, `use` inside a
function body, re-export (`public use`), actors and `service` exports.

| Question | Answer |
|---|---|
| Readability | `geometry.Point` and `MAX_PATH` replace copied declarations and magic numbers. |
| Ceremony | One word, `public`, per export. |
| Progressive complexity | Single-file programs are unaffected. |
| Composability | Prerequisite for typed library APIs. |
| Diagnostic clarity | Names the module and the private item. |
| Semantic transparency | Constants are compile-time; instances are deterministic. |
| Cost and impact | Largest change to lowering order; compile time grows with instances. |

### P0-3 — Tagged data

**Syntax** (illustrative):

```text
enum Parse begin
    Ok_(I64);
    BadByte(U8, I64);
    Empty;
end

match parse(line) begin
    Parse::Ok_(n) => begin print n; end,
    Parse::BadByte(b, at) => begin print at; end,
    Parse::Empty => begin print 0; end
end

let n: I64 = read_count(line)?;
```

**Twin.** `enum` = `PILIHAN` (exists), `match` = `PADAN` (proposal); `?` is a
symbol and is identical in both.

**AST.** LEX-D8 changes `EnumDecl.variants` to
`Vec<GenericVariant>`, `GenericVariant.payload` to `Vec<Type>`, and
`MatchPattern::Variant.binding` to `bindings: Vec<String>`. `?` is
`Expr::Try { value, span }` (additive). HIR already has
`EnumPayloadAst::Tuple(Vec<TypeAst>)`; tag test and payload read are additive
HIR nodes, not a second representation.

**Layout.** `LayoutEngine` gives a tag plus the largest payload, with the
alignment of the most aligned member (LEX-D6). Codegen computes no offset of its
own. Payloads are stored inline, as LEX-HF-7 stores struct fields, enum payloads
and array elements: every place owns its bytes, and a copy or move copies them.
The HF-7 copy walks struct fields, so P0-3 must define the copy of a union: the
tag, then the active payload only.

**HIR pre-pass sizes.** `src/hir/lowering/module.rs` records every user-struct
field as 8 bytes and the total as fields × 8. Inline storage makes these wrong.
P0-3 corrects them from `LayoutEngine`; until then no size or limit may use them
(`OD-LEX-HF7-01` section 4).

**Typing and ownership.** Payloads may be any sized type, including user structs
and enums (DF-4), except views and the enclosing type itself. An enum is Affine
if any payload is Affine (D5, per instance). Only the active payload is
initialized, copied or counted as moved. Moving and borrowing of a matched value
keep the current Stage B rules; non-consuming match stays FUT-28.

**Where `match` is checked.** Today `src/hir/lowering/matching.rs` rewrites
`match` into an `if` chain before the gate, so `semantic_gate` never sees the
arms. P0-3 adds `StmtAst::Match` and its HIR node `HirStmt::Match` (additive;
each arm keeps its pattern, body and span) for the existing `ast::Stmt::Match`.
Lowering keeps the node. `semantic_gate` checks the matched value, missing,
repeated and unreachable arms, and ownership per arm, on that node. The branch
form is produced only after the gate passes, from the validated node, so no
meaning is decided in lowering. LEX-HF-5 behaviour (value evaluated once, place
kept, arm scopes) is unchanged. `hir` records of programs with `match` change;
`ir` may change and is listed; a changed `run` record is a stop.

**Exhaustiveness (DF-6, `OD-LEX-00-01` section 3.3).** Plain and generic enums,
`Option`, `Result`: every variant, or `_`. Integers, `Bool`, text: `_` is
required. An arm after `_`, or a repeated arm, is a compile error. The
diagnostic names the missing cases.

**Every matched value is checked**, including when the only arm is `_`
(`OD-LEX-HF5-CHECK-01` section 3). **Known current limit:** on the base,
`match zz begin _ => ... end` with `zz` undefined still compiles and runs.
P0-3 must reject it.

**`?`.** `e?` applies to `Result<T, E>` in a function returning `Result<_, E>`,
and to `Option<T>` in a function returning `Option<_>`. It evaluates `e` once
and either yields the payload or returns `Err(e)`/`None` immediately. The error
types must be identical; there is no conversion.

**Defined failures.** All are compile-time. No new runtime ID.
**Stays rejected.** Nested patterns, guards, `match` as an expression, named
variant fields, recursive enums, `true`/`false` patterns, `?` elsewhere.

| Question | Answer |
|---|---|
| Readability | A variant says what it carries; `?` keeps the success path straight. |
| Ceremony | No tag constants or parallel fields. |
| Progressive complexity | Payload-free enums are written as today. |
| Composability | Works with generics, modules and library errors. |
| Diagnostic clarity | Missing cases are listed by name. |
| Semantic transparency | `?` is the only early return it adds and is visible. |
| Cost and impact | New layout; tag test per arm; some accepted programs become errors (section 7). |

### P0-4 — Generic structs, integer parameters, element places

**Syntax** (illustrative):

```text
struct FixedVec<T, const N: I64> begin
    items: [T; N];
    len: I64;
end

v.items[v.len] = x;
let old: T = replace(v.items[i], x);
swap(v.items[i], v.items[j]);
```

**Twin.** `struct` = `BENTUK`; `const` = `TETAP`; `replace` = `ganti`, `swap` =
`tukar` (proposals, dictionary identifiers).

**AST.** `Stmt::GenericStructDecl { name, params, fields, is_public, span }`
(additive). `GenericFunction.type_params` and `GenericEnumDecl.type_params`
become `Vec<GenericParam>` (LEX-D8). Symbolic lengths are the additive
`Type::ArrayParam` and `Type::OwnedTextParam`; an integer argument is the
additive `Type::ConstArg`. Element places use the existing
`Stmt::Assign { target: Expr, .. }`. `replace` and `swap` are intrinsic calls,
not new nodes.

**Typing and ownership.** Integer arguments are bounded constant expressions;
array and text limits are checked per instance. An element or field place may be
assigned. `replace(place, v)` stores `v` and returns the old value;
`swap(a, b)` exchanges two places of one type. Both keep every slot initialized,
so partial moves stay rejected (D16). Each index runs once, left to right.
`swap` of one place with itself does nothing.

**Array fill `[v; N]`** (`OD-LEX-BC-RFC-R1` section 3). Today every element must
be written and `[0; 4]` is rejected, so no `FixedVec<T, N>` can be created for
any `N`. Illustrative:

```text
let items: [Option<T>; N] = [None; N]
```

- `N` is a bounded constant expression or an integer parameter, within the
  existing array-length limits.
- `v` is evaluated once, then copied into each element.
- `v` must be Copy, or the literal `None`, whose type comes from the expected
  type. Any other Affine value is a compile error, because one owned value
  cannot fill two places.
- The syntax is the same in Malay and English. AST: additive
  `Expr::ArrayFill { value, len, span }`; HIR: an additive node. No new runtime
  ID.
- As with today's array literal, it initializes a typed local; bind it first,
  then pass it to a constructor.

A container of an Affine `T` therefore stores `Option<T>`, or is given a full
array by its caller.

**Element storage.** Elements are stored inline (LEX-HF-7). An element place is
the slot itself; `replace` and `swap` copy bytes through a temporary.

**Containers of text.** An array of `STR[N]` is rejected (FUT-29, deferred P1),
so `FixedVec<STR[8], N>` cannot be instantiated. The diagnostic is
`UnsupportedConstruct`, key `semantic_gate.text_array_element_unsupported`:
"Arrays of owned text (STR[N]) are not supported in Stage B". Hold the text in a
struct (`struct Name begin text: STR[8]; end`); arrays of that struct work today.

**Failures.** Index out of range: existing runtime ID 1001 or compile error.
**Stays rejected.** Traits and bounds, specialization, default parameters,
non-integer const parameters, arithmetic on parameters inside a type, `INOUT`
on a field or element other than through these intrinsics, partial moves,
recursive structs.

| Question | Answer |
|---|---|
| Readability | One container for every `T` and `N`. |
| Ceremony | Parameters are written once, at the declaration. |
| Progressive complexity | Only container authors see `const N`. |
| Composability | With P0-2 a library can export it. |
| Diagnostic clarity | An instance error names the generic and the arguments (D13). |
| Semantic transparency | `replace` and `swap` are named operations; no hidden move. |
| Cost and impact | Code size grows with instances; no heap. |

### P0-5 — Parameter-only views

**Syntax** (illustrative):

```text
function sum(xs: []I64) -> I64 begin ... end
function clear(UBAH xs: []U8) -> I64 begin ... end
function count_slash(t: STR[]) -> I64 begin ... end

sum(samples);          // whole array
sum(samples[0..n]);    // checked half-open sub-range
```

**Twin.** `STR[]` = `TEKS[]`; brackets and ranges are identical.

**AST.** `Type::Slice { element }` (exists, rejected today) and the additive
`Type::TextView`. A sub-range is the existing `Expr::Index` with an additive
`Expr::Range { start, end }` as the index.

**Meaning.** A view is a parameter convention over caller storage: an address
and a length. It copies and allocates nothing. `array_len` and `text_len` give
the run-time length. A read view (`let` mode) cannot be written. `UBAH` grants
exclusive write access for the call; a `UBAH STR[]` destination keeps the
caller's capacity, and overflow is runtime ID 1002. A view may be passed on to
another view parameter.

**Elements through a view.** Elements are stored inline, so a view is the address
of the first element and a length. Reading a Copy element copies it. An Affine
element follows the Stage B rule: its fields are read in place, and taking it by
value is rejected (`PartialMoveNotSupported`). `replace` and `swap` work through
a `UBAH` view only; through a read view they are compile errors.

**Cannot** be stored in a local, field, element or payload; returned; sent or
captured; used as a generic argument; or declared by an `extern` function.

**Aliasing.** A `UBAH` view argument may not overlap another argument of the
same call, judged by root local (`InoutAliasConflict`).

**Defined failures.** `0 <= start <= end <= length`, else runtime ID 1001 for
arrays and 1003 for text, plus 1004 for a text bound inside a scalar value;
a constant violation is a compile error. Every index through a view is checked.

| Question | Answer |
|---|---|
| Readability | One `count_slash` for every capacity. |
| Ceremony | `[]T` or `STR[]` at the parameter only. |
| Progressive complexity | Fixed-size parameters still work unchanged. |
| Composability | Basis for decoders, scanners and `std.path`-style APIs. |
| Diagnostic clarity | Each forbidden position has its own message. |
| Semantic transparency | No copy; mutation needs `UBAH`. |
| Cost and impact | Pointer plus length; run-time bounds checks. |

#### D7 / D12 / AR-1 amendment text (takes effect only on RFC approval)

> **D7, added:** A parameter may have view type `[]T` or `STR[]`, in `let` or
> `INOUT`/`UBAH` mode. A view is a parameter convention, not a type of values:
> it cannot be stored, returned, captured, sent or used as a type argument. No
> reference type and no lifetime is introduced.
>
> **D12, "no borrowed views" becomes:** no borrowed view *values*. A
> parameter-only view under D7 may observe, or under `UBAH` modify, caller
> storage for the duration of one call. Results are still written into
> `UBAH` destinations; overflow and range failures keep IDs 1002, 1003 and 1004.
>
> **AR-1, "No slice type in Stage B" becomes, for LEX-BC onward:** fixed arrays
> pass by `let` or `UBAH` as before, and may also bind to a `[]T` view parameter.
> Stage B behaviour and records are not changed.

### P0-6 — Function references without capture

**Syntax** (illustrative):

```text
function sort<T, const N: I64>(UBAH a: [T; N], less: FN(T, T) -> Bool) -> I64 begin ... end

sort(scores, by_score);
let op: FN(UBAH Counter) -> I64 = tick;
```

**Twin.** `FN` = `FUNGSI`; modes as `UBAH`/`AMBIL`.

**AST.** `Type::FunctionRef { params: Vec<(ParamMode, Type)>, return_type }`
(additive). A name in value position stays `Expr::Variable`; a call through it
stays `Expr::Call`. HIR: additive `ExprAst::FunctionRef`.

**Typing.** Parameter types, modes and return type are all part of the type and
must match exactly. A reference names a top-level or module function; a generic
function needs every argument fixed by the expected type. The value is Copy,
always initialized, never null, and may be a parameter, local, field, element or
return value.

**Failures.** Compile errors only; an indirect call checks arguments exactly like
a direct one.
**Stays rejected.** Capture, closures, methods as values, `extern C` references
and callbacks, comparison and printing, sending on a channel.

| Question | Answer |
|---|---|
| Readability | `sort(scores, by_score)` says what it does. |
| Ceremony | One type annotation on the receiving side. |
| Progressive complexity | Invisible until used. |
| Composability | Comparators and dispatch tables without traits. |
| Diagnostic clarity | Shows both signatures with modes. |
| Semantic transparency | No hidden environment. |
| Cost and impact | Indirect call; less inlining. |

### P0-7 — Small surface set

| Form | Meaning and canonical AST | Malay twin |
|---|---|---|
| `else if c begin ... end` | `Stmt::If` whose `else_branch` is one `Stmt::If`; one closing `end` per chain link | `MELAINKAN JIKA` |
| `+= -= *= /= %= &= \|= ^= <<= >>=` | additive `Stmt::CompoundAssign { target, op, value, span, target_span, value_span }` | symbols |
| `for i in a..b begin ... end` | existing `Stmt::For { variable, iterable }` with `Expr::Range` | `UNTUK i DALAM a..b` |
| `'a'`, `0x1F`, `1_000` | `Expr::TypedInteger` / `Expr::Integer`; lexer only | literals |
| `a.b[i].c`, `f(x)[0]`, `m[i][j]` | existing `Index` and `FieldAccess` over any base | symbols |
| line ending ends a statement | parser rule only | both |

- **Compound assignment.** The value runs first, then each target index once,
  left to right, then read, operate, store. Operators keep S-2 to S-4.
- **`for`.** Both bounds are one integer type and run once, left to right,
  before the first turn. The range is half-open, `i` is read-only, `continue`
  advances, and `a >= b` runs nothing. No overflow is possible.
- **Literals.** A character literal is one ASCII byte of type `U8`; anything
  else is a compile error. Range rules are the existing ones.

**Line endings (`OD-LEX-BC-03` section 6, owner-accepted).**

- A line ending may end a `let`, assignment (including compound), call, `print`,
  `return`, `break` or `continue`, in either language.
- `;` stays valid everywhere. Existing programs do not change.
- The word that closes a block (`end`, `TAMAT` or `}`) also ends the statement
  before it, so `begin digits += 1 end` is valid. `PAPAR 1 TAMAT` compiles
  today; `print 1 end` does not.
- Hardware, raw-address and other critical blocks still require `;`.
- A line that ends inside `(` or `[` continues on the next line.
- Outside brackets a statement never continues: `x = a` followed by a line
  `- b` is not joined, and a line ending after an operator is an error.

The dictionary's `beginner_statement_policy` text and the test
`keeps_expert_let_semicolon_mandatory` change in the same card, together with
the now-unused allow-list entry for `src/parser/cursor.rs`. The card lists every
changed baseline record (`lib/core/memori.ldx` is known to fail at a later
position). A changed `ir` or `run` record is a stop.

**Stays rejected.** `++`/`--`, assignment as an expression, inclusive or stepped
ranges, `for x in view`, `if` as an expression, string or non-ASCII character
literals as integers.

| Question | Answer |
|---|---|
| Readability | `n += 1`, `'/'` and `for` replace `n = n + 1`, `47` and manual counters. |
| Ceremony | Fewer `;` and nested blocks. |
| Progressive complexity | The first forms a beginner reaches for. |
| Composability | Works with views and chains. |
| Diagnostic clarity | A split statement is reported at the split. |
| Semantic transparency | Targets and bounds run once, stated above. |
| Cost and impact | Parser and lexer; no run-time cost. |

### P0-8 — One dictionary and Malay spellings

**Syntax and AST.** No new node. `dict/core_map.json` becomes the only spelling
source; the built-in list in `src/lexer/lexicon.rs` is derived from it or
removed. Words with no grammatical role at a position (`read`, `buffer`, `c`,
`result`) are usable as names there; structural words stay reserved.

**Also.** Correct the `LET` description: bindings are reassignable, `MUT` stays
reserved, immutable names are `const`. Make `examples/poc/01-calculator/calc_malay.ldx`
and `calc_expert.ldx` compile, or mark them historical.

**Twin test.** For every form, the English and Malay programs give identical
canonical HIR (V2 identity gate).
**Stays rejected.** Other grammars, lower-case Malay reserved words as new
policy, mixed-meaning synonyms. Spellings that compile today keep compiling.

| Question | Answer |
|---|---|
| Readability | A Malay program can be Malay throughout. |
| Ceremony | None. |
| Progressive complexity | Fewer surprising reserved words. |
| Composability | One list for compiler, docs and tools. |
| Diagnostic clarity | Enables nearest-word suggestions. |
| Semantic transparency | Spelling ends at the token; meaning is shared. |
| Cost and impact | Dictionary and lexer; names must settle before libraries publish them. |

### 4.1 Malay glossary proposal (separate owner approval)

| English | Proposed Malay | Note |
|---|---|---|
| `match` | `PADAN` | already in `SPECIFICATION.md` and guide ch05; not in the dictionary |
| `for` | `UNTUK` | same |
| `in` | `DALAM` | the docs write `DARI` / `HINGGA`; owner picks, recommendation `DALAM` |
| `const` | `TETAP` | new |
| `public` | `AWAM` | exists in the lexicon; move to the dictionary |
| `else` | `SEBALIKNYA` (synonym of `MELAINKAN`) | used by `calc_malay.ldx` |
| `return` | `KEMBALIKAN` | named in `OD-LEX-BC-03` section 3; no repository program uses it; recommendation: do not add, `PULANG` is enough |
| `Some` / `None` | `ADA` / `TIADA` | new |
| `Ok` / `Err` | `JADI` / `RALAT` | new |
| `replace` / `swap` | `ganti` / `tukar` | new, identifier aliases |

Nothing in this table is approved by approving the RFC.

## 5. Paired exit-workload examples

### 5.1 Status function — ordinary code

**Compiles** on the base and prints `Lulus`, in both languages:

```text
FUNGSI tentukan_status(markah: I64) -> STR[16] MULA
    JIKA markah >= 80 MULA
        PULANG "Cemerlang"
    TAMAT
    JIKA markah >= 50 MULA
        PULANG "Lulus"
    TAMAT
    PULANG "Gagal"
TAMAT
```

```text
function status(mark: I64) -> STR[16] begin
    if mark >= 80 begin
        return "Cemerlang";
    end
    if mark >= 50 begin
        return "Lulus";
    end
    return "Gagal";
end
```

**Illustrative** (P0-7):

```text
function status(mark: I64) -> STR[16] begin
    if mark >= 80 begin
        return "Cemerlang"
    end else if mark >= 50 begin
        return "Lulus"
    end
    return "Gagal"
end
```

Simpler: one decision chain; English needs no `;`. Explicit: the parameter type
and result capacity, because they are the function's contract.

### 5.2 Token classifier — `match`, literals, `for`, compound assignment

**Compiles** (prints `3`):

```text
function classify(b: I64) -> I64 begin
    match b begin
        32 => begin return 0; end,
        43 => begin return 2; end,
        47 => begin return 2; end,
        _ => begin
            if b >= 48 && b <= 57 begin
                return 1;
            end
            return 3;
        end
    end
end

// in main
let i: I64 = 0;
while i < text_len(line) begin
    if classify(text_byte_at(line, i) as I64) == 1 begin
        digits = digits + 1;
    end
    i = i + 1;
end
```

**Illustrative** (P0-3, P0-5, P0-7):

```text
enum Kind begin Space; Digit; Operator; Other; end

function classify(b: U8) -> Kind begin
    match b begin
        ' ' => begin return Kind::Space end,
        '+' => begin return Kind::Operator end,
        '/' => begin return Kind::Operator end,
        _ => begin
            if b >= '0' && b <= '9' begin return Kind::Digit end
            return Kind::Other
        end
    end
end

function count_digits(line: STR[]) -> I64 begin
    let digits: I64 = 0
    for i in 0..text_len(line) begin
        match classify(text_byte_at(line, i)) begin
            Kind::Digit => begin digits += 1 end,
            _ => begin end
        end
    end
    return digits
end
```

Simpler: characters instead of byte numbers, no manual index, named kinds.
Explicit: `_` for an integer match, the enum's cases, the loop bounds.

### 5.3 Generic sort with a comparator — generics and function references

**Compiles** (prints `1`, `4`) for one length and the built-in `>` only:

```text
function sort4<T>(UBAH a: [T; 4]) -> I64 begin
    let i: I64 = 0;
    while i < 4 begin
        let j: I64 = 0;
        while j < 3 - i begin
            if a[j] > a[j + 1] begin
                let t: T = a[j];
                a[j] = a[j + 1];
                a[j + 1] = t;
            end
            j = j + 1;
        end
        i = i + 1;
    end
    return 0;
end
```

**Missing:** integer parameter `N` (P0-4), a comparator value (P0-6). A struct
element cannot be compared with `>`.

**Illustrative:**

```text
function sort<T, const N: I64>(UBAH a: [T; N], less: FN(T, T) -> Bool) -> I64 begin
    for i in 0..N begin
        for j in 0..N - 1 - i begin
            if less(a[j + 1], a[j]) begin
                swap(a[j], a[j + 1])
            end
        end
    end
    return 0
end

let r: I64 = sort(scores, by_score)
```

Simpler: one function for every length and element type. Explicit: `UBAH` for
mutation, the comparator, `swap` instead of a hidden move.

### 5.4 Binary record decoder — views, typed errors, exact widths

**Compiles** (prints `258`) for exactly four bytes and integer error codes:

```text
function decode(bytes: [U8; 4]) -> Result<I64, I64> begin
    if bytes[0] != 1 as U8 begin
        return Err(1);
    end
    let low: U16 = bytes[2] as U16;
    let high: U16 = bytes[1] as U16;
    let length: U16 = (high << 8 as U16) | low;
    return Ok(length as I64);
end
```

**Missing:** any-length input (P0-5), an error enum with data (P0-3), `?`.

**Illustrative:**

```text
enum DecodeError begin
    Short(I64);
    BadKind(U8);
end

struct Record begin kind: U8; length: U16; end

function be16(b: []U8) -> Result<U16, DecodeError> begin
    if array_len(b) < 2 begin return Err(DecodeError::Short(array_len(b))) end
    return Ok((b[0] as U16 << 8u16) | b[1] as U16)
end

function decode(bytes: []U8) -> Result<Record, DecodeError> begin
    if array_len(bytes) < 3 begin return Err(DecodeError::Short(array_len(bytes))) end
    if bytes[0] != 1u8 begin return Err(DecodeError::BadKind(bytes[0])) end
    let length: U16 = be16(bytes[1..3])?
    return Ok(Record(bytes[0], length))
end
```

Simpler: any buffer length, failures say why, one `?` per fallible step.
Explicit: every width and cast, byte order, the length check, the error type.

### 5.5 Master-roadmap exit workloads

| Workload | Capabilities proved |
|---|---|
| CPB-4 token classifier | P0-1, P0-2, P0-3, P0-5, P0-7, P0-8 |
| Module path normalizer | P0-2, P0-5, P0-7 |
| Diagnostic formatter | P0-1, P0-2, P0-3, P0-5 |
| Generic sort and search, unsigned above 2^63 and user types | P0-2, P0-4, P0-6 |
| Fixed-capacity vector and map with owned text | P0-1, P0-2, P0-3, P0-4 |
| Binary record decoder on in-memory data | P0-3, P0-5, P0-7 |

**Limit of the vector and map workload.** It cannot use `FixedVec<STR[8], N>`
(P0-4, "Containers of text"). The text is held in a struct, and the diagnostic for
the direct form is `semantic_gate.text_array_element_unsupported`. An array of
such a struct is Affine: it moves, its elements are not taken by value, and it is
passed to a function by `UBAH` or a view. A generic container of it is filled
with `[None; N]` and takes an element out with `replace`.

Each has negative cases and a Malay twin, is built through the normal module
path, and uses the bilingual, negative and regression tests of its cards. There
is no second test set.

## 6. Frozen-API evolution and semantics

### 6.1 LEX-D8 change list

Accepted by `OD-LEX-00-01` section 3.1: **one** breaking change, as the first
LEX-BC card; after it, additive variants only.

**Marked `#[non_exhaustive]`:** `ast::Stmt`, `ast::Expr`, `ast::BinaryOp`,
`ast::Type`, `hir::StmtAst`, `hir::ExprAst`, `hir::TypeAst`. Also proposed, as
reachable from them: `ast::MatchPattern`, `hir::ItemAst`.

**Span added** (`span: Span`) to `ast::Stmt` variants `Use`, `HardwareDecl`,
`HardwareZone`, `ExprStmt`, `While`, `Loop`, `For`, `Block`, `EnumDecl`,
`UnsafeBlock`, `Match`, `IndexAssign`, `Service`. `Block(Vec<Stmt>)` becomes
`Block { body, span }`.

**Fields changed**, so that no later card needs a second break:

| Item | Change | For |
|---|---|---|
| `Stmt::StructDecl`, `EnumDecl`, `GenericEnumDecl`, `GenericFunction` | add `is_public: bool` | P0-2 |
| `Stmt::EnumDecl.variants` | `Vec<String>` → `Vec<GenericVariant>` | P0-3 |
| `ast::GenericVariant.payload` | `Option<Type>` → `Vec<Type>` | P0-3 |
| `ast::MatchPattern::Variant.binding` | `Option<String>` → `bindings: Vec<String>` | P0-3 |
| `Stmt::GenericFunction.type_params`, `GenericEnumDecl.type_params` | `Vec<String>` → `Vec<GenericParam>`; `GenericParam` is exactly `{ name: String, kind: GenericParamKind, span: Span }`, with `#[non_exhaustive] pub enum GenericParamKind { Type }` | P0-4 |
| `ast::MatchArm` | add `span: Span` | P0-3 |
| `ast::GenericVariant` | add `span: Span` | P0-3 |
| `ast::Param` (parameters, struct fields, `extern` parameters) | add `span: Span` | P0-1, P0-5, P0-6 |

**Span check of the other three structs.**

- `MatchArm` holds only `pattern` and `body`; a repeated or unreachable arm needs
  its own position. **Added.** `MatchPattern` needs none: the arm span covers it.
- `GenericVariant`: a variant error (view or enclosing-type payload, duplicate)
  needs the variant's line. On the base `enum E begin A; A; end` is accepted.
  **Added.**
- `Param`: errors about one parameter or field need its line. On the base
  `function f(a: I64, a: I64)` is accepted and `f(1, 2)` returns `2`. **Added.**
  The two acceptances are reported to the owner (section 14); this RFC does not
  change them.

No HIR field changes. The card ships a migration note, the two tightened
`Span::unknown()` assertions, a successor baseline that changes `ast` records
only (any changed `ir`, `run` or `check` record is a stop), and a test that
fails if a frozen variant disappears. The current `cpb3_api_freeze` test would
not catch that.

### 6.2 Frozen-variant inventory at `82c64bc`

LEX-HF-7 changed only codegen under `src/`, so the inventory is the one counted
at `472125c`.


| Enum | N | Variants that must remain |
|---|---|---|
| `ast::Stmt` | 27 | Use, HardwareDecl, HardwareZone, Function, TestFunction, Let, Print, Return, ExprStmt, If, While, Loop, For, Break, Continue, Block, StructDecl, EnumDecl, GenericFunction, GenericEnumDecl, UnsafeBlock, ExternBlock, Match, Actor, Assign, IndexAssign, Service |
| `ast::Expr` | 33 | Integer, TypedInteger, Float, Cast, Unary, Boolean, StringLiteral, Variable, AddressOfLiteral, Call, QualifiedCall, Binary, Index, ArrayLiteral, Ok, Err, Some, None, MethodCall, FieldAccess, EnumVariant, EnumConstruct, ChannelCreate, Spawn, Send, Recv, Join, TrySend, TryRecv, Yield, Sleep, TimeoutRecv, Grouped |
| `ast::BinaryOp` | 18 | Add, Subtract, Multiply, Divide, Modulo, Greater, GreaterEqual, Less, LessEqual, Equal, NotEqual, And, Or, BitAnd, BitOr, BitXor, ShiftLeft, ShiftRight |
| `ast::Type` | 23 | I32, I64, U16, U32, I8, I16, U8, U64, F32, F64, Bool, Pointer, String, Named, Generic, Slice, Array, OwnedText, Buffer, Result, Option, Opaque, Channel |
| `ast::MatchPattern` | 9 | Ok, Err, Some, None, Wildcard, Literal, Identifier, Tuple, Variant |
| `hir::ItemAst` | 4 | Function, Struct, Enum, ExternBlock |
| `hir::StmtAst` | 12 | Let, Assign, If, While, Loop, Break, Continue, UnsafeBlock, HardwareZone, HardwareDecl, Expr, Return |
| `hir::ExprAst` | 22 | Literal, Variable, Binary, Unary, Call, QualifiedCall, Field, Index, ArrayLiteral, EnumVariant, ResultOk, ResultErr, OptionSome, OptionNone, Cast, Spawn, Join, ChannelCreate, ChannelSend, ChannelRecv, ChannelTrySend, ChannelTryRecv |
| `hir::TypeAst` | 7 | Named, Pointer, Array, OwnedText, Result, Option, Unit |

### 6.3 LEX-D9

S-1 to S-6 of `OD-LEX-BC-02` section 3 are **already implemented** (LEX-HF-2)
and accepted as final (`OD-LEX-00-01` section 3.2): short-circuit `&&`/`||`;
runtime ID 1006 for division by zero; wrapping `MIN / -1`; defined shifts with
ID 1007 for a negative count; exit 70 hosted and trap elsewhere; left-to-right
order, with `v` before `i` in `xs[i] = v` and a matched expression evaluated
once. `+ - *` keep wrapping. Nothing is reopened.

### 6.4 Diagnostics

- New user messages follow NR-1 to NR-3: catalog keys in English and Malay with
  a real source span.
- `DiagnosticCode` identities are frozen (D17). LEX-BC needs additive codes,
  provisionally: non-exhaustive match, unreachable or repeated arm, view in a
  forbidden position, invalid `?`, private or unknown export, invalid constant.
  Each is added with the identity registry and freeze test in its card.
  Accepted in principle (`OD-LEX-BC-RFC-R1` section 4); it takes effect with RFC
  approval and covers additive codes only.
- No new runtime ID. Views and `replace`/`swap` reuse 1001 to 1004.

### 6.5 Positions of expression errors

**Method: a stated limit. No AST or HIR change for expressions.** Positions that
exist today: statements; call and constructor arguments; array-literal elements;
condition, initializer, target and value parts; unknown names. An expression error
points to the smallest of these that holds it. If that part itself covers several
lines, the error points to its first line.

**Cost and baseline effect:** no card, no API change, no changed record.
**Not chosen:** spans on the 30 `Expr` variants that have none (gate errors would
also need them in HIR, against "no HIR field changes"; about 290 `Expr::` and 90
`ExprAst::` uses in `src/`), and a located-expression wrapper (every matcher must
unwrap it, and a missed one silently stops matching). After LEX-D8 the first can
no longer be added, so this choice is for the owner to confirm.

An error on the third line of a call (illustrative: a call cannot be split today;
the P0-7 card pins this output). The position is the argument's, so line 5 is
reported, not line 3:

```text
function g(a: I64, b: I64) -> I64 begin return a; end
function main() -> I64 begin
    let r: I64 = g(
        1,
        true)
    return r
end
```

```text
code: TypeMismatch
span: file 0:5:9-5:13
Error: Function `g` argument 2 type mismatch: expected Primitive(I64), got Primitive(Bool)
```

The internal type names in the message are DF-7 and are removed by P0-1.

### 6.6 Ownership and memory constraints

M13 core with M00 fixed-capacity inline storage is unchanged: no heap, regions,
reference counting, handles, references or lifetimes. D5 (Copy and Affine), D13
(per instance), D14 (no Affine across actors) and D16 (no partial moves) hold.

**Struct storage (base for P0-3, P0-4 and P0-5).** LEX-HF-7 (`OD-LEX-HF7-01`,
PR #237) is merged and DF-14 is fixed:

- every struct and enum place owns its bytes; fields, enum payloads and array
  elements hold the value inline;
- `let`, assignment, stores, constructor arguments, parameter entry, `return` and
  payload binding copy those bytes; a move copies them too, and `semantic_gate`
  still marks the source moved;
- assignment through `INOUT` writes the caller's storage;
- an earlier struct or array operand is snapshotted when a later operand of the
  same call, constructor, literal or indexed store contains a call;
- copy shapes come from the LLVM type, never from the HIR pre-pass sizes.

## 7. Compatibility

| Capability | Delta |
|---|---|
| P0-1 | `Option<I64>`/`Result<I64, I64>` ↔ `I64` rejected; layout and IR change |
| P0-2 | duplicate parameters, type parameters, enum variants, types and callables in one module rejected, including in single-file programs; a module may name another module's item only if it imports that module directly; module lowering records may change (`OD-LEX-BC-P02-01`) |
| P0-3 | non-exhaustive, unreachable and repeated arms rejected; undefined value in `_`-only `match` rejected |
| P0-4, P0-5, P0-6 | accept more; no accepted program changes meaning |
| P0-7 | accepts more; some rejected files fail at a later position |
| P0-8 | accepts more names and spellings |
| LEX-D8 | source break for Rust consumers of the AST and HIR; no `.ldx` change |

All are compatibility deltas, not equivalence.

### 7.1 Repository programs affected by DF-6 and DF-9

**Method.** A throwaway copy of the base logged every `match` without full
coverage and every `Option`/`Result` ↔ `I64` acceptance in `semantic_gate`,
during `cargo test` and a `compile` of all 106 `.ldx` files. Log hits were then
read by hand, because match lowering and `None` typing also use the scalar ABI
internally. Programs that no test or corpus run reaches are not covered; each
card repeats the check. It was run at `472125c`; the tests LEX-HF-7 added since
use exhaustive matches.

**DF-6, newly rejected:** no `lib/`, `examples/` or fixture program. Only test
programs with integer or text arms and no `_`, all in
`tests/lex_hf5_match_once.rs`, by scratch name: `arithmetic`, `computed_index`,
`fall_through`, `index`, `inout_index`, `integer`, `malay`, `names`, `owned`,
`returned_field`, `text_field`. Each gets a `_` arm; its expected output must
not change. The `IoError` matches in `examples/stage_b_exit_proof*.ldx` list all
seven variants and stay accepted. One already-failing type-checker case with
only an `Ok` arm would gain a second diagnostic. No arm after `_` and no
repeated arm was found.

**DF-9, affected:**

| Program | Relies on | Result under P0-1 |
|---|---|---|
| `tests/generic_option_result.rs`, `scalar_forms_coerce_but_other_instances_do_not` | `let n: I64 = o` | becomes `TypeMismatch`; test flips |
| same file, `pin_scalar_abi_signatures_and_encoding_are_unchanged` | scalar IR and encoding | pin replaced |
| `tests/actor_boundary.rs`, `Spawn` acceptance cases | `Option<I64>`/`Result<I64, I64>` as an actor argument, allowed only as scalars | rejected, with the actor-boundary diagnostic `Option<U64>` gets today (`OD-LEX-BC-RFC-R1` section 4) |
| `tests/compiler_result_option_foundation.rs`, `option_return_none` | `print` of `Option<I64>` | rejected (`OD-LEX-HF4-01` kept it only until DF-9) |
| `tests/lex_hf4_print_equality.rs`, `scalar_abi` case | `print` of `Option`/`Result` | rejected |
| Root `let r = Ok(u());` or `Err(u())` | payload type unknown to monomorphization | `hir.generic_type_not_inferred`; write `let r: Result<Unit, I64> = Ok(u());` (`OD-LEX-BC-DF9-01` section 3) |
| Root `let r = Ok(x[0]);` or `Err(x[0])`, `x: [U8; 1]` | same | `hir.generic_type_not_inferred`; write `let r: Result<U8, I64> = Ok(x[0]);` |
| `tests/lex_hf1_storage_unsigned.rs`, `unit_argument_and_enum_payload_stay_inside_their_slot` | `let r = Ok(u());` | annotated; expected result unchanged |
| Unannotated `Some`/`Ok`/`Err` over a payload with no type, for example `Some("abc")` | scalar fallback | `hir.generic_type_not_inferred` (`OD-LEX-BC-DF9-01` section 4) |

`lib/core/option.ldx` and `lib/core/result.ldx` use only `match`; their source
should not change, but they need P0-2 monomorphization to keep working. Fixtures
`p01`, `p04`, `p09`, `p10` and `p11` under `tests/fixtures/stage_b_integration/`
use these types through `match`: accepted, with changed IR.

### 7.2 Owner decision: assigning a default parameter inside the callee

D7 (`stage-b-memory-owner-decisions-d5-d9.json`) says a default parameter is
"Read-only; cannot be assigned or moved out". The compiler rejects reassigning a
whole Affine one, but accepts `n = 9` on a Copy parameter and `q.x = 9` or
`a[0] = 7` on a struct or array parameter. The write stays in the callee's copy;
the caller's value does not change. LEX-HF-7 left this as is
(`OD-LEX-HF7-01` section 4).

A default Copy parameter can also be passed to an `INOUT` parameter, which
changes the callee's copy, although D7's `inout` rule asks for an `Owned` local.

**Recommendation: enforce D7.** Reject all four forms (whole, field, element and
`INOUT` forwarding) with the existing keys `semantic_gate.borrowed_param_reassigned`
and `semantic_gate.borrowed_param_mutated`, or a catalog message for field and
element. A write through a raw pointer parameter is not a write to the callee's
copy and is outside this rule. The change is outside the eight capabilities, so it
needs its own scoped authorization, preferably before P0-5, where a read view
cannot be written either.
**Not recommended:** keep the local write and amend D7.

**Affected programs.** A throwaway copy of `82c64bc` logged every assignment and
`INOUT` argument rooted at a default parameter; a probe with all four forms
confirmed the log. It ran during `cargo test` (1,540 passed, 0 failed, 5
ignored) and a `check` of all 106 `.ldx` files.

- **`.ldx` files: none affected.** 74 files reach `semantic_gate` with a function
  body and none logs a hit. 6 pass `check` with no function body. 26 stop before
  the gate; a text scan of them finds writes rooted at a parameter only in
  `lib/core/{memori,ring_buffer,scheduler,sync}.ldx`, all through `*mut`
  pointers. Those four do not compile today.
- **Tests that would have to expect the rejection**, all in
  `tests/lex_hf7_struct_copies.rs`, by scratch name: `array_param`, `large`,
  `default_param`, `text_array_parameter`, `nested_parameter`, `text_parameter`,
  `with_array_parameter`, `option_option_parameter`.
- **Already rejected:** the `semantic_gate` unit test
  `affine_let_parameter_cannot_move_out_or_be_reassigned`.
- **`INOUT` forwarding:** no program or test uses it.

## 8. Defects, dependencies and cards

### 8.1 DF-1 to DF-14

| ID | Defect | Status at `82c64bc` |
|---|---|---|
| DF-1 | unsigned operations signed | Fixed (LEX-HF-1, #229) |
| DF-2 | `&&`, `\|\|` evaluate both sides | Fixed (LEX-HF-2, #231) |
| DF-3 | division and shift undefined | Fixed (LEX-HF-2, #231) |
| DF-4 | generic enums over user types | **Open** → P0-3 |
| DF-5 | unsupported forms silently dropped | Fixed (LEX-HF-3, #232) |
| DF-6 | non-exhaustive `match` accepted | **Open** → P0-3 |
| DF-7 | internal names and `0:0` in diagnostics | **Open** → P0-1 |
| DF-8 | `Unit` storage corrupts the stack | Fixed (LEX-HF-1, #229) |
| DF-9 | 63-bit `Option`/`Result` payload | **Open** → P0-1, after P0-2 |
| DF-10 | print and equality on unsupported types | Fixed (LEX-HF-4, #233) |
| DF-11 | matched expression evaluated more than once | Fixed (LEX-HF-5, #235) |
| DF-12 | `_`-only `match` loses statements | Fixed (LEX-HF-5, #235) |
| DF-13 | loops grow the stack | Fixed (LEX-HF-6, #234) |
| DF-14 | struct and enum copies share storage | Fixed (LEX-HF-7, #237) |

Numbering follows `OD-LEX-BC-01` section 3.3. The `CHANGELOG.md` HF-2 entry
swaps DF-2 and DF-3; its correction belongs to the separate docs-only PR of
`OD-LEX-00-01` section 3.9, not to this RFC.

### 8.2 Order

**Approved staged order.** `OD-LEX-BC-RFC-APPROVAL-01` accepts the proposed order
and amends `OD-LEX-00-01` section 4. Stage 1 is gated by the merged RFC PR and
the merged performance-base PR; no Stage 1 code starts before both are merged.

```text
LEX-D8 change
  -> P0-2
  -> DF-9
  -> P0-8, P0-7, DF-7
  -> P0-3 and P0-6 (may interleave)
  -> P0-4
  -> P0-5 (separate owner yes required)
  -> workloads and closure
```

| Stage | Work | Opens when |
|---|---|---|
| 1 | LEX-D8 change; P0-2; DF-9 | PR #236 merges and the performance base merges |
| 2 | P0-8, P0-7, DF-7; D7 enforcement; P0-3 and P0-6 | owner accepts the Stage 1 report and glossary |
| 3 | P0-4; then an owner decision on P0-5; workloads and closure | owner accepts the Stage 2 report |

| Step | Waits for | Why |
|---|---|---|
| LEX-D8 change | performance base | the one breaking API change; later cards only add variants |
| P0-2 | LEX-D8 | module completeness is the base for typed library APIs and duplicate-name rejection |
| DF-9 | P0-2 | `lib/core/{option,result}.ldx` need monomorphization across modules; it closes the wrong-number defect before P0-3 |
| P0-8, P0-7, DF-7 | DF-9 | dictionary, surface and diagnostics then work on settled module and scalar-ABI behavior |
| P0-3 | the step above | uses Malay `match` words and DF-7 wording; it owns tagged layout and exhaustiveness |
| P0-6 | the step above | uses `UBAH`/`AMBIL` modes and exported functions; it may interleave with P0-3 |
| P0-4 | P0-3 and P0-6 | containers of Affine `T` use tagged layout; comparators use `FN`; `[v; N]` is included |
| P0-5 | P0-4 and a separate owner yes | `replace` and `swap` through a `UBAH` view need element places; views reach caller storage |
| Workloads, closure | P0-5 or the owner's explicit deferral decision | section 5.5 and the Stage 3 report |

The glossary needs owner approval before the card that introduces each spelling:
`TETAP` is approved now for P0-2; the remaining Malay glossary is a separate
approval before P0-8. The performance base is a prerequisite, not a new
capability or gate.

### 8.3 Cards (ESTIMATE, not a commitment)

Capability cards total **25 to 39**: the per-row figures of LEX-00 section 3
(24 to 38) plus about one card inside P0-4 for array fill.
`OD-LEX-BC-03` adds about one card inside P0-7. The LEX-D8 card and one to three
workload and closure cards are outside those rows, so the realistic range is
about **28 to 44**. Size: S ≤ 200 changed lines, M ≤ 600, L > 600
(`size-exception`; split where possible).

| Cards | Size | Files (likely) | Frozen items | Tests | Baseline effect |
|---|---|---|---|---|---|
| D8 (1) | L | `ast.rs`, `hir/model.rs`, parser, lowering | the seven enums | variant inventory, `cpb3_api_freeze` | `ast` only |
| P0-2 (4–6) | M–L | `module_loader.rs`, `hir/lowering/{module,generics}.rs`, `parser/declarations.rs` | `Stmt`, `Type`, `ItemAst`, loader types | `module_system_stage0`, `module_dotted_paths` | `ast`, `hir`, `ir` |
| P0-1 DF-9 (1) | M | `hir/lowering/{matching,generics}.rs`, `semantic_gate/types.rs`, codegen, `lib/core/{option,result}.ldx` | `TypeAst` | 64-bit boundary probes | `ir`, `run`, `check` |
| P0-8 (2–3) | M | `dict/`, `lexer/lexicon.rs` | `Lexicon`, `TokenKind` | `v2_dictionary_identity`, `nr3_language_catalog` | `tokens`, `check` |
| P0-7 (3–5) | S–M | lexer, parser, lowering | `Stmt`, `Expr`, `TokenKind` | parser tests, twins, once-only evaluation | `tokens`, `ast`, `check` |
| P0-1 DF-7 (1–2) | M | `semantic_gate/`, `span.rs`, `dict/` | `DiagnosticCode` | `diag_*` | `check` |
| P0-3 (4–6) | L | parser, `hir/lowering/{matching,expressions}.rs`, `semantic_gate`, `layout.rs`, `codegen/aggregates.rs` | `Stmt`, `Expr`, `ExprAst`, `StmtAst` | `generic_option_result`, ownership per state | `hir`, `ir`, `check` |
| P0-6 (2–4) | M | `hir/lowering/callables.rs`, `semantic_gate/callables.rs`, `codegen/calls.rs` | `Type`, `TypeAst`, `ExprAst` | `cpb2_callable_*` | new members only |
| P0-4 (5–7) | M–L | parser, `generics.rs`, `semantic_gate/{arrays,ownership}.rs`, `layout.rs`, codegen | `Stmt`, `Type` | `generics_core`, `core_array_stage1` | new members only |
| P0-5 (4–6) | M–L | `parser/type_syntax.rs`, `semantic_gate/{ownership,callables}.rs`, `codegen/abi.rs` | `Type`, `TypeAst` | `m13_*`, `lg001_array_by_value`, one negative per forbidden position | new members only |
| Workloads, closure (1–3) | M | `tests/`, `examples/`, docs | — | section 5.5 | new members |

Every card uses the successor-baseline procedure of `OD-MOD-BC-LEX-ALIGN-01`
section B3 and declares each changed record.

### 8.4 Performance budget plan

As approved in `OD-LEX-00-01` section 3.8. It is a plan; nothing is measured by
this RFC.

1. Add compile inputs of at least about 0.5 s covering generics, modules and
   matching, and runtime division, shift and element-access loops.
2. At least 10 samples per item on an idle host; builds repeated at least 5 times.
3. N = (max − min) / median. Budget for compile time and runtime: Δ ≤ max(2%, N).
   When N is above 10%, report and do not gate.
4. Release binary (109,647,776 bytes in the MOD-BC record): report per card;
   growth above 5% across LEX-BC goes to the owner.
5. A miss is listed for the owner under `OD-MOD-BC-PERF-PRACTICAL-01`; it is not
   an automatic stop.

The base is measured on or after `82c64bc` and before the first LEX-BC card. It
is not measured yet, and neither is the HF-7 copy cost that `OD-LEX-HF7-01`
section 6 asks for.
No committed HF-2 performance result was found (PR #231 body included); the
2026-12-22 review's prototype loops are not a substitute. `e7cea2f` against its
parent is still to be measured.

### 8.5 Library classification (no file is edited or moved)

Accepted by `OD-LEX-00-01` section 3.9; reasons are in LEX-00 section 8.

| Class | Files |
|---|---|
| Target workload (rewrite) | `core/ring_buffer` |
| Archive candidate (owner decides later) | `core/memori`, `core/shard_manifest`, `core/thread`, `core/gate` |
| Out of scope | `core/file` (FUT-17), `core/sync` (FUT-11), `core/scheduler`, `core/capability`, `core/io_error` (until P0-2/P0-3 exist), `std/net` |

### 8.6 Open defects: card and closing test

A defect is closed when the named test passes on the card's merged head. Test
cases are new; the files and tools exist.

| Open defect | Card | Closing test |
|---|---|---|
| DF-4 generic enums over user types | P0-3 | `Option` over a user struct declared in the same file now works; remaining work is `Result`/`Option` coverage for user enums and imported or cross-module user types, plus the P0-3 tagged-layout/exhaustiveness closure test |
| DF-6 non-exhaustive `match` accepted | P0-3 | `tests/lex_hf5_match_once.rs`: a missing variant, an integer match without `_`, an arm after `_` and a repeated arm are each rejected |
| `match zz` wildcard-only accepts an undefined `zz` | P0-3 | same file: `match zz begin _ => ... end` is rejected; a defined value is still evaluated once |
| HIR pre-pass sizes of 8 bytes per field (`OD-LEX-HF7-01` section 4) | P0-3 | `tests/lex_hf7_struct_copies.rs`: sizes of nested and array fields equal `LayoutEngine` |
|| DF-7 internal names and `0:0` in diagnostics | P0-1 (DF-7) | `tests/diag_span_coverage.rs`: no `StructLayoutId(`, `Primitive(`, `__ldx_mod_`, debug dump or raw line break, in both languages. **Open finding retained beside the test:** array-length diagnostics can show `__ldx_mod_geo__BIG` instead of source spelling `geo.BIG`; do not repair in Stage 1. In Stage 2, `let o = geo.zz(4); let q = o; match q ...` must no longer say `Name 'o' was not found`; this remains a documented defect and is not repaired here. The source position for the new primitive-`STR` `match` rejection, and for `while x != "q"`, moves to card 10 (DF-7); `0:0` is accepted until then. |
| DF-9 63-bit `Option`/`Result` payload | P0-1 (DF-9) | `tests/generic_option_result.rs`: the `I64` minimum and maximum and `2^62` round-trip through `Some`, `Ok` and `Err`; `let n: I64 = o` is rejected |
| Printing a `STR` variable, `STR` field or `STR` function result prints its length, not its text: `let x: STR = "hello"; print(x);` prints `5` | Card 1 | Fixed-size `STR[N]` and string literals remain printable. Unsized primitive `STR` values are rejected with `semantic_gate.str_text_unavailable`; the message tells the user to write a fixed-size `STR[N]`, for example `STR[16]`. |
| Default parameter can be assigned (section 7.2) | Stage 2, before P0-3; D7 enforcement | Enforce D7 in one PR; negative cases in `tests/m13_pass_modes.rs` for whole, field, element and `INOUT` forwarding |
| Plain function after `extern "C" fn ...;` | P0-7 | A parser lane-boundary defect: a valid plain function is rejected after an extern declaration; record and repair in P0-7. |

### 8.7 Card acceptance

Added to the acceptance of each applicable card. It uses `cargo test` and the
existing compile-and-run test helpers; it adds no tool, dependency, phase or gate.

- **Model:** expected results come from a small independent model written in the
  Rust test, not from compiler output, and the compiled program must match it.
- **Boundaries:** the test generates the values: minimum, maximum, zero, one, and
  one below, at and above each limit of the feature.
- **Twins:** the English and Malay programs give equal output and exit status,
  and identical canonical HIR.

| Card | Model | Generated boundaries | Twins |
|---|---|---|---|
| LEX-D8 | — | — | — (`ast` records only) |
| P0-2 | constant expressions | `I64` limits, overflow, zero divisor | yes |
| DF-9 | payload round trip | full 64-bit `I64` | yes |
| P0-8 | — | — | yes |
| P0-7 | compound assignment, `for` | operand limits, empty and reversed ranges | yes |
| DF-7 | — | — | yes, the same diagnostic identity and span |
| P0-3 | variant selection and payload | payload limits, every variant | yes |
| P0-6 | call through a reference equals a direct call | argument limits | yes |
| P0-4 | container operations, `[v; N]` | index and length limits | yes |
| P0-5 | sums and scans over views | empty, full and out-of-range sub-ranges | yes |
| Workloads | each exit workload | its input limits | yes |

"—" means the card changes no run-time result to compare. Comparing optimized
with unoptimized output is **not available**: `logicodex compile` has no option
that selects the optimization level. None is proposed.

## 9. Risks and acceptance

| Risk | Control |
|---|---|
| Union layout breaks move tracking | only the active payload initialized; pin tests per ownership state |
| A view escapes through a generic instance | reject per instance; one negative test per forbidden position |
| Line-ending rule changes a meaning | no accepted split statement exists today; `ir`/`run` change is a stop |
| Wasm and non-Linux have no failure action for bounds checks | existing D1 rule: such constructs are rejected there |
| Scope growth | cap of eight; P1 needs evidence and an owner decision |

Closure needs: positive and negative tests per feature; boundary values; Malay
twin with identical canonical HIR; ownership cases; exact runtime IDs; native,
freestanding and wasm IR with no new undefined freestanding symbol; performance
report; `make integrity`; the exit workloads; closure under master-roadmap
section 8 with owner authorization.

## 10. Non-goals and authorization

**Master-roadmap section 6.1 non-goals:** first-class references or lifetimes;
capturing closures; dynamic dispatch; heap allocators and growable collections;
regions, RC or generational handles; general compile-time evaluation, macros or
reflection; SIMD; mutable statics; foreign ABI expansion or FFI callbacks;
recursive value types and destructors. Static traits enter only as P1 with an
owner-approved evidence trigger.

**Placed elsewhere:** bit operations, checked arithmetic and checked conversions
are LDX library functions in NCL-BC. Exact `F32`/`F64` printing is NCL-BC.
Structural equality is P1. Both stay rejected until then. Other grammars and
language adapters are out of scope.

**Deferred P1:** nested patterns, `match`/`if` expressions, `for x in view`,
arrays of text (FUT-29), compile-time assertion, static traits.

**Deferred, not a capability:** `SPAWN` in very long loops. The actor context
(`__ctx_`) is still reserved on the stack on every turn, so such a loop is
unqualified (`CHANGELOG.md`, LEX-HF-6; `OD-LEX-HF6-NR2-01`). It does not enter
the eight.

- **Owner:** the repository owner, `adyabd79`.
- **Trigger:** an exit workload or an accepted program needs `SPAWN` in a loop
  whose turn count is large or known only at run time, or such a loop is
  reproduced failing. The owner then decides on a separate scoped fix.

**NOT AUTHORIZED** by this RFC in its proposed state, and by `OD-LEX-BC-02`
section 7 and `OD-LEX-00-01` section 5: any LEX-BC feature, including small
syntax; the LEX-D8 enum change; changes to `master-roadmap.md` or `dict/`; moving
library files; reopening Stage B or MOD-BC; a merge or a release. This RFC
changes no source, test, dictionary, library, Cargo or workflow file.

**Stop condition.** Work stops after this RFC is submitted. Implementation
starts only when the owner approves the RFC **and** `current-authority.md` names
LEX-BC. The LEX-HF-7 condition is met (`82c64bc`).

## 11. Crosswalk to D2–D4 and FUT items

A transferred obligation is qualified once, in LEX-BC, and recorded as satisfied
by that evidence.

| Item | Transfer |
|---|---|
| D2 full generic types and functions | **Part:** generic structs, integer parameters, exported generics (P0-2, P0-4). Bounds and the rest stay in D2. |
| D3 collections, allocators, memory contracts | **None.** Fixed-capacity containers are workloads only. |
| D4 traits | **None.** Trigger-gated P1. |
| D5, D1, D6 | None. |
| FUT-06 borrowed views and slices as values | Stays; P0-5 adds parameters only. |
| FUT-07 field and element modes | **Part:** element places, `replace`, `swap`. No call-site markers. |
| FUT-10 traits, bounds, generic structs, const generics, user Copy/Affine | **Part:** generic structs and const generics. |
| FUT-26 scalar `Option`/`Result` ABI | **All** (P0-1). |
| FUT-27 cross-module types | **All** (P0-2). |
| FUT-04, 05, 08, 11, 19, 20, 28, 29 | Stay. |

## 12. Review reconciliation

Inputs, not committed, cited by name and hash (`OD-LEX-00-01` section 3.10):

| File | SHA-256 |
|---|---|
| `logicodex-lex-bc-independent-review-20261222.md` | `3078e06c85d1f9147d79036adb8d6a6ba59ae7c624c98981c2790d1d02fe18c7` |
| `logicodex-lexbc-probes-20261222.tar.gz` | `3c7a5c4d765932ba904b950b6debfc54c2bab26c409e269ab2ab2371939868ec` |

The review examined `3efb15a`. Its probe programs were recompiled on `472125c`
(compile only). Where the review and the live tree differ, the live tree wins.

| Review row | Live result | Disposition |
|---|---|---|
| Implemented: `if`, loops, casts, unsigned `U8`–`U32`, generics, structs, modes, bounds, missing return | consistent with LEX-00 | keep; `U64` now fixed too |
| Partial: `match` | DF-11/12 fixed; no exhaustiveness (`D14` accepted); no nesting (`D13`) | P0-3; nesting P1 |
| Partial: generic enums over user types | `D08`–`D10` rejected | P0-3 |
| Partial: modules | `C01`, `C02` rejected with a raw debug dump | P0-2, P0-1 |
| Partial: postfix chains | `E05` rejected | P0-7 |
| Approved for design: views, function references, tagged layout, dictionary | `E03`, `E04`, `F01` rejected | P0-5, P0-6, P0-3, P0-8 |
| Defective DF-1, 2, 3, 5, 8 | history after the hotfixes | closed |
| DF-4, 6, 7, 9 | still open | section 8.1 |
| Missing: `else if`, compound, `for`, literals | `A01`, `A03`–`A05`, `N_hex`, `N_underscore` rejected | P0-7 |
| Missing: `match`/`if` expressions | `A06`, `N_ifexpr` rejected | P1 |
| Missing: `?`, `const`, generic structs, variant payloads, function values | `A07`, `A08`, `D01`–`D03`, `F01` rejected | P0-2 to P0-6 |
| Not in review's list: method syntax | `F02` rejected | not in P0 |
| Text capacity per function | `E01`, `C03` rejected | P0-5 |
| Element `inout` | `E06` rejected | P0-4 (`replace`, `swap`) |
| Arrays of text | `E09` rejected | P1 (FUT-29) |
| Contextual keywords | `B01`–`B04` rejected | P0-8 |
| Malay `match` words | `N_ms_match_words` rejected | P0-8 glossary |
| Recursive enum | `D04` rejected | non-goal |
| Matrix: checked, saturating, bit, endian functions | `N_checked_add_lib`, `N_rotl`, `N_popcnt` compile as plain LDX | NCL-BC library |
| Matrix: pre/postconditions, closures, heap | — | deferred |
| Review R-3, R-4, R-5 | accepted as LEX-D6 retirement (DF-9), LEX-D8, cap of eight | sections 4, 6 |

## 13. UNKNOWN items from LEX-00

| Item | Disposition |
|---|---|
| Methods (`p.len()`) | **Resolved:** rejected on this base (`F02`); not in P0. |
| Freestanding and wasm per feature | **Kept:** only trap and IR behaviour were probed; each card must check its own targets. |
| Pointer and channel `print`/equality | **Kept:** outside the HF-4 table and all eight capabilities. |
| `let` mutability | **Resolved:** reassignable (`OD-LEX-00-01` section 3.7). |
| External consumers of the AST and HIR | **Kept:** not observable from this repository; the migration note covers them. |
| Review's LEX-03/LEX-05 interleave | **Resolved:** section 8.2 (P0-3 and P0-6 may interleave). |

## 14. Owner handoff

**Principle applied:** ordinary code loses punctuation, byte numbers, manual
indices and copied declarations; every mutation (`UBAH`, `swap`, `replace`),
failure (`?`, `Err`), width and cast stays visible.

**Serves it best:** P0-7 and P0-8 for everyday reading; P0-3 and P0-5 for
advanced code that stays precise.

**Tradeoffs:** one source break of the Rust API; two compatibility breaks for
`.ldx` (exhaustive `match`, `Option<I64>` conversion); more instances means more
compile time and code size.

**Deferred or rejected:** section 10.

**Already answered** (`OD-LEX-BC-RFC-R1` section 4): the LEX-D8 list, including
`MatchPattern` and `ItemAst`, is accepted, with the span check and the expression
position outcome added here; additive `DiagnosticCode` variants are accepted in
principle; after DF-9, `Option<I64>`/`Result<I64, I64>` as `SPAWN` arguments are
rejected with the diagnostic `Option<U64>` gets today; the card estimate is
accepted as an estimate (now 28 to 44 with array fill).

**Decisions recorded by `OD-LEX-BC-RFC-APPROVAL-01`**

1. RFC design: **approved**, staged; only Stage 1 is authorized.
2. Expression positions (section 6.5): the stated limit is accepted.
3. Card order (section 8.2): the proposed order is accepted and amends
   `OD-LEX-00-01` section 4.
4. Assigning a default parameter, or passing it to `INOUT` (section 7.2):
   enforce D7 and reject all four forms. The diagnostic tells the user to copy
   the parameter into a `let` first. This is a separate Stage 2 PR before P0-3.
5. Duplicate parameter names and duplicate plain-enum variants (section 6.1):
   reject in P0-2; struct fields are already rejected today.
6. Glossary (section 4.1): `TETAP` for `const` is approved now for P0-2; the
   remaining glossary is a separate owner decision before P0-8.

Stage 1 is: LEX-D8 change, P0-2 and DF-9, and opens only after PR #236 and the
performance-base PR merge. Stage 2 and Stage 3, including P0-5, remain
unauthorized until their stated reports and owner decisions.

Approval block:

| Item | Owner entry |
|---|---|
| RFC LEX-BC | **APPROVED, STAGED — Stage 1 only** |
| Decision | `OD-LEX-BC-RFC-APPROVAL-01` |
| Signed for / date | Mohamad Supardi Abdul / 2026-12-23 |
