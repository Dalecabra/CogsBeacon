#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Install a released cogsbeacon binary from GitHub Releases and verify its sha256 checksum
# (and GitHub build provenance attestation when `gh` is available).
set -euo pipefail

REPO="${COGSBEACON_REPO:-dalecabra/cogsbeacon}"
VERSION=""
PREFIX="${HOME}/.local"
VERIFY_ATTESTATION=1
DRY_RUN=0

usage() {
  cat <<'EOF'
Usage: install.sh [OPTIONS]

Install a prebuilt cogsbeacon release archive from GitHub Releases.

Options:
  --version X.Y.Z           Release version to install (e.g. 0.1.0; tag v0.1.0). Required unless
                            resolved via latest release.
  --prefix DIR              Installation prefix (binary goes to DIR/bin; default: ~/.local).
  --repo OWNER/REPO         GitHub repository (default: dalecabra/cogsbeacon).
  --no-verify-attestation   Skip `gh attestation verify` (sha256 check still runs).
  --dry-run                 Print resolved target, archive URL, and destination without downloading.
  -h, --help                Show this help text.
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --version)
      VERSION="${2:?--version requires a value}"
      VERSION="${VERSION#v}"
      shift 2
      ;;
    --prefix)
      PREFIX="${2:?--prefix requires a value}"
      shift 2
      ;;
    --repo)
      REPO="${2:?--repo requires a value}"
      shift 2
      ;;
    --no-verify-attestation)
      VERIFY_ATTESTATION=0
      shift
      ;;
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "install.sh: unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

detect_target() {
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"
  case "${os}-${arch}" in
    Linux-x86_64|Linux-amd64) echo "x86_64-unknown-linux-gnu" ;;
    Linux-aarch64|Linux-arm64) echo "aarch64-unknown-linux-gnu" ;;
    Darwin-x86_64) echo "x86_64-apple-darwin" ;;
    Darwin-arm64|Darwin-aarch64) echo "aarch64-apple-darwin" ;;
    MINGW*-x86_64|MSYS*-x86_64|CYGWIN*-x86_64) echo "x86_64-pc-windows-msvc" ;;
    *)
      echo "install.sh: unsupported platform ${os}-${arch} (supported: 5 targets in release.yml)" >&2
      exit 1
      ;;
  esac
}

TARGET="$(detect_target)"

if [ -z "$VERSION" ]; then
  if [ "$DRY_RUN" = 1 ]; then
    VERSION="0.1.0"
  elif command -v gh >/dev/null 2>&1; then
    TAG="$(gh release view --repo "$REPO" --json tagName --jq '.tagName' 2>/dev/null || true)"
    if [ -z "$TAG" ]; then
      echo "install.sh: no published release found in ${REPO}; pass --version or install via cargo" >&2
      exit 1
    fi
    VERSION="${TAG#v}"
  else
    echo "install.sh: --version X.Y.Z is required when gh CLI is not installed" >&2
    exit 2
  fi
fi

TAG="v${VERSION}"
ARCHIVE="cogsbeacon-${TARGET}.tar.gz"
BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"
BIN_DIR="${PREFIX}/bin"

if [ "$DRY_RUN" = 1 ]; then
  echo "repo:        ${REPO}"
  echo "tag:         ${TAG}"
  echo "target:      ${TARGET}"
  echo "archive_url: ${BASE_URL}/${ARCHIVE}"
  echo "sha256_url:  ${BASE_URL}/${ARCHIVE}.sha256"
  echo "install_dir: ${BIN_DIR}"
  exit 0
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Downloading ${ARCHIVE} (${TAG}) from ${REPO}..."
if command -v curl >/dev/null 2>&1; then
  curl -fsSL "${BASE_URL}/${ARCHIVE}" -o "${TMP_DIR}/${ARCHIVE}"
  curl -fsSL "${BASE_URL}/${ARCHIVE}.sha256" -o "${TMP_DIR}/${ARCHIVE}.sha256"
elif command -v wget >/dev/null 2>&1; then
  wget -qO "${TMP_DIR}/${ARCHIVE}" "${BASE_URL}/${ARCHIVE}"
  wget -qO "${TMP_DIR}/${ARCHIVE}.sha256" "${BASE_URL}/${ARCHIVE}.sha256"
else
  echo "install.sh: curl or wget is required" >&2
  exit 1
fi

(
  cd "$TMP_DIR"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum -c "${ARCHIVE}.sha256"
  else
    shasum -a 256 -c "${ARCHIVE}.sha256"
  fi
)

if [ "$VERIFY_ATTESTATION" = 1 ]; then
  if command -v gh >/dev/null 2>&1; then
    gh attestation verify "${TMP_DIR}/${ARCHIVE}" --repo "$REPO"
  else
    echo "install.sh: gh not found; skipped build provenance attestation (sha256 verified)" >&2
  fi
fi

mkdir -p "$BIN_DIR"
tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "$TMP_DIR"
BIN_NAME="cogsbeacon"
if [ -f "${TMP_DIR}/cogsbeacon.exe" ]; then
  BIN_NAME="cogsbeacon.exe"
fi
install -m 0755 "${TMP_DIR}/${BIN_NAME}" "${BIN_DIR}/${BIN_NAME}"
echo "Installed ${BIN_DIR}/${BIN_NAME}"
"${BIN_DIR}/${BIN_NAME}" --version
