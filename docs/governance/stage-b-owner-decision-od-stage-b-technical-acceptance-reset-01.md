# Owner decision: Stage B technical acceptance reset

**Decision ID:** `OD-STAGE-B-TECHNICAL-ACCEPTANCE-RESET-01`
**Date:** 2026-12-15
**Status:** OWNER-ISSUED / IN FORCE. This is the single authoritative record of the decision; it does not close Stage B, sign for the owner, or record an audit result.
**Owner:** `adyabd79`
**Source:** owner-issued document "Awang — Stage B Acceptance Reset and Final Producer Delivery", reproduced verbatim below (SHA-256 of the source file: `99dfc5163643d975443dd313854077384dddc3724bbe7b1de33ea503c73b3285`).

## Supersession and scope of this record

This record is referenced from `docs/architecture/current-authority.md`. It adds no parallel authority chain. It supersedes, only to the extent stated in the decision text, the following active procedure and readiness rules; every historical file keeps its original content and hashes:

| Earlier record or rule | Effect of this decision |
|---|---|
| LLVM `23.1.7` as an audit *acceptance* requirement (`stage-b-immutable-evidence-snapshot-20261214.json` `llvm_required_by_audit`, `compiler-api-freeze.md` limitations, `stage-b-pr30-cpb3-evidence-matrix-20261214.json` `environment_gate`, D19 reports) | Superseded for qualification: any LLVM `23.1.x` is accepted. `toolchain/llvm.lock.json` stays at `23.1.7` as the default reproducibility pin. The `23.1.6`/`23.1.7` statements are separate historical and current observations. |
| Historical `NOT_ESTABLISHED` reviewer-independence flag (`stage-b-d19-corrective-action-register-20261214.json`, D19 consolidated decision) | Preserved as historical evidence; no longer a procedural blocker. Fresh-session owner appointment plus the reviewer declaration (decision section 7) applies. |
| NQ lane rollup by raw harness status (`closure_gate.py` `LANE_RAW_MISMATCH`, `OD-STAGE-B-FINAL-CLOSURE-01` lane vocabulary) | Raw results `4 PASS / 6 NOT_TESTED` stay unchanged. A versioned current-scope matrix adjudicates applicability; lane status vocabulary adds `PASS_WITH_AUTHORIZED_LIMITATIONS`. `OD-STAGE-B-FINAL-CLOSURE-01` remains in force as the applicability boundary and is not repealed. |
| Closure readiness ordering (technical, audit, owner and PR sequence evaluated as one chain) | Replaced by three independent states: `technical_evidence_ready`, `independent_audit_accepted`, `formal_closure_eligible`. PR-29 before PR-30 sequencing and other audit-dependent documentation steps are `POST_AUDIT_ADMIN`, not technical failures. |
| Generated compiler binary stored under `research/**/results/**` | Generated binaries live in an artifact root outside the scanned tree; original evidence hashes are preserved. |

Not changed: `master-roadmap.md`, M13/M00, `semantic_gate` Meaning Authority, canonical HIR, LLVM as production backend, `D10`-`D19` and `CPB3-1` in `stage-b-decisions-final.json` (no conflict found). MOD-BC and Stage C do not start before formal Stage B closure.

Implementation records (producer side, no closure claim):

- Objective crosswalk and current-scope matrix: `docs/governance/stage-b-ta-crosswalk-and-current-scope-matrix-20261215.json`
- CPB-3 predecessor compatibility: `docs/governance/stage-b-cpb3-predecessor-compat-20261215.json`
- NQ-07 guard-reachability inspection: `docs/governance/stage-b-nq07-guard-reachability-20261215.md`
- Readiness logic: `research/prototypes/mem_b_supplementary_qualification/closure_gate.py`

Formal closure, owner signature and the independent audit remain **PENDING**.

---

# Verbatim owner document

# Awang — Stage B Acceptance Reset and Final Producer Delivery

