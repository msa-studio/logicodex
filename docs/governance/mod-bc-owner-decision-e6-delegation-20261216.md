# Owner decision — E6 delegation: Awang creates and verifies the off-machine evidence copy

**Decision ID:** `OD-MOD-BC-E6-DELEGATION-01`
**Revision:** 2 (2026-12-16) — supersedes revision 1 in full
**Owner and uploader:** GitHub account **`msa-studio`** — the owner's main admin account — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Applies to:** MOD-00b, PR #198, entry gate E6 of `OD-MOD-BC-A-MOD-1`
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-e6-delegation-20261216.md`, in PR #198.

---

## 0. What changed in revision 2

1. **Identity.** `msa-studio` is the owner's main admin account and acts as both owner of record and uploader for E6. Earlier MOD-BC and Stage B records signed `adyabd79` belong to the same owner; this decision does not re-sign or change them.
2. **Member-count criterion corrected.** Revision 1 required `tar -tzf … | wc -l` to print `109`. That was wrong: the evidence index counts **regular files** (108 evidence files + `ARCHIVE-MANIFEST.json` = 109), while `tar -tzf` also lists directory entries. Awang's observation — 109 regular files + 24 directories = 133 entries, hash and size exact — is consistent with the evidence index. The criterion in section 4 now checks file types separately and adds the manifest hash.
3. **Resume, do not recreate.** Draft release `484813883` (tag `evidence-stage-b-20261216`, unpublished) already holds the uploaded archive. Awang verifies that draft; no new upload is needed.

The OWNER-QUESTION posted in PR #198 about the member count is answered by this revision.

## 1. Decision

The owner delegates to Awang the creation, upload and verification of the off-machine copy of the Stage B evidence archive, using the `gh` session signed in as **`msa-studio`** on the owner's machine.

This **amends** the earlier MOD-00b owner decision (section 4.2 "Awang does not upload, publish or create releases" and section 4.5 "Do not create, publish, edit or delete any GitHub release") **for this one draft release only**.

It also **clarifies** the work order approval ("This approval does not authorise … any release"): a draft evidence release that is never published is an evidence-storage record, not a software release. Every other release action stays forbidden.

## 2. Authorised actions — exactly these

| # | Action | Limit |
|---|---|---|
| 1 | Verify the existing draft release `484813883` | Repository `msa-studio/logicodex`, tag `evidence-stage-b-20261216` |
| 2 | Download the archive asset back from GitHub and verify it | Section 4 criteria |
| 3 | Post the E6 evidence comment in PR #198 | Template in section 5 |
| 4 | Record E6 in the MOD-00b audit addendum and commit this file | Section 6 |
| 5 | Only if section 4.2 finds the draft missing, not a draft, or with wrong assets: delete that release, create it once more with the exact title, notes and two assets of revision 1, then run section 4 again | One retry; then stop |

## 3. Not authorised

- Publishing the draft, marking it latest or pre-release, or creating or pushing any git tag.
- Any other release, tag, asset, repository, fork or storage service.
- Editing, deleting or re-uploading anything after the E6 comment is posted.
- Changing the archive, its copies in WSL or `D:`, or any Stage B record (including `stage-b-evidence-index-20261216.json`).
- Running the `Release` workflow or `workflow_dispatch` of any workflow.
- Using any GitHub account other than `msa-studio`, any credential other than its existing `gh` session, switching accounts, or printing any token.

## 4. Verification procedure

Run on the owner's machine, in WSL, outside any repository worktree. Stop at the first failed check.

```bash
set -euo pipefail
EXP=24eb3a7446970b859c7122d8175f306e457d93e562a3b09b81473b8850c4f40d
EXP_MANIFEST=137a2948fee1df2f22fcffe2ff59d1ea280d0993b329f6cb4008fc07ef5c1144
W="$(mktemp -d)"

