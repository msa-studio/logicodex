# Owner decision — LEX-HF-3 unsupported forms

**Decision ID:** `OD-LEX-HF3-FORMS-01`
**Date:** 2026-12-22
**Answers:** `OWNER-QUESTION-LEX-HF3-UNSUPPORTED-LIB-20261222.md`
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `e7cea2f7969c915c465bc0270b660200466a20cd` (LEX-HF-2, PR #231)
**Extends:** `OD-LEX-BC-02` section 2.4
**Commit this file verbatim as:** `docs/governance/lex-hf3-owner-decision-unsupported-forms-20261222.md`, first commit of the HF-3 PR

## Owner approval

| Item | Owner entry |
|---|---|
| Sections 1 to 5, including the Malay text in section 3 | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-22, 15:21 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to provide the solution and sign the approval |
| Scope of signature | This decision only. It does not merge any PR, approve the LEX-BC RFC or authorize LEX-BC implementation. |

---

## 1. Answer: B

`lib/core/memori.ldx`, `lib/core/file.ldx` and `lib/core/ring_buffer.ldx` are not supported library surface. HF-3 may reject their forms in every position. No exception is needed.

This is already the repository's recorded position:

- `docs/architecture/stdlib-migration-status.md` lists all three as `LegacyNotFunctioning`.
- `docs/stdlib/core-trust-state.md` lists them as `LegacySourceOnly`.
- `docs/stdlib/CONTRACT.md` says they must not be presented as stable active stdlib APIs.

**HF-3 does not break them, because they do not compile today.** Each one stops in the parser, before lowering:

| File | Current parser error at |
|---|---|
| `file.ldx` | 8:13 |
| `memori.ldx` | 16:44 |
| `ring_buffer.ldx` | 18:18 |

Do not edit, move or delete these files in HF-3. LEX-00 item 7 decides what happens to them.

---

## 2. Measured impact

The review instrumented every silent fallback in `lower_type_ast`, `lower_stmt_ast` and `lower_expr_ast` on the base commit. It then ran `check` on all 106 tracked `.ldx` files and ran the full test suite (1,381 passed).

- **`.ldx` files that reach a fallback: none.** No library, example or fixture needs a change.
- **Existing tests that reach a fallback: four.** The question did not list them.

| Test | Today | Decision |
|---|---|---|
| `tests/cpb_fixed_array_boundary.rs`: `cpb_slice_parameter_syntax_is_not_a_full_slice_api_claim` | Asserts that an unused `[]I64` parameter passes `check` | Pins the defect. Invert it: expect `UnsupportedConstruct`. Rename it to `cpb_slice_parameter_is_rejected_as_unsupported`. |
| `tests/p1b5_file_io_boundary.rs`: `p1b5_filehandle_is_not_a_contract_backed_file_api_yet` | Expects `TypeMismatch` for `FileHandle` | Still rejected. Change the expected code to `UnsupportedConstruct`. |
| `tests/e2e_pipeline.rs`: `capability_unknown_gate_is_warning_but_passes` | Top-level `service` passes `check` with a warning | **Unchanged.** See 2.1. |
| `tests/e2e_pipeline.rs`: `capability_valid_gate_passes_silently` | Top-level `service` passes `check` | **Unchanged.** See 2.1. |

Changes to the first two tests are authorized. No other existing assertion may be weakened.

The instrumentation sees only code that reaches lowering. A generic function that is never used, or a file that stops in the parser, does not appear in it. Awang still produces the list that `OD-LEX-BC-02` section 2.4 asks for.

### 2.1 Top-level `service`

A `service` declaration is parsed and its capability is checked. It is then dropped, and `compile` produces a program without the service. `docs/runtime/PROFILES.md` says pending profiles must fail loudly. Actors already follow that rule: `check` passes and `compile` reports that the runtime is pending.

Treat `service` the same way:

- **`check`:** unchanged, including the capability warning and error.
- **`compile`, in every output form:** error, using the third message in section 3.
- **`service` inside a function or block:** rejected by section 3, message 2. Today it also skips the capability check.
- In lowering, give top-level `service` its own explicit arm, with a comment that names this decision. It must not share a catch-all arm.

---

## 3. Diagnostics

Messages 1 and 2 use `UnsupportedConstruct`. All three have class `U`.

```text
1. key:     hir.unsupported_type
   params:  type
   English: Error: Type `{type}` is not supported yet
   Malay:   Ralat: Jenis `{type}` belum disokong

2. key:     hir.construct_not_supported_in_block
   params:  construct
   English: Error: `{construct}` is not supported inside a block; move it to the top level of the file
   Malay:   Ralat: `{construct}` tidak disokong di dalam blok; alihkannya ke aras atas fail

3. key:     cli.service_runtime_unavailable
   params:  service
   English: service runtime not available yet: service `{service}` is checked but cannot be compiled. See docs/runtime/PROFILES.md (service profile: runtime-pending).
   Malay:   masa larian servis belum tersedia: servis `{service}` disemak tetapi tidak boleh dikompil. Lihat docs/runtime/PROFILES.md (profil service: masa larian belum tersedia).
```

- `{construct}` is the canonical English keyword: `function`, `struct`, `enum`, `actor`, `extern`, `use`, `service` or `test function`.
- Message 3 follows the same error path as `cli.actor_runtime_unavailable`.
- This decision fixes the Malay text. Record it in `docs/governance/reviews/lex-hf3-malay-review.md`. `ms.review.json` stays `REVIEWED`.

---

## 4. Implementation rules

**Reject before lowering.** `lower_type_ast` has no span and cannot report a diagnostic. Add one read-only check over the AST inside the `hir` lowering entry points, so the CLI and in-process callers get the same result. It must run:

- on the root file and on every imported module;
- before monomorphization, so an unused generic function is also checked.

**What it checks:**

- Types `[]T`, `Buffer<T>` and opaque types, at any depth: locals, parameters, returns, struct fields, enum payloads, casts, array elements, pointers, generic arguments, `Option`, `Result`, channel types, actor parameters and `extern` signatures.
- The constructs in section 3, message 2, inside **any** block. This includes `if`, `while`, `loop`, `match` arms, `unsafe`, and top-level script blocks, not only function bodies.

**What it does not do:** decide any other type rule. `semantic_gate` stays the only meaning authority. This check only says that a form is not implemented.

**Spans.** Use the type or declaration span if the AST has one, otherwise the enclosing statement or declaration. Do not change frozen AST types to add spans.

**Fallback arms.** Replace the final `_ =>` arms in the three lowering functions with explicit arms. A form that should already have been rejected becomes an internal error with the bilingual header, never `Unit`. This includes:

- the unknown unary operator arm in `lower_expr_ast`;
- `_ => 0` for a `HardwareDecl` address in `lower_stmt_ast`. A register must never silently use address 0.

If one of these is reachable from valid source and has no message above, stop and ask.

**Not changed:** top-level `use` and `import`, which the module loader handles, and top-level functions beside script statements. Both stay accepted.

---

## 5. Acceptance

- One negative test per type position and per construct in section 4, each checking code, key and a real span. One Malay/English twin per construct.
- Positive controls: fixed arrays `[T; N]`, `STR[N]`, top-level `use`, a top-level function with script statements, and `check` on a top-level `service`.
- An unused generic function with a `[]T` parameter is rejected. The same form in an imported module is rejected.
- Probes `M_*`, `E03` and `E04` are rejected. So are the probes that relied on `[]I64` to reproduce DF-8: `Q_slice_let2`, `Q_slice_eq`, `Q_slice_struct`, `Q_struct_unit` and `Q_unit_pass`. HF-1 regression tests must keep a form that does not use these types.
- `cargo test --locked`, `make quick`, `make integrity`, `cpb3_api_freeze` and `architecture_fitness` pass.
- **`mod_bc_baseline.sh verify` must pass without a successor baseline.** No corpus member reaches these forms, so no record should change. If one does, stop and ask.
- In `research/mod_bc/baseline-history/LEX-HF-2/successor.json`, `hotfix_merge_commit` is `null`. HF-3 may set it to `e7cea2f7969c915c465bc0270b660200466a20cd`. Change nothing else there.

**For LEX-00, not HF-3:** the guide (`ch01`, `ch17`), `docs/HANDBOOK.md` and `SPECIFICATION.md` still list these modules without saying they do not work. Add this to item 7 of the LEX-00 report.

---

## 6. Next step

Start HF-3 from `e7cea2f` with the failing tests first. After HF-3 merges, continue with LEX-00 under `OD-LEX-BC-02` section 6.

*End of decision.*
