# Releasing CogsBeacon

The release owner tags a reviewed commit on `main`. The [release workflow](https://github.com/Dalecabra/CogsBeacon/blob/main/.github/workflows/release.yml)
builds a draft GitHub Release. Publishing the draft and approving the crates.io deployment are
separate decisions. See the [release sources](sources/F6.md) and [first-publish sources](sources/PR6.md).

## Prepare the release pull request

1. Confirm the package and lockfile versions, both marketplace manifest versions, installer examples
   and Action comments. Date the changelog when the release date is known. Keep every commit signed off.
2. Review the current price source and date in `pricing.lock`, spot checks in `tests/pricing_snapshot.rs`
   and the generated skips and cross-check under `docs/dev/`. Resolve competing refresh PRs.
   If a refresh is needed, pin a full source commit, import it, cross-check and regenerate
   before the final tests. Confirm the upstream license matches `THIRD_PARTY_LICENSES.md`.
3. From the clean, committed release branch run the checks below. Use the minimum Rust version
   declared in `Cargo.toml` for the second set of tests. The publish rehearsal needs registry access.

```bash
set -euo pipefail
scripts/check.sh
cargo deny check
msrv="$(sed -n 's/^rust-version = "\([^"]*\)"/\1/p' Cargo.toml)"
case "$msrv" in *.*.*) ;; *.*) msrv="$msrv.0" ;; *) exit 1 ;; esac
cargo "+$msrv" fmt --all -- --check
cargo "+$msrv" check --all-targets --locked
cargo "+$msrv" clippy --all-targets --locked -- -D warnings
cargo "+$msrv" test --locked
actionlint .github/workflows/*.yml examples/workflows/*.yml
zizmor .
scripts/regen_derived.sh
tree="$(git status --porcelain)"
test -z "$tree"
scripts/rehearse_release.sh
cargo publish --dry-run --locked
make bench
```

The rehearsal verifies the host archive and checksum, compares all three head reports and
runs `verify`. It rejects a dirty checkout, failed or empty package listings and any file
under `.harness/`, `.github/`, `docs/dev/`, `reference/` or `site/`. Run two independent demo
builds and compare the base and head outputs byte for byte. Follow [the Linux scale procedure](PERFORMANCE.md)
for the 1,000,000,000-byte limit. Record the measured peak and test count in the PR.

Require six passing OS and Rust test jobs, lint, CodeQL and a successful dogfood run with
one sticky comment on the final commit. Check the same results on the upstream PR, approving
fork checks if needed. Obtain the required CODEOWNERS review and use a merge commit to retain
sign-offs. If the release tree changes, rerun verification before tagging.

## Tag the reviewed main branch

Enable immutable releases and configure the `release` environment with required reviewers
and a policy allowing release tags and `main`. Assign an eligible second reviewer when
self-review is prevented. Use a final version directly, without a prerelease tag.
From the upstream clone confirm the clean working tree and reviewed commit before pushing.

```bash
set -euo pipefail
git switch main
git pull --ff-only origin main
tree="$(git status --porcelain)"
test -z "$tree"
git log -1 --oneline
version="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
test -n "$version" && git tag -a "v$version" -m "CogsBeacon v$version" &&
  git push origin "refs/tags/v$version"
```

The guard checks that the tag equals `v` plus the package version. Verify five OS and architecture
builds, archive smoke tests and attestations. Inspect the draft for five archives and five matching
SHA-256 files. Check the release notes, accept the Marketplace Developer Agreement if needed,
enable two-factor authentication, select **Publish this Action to the GitHub Marketplace** and
choose a category. Publish only after all assets are present. Publication locks the tag and
assets when immutable releases are enabled.

## Publish the crate

**First publication only.** The registry requires an existing crate for trusted publishing.
Reject the waiting `publish-crate` deployment for this tag. This intentionally leaves that job
unapproved. Use a short-lived crates.io token restricted to publishing new crates. From a clean
checkout of the exact tag, enter the token at the interactive login prompt.

```bash
set -euo pipefail
git switch --detach "v$version"
cargo publish --dry-run --locked
cargo login
cargo publish --locked
cargo info "cogsbeacon@$version"
cargo logout
```

Revoke the temporary token on crates.io. In the crate settings configure the GitHub trusted
publisher with repository `Dalecabra/CogsBeacon`, workflow `release.yml` and environment `release`.

**Later versions.** After reviewing the draft and publishing the GitHub Release, approve the
`release` deployment. Verify that `publish-crate` succeeds and `cargo info "cogsbeacon@$version"`
returns the intended version.

## Verify distribution and recover from mistakes

- Test `bash scripts/install.sh --version "$version"` against the published assets with
  attestation verification enabled. Run the installed binary with `--version`.
- Confirm the [landing page](https://cogsbeacon.dalecabra.com/) and [demo](https://cogsbeacon.dalecabra.com/demo)
  after the site deploys from `main`. Compare the full Verify digest to
  `examples/demo/head/report.json`. Replace Action placeholders in follow-up examples with the
  reviewed tag's commit ID. Use the peeled `^{}` line from the README lookup for annotated tags.
- Hold an incorrect draft. For a published error, fix the issue on `main`, increment the patch
  version, repeat verification, and mark the old notes superseded. Never recycle a tag or
  registry version. If a bad crate version should be discouraged, the owner can run
  `cargo yank --version "$version" cogsbeacon`. Existing lockfiles continue to work.
