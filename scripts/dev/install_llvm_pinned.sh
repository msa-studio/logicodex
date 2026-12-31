#!/usr/bin/env bash
# install_llvm_pinned.sh — install the pinned Linux LLVM toolchain for
# Logicodex CI, release and local development (TC-2, A-TC2-1, A-TC2-2).
#
# Reads toolchain/llvm.lock.json as the single source of truth for the
# version, archive URL and SHA-256. Downloads the archive, verifies its
# SHA-256 fail-closed, unpacks it to a prefix, and prints shell-sourceable
# environment exports for the llvm-sys build (LLVM_SYS_<ver>_PREFIX,
# LLVM_CONFIG_PATH, RUSTFLAGS).
#
# Usage:
#   scripts/dev/install_llvm_pinned.sh [--prefix DIR] [--cache DIR]
#
# Defaults:
#   --prefix  ${LOGICODEX_LLVM_PREFIX:-$HOME/.local/logicodex-llvm/<version>}
#             (CI should pass --prefix "$RUNNER_TEMP/llvm")
#   --cache   ${LOGICODEX_LLVM_CACHE:-$HOME/.cache/logicodex-llvm}
#
# Only this script and toolchain/llvm.lock.json decide the pinned LLVM
# version/URL/SHA-256; do not hard-code them elsewhere (A-TC2-1 section 3.2).

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$HERE/../.." && pwd)"
LOCK_FILE="$REPO_ROOT/toolchain/llvm.lock.json"

if [[ ! -f "$LOCK_FILE" ]]; then
  echo "install_llvm_pinned.sh: missing $LOCK_FILE" >&2
  exit 1
fi

need() { command -v "$1" >/dev/null 2>&1 || { echo "install_llvm_pinned.sh: missing required command '$1'" >&2; exit 1; }; }
need python3
need curl
need sha256sum
need tar

jqget() {
  python3 - "$LOCK_FILE" "$1" <<'PY'
import json, sys
data = json.load(open(sys.argv[1]))
path = sys.argv[2].split(".")
for part in path:
    data = data[part]
print(data)
PY
}

LLVM_VERSION="$(jqget llvm_version)"
ASSET_NAME="$(jqget platforms.linux-x64.asset_name)"
ASSET_URL="$(jqget platforms.linux-x64.url)"
ASSET_SHA256="$(jqget platforms.linux-x64.sha256)"
ARCHIVE_ROOT_DIR="$(jqget platforms.linux-x64.archive_root_dir)"

PREFIX="${LOGICODEX_LLVM_PREFIX:-$HOME/.local/logicodex-llvm/$LLVM_VERSION}"
CACHE_DIR="${LOGICODEX_LLVM_CACHE:-$HOME/.cache/logicodex-llvm}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix) PREFIX="$2"; shift 2 ;;
    --cache) CACHE_DIR="$2"; shift 2 ;;
    *) echo "install_llvm_pinned.sh: unknown argument '$1'" >&2; exit 1 ;;
  esac
done

mkdir -p "$CACHE_DIR"
ARCHIVE_PATH="$CACHE_DIR/$ASSET_NAME"

if [[ -f "$ARCHIVE_PATH" ]]; then
  echo "$ASSET_SHA256  $ARCHIVE_PATH" | sha256sum -c - >/dev/null 2>&1 || rm -f "$ARCHIVE_PATH"
fi

if [[ ! -f "$ARCHIVE_PATH" ]]; then
  echo "install_llvm_pinned.sh: downloading $ASSET_NAME ($LLVM_VERSION)" >&2
  curl --fail --silent --show-error --location -o "$ARCHIVE_PATH.partial" "$ASSET_URL"
  mv "$ARCHIVE_PATH.partial" "$ARCHIVE_PATH"
fi

echo "$ASSET_SHA256  $ARCHIVE_PATH" | sha256sum -c -

EXTRACT_MARKER="$PREFIX/.llvm-lock-sha256"
if [[ -f "$EXTRACT_MARKER" ]] && [[ "$(cat "$EXTRACT_MARKER")" == "$ASSET_SHA256" ]]; then
  echo "install_llvm_pinned.sh: $PREFIX already matches the pinned SHA-256, skipping extract" >&2
else
  # The folder is replaced. Only an empty folder or an earlier installation of
  # this script may be removed; the marker of an installation is its proof.
  if [[ -L "$PREFIX" || ( -e "$PREFIX" && ! -d "$PREFIX" ) ]]; then
    echo "install_llvm_pinned.sh: --prefix '$PREFIX' is not a folder" >&2
    exit 1
  fi
  if [[ -d "$PREFIX" && ! -f "$EXTRACT_MARKER" && -n "$(ls -A -- "$PREFIX")" ]]; then
    echo "install_llvm_pinned.sh: '$PREFIX' has files that this script did not install; choose an empty or new --prefix" >&2
    exit 1
  fi
  rm -rf -- "$PREFIX"
  mkdir -p "$PREFIX"
  # Marked before the unpacking, so that an interrupted one can be repeated.
  echo "incomplete" > "$EXTRACT_MARKER"
  tar -xf "$ARCHIVE_PATH" -C "$PREFIX" --strip-components=1
  echo "$ASSET_SHA256" > "$EXTRACT_MARKER"
fi

LLVM_CONFIG="$PREFIX/bin/llvm-config"
if [[ ! -x "$LLVM_CONFIG" ]]; then
  echo "install_llvm_pinned.sh: $LLVM_CONFIG not found or not executable after extraction" >&2
  exit 1
fi

OBSERVED_VERSION="$("$LLVM_CONFIG" --version)"
if [[ "$OBSERVED_VERSION" != "$LLVM_VERSION" ]]; then
  echo "install_llvm_pinned.sh: extracted llvm-config reports '$OBSERVED_VERSION', expected '$LLVM_VERSION'" >&2
  exit 1
fi

LLVM_MAJOR_MINOR_NODOTS="$(printf '%s' "$LLVM_VERSION" | cut -d. -f1,2 | tr -d '.')"
echo "export LLVM_SYS_${LLVM_MAJOR_MINOR_NODOTS}_PREFIX=\"$PREFIX\""
echo "export LLVM_CONFIG_PATH=\"$LLVM_CONFIG\""
echo "export RUSTFLAGS=\"-L$PREFIX/lib\""
echo "install_llvm_pinned.sh: pinned LLVM $LLVM_VERSION installed at $PREFIX" >&2
