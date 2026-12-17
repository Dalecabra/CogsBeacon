# Releasing CogsBeacon

Owner runbook. The release workflow is [.github/workflows/release.yml](../.github/workflows/release.yml).
It runs on a pushed `v*` tag and creates a **draft** GitHub Release only: publishing the draft and
approving the `release` deployment are manual owner actions. Facts and quoted sources: [sources/F6.md](sources/F6.md).

## Before the first release

- Enable **immutable releases** (repository setting). Once a release is published, its assets
  cannot be added, replaced or deleted, and its tag cannot be moved or deleted while the release
  exists. Create the release as a draft, attach every asset, then publish.
- Have a `release` environment with required reviewers. Its deployment branch/tag policy must
  allow `main` and `v*`. With only one maintainer and `prevent_self_review` enabled, add a second
  reviewer (or turn that toggle off) before the first deployment can be approved.
- Add the crates.io **trusted publisher** for repository `dalecabra/cogsbeacon`, workflow
  `release.yml`, environment `release` (crates.io account setting; see the H4 note and
  [sources/H4.md](sources/H4.md) S-H4-21).
- The default branch requires the CI checks and a CODEOWNERS review. Tag pushes are done by the
  owner, not by a pull request.

The release workflow's `guard` job fails unless the pushed tag is exactly `v` plus the
`[package] version` in `Cargo.toml`. Every build job then packages its target, runs the archive's
binary on its own OS (`cogsbeacon --version` and a demo `report`), attests the archive, and uploads
the archive plus `.sha256` for the draft release.

## Release candidate (for example v0.1.0-rc.1)

1. Set `Cargo.toml` `[package] version = "0.1.0-rc.1"` and add the matching `CHANGELOG.md` entry.
   Run `cargo check` so the `cogsbeacon` entry in `Cargo.lock` picks up the new version, then
   `make check` until every line passes.
   Optional rehearsal: `cargo package --list --locked` must list no `.harness/`, `.github/` or
   `docs/dev/` files, and `cargo publish --dry-run --locked` must pass.
2. Commit and push `main`, then create and push the tag that equals `v` + the version:

   ```sh
   git add Cargo.toml Cargo.lock CHANGELOG.md
   git commit -s -m "Release v0.1.0-rc.1"
   git push origin main
   git tag -a v0.1.0-rc.1 -m "CogsBeacon v0.1.0-rc.1"
   git push origin v0.1.0-rc.1
   ```

3. Watch the **Release** workflow. The `guard` job validates the tag, the five OS builds run their
   smoke tests, the archives are attested, and the `release` job creates a **draft** release. The
   `publish-crate` job waits at the `release` environment gate.
4. In GitHub → Releases, open the draft, check the five archives and their `.sha256` files, the
   workflow logs and the attestations. For an rc, tick **Set as a pre-release**. Click
   **Publish release** when it is right. After that click, the assets and tag are immutable.
5. Approve the pending `release` environment deployment (Actions → the run → Review deployments)
   to let `publish-crate` run `cargo publish --locked`. If you do not want a crates.io
   prerelease, do not approve it. A crates.io version cannot be overwritten; a broken one is
   yanked, not deleted.

## v0.1.0 (final)

1. Set `Cargo.toml` version to `0.1.0`, update the `CHANGELOG.md` heading/date and entries, run
   `cargo check`, then `make check`. Confirm `cargo package --list --locked` has no `.harness/`,
   `.github/` or `docs/dev/` entries and `cargo publish --dry-run --locked` passes.
2. Commit and push `main`; create and push the tag `v0.1.0`:

   ```sh
   git add Cargo.toml Cargo.lock CHANGELOG.md
   git commit -s -m "Release v0.1.0"
   git push origin main
   git tag -a v0.1.0 -m "CogsBeacon v0.1.0"
   git push origin v0.1.0
   ```

3. Watch the Release workflow: `guard` (tag == `v0.1.0`), five builds with per-OS smoke tests,
   attestations, then the draft GitHub Release. Approve nothing yet.
4. Review the draft release, its five archives, five checksums and the attestations. Click
   **Publish release** (leave it unmarked as pre-release, and publish it as the latest release).
5. Approve the `release` environment deployment so `publish-crate` runs `cargo publish --locked`.
   Check the run is green, the crate version exists (`cargo info cogsbeacon@0.1.0`), and the
   published GitHub release shows the five archives.

## Rollback

- **Still a draft:** nothing is immutable yet; the draft (and, before publication, its tag) can be
  corrected or deleted and the tag workflow re-run. Never publish a draft you know is wrong.
- **Already published:** do not try to replace an asset, move/delete the tag, or reuse the tag
  name. Immutable releases lock the assets and tag to that commit while the release exists.
  Fix on `main`, bump `Cargo.toml` and `CHANGELOG.md` to the next patch version (for example
  `0.1.1`), run `make check`, commit and push, then release `v0.1.1` with the same draft →
  review → publish → approve steps. Mark the old release notes as superseded (title and notes can
  still be edited) and make the fixed release the latest.
- **Bad crates.io version:** publish the next patch rather than trying to reuse the version. If the
  old version must be discouraged, run `cargo yank --version 0.1.0 cogsbeacon`; a yank does not
  delete code and existing lockfiles keep working. Never delete a published release to recycle its
  tag: an immutable release's tag name cannot be reused.
