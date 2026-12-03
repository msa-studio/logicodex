# Logicodex Stage B — Amendment A20-1: PR-20 (NR-2 M3) scope, Malay review decisions (W-19-1), and PR-19 gate record

**Date:** 2026-12-03
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `670983d` (#169, PR-19 merged)
**Commit as:** `docs/governance/stage-b-pr20-amendment-a20-1.md` (first commit of `feat/stage-b-pr20-nr2-m3-20261203`)
**PR order:** unchanged. One item (Diagnostic field privacy) moves from PR-20 to PR-21.
**Status:** OWNER DECISION — includes the owner's Malay review decisions for the 37 pending keys (section 3). Effective when committed or handed to the agent by the owner.

---

## 1. Facts at `670983d`

| Item | State |
|---|---|
| PR-19 (#169) | Merged by the owner with `dict/lang/ms.review.json` = `DRAFT_NOT_REVIEWED`, **37** pending keys. A19-1 §2.5 said PR-19 would not merge with pending keys |
| Catalog | 161 canonical keys, 161 Malay templates |
| `Diagnostic` | Defined in `src/span.rs` with public `message_ms` / `message_en`; PR-21 is planned to change `Diagnostic` (template + structured fields) |
| M3 files | `src/semantic.rs`, `src/semantic/type_checker.rs`, `src/net/*`, `src/tier2/*` still contain in-source bilingual or English literals |

---

## 2. Decisions

### A20-1.1 — Record the PR-19 gate waiver

The owner's merge of #169 is recorded as waiver **W-19-1**: "PR-19 merged with 37 Malay templates pending review; review completed by this amendment and applied as the first code commit of PR-20." No other PR-19 condition is waived.

### A20-1.2 — Apply the owner's Malay review first

- The owner's decisions for all 37 keys are in **section 3** of this document. They are final.
- The agent applies them exactly as the **first code commit** of PR-20 (`chore: apply owner Malay review W-19-1 (A20-1)`):
  1. Update `dict/lang/ms.json` with the final Malay text in section 3 (only row 11 changes; all other rows keep the current draft).
  2. In `dict/lang/ms.review.json`: empty `pending`, set `status` to `REVIEWED`.
  3. Commit `docs/governance/reviews/malay-review-w19-1.md` containing: owner, date (2026-12-03), 37 rows reviewed, 36 approved unchanged, 1 corrected (row 11), the glossary in section 3.2, and the EN-CONTENT follow-ups in section 3.3.
- Byte check: after the commit, rendering every one of the 37 keys gives exactly the section 3 Malay text; no placeholder changed.

### A20-1.3 — Authorize catalog migration for M3 sites

PR-20 may add and change:

- `dict/messages.json`, `dict/lang/ms.json`, `dict/lang/ms.review.json` (new M3 keys start as pending; the agent drafts Malay using the section 3.2 glossary; the owner reviews them before PR-20 merges, same procedure);
- `docs/governance/nr2-message-classification.json` (M3 sites);
- `docs/governance/stage-b-known-lowering-gaps.json` (only if an M3 site is class R).

**Classification rule for M3 files:** a site is **U** only if some `logicodex` CLI command path can show it to a user. Code not reachable from any CLI command — proven with a call-graph/grep note per file in the classification file, not assumed — is **I** (developer text, English allowed, no Malay needed). Candidates to prove: the legacy analyzer `src/semantic.rs` (`LegacyReferenceOnly`), `src/net/*`, `src/tier2/*`. Malay text currently in those files is removed from Rust source in either case (NR-3 rule 3): reachable sites move to the catalog; unreachable sites become English-only developer text.

### A20-1.4 — Move `Diagnostic` field privacy to PR-21

Making `message_ms` / `message_en` private needs `src/span.rs` and every consumer, and PR-21 rewrites `Diagnostic` to `template` + `fields`. Doing both separately would change the same struct twice.

- **PR-20:** no change to `src/span.rs`. "User-facing text only from catalog keys" is enforced by a source-scan test (A20-1.5).
- **PR-21:** adds field privacy together with structured fields; afterwards `Diagnostic` can be built only from a catalog key and fields.

### A20-1.5 — PR-20 enforcement test (`tests/nr3_enforcement.rs`)

1. No Malay word (fixed word list + allow-list file `tests/fixtures/nr3_allowlist.txt`) in any Rust string literal under `src/`, except `src/lexer.rs` alias tables.
2. Every user-facing message site is listed in `nr2-message-classification.json` as class U with a catalog key that exists; every U key has a Malay template.
3. English literals passed to `Diagnostic` construction or user-facing CLI output exist only at sites classified I.
4. Every class R entry appears in `stage-b-known-lowering-gaps.json`.
5. `dict/lang/ms.review.json` has `status: REVIEWED` and an empty `pending` list.
6. `ms != en` for every key; placeholder sets match in both languages.

### A20-1.6 — PR-20 file scope

| File | Change |
|---|---|
| `docs/governance/stage-b-pr20-amendment-a20-1.md` | This document |
| `docs/governance/reviews/malay-review-w19-1.md` | Review record (A20-1.2) |
| `dict/messages.json`, `dict/lang/ms.json`, `dict/lang/ms.review.json` | A20-1.2, A20-1.3 |
| `docs/governance/nr2-message-classification.json`, `docs/governance/stage-b-known-lowering-gaps.json` | A20-1.3 |
| `src/semantic.rs`, `src/semantic/type_checker.rs`, `src/net/*`, `src/tier2/*` | Migrate U sites to catalog keys; unreachable sites become English-only developer text |
| `src/messages.rs` | Only if a render helper is needed for these files |
| `tests/nr3_enforcement.rs`, `tests/fixtures/nr3_allowlist.txt` | New (A20-1.5) |
| Existing tests | SR-1 mechanical; `OUTPUT-CHANGED` list for any user-visible text change |

Not in scope: `src/span.rs`, `Diagnostic` shape, English wording changes (see 3.3).

### A20-1.7 — Merge conditions

- Section 3 applied; `ms.review.json` `REVIEWED` and empty (including any new M3 keys, after owner review).
- Enforcement test green; full suite, `make quick`, `make integrity` pasted.
- Review records committed (two reviews if > 1,000 changed lines).
- Owner merge instruction; `Check waivers:` for any red check; no pending checks.

---

## 3. Owner Malay review decisions (37 keys)

### 3.1 Decision rule applied

The owner chose **glossary option A** for terminology, and the reviewer's suggestion where it is not a glossary term. Result: **36 keys keep the current draft unchanged; 1 key (row 11) is corrected.** No placeholder changes.

| # | Key | Final Malay template | Change |
|---|---|---|---|
| 1 | `registry.ffi_struct_needs_layout` | Jenis struct dalam FFI memerlukan layout eksplisit (Sprint 3) | unchanged |
| 2 | `registry.ffi_enum_needs_representation` | Jenis enum dalam FFI memerlukan perwakilan eksplisit (Sprint 3) | unchanged |
| 3 | `registry.ffi_result_needs_abi_contract` | Jenis Result dalam FFI memerlukan kontrak ABI eksplisit sebelum melintasi FFI | unchanged |
| 4 | `registry.ffi_option_needs_abi_contract` | Jenis Option dalam FFI memerlukan kontrak ABI eksplisit sebelum melintasi FFI | unchanged |
| 5 | `registry.ffi_owned_text_rejected` | Jenis teks bermilik (STR[N]) tidak boleh melintasi FFI dalam Stage B | unchanged |
| 6 | `registry.ffi_never_rejected` | Jenis Never tidak boleh digunakan dalam FFI | unchanged |
| 7 | `registry.ffi_unknown_rejected` | Jenis Unknown tidak boleh digunakan dalam FFI | unchanged |
| 8 | `cli.internal_compiler_error` | Ralat dalaman pengkompil: ini ialah kecacatan dalam pengkompil Logicodex, bukan dalam program anda. Sila laporkannya dan sertakan baris perincian di bawah. | unchanged (glossary A: *kecacatan*) |
| 9 | `cli.unknown_profile` | profil tidak dikenali `{profile}` (dijangka: bare, std, safe, actor, service) | unchanged |
| 10 | `cli.profile_safe_not_implemented` | profil `safe` (penguatkuasaan keupayaan) belum dilaksanakan; jenis keupayaan wujud tetapi tidak dikuatkuasakan semasa larian. Gunakan `--profile std` (print + sleep + yield) atau `--profile bare`. Lihat docs/runtime/PROFILES.md untuk kesediaan profil semasa. | unchanged |
| 11 | `cli.profile_service_not_implemented` | profil `service` (reaktor tempatan/semakan kesihatan/metrik) belum dilaksanakan. Gunakan `--profile std` (print + sleep + yield) atau `--profile bare`. Lihat docs/runtime/PROFILES.md untuk kesediaan profil semasa. | **corrected**: *kesihatan* → *semakan kesihatan* (health check) |
| 12 | `cli.unknown_grant_capability` | keupayaan tidak dikenali `{capability}` untuk --grant; dijangka salah satu: console, storage.read, storage.write | unchanged |
| 13 | `cli.manifest_error` | ralat manifes: {error} | unchanged |
| 14 | `cli.write_runtime_assembly_failed` | gagal menulis assembly masa larian {path} | unchanged |
| 15 | `cli.write_actor_runtime_failed` | gagal menulis sumber masa larian actor {path} | unchanged |
| 16 | `cli.module_loading_failed` | pemuatan modul gagal: {error} | unchanged |
| 17 | `cli.hir_lowering_failed` | penurunan HIR gagal: {details} | unchanged |
| 18 | `cli.actor_runtime_unavailable` | masa larian actor/saluran belum tersedia: program ini menggunakan `{op}`, yang dihuraikan dan dijana kodnya tetapi tiada bahagian belakang masa larian dalam binaan ini (dikhaskan untuk Phase B, berasaskan pthread). Ia lulus semakan jenis (`check` lulus), tetapi tidak boleh dipautkan menjadi fail boleh laku. Lihat docs/runtime/PROFILES.md (profil actor: menunggu masa larian). | unchanged (glossary A: *bahagian belakang*) |
| 19 | `cli.wasm_raylib_unsupported` | sasaran WASM tidak menyokong fungsi grafik Raylib ({count} ditemui: {names}). Gunakan WebGL atau Canvas API melalui hos WASM sebagai gantinya. | unchanged |
| 20 | `cli.write_security_plan_failed` | gagal menulis pelan pengesahan keselamatan {path} | unchanged (glossary A: *pengesahan*) |
| 21 | `cli.write_freestanding_plan_failed` | gagal menulis pelan sasaran freestanding {path} | unchanged |
| 22 | `cli.read_source_failed` | gagal membaca fail sumber Logicodex {path} | unchanged |
| 23 | `cli.load_dictionary_failed` | gagal memuatkan kamus {path} | unchanged |
| 24 | `cli.source_extension_required` | fail sumber Logicodex mesti menggunakan sambungan rasmi .ldx: {path} | unchanged |
| 25 | `cli.linker_invoke_failed` | gagal memanggil penaut `{linker}` | unchanged (glossary A: *penaut*) |
| 26 | `cli.linker_failed` | penaut `{linker}` gagal dengan status {status} | unchanged (glossary A: *penaut*) |
| 27 | `cli.capability_check_failed` | semakan keupayaan gagal:\n  {errors} | unchanged |
| 28 | `cli.capability_malformed` | servis '{service}' mempunyai keupayaan yang salah bentuk '{capability}' (dijangka Domain.Operation) | unchanged (glossary A: *servis*) |
| 29 | `cli.capability_not_standard` | amaran: servis '{service}' memerlukan '{capability}', yang tiada dalam kosa kata keupayaan piawai | unchanged (glossary A: *servis*) |
| 30 | `codegen.failure_action_unsupported_hosted_target` | tindakan kegagalan masa larian {what} tidak dilaksanakan untuk sasaran dihoskan ini `{native_triple}` (hanya Linux x86_64 ditakrifkan oleh polisi D1); {feature} ditolak sehingga polisi bagi setiap sasaran wujud | unchanged (glossary A: *polisi*) |
| 31 | `codegen.failure_action_unsupported_wasm` | tindakan kegagalan masa larian {what} tidak dilaksanakan untuk sasaran wasm; {feature} ditolak sehingga polisi bagi setiap sasaran wujud | unchanged (glossary A: *polisi*) |
| 32 | `codegen.callable_signature_type_unsupported` | laluan codegen tidak disokong: jenis {kind} belum diturunkan dalam tandatangan callable | unchanged |
| 33 | `codegen.global_symbol_unsupported` | laluan codegen tidak disokong: ungkapan simbol global belum dilaksanakan | unchanged |
| 34 | `codegen.array_literal_not_local_initializer` | laluan codegen tidak disokong: literal tatasusunan hanya disokong sebagai penginisialan tempatan bertaip | unchanged |
| 35 | `codegen.text_array_element_unsupported` | laluan codegen tidak disokong: elemen tatasusunan teks bermilik (STR[N]) belum diturunkan dalam Stage B | unchanged |
| 36 | `codegen.color_constructor_literal_only` | laluan codegen tidak disokong: pembina Color pada masa ini memerlukan argumen bait literal | unchanged |
| 37 | `codegen.print_owned_text_needs_hosted_target` | laluan codegen tidak disokong: `print` bagi teks bermilik memerlukan sasaran dihoskan Linux x86_64 | unchanged |

Row 27: `\n  ` means the existing newline and two-space indent; keep the current string exactly.

### 3.2 Malay glossary (option A) — binding for all future templates

| English | Malay (use) |
|---|---|
| defect / bug | kecacatan |
| linker | penaut |
| service | servis |
| policy | polisi |
| backend | bahagian belakang |
| attestation | pengesahan |
| health check | semakan kesihatan |
| error | ralat (prefix *Ralat:* where the English has *Error:*) |
| array | tatasusunan |
| owned text | teks bermilik |
| capability | keupayaan |
| target | sasaran |
| hosted | dihoskan |
| runtime | masa larian |
| lowered / lowering | diturunkan / penurunan |
| manifest | manifes |
| dictionary | kamus |

Never translated: code names and keywords, placeholders `{…}`, CLI flags, capability names (`console`, `storage.read`, `storage.write`), profile names, file paths, roadmap stage names (*Stage B*, *Phase B*).

### 3.3 EN-CONTENT follow-ups (fixed in PR-21, not in PR-20)

| Key | Issue |
|---|---|
| `registry.ffi_struct_needs_layout`, `registry.ffi_enum_needs_representation` | Remove "(Sprint 3)" — internal planning term in a user message (English and Malay updated together in PR-21) |
| `cli.actor_runtime_unavailable` | "reserved for Phase B, pthread-based" — verify against the current actor runtime status and correct the English; update Malay with the same glossary |

---

## 4. Effects on other PRs (order unchanged)

| PR | Change |
|---|---|
| PR-21 | Adds `Diagnostic` field privacy (moved from PR-20); fixes the section 3.3 EN-CONTENT items in both languages (new Malay text goes through the same owner review); relaxes PR-20 source-scan rule 3 once the type guarantees it |
| PR-22 | Freezes catalog keys after PR-21, including the reviewed Malay keys and the glossary |
| PR-30 | NR-3 closure predicate: `ms.review.json` `REVIEWED` and empty; enforcement test green; W-19-1 closed |
