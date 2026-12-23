# OWNER-QUESTION: LEX-HF-5 rejects a program that used to compile

Status: open. HEAD `91f82bc`, compared with base `95b5c81`. No source was changed.

## Reproduction

```
struct P begin
    t: STR[8];
    n: I64;
end
function main() -> I64 begin
    let a: [P; 1] = [P("a", 4)];
    match a[0].n begin
        4 => begin print 1; end,
        _ => begin print 2; end
    end
    return 0;
end
```

Compiled with `logicodex compile --profile actor`:

| Matched value and arms | `95b5c81` | `91f82bc` |
|---|---|---|
| `a[0].n`, literal arm and `_` | prints 1 | `PartialMoveNotSupported` |
| `a[0].t`, literal arm and `_` | prints 1 | `PartialMoveNotSupported` |
| `a[0].n` or `a[0].t`, `_` only | prints 3 | prints 3 |
| `a[0]` (whole struct), `_` only | prints 3 | prints 3 |

## Cause

`split_root` (`src/hir/lowering/matching.rs:59`) keeps field accesses as a place but
binds everything under them to a temporary. For `a[0].n` it emits
`let temp = a[0]`, which moves an affine struct out of the array.

The focused test (26/26 pass) covers `p.t` and `mk().t`, not a field of an element.

## Question

How should this be resolved?

1. **Repair (recommended).** Keep an index access as a place too, and bind only the
   index (and a non-variable array root) to temporaries. Stays in
   `matching.rs`, needs more than one reserved temporary name, and adds a test for
   the reproduction. No HIR shape, diagnostic or codegen change is expected.
   This has not been prototyped or tested.
2. **Accept the delta.** Keep the rejection and record it in `CHANGELOG.md`.
