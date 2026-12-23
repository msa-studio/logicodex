# OWNER-QUESTION: LEX-HF-5 still rejects programs that `95b5c81` compiles

Status: open. HEAD `cf24069`, compared with base `95b5c81` and with `de6fa83`
(before `OD-LEX-HF5-PLACE-01` was implemented).

`OD-LEX-HF5-PLACE-01` is implemented and its Section 3 tests pass. Its Section 5
stop condition is met: the programs below compile on base and are still rejected.

## Reproductions

```
struct P begin
    t: STR[8];
    n: I64;
end
function eat(SINK p: P) begin
    print 7;
end
function main() -> I64 begin
    let a: [P; 1] = [P("a", 4)];
    let p: P = P("a", 4);
    let k: I64 = 0;
    <prefix>
    match <value> <arms>
    return 0;
end
```

`_` arm only is `begin _ => begin print 1; end end`. Compiled with
`--profile actor`; base prints 1 (7 then 1 for `eat(p)`) in every row of the
first table.

### A. `_`-only matches that are now rejected

| Prefix | Value | `de6fa83` | `cf24069` |
|---|---|---|---|
| | `a[0].zz` | prints 1 | `TypeMismatch` |
| | `P("a", 4).zz` | prints 1 | `TypeMismatch` |
| | `a[5].n` | `IndexOutOfBounds` | `IndexOutOfBounds` |
| | `a[zz].n` | `UnknownName` | `UnknownName` |
| | `a[true].n` | `TypeMismatch` | `TypeMismatch` |
| `let b = a;` | `a[0].n` | `UseAfterMove` | `UseAfterMove` |
| `eat(p);` | `eat(p)` | `UseAfterMove` | `UseAfterMove` |
| | `nope()` | `UnknownFunction` | `UnknownFunction` |
| | `zz + 1` | `UnknownName` | `UnknownName` |
| | `1 + "a"` | `TypeMismatch` | `TypeMismatch` |

Also, `compile --target wasm` of `match a[k].n` with only a `_` arm compiles on
base and is now `RuntimeFailureUnavailableOnTarget` (same on `de6fa83`).
Freestanding and hosted still compile.

Cause: base never lowered a `_`-only value, so nothing in it was checked. Rule 5
and DF-11 evaluate it once, so `semantic_gate` now checks it. A variable or a
field of a variable (`zz`, `p.zz`) is still not evaluated and still compiles.

### B. Rule 3 turns a compile error into a runtime trap

Not a new rejection, but a diagnostic change the decision did not intend.

| Value, with a literal arm and `_` | `95b5c81` and `de6fa83` | `cf24069` |
|---|---|---|
| `a[-1].n` | `IndexOutOfBounds` | runtime 1001 |
| `a[1 + 5].n` | `IndexOutOfBounds` | runtime 1001 |

Cause: `-1` and `1 + 5` are not literals, so rule 3 binds them, and the
constant-index check (`semantic_gate/arrays.rs`) no longer sees a constant.

## Questions

**A. Are these rejections accepted?**

1. **Accept and record (recommended).** Add to `CHANGELOG.md` that a `_`-only
   value is now checked like any other expression, including on `wasm`. Every
   row is an error the compiler reports when the same value is read elsewhere.
2. **Keep base acceptance.** Name which rows must compile. They cannot both be
   evaluated once and go unchecked, so this conflicts with rule 5 and DF-11 and
   needs a new rule.

**B. Should constant integer indexes stay unbound?**

1. **Yes (recommended).** In rule 3, treat literals, negation and `+ - *` over
   them as literal. They have no side effects and `INOUT` cannot change them.
   Stays in `matching.rs`. Not prototyped.
2. **No.** Keep rule 3 as written and record the change in `CHANGELOG.md`.

## State

- `lex_hf5_match_once`: 35 passed, 0 failed.
- `make integrity` on `cf24069`: `full_integrity=PASS`.
- `mod_bc_baseline.sh verify`: PASS, records identical to the baseline.
- Nothing pushed; no PR.
