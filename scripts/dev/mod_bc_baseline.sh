#!/usr/bin/env bash
# mod_bc_baseline.sh — MOD-01 baseline orchestrator.
#
#   record       write the enumerated baseline artifacts (only writer)
#   verify       read-only: capture twice, compare with the committed baseline
#   perf         read-only: print scratch performance measurements
#   perf-accept  compare current medians with the baseline perf.json
#
# Exit: 0 PASS, 1 FAIL, 3 BLOCKED (toolchain/host identity), 2 usage.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
cd "$ROOT"

SOURCE_REVISION="d5e54ddc13197899c8f5d3f59571ba29d7f8ae48"
BASE_DIR="research/mod_bc/baseline"
SPEC="research/mod_bc/corpus-spec.json"
HARNESS_LOCK="research/mod_bc/harness-lock.json"
LLVM_PREFIX="${LOGICODEX_LLVM_PREFIX:-$HOME/.cache/logicodex-llvm-23.1.7}"
MEMBERS=(corpus.json env.json records.jsonl perf.json)
ALLOW_DIRTY=("$BASE_DIR/corpus.json" "$BASE_DIR/env.json" "$BASE_DIR/records.jsonl" "$BASE_DIR/perf.json" "$BASE_DIR/digest.json")

export LC_ALL=C LANG=C TZ=UTC NO_COLOR=1

die() { echo "mod_bc_baseline: $*" >&2; exit "${2:-1}"; }
blocked() { echo "BLOCKED: $*" >&2; exit 3; }

pinned_llvm() {
  local want got
  want="$(python3 -c 'import json;print(json.load(open("toolchain/llvm.lock.json"))["llvm_version"])')"
  eval "$(bash scripts/dev/install_llvm_pinned.sh --prefix "$LLVM_PREFIX" 2>/dev/null | grep '^export ')" || blocked "pinned LLVM install"
  got="$("$LLVM_CONFIG_PATH" --version 2>/dev/null)" || blocked "llvm-config unavailable"
  [[ "$got" == "$want" ]] || blocked "llvm-config $got != pinned $want"
  export LLVM_SYS_231_PREFIX LLVM_CONFIG_PATH RUSTFLAGS
  echo "llvm=$got"
}

# Status + diff digest of the tracked/untracked tree, ignoring `.hermes/`.
state() {
  { git status --porcelain --untracked-files=all | grep -v ' \.hermes/' || true
    git diff HEAD | sha256sum; } | sha256sum | cut -d' ' -f1
}
dirty_paths() { git status --porcelain --untracked-files=all | grep -v ' \.hermes/' | sed 's/^...//' || true; }

require_clean() {
  [[ -z "$(dirty_paths)" ]] || die "PRE_CLEAN required; dirty: $(dirty_paths | tr '\n' ' ')"
}

digest_json() { # dir -> digest.json on stdout
  python3 - "$1" <<'PY'
import hashlib, json, sys
d = sys.argv[1]
members = ["corpus.json", "env.json", "records.jsonl", "perf.json"]
agg = hashlib.sha256(); rows = []
for m in members:
    b = open(f"{d}/{m}", "rb").read()
    if b"\r" in b: sys.exit(f"CRLF in {m}")
    agg.update(m.encode() + b"\0" + b)
    rows.append({"file": m, "bytes": len(b), "sha256": hashlib.sha256(b).hexdigest()})
print(json.dumps({"schema": "mod-bc-digest-v1", "newline": "LF", "members": rows,
                  "baseline_record_sha256": agg.hexdigest()}, indent=2))
PY
}

capture() { # out_dir revision-env...
  local out="$1"; mkdir -p "$out"
  MOD_BC_MODE="$MODE" MOD_BC_OUTPUT="$out/records.jsonl" MOD_BC_SOURCE_REV="$SOURCE_REVISION" \
    MOD_BC_HARNESS_REV="$HARNESS_REVISION" ${MOD_BC_KEEP:+MOD_BC_KEEP="$MOD_BC_KEEP"} \
    timeout --kill-after=10s 1500s cargo test --test mod_bc_equivalence -- --ignored mod_bc_capture \
    > "$out/capture.log" 2>&1 || { tail -40 "$out/capture.log" >&2; die "capture failed (log $out/capture.log)"; }
}

