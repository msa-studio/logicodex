# LEX-BC Stage 2 report

**Merged main checked:** `c46238679fd277903aac9c12471a01d87cb0171c` (PR #274 merge)
**Scope:** report and measurements only. This PR makes no compiler change. **Stage 2 and LEX-BC status remain for owner decision; this report does not close either.**

## Delivered cards and tests

The owner-approved Stage 2 sequence delivered:

- **Card 1:** STR safety and activation boundary — 13 card tests.
- **Card 2:** one-word list and ordinary words as names; its tests are in `tests/v2_dictionary_identity.rs`.
- **Card 3:** approved Malay glossary and ordinary-word handling — 2 card tests.
- **Card 4:** typed literals and `else if` / leftover syntax rejection — 16 tests across literals and leftovers.
- **Card 5:** compound assignment and leftovers — 18 tests.
- **Card 6:** `for` over a range — 16 tests.
- **Card 7:** chained reads — 12 tests.
- **Card 8:** line endings and extern-function parsing — 10 tests.
- **Card 9:** diagnostic-code front and readable types — 24 tests.
- **Card 10:** diagnostic codes, real positions and textless cases — 26 tests.
- **Card 11:** read-only default parameters — 13 tests.
- **Card 12a:** tagged layout for enums, `Option` and `Result` — 7 tests.
- **Card 12b:** enum payloads — 16 tests.
- **Card 13:** semantic-gate `match` checks — 73 tests.
- **Card 14:** `FN(...)` values, function references and calls through references/tables — 17 tests.
- **Card 15:** typed `?`, including success/error propagation, direct/reference calls and array indexing — 32 tests.
- **Card 15b:** plain-enum identity and tagged payload qualification — **106 executed cases** in its test target.

The card-specific files contain **315 Rust `#[test]` functions** on merged main; generated case counts can be larger. Fresh targeted execution on this commit was **17 passed** for card 14, **32 passed** for card 15, and **106 passed** for card 15b. A clean-worktree full-suite run at `c46238679fd277903aac9c12471a01d87cb0171c`, with a new empty `CARGO_TARGET_DIR`, `LOGICODEX_STD` and `LOGICODEX_LANG` unset, and no competing cargo/Logicodex process, produced **2,109 passed, 0 failed, 5 ignored** across 132 targets. The earlier failures were environment contamination: the shared target retained test binaries whose `CARGO_MANIFEST_DIR` pointed at a removed worktree.

## MOD-BC baseline successors

Successor baselines committed during Stage 2 are:

- `LEX-CARD3`
- `LEX-CARD8`
- `LEX-CARD9A` and `LEX-CARD9B`
- `LEX-CARD10`
- `LEX-CARD12A`
- `LEX-CARD12B`
- `LEX-CARD13`
- `LEX-CARD15B`

Cards 1, 2, 4, 5, 6, 7, 11, 14 and 15 did not commit a successor baseline. No baseline successor is added by this report PR.

## What users can write now

Both programs compile and print `34`.

```ldx
enum Shape begin
    Square(I64);
    Rect(I64, I64);
end
function twice(x: I64) -> I64 begin
    return x * 2;
end
function area(s: Shape) -> Result<I64, IoError> begin
    match s begin
        Shape::Square(a) => begin return Ok(a * a); end,
        Shape::Rect(a, b) => begin
            if a == 0 begin return Err(IoError::Other); end
            return Ok(a * b);
        end
    end
end
function total(f: FN(I64) -> I64) -> Result<I64, IoError> begin
    let sum: I64 = 0;
    for i in 1..4 begin
        sum += f(area(Shape::Square(i))?);
    end
    return Ok(sum + area(Shape::Rect(2, 3))?);
end
match total(twice) begin
    Ok(v) => begin print v; end,
    Err(e) => begin print e as I64; end
end
```

```ldx
PILIHAN Bentuk MULA
    Petak(I64);
    Segi(I64, I64);
TAMAT
FUNGSI ganda(x: I64) -> I64 MULA
    PULANG x * 2;
TAMAT
FUNGSI luas(s: Bentuk) -> Result<I64, IoError> MULA
    PADAN s MULA
        Bentuk::Petak(a) => MULA PULANG JADI(a * a); TAMAT,
        Bentuk::Segi(a, b) => MULA
            JIKA a == 0 MULA PULANG RALAT(IoError::Other); TAMAT
            PULANG JADI(a * b);
        TAMAT
    TAMAT
TAMAT
FUNGSI jumlah(f: FUNGSI(I64) -> I64) -> Result<I64, IoError> MULA
    BINA j: I64 = 0;
    UNTUK i DALAM 1..4 MULA
        j += f(luas(Bentuk::Petak(i))?);
    TAMAT
    PULANG JADI(j + luas(Bentuk::Segi(2, 3))?);
TAMAT
PADAN jumlah(ganda) MULA
    JADI(v) => MULA PAPAR v; TAMAT,
    RALAT(e) => MULA PAPAR e SEBAGAI I64; TAMAT
TAMAT
```

## Programs newly rejected by Stage 2

| Card | Rejected | Write instead |
|---|---|---|
| 1 | `print`, `==`, `!=` and `match` on a `STR` value (`LDX-0118`) | a fixed size: `let s: STR[16] = "ab";` |
| 3 | `PADAN`, `SEBALIKNYA`, `ADA`, `TIADA`, `JADI` and `RALAT` as names | another name; lower case is free |
| 11 | a change to a parameter without `INOUT` or `SINK` (`LDX-0199`) | copy it first: `let a: I64 = a;` |
| 12 | an enum that contains itself (`LDX-0200`) | no direct form today; hold the values in an array and refer to them by index |
| 13 | a `match` that misses a variant (`LDX-0202`), or has no `_` on a type that is not an enum (`LDX-0203`) | the missing arm, or `_ => begin ... end` |
| 13 | an arm after `_` (`LDX-0204`), a repeated arm (`LDX-0205`), an arm that does not fit the type (`LDX-0206`) | remove or correct the arm |
| 15b | an integer or another enum where an enum is expected | a variant of that enum, such as `E::A` |
| 15b | an enum where an integer is expected, also as an index or a bound | `e as I64` |
| 15b | `77 as E`, a cast between enums, arithmetic and ordering on an enum, `==` between different enums | a `match` that returns the variant, or `e as I64` first |

Card 9 also changes output: messages are in English by default. Use `--lang ms` or `LOGICODEX_LANG=ms` for Malay, and `--lang both` for the earlier form. The CHANGELOG has the full list. The rejections of card 14 and card 15 apply only to new syntax.

Representative programs were compiled and executed on `c462386` before this report was written:

- `array_ok.ldx` → `3`
- `enum_ok.ldx` → `1`
- `tagged_ok.ldx` → `1`
- `fnref_ok.ldx` → `5`
- `try_ok.ldx` → `4`
- `wrong_enum.ldx` → rejected with `LDX-0107`
- `f32_wrong.ldx` → rejected with `LDX-0030` (`expected F32, got F64`)
- `no_semicolon.ldx` → rejected with `LDX-0156`

## Performance comparison

The committed runner `research/performance/lex_bc_perf_base.py` was used without changing the repository runner or committed `perf.json`. Its revision labels were mapped at runtime to:

- baseline: `a25cafad31506e49557278e2a1b21492f06aace9`
- merged Stage 2: `c46238679fd277903aac9c12471a01d87cb0171c`

Ten alternating samples were measured. Host: Intel Xeon E5-1650 @ 3.20GHz, 12 CPUs, WSL2 kernel `6.18.58.1-microsoft-standard-WSL2`, Rust/Cargo `1.100.0`, pinned LLVM `23.1.7`, GCC/cc `13.3.0`. Raw results are committed at `research/performance/lex-bc-stage2-final-20261228.json` (SHA-256 `cd2a882fa548b5c36b99bef3d61ac729f6d448f483c7d97428488d94eebb90ef`).

| Workload | `a25cafad` median | merged median | delta | observation |
|---|---:|---:|---:|---|
| compile_generics | 0.2625 s | 0.2686 s | +2.3% | slower |
| compile_modules | 0.4068 s | 0.4023 s | -1.1% | faster |
| compile_matching | 0.2297 s | 0.2307 s | +0.4% | slower |
| rt_division | 0.6143 s | 0.6137 s | -0.1% | faster |
| rt_shift | 0.6210 s | 0.6216 s | +0.1% | slower |
| rt_elements | 0.7794 s | 0.7786 s | -0.1% | faster |
| rt_struct_copy | 1.3203 s | 1.3149 s | -0.4% | faster |
| rt_hf2 | 0.6324 s | 0.6334 s | +0.2% | slower |

The runner also measured five cold builds: baseline median **54.4826 s** and merged median **not separately available from the runner's build phase**, because its committed build phase is pinned to the baseline worktree. No replacement `perf.json` was made. The cause of the current `a25cafad` `compile_generics` median of 0.26 s versus 0.80 s in the Stage 1 report is **not established** by the preserved evidence; the compiler binary sizes and measurement context differ, so the two numbers must not be treated as a causal regression comparison. The compiler binary sizes were **109,900,048 bytes** at `a25cafad` and **110,221,696 bytes** at merged main.

## Open findings rechecked on merged main

The following remain recorded on `c462386`; no card-16 source change repairs them:

- `s.f(8)`, `m.giv()(9)` and `gf(k)?(4)` still require a local first; the `s.f(8)` diagnostic still mentions modules.
- `struct S begin f: FN(S) -> I64; end` is still rejected with `Type S was not found`.
- `LDX-0207` on a return statement still points at the whole statement.
- `None?` is still `LDX-0012` in the root file while an imported module accepts it.
- `sleep(true)` still gives `LDX-0069` without a position.
- A wrong argument in `spawn W(...)` still gives `LDX-0017` with internal text containing `frozen actor callable CallableId(..)` rather than naming the types.
- `let x: F32 = 1.5` is still rejected because the literal is `F64`; `1.5f32` works.
- `import`, `const` and `extern` lines still require `;`.

## Owner decisions requested

Facts only; no decision is made here:

1. Whether to authorize **Stage 3**. No part of it is authorized today.
2. Whether to authorize **P0-4** (`replace` and `swap`). Fact: an owned value, such as `STR[N]`, cannot be taken out of a field or an element today.
3. Whether to authorize **P0-5** (parameter views). Fact: a function receives a fixed array by value or through `INOUT`, and its length is part of the type.
4. The future of `STR` values without a length. Fact: since card 1 they cannot be printed or compared.
5. Whether writing through element chains is authorized. Fact: `m[1][0]` can be read since card 7; `m[1][0] = v` is rejected.
6. Whether the open findings above are fixed before NCL-BC or stay deferred.

This is the final Stage 2 card report. It does not authorize Stage 3, P0-4, P0-5, NCL-BC, release, or any compiler change.
