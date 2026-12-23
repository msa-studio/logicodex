# RFC: LEX-BC — Language Expressiveness

Status: **PROPOSED — NOT APPROVED. Implementation is NOT AUTHORIZED.**
Base: `main` at `472125c72688c4ef64c2a1d78c5f753a20b6f724` (LEX-HF-5, PR #235), hosted Linux x86_64.
Authority: `OD-LEX-BC-01`, `OD-LEX-BC-02`, `OD-LEX-00-01` (wins where records differ),
`OD-LEX-BC-03`, `OD-LEX-HF5-STORAGE-01`, `OD-LEX-HF5-CHECK-01`.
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
   the right line. For an unknown word at the start of a statement it suggests
   the nearest reserved word when the match is clear.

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
representation of P0-3's layout: the payload keeps all 64 bits. Neither converts
to or from `I64`, implicitly or with `as`. The scalar forms
`(payload << 1) | tag` are removed. FUT-26 is closed by this.

Diagnostics (DF-7) must not show internal names (`StructLayoutId(0)`,
`Primitive(F64)`, `__ldx_mod_…`), debug dumps or a `0:0` position. A raw line
break is never printed as the found token.

**Malay/English twin.** Every new or changed message has both catalog entries.
**Failures.** `TypeMismatch` for any `Option`/`Result` ↔ `I64` use.
**Stays rejected.** Every conversion above.
**Order.** DF-9 lands after P0-2, because imported modules do not take part in
monomorphization today. DF-7 lands first.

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
(LEX-D8). Qualified names: `Type::Qualified { module, name }`,
`Expr::QualifiedEnumConstruct` (additive); qualified calls and constructors
reuse `Expr::QualifiedCall`. HIR: `ItemAst::Const` (additive).

**Typing and ownership.** A type keeps one identity across the module graph.
Monomorphization runs once over the graph; an instance's name depends only on
its defining module and type arguments. Ownership class is computed per instance
(D13). A constant has an explicit type and a **bounded constant expression**:
literals, other constants, unary minus, `+ - * / %` on integers. It is
evaluated by `semantic_gate`; overflow, division by zero and cycles are compile
errors. A constant is immutable and may be used wherever a literal of its type
may, including array lengths and integer generic arguments.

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
own.

**Typing and ownership.** Payloads may be any sized type, including user structs
and enums (DF-4), except views and the enclosing type itself. An enum is Affine
if any payload is Affine (D5, per instance). Only the active payload is
initialized, copied or counted as moved. Moving and borrowing of a matched value
keep the current Stage B rules; non-consuming match stays FUT-28.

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
| `Stmt::GenericFunction.type_params`, `GenericEnumDecl.type_params` | `Vec<String>` → `Vec<GenericParam>` | P0-4 |

No HIR field changes. The card ships a migration note, the two tightened
`Span::unknown()` assertions, a successor baseline that changes `ast` records
only (any changed `ir`, `run` or `check` record is a stop), and a test that
fails if a frozen variant disappears. The current `cpb3_api_freeze` test would
not catch that.

### 6.2 Frozen-variant inventory at `472125c`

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
  **Approval of this RFC is requested to cover additive codes only.**
- No new runtime ID. Views and `replace`/`swap` reuse 1001 to 1004.

### 6.5 Ownership and memory constraints

M13 core with M00 fixed-capacity inline storage is unchanged: no heap, regions,
reference counting, handles, references or lifetimes. D5 (Copy and Affine), D13
(per instance), D14 (no Affine across actors) and D16 (no partial moves) hold.

**DF-14 (struct and enum copies share storage)** is treated by this RFC as fixed
and resolved, as `OD-LEX-HF5-STORAGE-01` section 5 directs, because P0-3, P0-4
and P0-5 depend on real copies. **It is not fixed on this base:**
`let q: P = p; q.x = 5; print p.x;` still prints `5`. LEX-HF-7 has its own owner
decision, and LEX-BC implementation cannot start before it merges.

## 7. Compatibility

| Capability | Delta |
|---|---|
| P0-1 | `Option<I64>`/`Result<I64, I64>` ↔ `I64` rejected; layout and IR change |
| P0-2 | none for single-file programs; module lowering records may change |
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
card repeats the check.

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
| `tests/actor_boundary.rs`, `Spawn` acceptance cases | `Option<I64>`/`Result<I64, I64>` as an actor argument, allowed only as scalars | **owner decision 5**; recommendation: reject, like other enums |
| `tests/compiler_result_option_foundation.rs`, `option_return_none` | `print` of `Option<I64>` | rejected (`OD-LEX-HF4-01` kept it only until DF-9) |
| `tests/lex_hf4_print_equality.rs`, `scalar_abi` case | `print` of `Option`/`Result` | rejected |

`lib/core/option.ldx` and `lib/core/result.ldx` use only `match`; their source
should not change, but they need P0-2 monomorphization to keep working. Fixtures
`p01`, `p04`, `p09`, `p10` and `p11` under `tests/fixtures/stage_b_integration/`
use these types through `match`: accepted, with changed IR.

## 8. Defects, dependencies and cards

### 8.1 DF-1 to DF-14

| ID | Defect | Status at `472125c` |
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
| DF-14 | struct and enum copies share storage | Treated as resolved for design; **live on this base**, LEX-HF-7 gates implementation (section 6.5) |

Numbering follows `OD-LEX-BC-01` section 3.3. The `CHANGELOG.md` HF-2 entry
swaps DF-2 and DF-3; its correction belongs to the separate docs-only PR of
`OD-LEX-00-01` section 3.9, not to this RFC.

### 8.2 Order

```text
LEX-HF-7 merged, performance base measured
  -> LEX-D8 enum change
  -> P0-8, P0-7, DF-7
  -> P0-2, then DF-9
  -> P0-3 and P0-6 (may interleave)
  -> P0-4, then P0-5
  -> workloads and closure
```

### 8.3 Cards (ESTIMATE, not a commitment)

Capability cards total **24 to 38**, the per-row figures of LEX-00 section 3.
`OD-LEX-BC-03` adds about one card inside P0-7. The LEX-D8 card and one to three
workload and closure cards are outside those rows, so the realistic range is
about **27 to 43**. Size: S ≤ 200 changed lines, M ≤ 600, L > 600
(`size-exception`; split where possible).

| Cards | Size | Files (likely) | Frozen items | Tests | Baseline effect |
|---|---|---|---|---|---|
| D8 (1) | L | `ast.rs`, `hir/model.rs`, parser, lowering | the seven enums | variant inventory, `cpb3_api_freeze` | `ast` only |
| P0-8 (2–3) | M | `dict/`, `lexer/lexicon.rs` | `Lexicon`, `TokenKind` | `v2_dictionary_identity`, `nr3_language_catalog` | `tokens`, `check` |
| P0-7 (3–5) | S–M | lexer, parser, lowering | `Stmt`, `Expr`, `TokenKind` | parser tests, twins, once-only evaluation | `tokens`, `ast`, `check` |
| P0-1 DF-7 (1–2) | M | `semantic_gate/`, `span.rs`, `dict/` | `DiagnosticCode` | `diag_*` | `check` |
| P0-2 (4–6) | M–L | `module_loader.rs`, `hir/lowering/{module,generics}.rs`, `parser/declarations.rs` | `Stmt`, `Type`, `ItemAst`, loader types | `module_system_stage0`, `module_dotted_paths` | `ast`, `hir`, `ir` |
| P0-1 DF-9 (1) | M | `hir/lowering/{matching,generics}.rs`, `semantic_gate/types.rs`, codegen, `lib/core/{option,result}.ldx` | `TypeAst` | 64-bit boundary probes | `ir`, `run`, `check` |
| P0-3 (4–6) | L | parser, `hir/lowering/{matching,expressions}.rs`, `semantic_gate`, `layout.rs`, `codegen/aggregates.rs` | `Stmt`, `Expr`, `ExprAst`, `StmtAst` | `generic_option_result`, ownership per state | `hir`, `ir`, `check` |
| P0-6 (2–4) | M | `hir/lowering/callables.rs`, `semantic_gate/callables.rs`, `codegen/calls.rs` | `Type`, `TypeAst`, `ExprAst` | `cpb2_callable_*` | new members only |
| P0-4 (4–6) | M–L | parser, `generics.rs`, `semantic_gate/{arrays,ownership}.rs`, `layout.rs`, codegen | `Stmt`, `Type` | `generics_core`, `core_array_stage1` | new members only |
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

The base is measured after LEX-HF-7 merges and before the first LEX-BC card.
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

**NOT AUTHORIZED** by this RFC in its proposed state, and by `OD-LEX-BC-02`
section 7 and `OD-LEX-00-01` section 5: any LEX-BC feature, including small
syntax; the LEX-D8 enum change; changes to `master-roadmap.md` or `dict/`; moving
library files; reopening Stage B or MOD-BC; a merge or a release. This RFC
changes no source, test, dictionary, library, Cargo or workflow file.

**Stop condition.** Work stops after this RFC is submitted. Implementation
starts only when the owner approves the RFC **and** `current-authority.md` names
LEX-BC, **and** LEX-HF-7 has merged.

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

**Decisions needed**

1. Approve or amend this RFC, including the eight capabilities and the
   D7/D12/AR-1 amendment.
2. Confirm the LEX-D8 change list (section 6.1), including
   `#[non_exhaustive]` on `MatchPattern` and `ItemAst` and the field changes.
3. Approve additive `DiagnosticCode` variants (section 6.4).
4. Glossary (section 4.1), separately.
5. `Option<I64>`/`Result<I64, I64>` as `SPAWN` arguments once the scalar ABI is
   gone (section 7.1). Recommendation: reject with `TypeMismatch`.
6. Confirm the card estimate reading (24–38 capability cards, about 27–43 total).

Approval block (left empty until the owner decides):

| Item | Owner entry |
|---|---|
| RFC LEX-BC | — |
| Signed for / date | — |
