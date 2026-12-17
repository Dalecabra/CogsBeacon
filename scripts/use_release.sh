#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Decide whether the action can use a published release archive for this action SHA, or must
# build from source. Also performs the verified download. Invoked by action.yml.
set -euo pipefail

usage() {
  echo "usage: $0 decide|download" >&2
  exit 2
}

target_for_runner() {
  case "${RUNNER_OS:-}-${RUNNER_ARCH:-}" in
    Linux-X64) echo "x86_64-unknown-linux-gnu" ;;
    Linux-ARM64) echo "aarch64-unknown-linux-gnu" ;;
    macOS-X64) echo "x86_64-apple-darwin" ;;
    macOS-ARM64) echo "aarch64-apple-darwin" ;;
    Windows-X64) echo "x86_64-pc-windows-msvc" ;;
    *) return 1 ;;
  esac
}

decide() {
  local use_release="${USE_RELEASE:-false}"
  local repo="${ACTION_REPO:-dalecabra/cogsbeacon}"
  local path="${GITHUB_ACTION_PATH:-.}"
  local target=""
  local version=""
  local resolved=false
  if [ "$use_release" = "true" ]; then
    if ! target="$(target_for_runner)"; then
      echo "cogsbeacon: no release archive is published for ${RUNNER_OS:-}-${RUNNER_ARCH:-}" >&2
      exit 1
    fi
    version="$(sed -n 's/^version = "\(.*\)"/\1/p' "${path}/Cargo.toml" | head -n 1)"
    if [ -z "$version" ]; then
      echo "cogsbeacon: could not read the crate version" >&2
      exit 1
    fi
    local tag="v${version}"
    local ref="${ACTION_REF:-}"
    if ! gh release view "$tag" --repo "$repo" >/dev/null 2>&1; then
      echo "cogsbeacon: no release ${tag} exists; building from source" >&2
    elif printf '%s' "$ref" | grep -Eq '^[0-9a-fA-F]{40}$'; then
      local obj_sha=""
      local obj_type=""
      obj_sha="$(gh api "repos/${repo}/git/ref/tags/${tag}" --jq '.object.sha' 2>/dev/null || true)"
      obj_type="$(gh api "repos/${repo}/git/ref/tags/${tag}" --jq '.object.type' 2>/dev/null || true)"
      if [ "$obj_type" = "tag" ] && [ -n "$obj_sha" ]; then
        obj_sha="$(gh api "repos/${repo}/git/tags/${obj_sha}" --jq '.object.sha' 2>/dev/null || true)"
      fi
      if [ "$obj_sha" = "$ref" ]; then
        resolved=true
      else
        echo "cogsbeacon: release ${tag} does not point at ${ref}; building from source" >&2
      fi
    else
      resolved=true
    fi
  fi
  {
    echo "use_release=$resolved"
    echo "target=$target"
    echo "version=$version"
  } >> "${GITHUB_OUTPUT:?GITHUB_OUTPUT is required}"
}

download() {
  local repo="${ACTION_REPO:-dalecabra/cogsbeacon}"
  : "${TARGET:?TARGET is required}"
  : "${VERSION:?VERSION is required}"
  : "${RUNNER_TEMP:?RUNNER_TEMP is required}"
  local dest="${RUNNER_TEMP}/cogsbeacon-release"
  rm -rf "$dest"
  mkdir -p "$dest"
  gh release download "v${VERSION}" --repo "$repo" \
    --pattern "cogsbeacon-${TARGET}.tar.gz*" --dir "$dest"
  cd "$dest"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum -c "cogsbeacon-${TARGET}.tar.gz.sha256"
  else
    shasum -a 256 -c "cogsbeacon-${TARGET}.tar.gz.sha256"
  fi
  gh attestation verify "cogsbeacon-${TARGET}.tar.gz" --repo "$repo"
  local bin_dir="${RUNNER_TEMP}/cogsbeacon-bin"
  rm -rf "$bin_dir"
  mkdir -p "$bin_dir"
  tar -xzf "cogsbeacon-${TARGET}.tar.gz" -C "$bin_dir"
  local bin="${bin_dir}/cogsbeacon"
  if [ -f "${bin}.exe" ]; then
    bin="${bin}.exe"
  fi
  chmod +x "$bin" 2>/dev/null || true
}

case "${1:-}" in
  decide) decide ;;
  download) download ;;
  *) usage ;;
esac