# 4.1 Identity: the active gh account must be msa-studio.
[ "$(gh api user --jq .login)" = "msa-studio" ] || { echo "STOP: active gh account is not msa-studio"; exit 1; }

# 4.2 Exactly one release with this tag; it is draft 484813883 with exactly the two assets.
gh api repos/msa-studio/logicodex/releases --paginate \
  --jq '[.[] | select(.tag_name=="evidence-stage-b-20261216") | {id, draft, prerelease, html_url, assets: [.assets[] | {id, name, size, digest}]}]' \
  | tee "$W/releases.json"
python3 - "$W/releases.json" <<'PY'
import json, sys
rs = json.load(open(sys.argv[1]))
assert len(rs) == 1, f"STOP: expected exactly one release with this tag, found {len(rs)}"
r = rs[0]
assert r["id"] == 484813883, f"STOP: release id {r['id']} is not 484813883"
assert r["draft"] is True and r["prerelease"] is False, "STOP: not a plain draft"
names = sorted(a["name"] for a in r["assets"])
assert names == ["SHA256SUMS", "stage-b-post194-evidence-20261216.tar.gz"], f"STOP: assets {names}"
arc = [a for a in r["assets"] if a["name"].endswith(".tar.gz")][0]
assert arc["size"] == 45133350, "STOP: uploaded size mismatch"
d = arc.get("digest")
assert d in (None, "sha256:24eb3a7446970b859c7122d8175f306e457d93e562a3b09b81473b8850c4f40d"), f"STOP: digest {d}"
print("release checks OK")
PY

# 4.3 Download the archive asset back from GitHub.
ID=$(python3 -c 'import json,sys; r=json.load(open(sys.argv[1]))[0]; print([a["id"] for a in r["assets"] if a["name"].endswith(".tar.gz")][0])' "$W/releases.json")
gh api -H "Accept: application/octet-stream" "repos/msa-studio/logicodex/releases/assets/$ID" > "$W/check.tar.gz"

# 4.4 Hash and size.
GOT=$(sha256sum "$W/check.tar.gz" | cut -d' ' -f1)
SIZE=$(stat -c %s "$W/check.tar.gz")
[ "$GOT" = "$EXP" ] || { echo "STOP: sha256 $GOT"; exit 1; }
[ "$SIZE" = "45133350" ] || { echo "STOP: size $SIZE"; exit 1; }

# 4.5 Members by type: 109 regular files, 24 directories, nothing else (133 entries in total).
tar -tvzf "$W/check.tar.gz" > "$W/listing.txt"
FILES=$(grep -c '^-' "$W/listing.txt" || true)
DIRS=$(grep -c '^d' "$W/listing.txt" || true)
OTHER=$(grep -vc '^[-d]' "$W/listing.txt" || true)
TOTAL=$(wc -l < "$W/listing.txt")
echo "files=$FILES dirs=$DIRS other=$OTHER total=$TOTAL"
[ "$FILES" = "109" ] && [ "$DIRS" = "24" ] && [ "$OTHER" = "0" ] && [ "$TOTAL" = "133" ] \
  || { echo "STOP: member counts differ"; exit 1; }

# 4.6 Clean extraction and manifest hash.
mkdir "$W/x"
tar -xzf "$W/check.tar.gz" -C "$W/x"
MAN=$(find "$W/x" -type f -name ARCHIVE-MANIFEST.json)
[ "$(printf '%s\n' "$MAN" | grep -c .)" = "1" ] || { echo "STOP: expected exactly one ARCHIVE-MANIFEST.json"; exit 1; }
GOT_MANIFEST=$(sha256sum "$MAN" | cut -d' ' -f1)
[ "$GOT_MANIFEST" = "$EXP_MANIFEST" ] || { echo "STOP: manifest sha256 $GOT_MANIFEST"; exit 1; }
echo "manifest=${MAN#"$W/x/"} sha256=$GOT_MANIFEST"

