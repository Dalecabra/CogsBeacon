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

## Tagging policy (no prerelease / `-rc` tags)

CogsBeacon does not use `-rc` or other prerelease tags. Once local rehearsal and the E2E fork-PR
test both pass, tag `v0.1.0` (or the target `vX.Y.Z`) directly. If a published release turns out to
be bad, ship a new patch version (for example `v0.1.1`) — never reuse a tag and never publish an
`-rc` tag.

## v0.1.0 (final)

1. Confirm `Cargo.toml` version is `0.1.0`, update the `CHANGELOG.md` heading/date and entries, run
   `cargo check`, then `make check`. Confirm `cargo package --list --locked` has no `.harness/`,
   `.github/`, `docs/dev/`, or `site/` entries and `cargo publish --dry-run --locked` passes, and
   confirm the E2E fork-PR test passes.
2. Commit and push `main`; create and push the tag `v0.1.0` directly:

   ```sh
   git add Cargo.toml Cargo.lock CHANGELOG.md
   git commit -s -m "Release v0.1.0"
   git push origin main
   git tag -a v0.1.0 -m "CogsBeacon v0.1.0"
   git push origin v0.1.0
   ```

3. Watch the Release workflow: `guard` (tag == `v0.1.0`), five builds with per-OS smoke tests,
   attestations, then the draft GitHub Release. Approve nothing yet.
4. Review the draft release, its five archives, five checksums and the attestations. Check
   **"Publish this Action to the GitHub Marketplace"** (`action.yml` already sets `name`,
   `description`, `author`, and `branding` with `bar-chart-2`/`blue`), pick a category (e.g.
   *Continuous integration* or *Code quality*), leave it unmarked as pre-release, and click
   **Publish release**.
5. Approve the `release` environment deployment so `publish-crate` runs `cargo publish --locked`.
   Check the run is green, the crate version exists (`cargo info cogsbeacon@0.1.0`), and the
   published GitHub release shows the five archives.
6. Keep `site/demo.html` synced with `examples/demo/head/report.html` whenever report rendering
   changes; Cloudflare Pages (output directory `site`, no build command) or GitHub Pages serves
   the static landing page and live demo report directly from `main`.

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
