# Owner decision: LEX-BC Stage 3 accepted, LEX-BC closure

**Decision ID:** `OD-LEX-BC-CLOSE-01`
**Date:** 2026-12-31
**Addressed to:** the card planner and reviewer, and the implementation agent (Awang)
**Base checked:** `62ae0df` (PR #299), tree `26529e0505a9972bdf3feaf1b1128b91baf1713d`
**Extends:** `OD-LEX-BC-RFC-APPROVAL-01`, `OD-LEX-BC-STAGE3-01`, `OD-LEX-BC-P05-01`
**Commit this file verbatim as:** `docs/governance/lex-bc-closure-owner-decision-20261231.md`

## Owner approval

| Item | Owner entry |
|---|---|
| Section 1: Stage 3 (P0-4 and P0-5) and its final report | **ACCEPT**. Stage 3 is **CLOSED** when PR #299 is merged |
| Section 2: closure of LEX-BC | **APPROVED**. LEX-BC is **CLOSED** when the PR that commits this file is merged |
| Section 3: place of each open finding, and the two status cells in the master roadmap | Directions prepared for the Owner. In force when the Owner gives this file to the agent |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner), by the drafting assistant on the Owner's written instruction of 2026-12-31, 19:54 MYT (UTC+08:00) to review the PR and close Stage 3, and of 20:22 MYT to include the closure of LEX-BC |
| Scope of signature | Stage 3 and LEX-BC. It does not merge a PR and does not authorize NCL-BC code, Stage C or a release |

## 1. Stage 3 is accepted

| Check on `62ae0df` | Result |
|---|---|
| Full test suite | 2,443 passed, 0 failed |
| `make integrity`, `make integrity-release` | PASS |
| `make boot-evidence`, `make boot-e2e` | PASS, exit 33 and expected serial output |
| MOD-01 | `verify` PASS, records identical twice |
| RFC 5.5 workloads | all six proven, in the form that RFC 5.5 sets |
| Random programs for views, text and parts against an independent model, normal and O2 builds | 900 programs, 0 differences |
| Release binary | +0.72% against the RFC reference; the limit is 5% |

Two proofs that RFC section 9 asks for were missing from the Stage 3 tests: the same canonical HIR for the Malay twin, and no new undefined symbol for freestanding and WebAssembly. The reviewer wrote them (`tests/lex_bc_closure.rs`, three tests); all pass without a compiler change. They are committed with this decision.

`compile_generics` is about 6 to 8% slower than `a25cafad`, with noise above 10%. RFC section 8.4 says that such a result is reported and does not gate. It is recorded under `OD-MOD-BC-PERF-PRACTICAL-01` and measured again in card O3.

## 2. Closure of LEX-BC

LEX-BC is closed. Every P0 row (P0-1 to P0-8) is delivered. The conditions of section 8 of the master roadmap:

| Condition | Evidence |
|---|---|
| Functional demonstration | RFC 5.5 workloads, and the default tools `sort`, `count`, `tolerance` and `bytes`, all written in Logicodex |
| Conformance | positive, negative and boundary tests of each card, with independent models |
| Regression | full suite; MOD-01 `verify` |
| Architecture integrity | the semantic-authority and architecture gates in `make integrity` |
| Bilingual evidence | Malay twins; Owner-approved Malay texts; identical HIR in `tests/lex_bc_closure.rs` |
| Reproducibility | the tests, seeds and gates run from a checkout |
| Release qualification | `make integrity-release` and boot tests, for the declared scope |
| Owner authorization | this decision |

The declared scope is hosted Linux x86_64, with freestanding and WebAssembly in their declared limits. This closure is not a release.

`OD-POST-LEX-PLAN-01` comes into force with this closure. Its file is committed in the same PR.

The PR updates these places and no other status text: `current-authority.md`, the status line of `rfc-lex-bc.md`, the final report, `CHANGELOG.md`, and in the master roadmap the LEX-BC status in section 3 and in the table of section 6.1. The active sequence in `current-authority.md` becomes the one of `OD-POST-LEX-PLAN-01`, and the authority gate and its test get the same text.

## 3. Open findings

None is a wrong result or a memory error.

| Finding | Place |
|---|---|
| Missing-field text for `s.zz(1)`; `logicodex_sleep` in a message; `_start` fails only in the linker; the second diagnostic for `Ph<4294967300>`, if it can still be produced | One small diagnostics PR, before Q1 |
| `a[1].f(5)` needs a local first | The same PR, if the repair is small; otherwise N2 |
| No way to ask a `UBAH STR[]` parameter for its capacity | N2, first candidate |
| `match` on an enum with text consumes it; an owned record inside `Option` cannot be read in place | N1 designs an API; no weaker ownership |
| `text_eq` with a literal; array literal or fill only in `let`; `[Some(250); 2]` inference; a text built-in cannot write a struct field directly (`LDX-0075`) | N2, only if a workload needs it |
| `text_append_i64` is signed only | N6 |
| No program arguments | ARG-1 |
| Files that are not UTF-8 | IO-1 |
| `count` is slow without optimization passes | OPT-1 |

---

*End of decision.*