echo "E6 verification PASS: sha256=$GOT size=$SIZE files=$FILES dirs=$DIRS total=$TOTAL manifest_ok"
rm -rf "$W"
```

Keep the full terminal output of 4.1–4.6 for the PR comment.

**Optional, report only (not a pass/fail gate):** if `ARCHIVE-MANIFEST.json` lists a SHA-256 per file, check each listed file in the extracted tree and report "N of N files match". A mismatch here is a stop condition.

If 4.2 fails, use authorised action 5 once. If any other step fails, stop and write `OWNER-QUESTION:` in PR #198 with the output.

## 5. E6 evidence comment (Awang posts in PR #198)

Fill `<…>` from the output of section 4 only.

```text
E6 VERIFIED — off-machine copy of the Stage B evidence archive
Performed by: implementation agent (Awang) for the owner, gh session msa-studio
Authority: OD-MOD-BC-E6-DELEGATION-01 revision 2 (docs/governance/mod-bc-owner-decision-e6-delegation-20261216.md)
Location: GitHub draft release `evidence-stage-b-20261216` (id 484813883) in msa-studio/logicodex (unpublished; write-access only)
Archive asset id: <asset id>
Assets: stage-b-post194-evidence-20261216.tar.gz (45,133,350 bytes), SHA256SUMS
SHA-256 at source:      24eb3a7446970b859c7122d8175f306e457d93e562a3b09b81473b8850c4f40d
GitHub asset digest:    <digest or "not reported">
SHA-256 after download: <GOT>
Size after download:    <SIZE> bytes
Members after download: <FILES> regular files (108 evidence + ARCHIVE-MANIFEST.json), <DIRS> directories, <TOTAL> entries, 0 other
ARCHIVE-MANIFEST.json SHA-256: <GOT_MANIFEST> (expected 137a2948fee1df2f22fcffe2ff59d1ea280d0993b329f6cb4008fc07ef5c1144)
Per-file manifest check: <"N of N match" or "manifest lists no per-file hashes">
Verified at: <UTC timestamp>
Answers: the earlier OWNER-QUESTION on member count (revision 2, section 0.2)
Secondary cold copy: none (optional, owner)
```

## 6. Records in PR #198

1. Commit this file (revision 2) verbatim at the path in the header. If revision 1 was already committed, replace it in place.
2. Change the E6 line of `docs/architecture/modularization-audit.md` (currently `PENDING OWNER CONFIRMATION`, referring to the "MOD-00 PR conversation") to:

   > E6: VERIFIED in PR #198 (<comment link>) by the implementation agent under `OD-MOD-BC-E6-DELEGATION-01` revision 2, gh account `msa-studio`. Off-machine copy: GitHub draft release `evidence-stage-b-20261216` (id 484813883); SHA-256 `24eb3a7446970b859c7122d8175f306e457d93e562a3b09b81473b8850c4f40d`, 45,133,350 bytes, 109 regular files and 24 directories (133 tar entries), `ARCHIVE-MANIFEST.json` SHA-256 `137a2948fee1df2f22fcffe2ff59d1ea280d0993b329f6cb4008fc07ef5c1144`, verified by download. The "separate storage" backup in `stage-b-evidence-index-20261216.json` is on the same host (`/mnt/d`); this draft is the off-machine copy. The index field `archive_member_count_observed: 109` counts regular files, not tar entries.

3. One commit for both: `docs(mod-00b): record delegated E6 evidence copy (OD-MOD-BC-E6-DELEGATION-01 r2)`.
4. `make quick` must pass. If the hygiene gate flags anything in this file or the new line, stop and report; do not add an exception.

## 7. Owner role after this

The owner does not need to post a comment for E6. The owner's merge of PR #198 accepts the recorded evidence. PR #198 stays unmerged by Awang, as before.

**Owner:** msa-studio — ACCEPT — 2026-12-16 (revision 2).
