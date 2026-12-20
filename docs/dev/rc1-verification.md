# v0.1.0-rc.1 verification

Date: 2026-12-18 (IST). Repo: Dalecabra/CogsBeacon. Local branch: `improve/foundation` at
`3fee7d85c0f1027983d67de12bdfa57ea08bd7e2` (clean tree). `gh auth status`: logged in as
`kakashi3lite` (keyring).

| Step | Command | Result |
|---|---|---|
| 0a | `git rev-parse HEAD` | `3fee7d85c0f1027983d67de12bdfa57ea08bd7e2` |
| 0a | `git status --short` | empty — clean working tree |
| 0a | `git log --oneline -3` | `3fee7d8 F6: record package and publish rehearsal results`; `f0193a6 F6: rehearse release draft, tag guard, smoke tests and use-release fallback`; `aa66863 F5: move dev docs under docs/dev and qualify competitor claims` |
| 0b | `gh api repos/Dalecabra/CogsBeacon/git/ref/tags/v0.1.0-rc.1 --jq .object` | **404 Not Found** — no tag `v0.1.0-rc.1`; TAG_SHA UNCONFIRMED |
| 0b | `gh api 'repos/Dalecabra/CogsBeacon/tags?per_page=100' --jq length` | `0` — the repository has no tags |
| 0c | read `Cargo.toml` + `.github/workflows/release.yml` guard | Cargo.toml `version = "0.1.0"`; guard expects `GITHUB_REF_NAME == "v${version}"` = `v0.1.0`, so it would **reject** `v0.1.0-rc.1`; `cogsbeacon --version` should print `cogsbeacon 0.1.0` |
| 0d | `gh release view v0.1.0-rc.1 --repo Dalecabra/CogsBeacon --json isDraft,isPrerelease,targetCommitish,assets` | `release not found` (exit 1) |
| 0d | `gh api 'repos/Dalecabra/CogsBeacon/releases?per_page=100' --jq length` | `0` — no draft or published release exists |
| 1 | derive asset list from dist config | **blocked** — no `dist-workspace.toml` and no Cargo.toml dist metadata exist in this checkout; `release.yml` is the hand-written config (matrix of 5 targets). No release exists to list assets from (UNCONFIRMED) |
| 2 | `gh release download v0.1.0-rc.1 --repo Dalecabra/CogsBeacon --dir <tmp>/assets` | **not run** — prerequisite failed: release/tag not found |
| 2 | sha256 compare; `gh attestation verify <file> --repo Dalecabra/CogsBeacon --format json` | **not run** — no assets exist; signer/ref/source digest UNCONFIRMED |
| 3 | extract; `cogsbeacon --version`; `cogsbeacon adapters`; README quickstart vs golden sha256; shell installer; `cogsbeacon verify` | **not run** — no archive for this OS/arch; results UNCONFIRMED |
| 4a | `gh run list --repo Dalecabra/CogsBeacon --workflow release.yml --limit 3` | no runs returned (exit 0) — no Release workflow run, so no per-OS smoke results |
| 4b | time download / extract / first report | **not measured** — no download/extract/report ran |
| 4c | `file`/`strings` on the downloaded binary | **not run** — no binary |

## Findings

1. **Blocking:** the draft release `v0.1.0-rc.1` does not exist in `Dalecabra/CogsBeacon`:
   `gh release view` says `release not found`, the releases list length is `0`, the tag ref is
   HTTP 404 and the repository has no tags. No Release workflow run exists.
2. **Tag/version guard would reject this tag at the only candidate commit:** local HEAD and the
   pushed `improve/foundation` branch are both `3fee7d8` with `Cargo.toml` `version = "0.1.0"`.
   The release guard requires `v0.1.0`, not `v0.1.0-rc.1`. There is no reachable rc commit
   (UNCONFIRMED whether one exists elsewhere; the repository has no tag).
3. **No dist config:** `dist-workspace.toml` and Cargo.toml dist metadata are absent; no
   installer or source-tarball expectations can be derived. The hand-written `release.yml`
   matrix lists five targets. Asset presence, archive checksums and attestations are UNCONFIRMED
   because there is no draft release.

## Deferred until published

- `gh release verify` (published-release immutability verification) is not applicable until the
  release is published; it was not run.
- The shell installer's public-release fetch, installer `/--help` and prefix handling, and the
  draft-only 404 behavior could not be tested: there is no installer asset and no draft release.
- All remaining steps (assets, download, checksums, attestations, install/run, quickstart hash
  comparison, `cogsbeacon verify`, per-OS smoke-test results) are blocked by the missing draft
  release and remain UNCONFIRMED.

## Decision

**NO-GO to publish the draft** — there is no draft release or tag `v0.1.0-rc.1` to publish or
verify, and the available `improve/foundation` commit (`version = "0.1.0"`) would fail the
release workflow's tag guard for `v0.1.0-rc.1`. Re-run this verification after creating the
`v0.1.0-rc.1` draft from a commit whose Cargo.toml version is `0.1.0-rc.1`.

Total wall time: verification stopped at pre-flight; download/extract/report timings were not
measured (UNCONFIRMED).

Status update (owner decision): NO-GO moot — project does not use prerelease tags; verified by local rehearsal and the E2E fork-PR test instead, see docs/RELEASING.md.
