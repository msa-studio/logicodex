#!/usr/bin/env bash
# Build the fuzz seed corpus at run time (D24-5.4). Nothing is committed.
# Copies every examples/**/*.ldx and tests/fixtures/**/*.ldx of at most 4096
# bytes, in sorted order, plus fuzz/regressions/<target>/*.ldx, into
# fuzz/corpus/<target>/ (git-ignored, recreated on each run).
set -euo pipefail

FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$FUZZ_DIR/.." && pwd)"
MAX_BYTES=4096
TARGETS=(lexer parser hir_lowering semantic_gate memory_affine text_ops)

mapfile -d '' seeds < <(
  cd "$REPO_ROOT" &&
    find examples tests/fixtures -type f -name '*.ldx' -size -$((MAX_BYTES + 1))c -print0 |
      LC_ALL=C sort -z
)

for target in "${TARGETS[@]}"; do
  dest="$FUZZ_DIR/corpus/$target"
  rm -rf "$dest"
  mkdir -p "$dest"
  index=0
  for seed in "${seeds[@]}"; do
    index=$((index + 1))
    cp "$REPO_ROOT/$seed" "$(printf '%s/seed-%05d.ldx' "$dest" "$index")"
  done
  if [ -d "$FUZZ_DIR/regressions/$target" ]; then
    for repro in "$FUZZ_DIR/regressions/$target"/*.ldx; do
      [ -e "$repro" ] || continue
      size=$(wc -c <"$repro")
      if [ "$size" -gt "$MAX_BYTES" ]; then
        echo "seed-corpus: error: $repro is $size bytes, exceeds MAX_BYTES=$MAX_BYTES" >&2
        exit 1
      fi
      cp "$repro" "$dest/regression-$(basename "$repro")"
    done
  fi
  echo "seed-corpus: $target $(find "$dest" -type f | wc -l) files"
done