**Decision:** OD-STAGE-B-TECHNICAL-ACCEPTANCE-RESET-01
**Date:** 2026-12-15
**Recipient:** Awang (implementation and evidence producer)
**Authority:** Effective upon explicit owner issuance; no formal closure or test PASS is implied by this document.

## 1. Purpose and controlling direction

Stop the repeated cycle of qualification, governance reconciliation, and audits that return the same unresolved administrative findings. Establish a finite, proportionate technical acceptance contract for the actual Stage B delivery. The owner authorizes Awang to implement this reset in the governing repository records and associated readiness logic, not merely append another advisory note. HambaAdy shall then perform a bounded independent technical assessment against the effective revised contract.

This decision explicitly supersedes conflicting Stage B audit procedure, toolchain patch-version restrictions for qualification, applicability rollups and closure readiness ordering to the extent stated below. It preserves substantive implemented-profile guarantees, existing historical results, and the architecture. It does not authorize fabricating evidence, hiding a defect, or bypassing genuine technical failures.

Retain M13/M00; `semantic_gate` as sole Meaning Authority; canonical HIR; LLVM as the production backend; freestanding operation without mandatory runtime; approved compatibility contracts; and the master roadmap as sole roadmap authority. Do not begin MOD-BC or Stage C until formal Stage B closure. Do not add production features for the purpose of satisfying this audit.

## 2. Basis and starting evidence

Use the 2026-12-15 `Logicodex-D19-Full-Audit-Report-20261215.md`, Awang's latest successor package and its completion report, plus the actual repository. The report records 95 Cargo result groups, 1,469 passed, zero failed, three ignored; passing boot and showcase E2E; C0 current semantics 12/12 versus historical 11/12; and an isolated closure-gate suite of eight passing tests after fixture correction. These are reported results, not automatic proof of every mandatory technical predicate. Do not add overlapping test counts together.

Expected historical technical SHA: `4d73ae208ff99deac7dbf234c16e3f1d10cbc8c9`. Reported governance HEAD: `c376d7b1a5dc615ddd30e32383e66eb92d8c627d`. Actual repository: `/home/msastudio/logicodex`. Determine the actual successor revision and content manifest before using them. The December 15 replay lacked the original Git commit object and used an ancestry adapter. Do not treat that adapter as proof of source identity; resolve it once using the actual repo or a Git bundle and comparison of relevant source/build inputs. Dirty test/evidence changes may be included in a frozen, hash-bound snapshot. If production code/build inputs change materially, establish a new candidate and rerun affected tests; no blanket restart.

## 3. Replace the acceptance contract with six finite objectives

| ID | Objective | Minimum acceptance evidence |
|---|---|---|
| TA-01 | Candidate integrity and build | Identifiable source snapshot; relevant dependency/build-input identity; actual Logicodex LLVM 23.1.x selection; successful build or verified candidate-bound build plus independent targeted rebuild/reproduction as needed. |
| TA-02 | Semantic correctness and compiler integrity | Existing mandatory test suite, contract tests, C0 semantic acceptance, semantic authority/HIR invariants, representative positive/negative lowering tests. No unexplained material failure. |
| TA-03 | Memory safety and representation | Current-scope NQ/HG evidence, active layout/overflow checks, ownership and aliasing tests, supported ABI and applicable guarantee-floor cells; no known unresolved violation of a mandatory implemented guarantee. |
| TA-04 | Native and freestanding execution | Hosted Linux x86_64 and supported freestanding execution, deterministic failure, normal execution, object/undefined-symbol boundary, relevant boot and E2E results. |
| TA-05 | API stability and Stage B exit | Defined CPB-3 public API inventory; comparison against the actual applicable predecessor contract; compile-time and material behavioral compatibility; B-Q1–B-Q5 and applicable Stage B technical exit predicates. |
| TA-06 | Evidence and readiness reliability | Correct candidate/artifact binding, substantive readiness controls and isolated positive/negative tests; no synthetic approval on the real path. |

