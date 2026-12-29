# Threat model

Scope: the `cogsbeacon` library and CLI, the composite Action in `action.yml`, the example
workflows in `examples/workflows/`, and the release workflow. The tool reads untrusted usage,
eval, billing, config and pricing files, produces a report, and (through a separate workflow)
posts that report as a pull request comment.

## Assets

- Repository contents and the default branch.
- GitHub tokens, Actions secrets, and the short-lived `GITHUB_TOKEN` used by workflows.
- LLM usage and eval data, and the derived report: model names, feature tags, trace ids, input
  hashes, costs, filenames.
- Report integrity: input hashes, pricing hash, config hash, baseline hash, `report_sha256`.
- Release artifacts, their digests and build provenance; the crates.io publishing token.
- Runner time and CI availability.

## Trust boundaries and mitigations

| Boundary | Untrusted input | Mitigation |
|---|---|---|
| Fork pull request into the producer workflow | PR code, changed files, workflow inputs, pull request metadata | `examples/workflows/cogsbeacon.yml` runs on `pull_request` with `contents: read` and `persist-credentials: false`; the fork token is read-only and has no secrets. The producer only writes a report and uploads the artifact. No `pull_request_target` is used anywhere. |
| Artifact from the producer run into the comment workflow | `report.json`, `report.md`, `head-sha.txt` produced from contributor-controlled input | The `workflow_run` comment job has only `actions: read` and `pull-requests: write`; it never checks out or executes PR code. It validates the report schema `cogsbeacon/report@1`, the first-line marker, the 60,000-character limit, and `head-sha.txt == workflow_run.head_sha`; it finds exactly one open PR by that head SHA and updates or creates only the bot comment that carries the marker. Invalid artifacts exit non-zero. |
| `workflow_run` token and other workflow tokens | GitHub-provided tokens | Job-scoped least privilege (`permissions: {}` at workflow level where possible); untrusted values reach shell steps through `env:`; no secret is exposed to `pull_request` runs. The privileged job only runs on completed `CogsBeacon` workflow runs for `pull_request` events. |
| Local CLI input | Usage, eval, billing, config and pricing files, filenames, JSON/CSV fields | Adapters parse data only. Negative or non-integer token counts are errors with a line number; text is hashed in memory and dropped; report text is escaped before Markdown output; reports record basenames, not full paths. The CLI does not use the network, the clock, randomness or float money. `verify` re-checks input hashes, pricing/config/baseline hashes and rebuilds the report. |
| Supply chain | Third-party actions, crates, the bundled pricing snapshot | Third-party actions are pinned to a 40-character SHA with a version comment; `actionlint`, `zizmor`, `cargo deny check`, the adapter line budget and the safety/pin scans run in `make check` and CI. `Cargo.lock` is committed and `--locked` is used. Release archives carry `.sha256` files and build provenance; `use-release` verifies both before running. Pricing data is locked in `pricing.lock` and attributed in `THIRD_PARTY_LICENSES.md`. |
| Release and publishing | Tags, release workflow environment, registry credentials | The release workflow is triggered by a tag, uses a `release` environment, and uses crates.io trusted publishing after the first manual publication. The owner settings checklist requires immutable releases, required reviewers, branch protection and the trusted publisher. |

## The tj-actions/changed-files lesson (CVE-2025-30066)

In March 2025, the tags for `tj-actions/changed-files` through v45.0.7 were moved to a malicious
commit. Workflows that referenced a movable tag ran attacker-controlled code, and the action
wrote secrets found in runner memory to its logs
([GitHub advisory GHSA-mrrh-fwg8-r2c3](https://github.com/advisories/GHSA-mrrh-fwg8-r2c3),
[CVE-2025-30066](https://nvd.nist.gov/vuln/detail/CVE-2025-30066)).

Controls in this repository:

- Every third-party `uses:` is a full 40-character commit SHA with a `# vX.Y.Z` comment; the CI
  pin check and `scripts/check.sh` reject anything else.
- No workflow gives a write token or secret to a `pull_request` run or to contributor code.
- The privileged comment path runs on `workflow_run`, does no checkout, and treats the artifact
  as untrusted data with a schema and SHA check.
- Jobs request only the permissions they use; checkout steps set `persist-credentials: false`.
- Dependabot updates are reviewed as code changes: a SHA pin stops a tag from moving; it does not
  make the pinned code trustworthy.

## Feature metadata in pull request comments

The feature breakdown exposes feature tags to everyone who can read a pull request.
Tags can identify projects, customers or internal launches. Use short, non-sensitive
categories. The renderers escape markup and mentions, but escaping cannot make
a sensitive product name private. History points contain digests, dates and metrics
only. Integrity checks detect edits without establishing the identity of the author.

## Residual risks

- The PR report neutralizes at-sign mentions. Markdown from `cogsbeacon share` keeps
  backslash-style escapes for compatibility. Mentions can remain live when pasted
  into a discussion. Review the summary or use plain text before sharing.

- A compromised maintainer account, GitHub Actions, or the pinned commit itself is not mitigated
  by SHA pinning.
- The artifact validator is the only gate between an untrusted report and a bot-authored comment.
  A validation bug could let contributor-controlled Markdown be posted under the bot identity.
- Reports contain metadata (model names, feature tags, trace ids, hashes, costs) and the comment
  is public on the pull request. Input text is not stored, but unsalted SHA-256 hashes of
  low-entropy prompts can be guessed.
- Hostile or huge usage/eval files can consume runner CPU and memory; parsing is in-process and
  not sandboxed.
- Verified reports prove internal consistency with the supplied inputs and hashes, not that the
  inputs are true, complete, or priced at current provider rates.
- The importer resolves dated rates at the snapshot date and omits unsupported pricing
  conditions. Time-of-day rates and later changes can still cause differences from invoices.
  Check `pricing.lock`, `docs/dev/PRICING_SKIPPED.md` and `docs/dev/PRICING_DIFFS.md`.
- Review `share` output for live at-sign mentions before posting it on GitHub.
- The `workflow_run` path depends on GitHub's event and artifact delivery. A pull request whose
  head SHA changes before the comment job runs is skipped rather than commented with stale data.
- Bedrock failed calls and error fields are UNCONFIRMED because the documented log schema has no
  such field; Bedrock status stays `unknown`.
