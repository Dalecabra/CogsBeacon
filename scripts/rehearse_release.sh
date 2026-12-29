#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Local offline release rehearsal: builds the host release binary, packages tar.gz + sha256
# matching .github/workflows/release.yml, runs smoke tests + verify, and audits cargo package.
set -euo pipefail

cd "$(dirname "$0")/.."

tree="$(git status --porcelain)"
if [ -n "$tree" ]; then
  echo "rehearse: FAIL commit changes before running the release rehearsal" >&2
  exit 1
fi

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
HOST_TARGET="$(rustc -vV | sed -n 's/^host: //p')"
OUT_DIR="$(mktemp -d)"
trap 'rm -rf "$OUT_DIR"' EXIT

echo "rehearse: version=${VERSION} host=${HOST_TARGET}"
cargo build --release --locked

NAME="cogsbeacon-${HOST_TARGET}"
STAGE="${OUT_DIR}/stage/${NAME}"
mkdir -p "$STAGE" "${OUT_DIR}/dist" "${OUT_DIR}/smoke"

BIN="target/release/cogsbeacon"
if [ -f "${BIN}.exe" ]; then
  BIN="${BIN}.exe"
fi
cp "$BIN" "$STAGE/"
tar -C "$STAGE" -czf "${OUT_DIR}/dist/${NAME}.tar.gz" .

(
  cd "${OUT_DIR}/dist"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "${NAME}.tar.gz" > "${NAME}.tar.gz.sha256"
    sha256sum -c "${NAME}.tar.gz.sha256"
  else
    shasum -a 256 "${NAME}.tar.gz" > "${NAME}.tar.gz.sha256"
    shasum -a 256 -c "${NAME}.tar.gz.sha256"
  fi
)

tar -xzf "${OUT_DIR}/dist/${NAME}.tar.gz" -C "${OUT_DIR}/smoke"
SMOKE_BIN="${OUT_DIR}/smoke/cogsbeacon"
if [ -f "${SMOKE_BIN}.exe" ]; then
  SMOKE_BIN="${SMOKE_BIN}.exe"
fi
chmod +x "$SMOKE_BIN"

"$SMOKE_BIN" --version
"$SMOKE_BIN" adapters >/dev/null
set +e
"$SMOKE_BIN" report \
  --usage examples/demo/usage-head.jsonl \
  --evals examples/demo/evals-head.jsonl \
  --baseline examples/demo/base/report.json \
  --config examples/demo/cogsbeacon.toml \
  --out "${OUT_DIR}/smoke/report"
rep_code=$?
set -e
if [ "$rep_code" -ne 0 ] && [ "$rep_code" -ne 1 ]; then
  echo "rehearse: FAIL smoke report exited $rep_code (expected 0 or 1)" >&2
  exit 1
fi
"$SMOKE_BIN" verify "${OUT_DIR}/smoke/report/report.json" \
  --usage examples/demo/usage-head.jsonl \
  --evals examples/demo/evals-head.jsonl \
  --baseline examples/demo/base/report.json \
  --config examples/demo/cogsbeacon.toml

for ext in json md html; do
  cmp "examples/demo/head/report.$ext" "$OUT_DIR/smoke/report/report.$ext"
done

PKG_LIST="$(cargo package --list --locked)" || {
  echo "rehearse: FAIL cargo package --list exited $?" >&2
  exit 1
}
if [ -z "$PKG_LIST" ]; then
  echo "rehearse: FAIL empty package list" >&2
  exit 1
fi
found=0
printf '%s\n' "$PKG_LIST" | grep -E '^(\.harness/|\.github/|docs/dev/|reference/|site/)' || found=$?
if [ "$found" -ne 1 ]; then
  echo "rehearse: FAIL excluded paths found or grep failed (exit $found)" >&2
  exit 1
fi
printf 'rehearse: package files %s\n' "$(printf '%s\n' "$PKG_LIST" | wc -l | tr -d ' ')"
echo "rehearse: PASS package list clean, archive verified, smoke + verify green"
