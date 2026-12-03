# Malay Review W-19-1

- Owner: Ady (`adyabd79`)
- Date: 2026-12-03
- Rows reviewed: 37
- Approved unchanged: 36
- Corrected: 1
- Source decision: A20-1 §3

## Correction

- `cli.profile_service_not_implemented`
- Old draft: `profil \`service\` (reaktor tempatan/kesihatan/metrik) belum dilaksanakan...`
- Final: `profil \`service\` (reaktor tempatan/semakan kesihatan/metrik) belum dilaksanakan...`
- Correction: `kesihatan` → `semakan kesihatan`.

## Review result

Every reviewed key remains in `dict/lang/ms.json`; placeholders and code spellings are unchanged. `dict/lang/ms.review.json` is now `REVIEWED` with an empty `pending` list.

## Glossary binding

Future Malay templates use the A20-1 §3.2 glossary, including `kecacatan`, `penaut`, `servis`, `polisi`, `bahagian belakang`, `pengesahan`, `semakan kesihatan`, `ralat`, `tatasusunan`, `teks bermilik`, `keupayaan`, `sasaran`, `dihoskan`, `masa larian`, `diturunkan`/`penurunan`, `manifes`, and `kamus`. Code names, placeholders, flags, capability names, profile names, paths, and stage names remain unchanged.

## EN-CONTENT follow-ups (A20-1 §3.3; fixed in PR-21, not in PR-20)

- `registry.ffi_struct_needs_layout`, `registry.ffi_enum_needs_representation`: remove "(Sprint 3)", an internal planning term in a user message. English and Malay are updated together in PR-21.
- `cli.actor_runtime_unavailable`: "reserved for Phase B, pthread-based" is verified against the current actor runtime status and the English corrected in PR-21. The Malay is updated with the same glossary.

## Waiver trace

This record closes the W-19-1 review gate recorded by A20-1.1. It does not authorize merge, release, publication, or Stage B closure.
