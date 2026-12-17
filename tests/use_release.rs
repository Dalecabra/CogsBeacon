// SPDX-License-Identifier: Apache-2.0
//! Unit tests for the Action's `use-release` decision and verified download (scripts/use_release.sh).
//! A stub `gh` on PATH simulates the GitHub API and the download; no network is used.
#![cfg(unix)]

mod common;

use sha2::{Digest, Sha256};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/use_release.sh");
const REPO: &str = env!("CARGO_MANIFEST_DIR");
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn stub_gh(dir: &Path) -> PathBuf {
    let path = dir.join("gh");
    fs::write(
        &path,
        r#"#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "${GH_LOG:-/dev/null}"
if [ "${1:-}" = "release" ] && [ "${2:-}" = "view" ]; then
  [ "${STUB_RELEASE_EXISTS:-0}" = "1" ] && exit 0
  exit 1
fi
if [ "${1:-}" = "api" ]; then
  case "$*" in
    *object.type*) echo "${STUB_OBJECT_TYPE:-commit}" ;;
    *git/tags*) echo "${STUB_TAG_SHA:-}" ;;
    *git/ref/tags*) echo "${STUB_TAG_SHA:-}" ;;
    *) exit 1 ;;
  esac
  exit 0
fi
if [ "${1:-}" = "release" ] && [ "${2:-}" = "download" ]; then
  dir=""; prev=""
  for a in "$@"; do
    if [ "$prev" = "--dir" ]; then dir="$a"; fi
    prev="$a"
  done
  [ -n "$dir" ] || exit 2
  cp "$STUB_ARCHIVE" "$dir/cogsbeacon-${STUB_TARGET}.tar.gz"
  cp "$STUB_CHECKSUM" "$dir/cogsbeacon-${STUB_TARGET}.tar.gz.sha256"
  exit 0
fi
if [ "${1:-}" = "attestation" ] && [ "${2:-}" = "verify" ]; then exit 0; fi
echo "unexpected gh args: $*" >&2
exit 97
"#,
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn path_with(dir: &Path) -> String {
    format!("{}:{}", dir.display(), std::env::var("PATH").unwrap_or_default())
}

fn run_decide(dir: &Path, use_release: &str, action_ref: &str, extra: &[(&str, &str)]) -> String {
    let out = dir.join("github-output.txt");
    fs::write(&out, "").unwrap();
    let mut cmd = Command::new("bash");
    cmd.arg(SCRIPT).arg("decide");
    cmd.env("PATH", path_with(dir))
        .env("USE_RELEASE", use_release)
        .env("ACTION_REPO", "dalecabra/cogsbeacon")
        .env("ACTION_REF", action_ref)
        .env("GITHUB_ACTION_PATH", REPO)
        .env("GITHUB_OUTPUT", &out)
        .env("RUNNER_OS", "Linux")
        .env("RUNNER_ARCH", "X64")
        .env("GH_LOG", dir.join("gh.log"));
    for (k, v) in extra {
        cmd.env(k, v);
    }
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "decide failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let text = fs::read_to_string(&out).unwrap();
    if text.contains("use_release=true") {
        assert!(text.contains(&format!("version={VERSION}")), "output: {text}");
    }
    text
}

#[test]
fn missing_release_falls_back_to_build_from_source() {
    let dir = common::tmpdir();
    stub_gh(&dir);
    let text = run_decide(&dir, "true", &"a".repeat(40), &[("STUB_RELEASE_EXISTS", "0")]);
    assert!(text.contains("use_release=false"), "output: {text}");
    assert!(text.contains("target=x86_64-unknown-linux-gnu"), "output: {text}");
}

#[test]
fn release_for_another_sha_falls_back_to_build_from_source() {
    let dir = common::tmpdir();
    stub_gh(&dir);
    let text = run_decide(
        &dir,
        "true",
        &"b".repeat(40),
        &[
            ("STUB_RELEASE_EXISTS", "1"),
            ("STUB_OBJECT_TYPE", "commit"),
            ("STUB_TAG_SHA", &"a".repeat(40)),
        ],
    );
    assert!(text.contains("use_release=false"), "output: {text}");
}

#[test]
fn release_at_the_action_sha_uses_the_archive() {
    let dir = common::tmpdir();
    stub_gh(&dir);
    let sha = "c".repeat(40);
    let text = run_decide(
        &dir,
        "true",
        &sha,
        &[
            ("STUB_RELEASE_EXISTS", "1"),
            ("STUB_OBJECT_TYPE", "commit"),
            ("STUB_TAG_SHA", &sha),
        ],
    );
    assert!(text.contains("use_release=true"), "output: {text}");
    assert!(text.contains("target=x86_64-unknown-linux-gnu"), "output: {text}");
}

#[test]
fn use_release_false_never_downloads_or_looks_up_a_release() {
    let dir = common::tmpdir();
    stub_gh(&dir);
    let log = dir.join("gh.log");
    let text = run_decide(&dir, "false", "", &[]);
    assert!(text.contains("use_release=false"), "output: {text}");
    assert!(
        !log.exists(),
        "gh should not be called: {}",
        fs::read_to_string(&log).unwrap_or_default()
    );
}

#[test]
fn stub_download_verifies_and_extracts_the_archive() {
    let dir = common::tmpdir();
    stub_gh(&dir);
    let payload = dir.join("payload");
    fs::create_dir_all(&payload).unwrap();
    let payload_bin = payload.join("cogsbeacon");
    fs::write(&payload_bin, "#!/bin/sh\necho 'cogsbeacon 0.1.0'\n").unwrap();
    fs::set_permissions(&payload_bin, fs::Permissions::from_mode(0o755)).unwrap();
    let target = "x86_64-unknown-linux-gnu";
    let archive = dir.join(format!("cogsbeacon-{target}.tar.gz"));
    let status = Command::new("tar")
        .args([
            "-czf",
            archive.to_str().unwrap(),
            "-C",
            payload.to_str().unwrap(),
            "cogsbeacon",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let digest = Sha256::digest(fs::read(&archive).unwrap());
    let mut hex = String::new();
    for b in digest {
        use std::fmt::Write as _;
        write!(&mut hex, "{b:02x}").unwrap();
    }
    let checksum = dir.join(format!("cogsbeacon-{target}.tar.gz.sha256"));
    fs::write(&checksum, format!("{hex}  cogsbeacon-{target}.tar.gz\n")).unwrap();
    let runner_temp = dir.join("runner-temp");
    fs::create_dir_all(&runner_temp).unwrap();
    let output = Command::new("bash")
        .arg(SCRIPT)
        .arg("download")
        .env("PATH", path_with(&dir))
        .env("ACTION_REPO", "dalecabra/cogsbeacon")
        .env("TARGET", target)
        .env("VERSION", VERSION)
        .env("RUNNER_TEMP", &runner_temp)
        .env("STUB_ARCHIVE", &archive)
        .env("STUB_CHECKSUM", &checksum)
        .env("STUB_TARGET", target)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "download failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let bin = runner_temp.join("cogsbeacon-bin").join("cogsbeacon");
    assert!(bin.is_file(), "binary not extracted at {}", bin.display());
    let out = Command::new(&bin).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("cogsbeacon 0.1.0"));
}