Map existing HG-1–HG-7, MEM-B, CPB-3 and Stage B technical predicates to these objectives. Maintain an explicit crosswalk: retain every mandatory substantive guarantee or identify the exact authorized applicability/procedure amendment. Do not silently delete a requirement. One requirement can use existing evidence already recorded for another objective. No separate duplicate test is required simply because evidence appears in multiple documents. Evidence quality is judged by relevance, reproducibility, identity and risk, not report length or number of independent files.

## 4. NQ qualification: fix the decision logic, not the historical data

Historical raw result 4 PASS / 6 NOT_TESTED remains unchanged. Create a versioned current-scope assessment. For every child test record raw result, applicability, rationale, evidence, and closure impact. A mandatory child that is untested or fails blocks the affected objective until resolved; an expressly deferred child retains NOT_TESTED and is excluded from the mandatory denominator. A lane may be `PASS_WITH_AUTHORIZED_LIMITATIONS` only when all applicable mandatory claims are supported. No unsupported PASS, no conversion of raw NOT_TESTED to executed PASS.

| Lane | Current acceptance boundary and action |
|---|---|
| NQ-01, 02, 05, 08 | Reuse independently replayed passing semantic routing, HIR, lowering and determinism evidence if candidate-bound. |
| NQ-03 | Require target contract, layout and object/representation consistency for supported compilation targets. Actual 32-bit execution is deferred unless explicitly promised in the Stage B delivery; static evidence must not be described as execution. |
| NQ-04 | Require risk-based coverage of material reachable checked-arithmetic paths: addition, multiplication, alignment, offsets, stride, nested aggregates and boundary/overflow cases where active. Use an inventory of active paths and existing tests, add focused missing cases only. Do not require an exhaustive theoretical cross-product or unimplemented packed layouts. |
| NQ-06 | Require materially distinct supported scalar and aggregate call/return round-trips and representation checks. No exhaustive matrix of unsupported ABIs or external C FFI. |
| NQ-07 | Apply approved A27-3 contract: correct static attribution, deterministic traps 1001–1005, normal execution, no silent continuation, prohibited-symbol/runtime checks. Resolve the 1002–1004 per-fixture guard-reachability gap by a documented inspection of fixture inputs and LLVM control flow plus targeted execution; automation is optional if manual evidence is reproducible and convincing. Guard presence alone is insufficient. No numeric recovery from a generic trap is required. |
| NQ-09 | Demonstrate implemented ownership, move, borrowing, aliasing and lifetime guarantees through existing property, negative, integration and soundness suites, plus targeted counterexamples where a material claim lacks evidence. Do not require a novel whole-language formal proof or exhaustive proof of all programs unless an existing substantive guarantee explicitly demands it; escalate such a conflict once. |
| NQ-10 | Confirm the authoritative host/native comparison contract and reproduce the relevant bounded Linux x86_64 parity evidence. Hosted/freestanding comparison is acceptable only if it actually establishes the required claim. Non-host native execution is deferred when outside the delivery boundary. |

Use the existing 30-cell guarantee-floor matrix. Preserve seven opt-in-runtime cells as DEFERRED_NOT_IMPLEMENTED and three U/X applicability cells subject to verification. Demonstrate implemented-profile static/runtime guarantees; record fail-closed behavior where relevant for unavailable features. Do not demand implementation of the deferred opt-in runtime, regions, reference counting, external C ecosystem, or future target execution. Keep a single deferred register with activation prerequisites. Authorized out-of-scope deferrals do not prevent technical acceptance; in-scope soundness defects do.

## 5. Resolve the reported integrity failure without redesigning the compiler

Awang shall inspect the version-reference scanner and generated compiler artifact at `research/prototypes/mem_b_supplementary_qualification/results/4d73ae208ff99deac7dbf234c16e3f1d10cbc8c9/inputs/logicodex`. Preserve original evidence and hash, then place generated binaries in a separate artifact root outside the scanned source tree. Update runner/manifest references consistently. If the scanner requires correction, use a narrowly defined generated-binary classification, retain version checks on actual source/text, and add one regression proving a real stale text reference is still rejected. Do not broadly exclude source or suppress real failures.