# ---------------------------------------------------------------- perf
perf_inner() { # out_json
  local out="$1" scratch; scratch="$(mktemp -d)"
  trap "rm -rf '$scratch'" EXIT
  mkdir -p "$scratch/src" "$scratch/bin"
  git archive HEAD | tar -x -C "$scratch/src"
  export CARGO_TARGET_DIR="$scratch/target"
  local status=OK cold warm inc bytes
  timed() { # cmd... ; prints elapsed seconds or TIMEOUT
    local rc=0
    /usr/bin/time -f '%e' -o "$scratch/time.txt" "$@" >/dev/null 2>&1 || rc=$?
    if [[ $rc -eq 124 || $rc -eq 137 ]]; then echo TIMEOUT; else tail -1 "$scratch/time.txt"; fi
  }
  build() { ( cd "$1" && timed timeout --kill-after=5s 300s cargo build --release --bin logicodex ); }
  cold="$(build "$scratch/src")"
  warm="$(build "$scratch/src")"
  cp -a "$scratch/src" "$scratch/src_inc"; touch "$scratch/src_inc/src/codegen.rs"
  inc="$(build "$scratch/src_inc")"
  for v in "$cold" "$warm" "$inc"; do [[ "$v" == TIMEOUT ]] && status=TIMEOUT; done
  local bin="$scratch/target/release/logicodex" units=()
  [[ -x "$bin" ]] || status=BLOCKED
  bytes="$(stat -c %s "$bin" 2>/dev/null || echo 0)"
  local list; list="$(python3 -c 'import json;print("\n".join(json.load(open("'"$SPEC"'"))["performance_units"]))')"
  local samples_file="$scratch/samples.tsv"; : > "$samples_file"
  if [[ "$status" == OK ]]; then
    while IFS= read -r unit; do
      local base exe; base="$(echo "${unit%.ldx}" | tr '/' '_')"; exe="$scratch/bin/$base"
      ( cd "$scratch/src" && "$bin" --lang both compile --target native --profile std -o "$exe" "$unit" >/dev/null 2>&1 ) || { status=BLOCKED; break; }
      [[ -x "$exe" ]] || { status=BLOCKED; break; }
      timeout --kill-after=5s 15s "$exe" </dev/null >/dev/null 2>&1 || true
      for i in 1 2 3 4 5; do
        local s; rm -f "$scratch/sample_time.txt"
        /usr/bin/time -f '%e' -o "$scratch/sample_time.txt" timeout --kill-after=5s 15s "$exe" </dev/null >/dev/null 2>&1 || true
        s="$(tail -1 "$scratch/sample_time.txt" 2>/dev/null || true)"
        printf '%s\t%s\n' "$unit" "$s" >> "$samples_file"
      done
    done <<< "$list"
  fi
  python3 - "$out" "$status" "$cold" "$warm" "$inc" "$bytes" "$samples_file" "$SPEC" <<'PY'
import json, platform, statistics, subprocess, sys
out, status, cold, warm, inc, nbytes, sf, spec = sys.argv[1:9]
units = json.load(open(spec))["performance_units"]
s = {u: [] for u in units}
for line in open(sf):
    u, v = line.rstrip("\n").split("\t")
    try: s[u].append(float(v))
    except ValueError: status = "BLOCKED"
def sh(*a):
    try: return subprocess.check_output(a, text=True).strip()
    except Exception: return "unknown"
cpu = next((l.split(":", 1)[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")), "unknown")
rows = []
for u in units:
    v = s[u]
    rows.append({"path": u, "samples": v, "median": statistics.median(v) if v else None,
                 "min": min(v) if v else None, "max": max(v) if v else None})
doc = {"schema": "mod-bc-perf-v1", "status": status, "profile": "release", "target_dir": "<SCRATCH>/target",
       "command": "timeout --kill-after=5s 300s cargo build --release --bin logicodex",
       "unit_command": "<SCRATCH>/target/release/logicodex --lang both compile --target native --profile std -o <SCRATCH>/bin/<stable-basename> <repo-relative-source>",
       "host": {"cpu": cpu, "cores": sh("nproc"), "kernel": platform.release(), "arch": platform.machine()},
       "toolchain": {"rustc": sh("rustc", "-V"), "cargo": sh("cargo", "-V"), "llvm": sh(__import__("os").environ.get("LLVM_CONFIG_PATH", "llvm-config"), "--version")},
       "builds": {"cold_seconds": cold, "warm_seconds": warm, "invalidated_incremental_seconds": inc},
       "release_binary_bytes": int(nbytes), "units": rows,
       "tolerance": {"absolute_seconds": 0.250, "relative": 0.10, "min_samples": 5}}
open(out, "w").write(json.dumps(doc, indent=2) + "\n")
PY
  [[ "$status" == OK ]] || return 3
}

perf_run() { # out_json
  pinned_llvm >/dev/null
  timeout --kill-after=10s 900s bash "$0" _perf_inner "$1" || {
    local rc=$?; [[ $rc -eq 124 || $rc -eq 137 ]] && blocked "TIMEOUT: perf exceeded 900s"; return "$rc"; }
}

# Fail closed unless the lock lists exactly the canonical harness files with matching SHA-256.
harness_lock_check() { # canonical-path...
  local msg
  msg="$(python3 - "$HARNESS_LOCK" "$HARNESS_REVISION" "$@" <<'PY'
import hashlib, json, os, re, sys
lock, rev, canon = sys.argv[1], sys.argv[2], sys.argv[3:]
def drift(what):
    print(f"HARNESS-DRIFT: {what}"); sys.exit(1)
def no_dups(pairs):
    d = {}
    for k, v in pairs:
        if k in d: drift("lock")
        d[k] = v
    return d
try:
    doc = json.load(open(lock, encoding="utf-8"), object_pairs_hook=no_dups)
except (OSError, ValueError):
    drift("lock")
if not isinstance(doc, dict) or doc.get("schema") != "mod-bc-harness-lock-v1" \
        or doc.get("baseline_harness_revision") != rev or not isinstance(doc.get("files"), dict):
    drift("lock")
files = doc["files"]
for p in sorted(set(canon) ^ set(files)): drift(p)
for p in sorted(canon):
    h = files[p]
    if not (isinstance(h, str) and re.fullmatch(r"[0-9a-f]{64}", h)): drift(p)
    if os.path.islink(p) or not os.path.isfile(p): drift(p)
    if hashlib.sha256(open(p, "rb").read()).hexdigest() != h: drift(p)
PY
  )" || die "${msg:-HARNESS-DRIFT: lock}"
}

# ---------------------------------------------------------------- commands
cmd_record() {
  MODE=record
  require_clean
  local pre; pre="$(state)"
  HARNESS_REVISION="$(git rev-parse HEAD)"
  echo "source_revision=$SOURCE_REVISION harness_revision=$HARNESS_REVISION"
  pinned_llvm
  [[ -f "$BASE_DIR/README.md" ]] || die "README.md missing from the harness commit"
  local tmp; tmp="$(mktemp -d)"; trap "rm -rf '$tmp'" EXIT
  capture "$tmp"
  local perf="$tmp/perf.json"; perf_run "$perf" || true
  [[ -s "$perf" ]] || die "perf capture produced no output"
  grep -q '"status": "OK"' "$perf" || blocked "performance capture not OK ($(grep '"status"' "$perf" | head -1))"
  cp "$tmp/corpus.json" "$BASE_DIR/corpus.json"
  cp "$tmp/env.json" "$BASE_DIR/env.json"
  cp "$tmp/records.jsonl" "$BASE_DIR/records.jsonl.tmp"
  cp "$perf" "$BASE_DIR/perf.json.tmp"
  mv "$BASE_DIR/records.jsonl.tmp" "$BASE_DIR/records.jsonl"
  mv "$BASE_DIR/perf.json.tmp" "$BASE_DIR/perf.json"
  digest_json "$BASE_DIR" > "$BASE_DIR/digest.json"
  local p ok
  while IFS= read -r p; do
    ok=0; for a in "${ALLOW_DIRTY[@]}"; do [[ "$p" == "$a" ]] && ok=1; done
    [[ $ok -eq 1 ]] || die "BASELINE_DIR_DIRTY violation: $p"
  done < <(dirty_paths)
  echo "pre_state=$pre"
  echo "BASELINE_READY diff_digest=$(git diff HEAD | sha256sum | cut -d' ' -f1) baseline_record_sha256=$(python3 -c 'import json;print(json.load(open("'"$BASE_DIR"'/digest.json"))["baseline_record_sha256"])')"
  echo "corpus_manifest_sha256=$(python3 -c 'import json;print(json.load(open("'"$BASE_DIR"'/env.json"))["corpus_manifest_sha256"])')"
}

cmd_verify() {
  MODE=verify
  require_clean
  local pre; pre="$(state)"
  for m in "${MEMBERS[@]}" digest.json README.md; do [[ -f "$BASE_DIR/$m" ]] || die "baseline member missing: $m"; done
  # Direct harness files executed or read by the capture path. Corpus inputs and
  # source under test are pinned by the baseline records/manifest, not listed here.
  local canonical=(
    scripts/dev/mod_bc_baseline.sh
    scripts/dev/install_llvm_pinned.sh
    tests/mod_bc_equivalence.rs
    tests/support/mod_bc_capture.inc
    research/mod_bc/corpus-spec.json
    toolchain/llvm.lock.json
  )
  HARNESS_REVISION="$(python3 -c 'import json;print(json.load(open("'"$BASE_DIR"'/env.json"))["harness_revision"])' 2>/dev/null)" || HARNESS_REVISION=""
  [[ "$HARNESS_REVISION" =~ ^[0-9a-f]{40}$ ]] || die "HARNESS-DRIFT: lock"
  git cat-file -e "$HARNESS_REVISION^{commit}" 2>/dev/null \
    || echo "note: harness_revision $HARNESS_REVISION not in local history (provenance only)" >&2
  harness_lock_check "${canonical[@]}"
  pinned_llvm
  digest_json "$BASE_DIR" | cmp -s - "$BASE_DIR/digest.json" || die "digest.json does not match baseline members"
  python3 - "$BASE_DIR/perf.json" "$SPEC" <<'PY' || die "perf.json schema/identity check failed"
import json, sys
p = json.load(open(sys.argv[1])); spec = json.load(open(sys.argv[2]))
assert p["schema"] == "mod-bc-perf-v1" and p["status"] == "OK", "perf status"
assert [u["path"] for u in p["units"]] == spec["performance_units"], "unit identities"
assert all(len(u["samples"]) >= 5 for u in p["units"]), "samples"
assert p["toolchain"]["llvm"] == json.load(open("toolchain/llvm.lock.json"))["llvm_version"], "llvm"
PY
  local tmp i; tmp="$(mktemp -d)"; trap "rm -rf '$tmp'" EXIT
  for i in 1 2; do
    capture "$tmp/run$i"
    cmp -s "$tmp/run$i/corpus.json" "$BASE_DIR/corpus.json" || die "MANIFEST-DRIFT: corpus.json differs (run $i)"
    cmp -s "$tmp/run$i/env.json" "$BASE_DIR/env.json" || die "env.json differs (run $i)"
    cmp -s "$tmp/run$i/records.jsonl" "$BASE_DIR/records.jsonl" || die "records.jsonl differs from baseline (run $i; see $tmp/run$i)"
  done
  [[ "$(state)" == "$pre" ]] || die "verify changed the repository state"
  echo "verify PASS: records.jsonl x2 identical to baseline; state unchanged"
}

cmd_perf() {
  MODE=perf
  require_clean
  local pre; pre="$(state)"
  local out; out="$(mktemp)"; trap "rm -f '$out'" EXIT
  perf_run "$out" || { cat "$out" 2>/dev/null; die "perf not OK" 3; }
  cat "$out"
  [[ "$(state)" == "$pre" ]] || die "perf changed the repository state"
}

cmd_perf_accept() {
  require_clean
  local out; out="$(mktemp)"; trap "rm -f '$out'" EXIT
  perf_run "$out" || blocked "current performance capture not OK"
  python3 - "$BASE_DIR/perf.json" "$out" <<'PY'
import json, sys
b = json.load(open(sys.argv[1])); c = json.load(open(sys.argv[2]))
if b["host"] != c["host"] or b["toolchain"] != c["toolchain"]:
    print("BLOCKED: host/CPU/toolchain mismatch"); sys.exit(3)
tol = b["tolerance"]; bad = []
for ub, uc in zip(b["units"], c["units"]):
    assert ub["path"] == uc["path"]
    if len(uc["samples"]) < tol["min_samples"]: bad.append((ub["path"], "samples")); continue
    d = uc["median"] - ub["median"]; rel = d / ub["median"] if ub["median"] else 0
    ok = d <= tol["absolute_seconds"] or rel <= tol["relative"]
    print(f'{ub["path"]}: base={ub["median"]:.3f} now={uc["median"]:.3f} delta={d:+.3f}s ({rel:+.1%}) {"ok" if ok else "REGRESSION"}')
    if not ok: bad.append((ub["path"], "regression"))
print("perf-accept", "FAIL" if bad else "PASS", bad); sys.exit(1 if bad else 0)
PY
}

case "${1:-}" in
  record) cmd_record ;;
  verify) cmd_verify ;;
  perf) cmd_perf ;;
  perf-accept) cmd_perf_accept ;;
  _perf_inner) perf_inner "$2" ;;
  *) echo "usage: $0 record|verify|perf|perf-accept" >&2; exit 2 ;;
esac
