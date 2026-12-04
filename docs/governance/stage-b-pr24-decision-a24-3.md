# Logicodex Stage B — PR-24 Decision A24-3 (owner, technical)

**Date:** 2026-12-05
**Answers:** the external review at HEAD `e2903100e57e470079d96ece2752ad1289af1056`, remaining blocker F-FUZZ-001
**Base check:** `origin/main` is still `0cc01c5`. No rebase is needed.
**Decision:** **Resolution 1.** Move the fix to the panicking function, `Parser::previous`. The current `Parser::parse` placement is **not** authorized as the fix.

---

## 1. Technical reason

From `src/parser.rs` at `0cc01c5`:

```rust
fn previous(&self) -> &Token { &self.tokens[self.current - 1] }   // ~1935
fn advance(&mut self) -> &Token { if !self.is_at_end() { self.current += 1; } self.previous() }
```

- **The defect.** `previous()` is not total. When no token has been consumed (`current == 0`), `current - 1` underflows. With debug assertions this panics as an overflow; in release it wraps and then panics on the index.
- **Why fixing `previous()` is better.** `previous()` has about 30 call sites. `advance()` reaches it even at end of input without having moved: a token stream of only `Eof` with `current == 0` panics. A guard in `parse()` removes only the input *shape* the fuzzer happened to find. Every other path that reaches `previous()` before the first consume stays a panic. Fixing `previous()` closes all of them, satisfies the A24-1 C1 rule (the fix is inside the panicking function), and needs no scope exception.
- **The same defect in a sibling.** `previous_statement_end()` (~408–414) has the same defect: `self.tokens[index - 1]` with `index == 0`. It is a direct helper on the same token-cursor path and uses the same pattern, so fix it together (D24-3.2).

## 2. Required change

- **D24-3.1. Fix in `Parser::previous`.**
  ```rust
  /// The last consumed token. Before the first consume there is none; the
  /// first token stands in so diagnostics always have a valid span. Total:
  /// never panics for a token stream produced by `Lexer` (which always ends
  /// in `Eof`).
  fn previous(&self) -> &Token {
      &self.tokens[self.current.saturating_sub(1)]
  }
  ```
- **D24-3.2. Fix in `Parser::previous_statement_end`.** Use the same rule: walk back with `index > 0`, as today, then return `self.tokens[index.saturating_sub(1)].clone()`. Nothing else in that function changes.
- **D24-3.3. Remove the `Parser::parse` guard** that was added for F-FUZZ-001, with one exception. You may keep it only if it emits an existing catalog diagnostic that A24-1 rev2 §6 C1(b) already allows **and** the outcome stays identical when the guard is removed (check by trying). Either way, record in the PR body which case applied. The goal is one mechanism, at the root.
- **D24-3.4. No other parser changes.** No change to the nesting guard (D24-6.1, already accepted), to grammar, or to any other function. Leave `Parser::new` with an empty `Vec` (no `Eof`, a library-API precondition the lexer always meets) **unchanged**. Record it as **CPB-3 API freeze input** in `stage-b-fuzzing.md` (one line). It is not reachable from any fuzz target.

## 3. Tests

1. **Unit tests** in the existing `#[cfg(test)] mod tests` of `src/parser.rs`, which have private access:
   - `Parser::new(vec![Eof token]).previous()` does not panic and returns the `Eof` token;
   - `advance()` on that parser does not panic;
   - `previous_statement_end()` with `current == 0` does not panic.
2. **Regression input.** `fuzz/regressions/parser/f-fuzz-001.ldx` stays. Its root test, which runs through the binary, must:
   - give a normal outcome (exit with a catalog diagnostic, or success), with no panic and no ICE;
   - give the same outcome before and after removing the `parse()` guard. If it differs, report it; don't adjust.
3. **Full re-run.**
   - full suite, `make quick` and `make integrity`;
   - `tests/fuzz_pipeline_parity.rs`;
   - one local two-run fuzz pass under A24-2 D24-4.2 (rev). `INITED` must be equal; coverage is reported only.
   - Earlier fuzz evidence from `e290310` does not carry over, because the parser changed.

## 4. Record

- **PR body.** Update the F-FUZZ-001 entry: class C1, root cause `previous()` underflow at `current == 0`, fix in `previous()` + `previous_statement_end()` (A24-3), guard removed or kept with the reason.
- **Decision file.** Commit this decision as `docs/governance/stage-b-pr24-decision-a24-3.md`.
- **CHANGELOG.** Still one CHANGELOG entry for the PR; add one line about F-FUZZ-001 to it.

## 5. After the fix

- Fresh technical review at the new HEAD.
- Then the A24-2 §1 push and draft-PR sequence: run R1 without the label, then R2 with it, then a re-run of R1.
- No other change to scope, bounds or allowlist. Merge stays owner-only.