Run the existing integrity gate against the final snapshot with durable logs, adequate execution time and separately recorded subgate exits. If the command tool cannot accommodate the umbrella command, execute the same required subgates individually with identical inputs and record every result. Under this owner amendment, complete equivalent subgate evidence is acceptable for technical readiness, but the historical wrapper failure remains recorded and the wrapper must not be labeled PASS unless it actually passes. CI/merge requirements remain applicable. Do not repeatedly run the entire Cargo suite if a complete candidate-bound run is already valid and only an artifact placement or documentation change needs revalidation.

## 6. Toolchain acceptance reset

Any LLVM 23.1.x patch release is acceptable for Stage B qualification. The default development/CI reproducibility lock may remain at 23.1.7; the audit acceptance policy is a version family, not a requirement to change the project's default pin. Implement this distinction in the relevant authority and validation logic. Record the actual version used by Logicodex's LLVM dependency, not merely Rust's bundled LLVM or the default system `llvm-config`. Use explicit environment selection and build/link logs. Record archive/library hashes where applicable and compiler binary hash. A differing binary hash across legitimate builds is not itself a failure; verify source/build relationship and material behavior. Reuse Awang's historical first-trust PR #187 attestation record if it matches the actual relevant artifact; no repeated attestation ceremony is required for the same verified archive. For another 23.1.x artifact, use a trusted distribution/release and available integrity checks; note missing supply-chain assurance as a limitation rather than a technical closure blocker unless a genuine integrity discrepancy or malicious artifact is indicated. Do not claim an attestation was independently verified if it was not. Reconcile stale 23.1.6/23.1.7 statements as separate historical/current observations. No privileged system changes without authority.

## 7. Independent audit reset

Owner appointment of a reviewer in a fresh session without previous-session memory is sufficient for the procedural appointment requirement. The reviewer makes a concise declaration of fresh-session operation, no known material implementation/evidence-preparation involvement in the present assessment, and any known actual conflict. Do not demand proof of a negative across all historical AI sessions, or reject the reviewer solely because an old report said NOT_ESTABLISHED. Preserve old reports as historical evidence. Fresh-session appointment is an owner-approved process convention, not proof of absence of an actual conflict; disclose known material involvement and do not falsely claim human external certification. HambaAdy can independently reproduce/review evidence, must not fix candidate code, and must issue his own conclusions. One consolidated audit is sufficient.

Use risk-based review: reuse verified candidate-bound logs and reproduce material/high-risk claims or uncertain evidence. No repeated full suite solely to satisfy a duplicate report requirement. If delegation fails, use available tools or execute directly. Produce a final report even with CHANGES_REQUIRED. The report must list exact technical findings, evidence, risk and minimum corrective action, not merely quote a historical aggregate. An actual missing mandatory test is a finding, not an administrative formality.

## 8. CPB-3 and closure sequencing: eliminate circular prerequisites

Technical readiness must be decidable before the audit and owner signature. CPB-3 candidate acceptance requires the inventory of intended public surfaces, applicable predecessor signature/compatibility comparison, and risk-based behavioral evidence. Awang reports 52 inventory items; verify completeness against the intended public contract rather than treating count or smoke test alone as proof. An accidental internal public symbol need not become a new supported API if excluded by the approved contract; do not silently remove previously promised APIs. Resolve any active compatibility break or obtain the actual applicable decision. Formal API freeze, owner signature, PR merges and publication occur after technical acceptance; their absence is not a reason to fail the pre-signature technical audit. Prepare PR-29 and PR-30 in parallel; retain the PR-29 then PR-30 formal sequence.

Maintain three separate states:

1. `technical_evidence_ready`: mandatory technical objectives supported, authorized deferred items excluded, no unresolved blocking technical finding. Does not require audit PASS or owner signature.
2. `independent_audit_accepted`: qualifying reviewer confirms the technical objectives on the exact candidate/evidence snapshot. Does not require owner signature or formal API freeze.
3. `formal_closure_eligible`: technical readiness and audit acceptance plus explicit owner authorization and applicable PR/CI requirements. Eligibility is not actual merge or closure.

Evaluate these states independently with stable reasons. Reuse existing gate implementation; correct only discrepancies. Test one isolated positive baseline and single-field negative controls for missing mandatory evidence, unauthorized deferral, candidate/artifact mismatch, missing audit and missing owner approval. Reuse the already reported P1/P2 and N1–N16 results where identity/coverage is valid; do not introduce another escalating quota. Synthetic controls must never authorize the real closure path. Report audit-dependent Stage-B-10 and documentation/sequence steps as pending administrative actions where applicable, not failed technical predicates.

## 9. Awang implementation — one bounded delivery before HambaAdy

1. Read the effective master roadmap, decision registry, RFC-B-MEM, Replan R2, A27-3, A-TC2-1, OD-STAGE-B-FINAL-CLOSURE-01 and existing closure evaluator. Record this owner decision once in the authoritative hierarchy, then update conflicting active references or add explicit supersession pointers. Preserve historical files and raw records. Update only the minimum machine-readable policies and evaluator logic needed; do not create another parallel authority chain.
2. Build a single objective crosswalk and current-scope NQ/HG/floor matrix. Mark each item `SATISFIED`, `DEFERRED_AUTHORIZED`, `OPEN_TECHNICAL`, or `POST_AUDIT_ADMIN` with specific evidence. Complete the finite residual mandatory checks, especially active arithmetic coverage, freestanding guard reachability, host/native contract and CPB-3 compatibility if still unsupported. Do not rerun the unchanged historical harness as a substitute for adjudicating applicability.
3. Fix artifact placement, verify final source identity against the Git candidate, and establish actual LLVM 23.1.x build inputs. Supply Git bundle/commit access or verifiable snapshot comparison. Reconcile current toolchain status and stale active authority fields, including historical independence flag not being a current procedural blocker. Validate final integrity subgates and gate controls. Bind valid evidence to final manifest; preserve earlier hashes and provenance.
4. Deliver a single frozen successor package, concise status report and objective matrix. List exact remaining material blockers, if any; do not claim audit PASS or sign for the owner. No new broad qualification programme, no repeat general authorization request. Commit/push only within existing authority and applicable gates; formal closure is separate.

## 10. Handoff to HambaAdy

Complete the producer work before commissioning the audit. Deliver one frozen successor package (or a clearly identified update to the existing 42.9 MB package), the effective owner amendment and objective crosswalk, actual repository access or a Git bundle, and a concise completion report. Include exact source and evidence identities, actual LLVM version, logs, authorized deferrals, and any remaining material technical gap. Do not issue the independent verdict yourself. HambaAdy has a separate audit mandate using the same six objectives.

## 11. Exit and owner decision

The next owner checkpoint is one concise request containing the candidate SHA, frozen manifest identity, six objective verdicts, independent MEM-B/CPB-3/Stage B conclusions, residual authorized limitations, and genuine blocking findings if any. A technically satisfactory audit does not require all future capabilities to be qualified. On explicit owner approval, Awang records approval, follows PR-29 then PR-30, performs applicable CI/merge steps and verifies final authority consistency before MOD-BC. Do not manufacture retrospective results. If a genuine mandatory guarantee cannot be demonstrated, the owner may choose remediation or an explicitly scoped delivery change, not a false PASS.

**End state:** finish the agreed Stage B delivery with defensible technical evidence and minimal necessary governance; stop expanding the audit programme.

**Awang: implement the acceptance reset and finish the bounded producer delivery. Do not return another general proposal.**
