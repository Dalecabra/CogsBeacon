# Automatic Base-Branch Baseline (Fork-Safe)

To compute **monthly COGS delta** and **gross-margin impact** (`docs/SPEC.md` §8), CogsBeacon
compares a pull request's report against a `report.json` from the base branch (`--baseline`).
Instead of committing `report.json` into git or using `pull_request_target`, use the two-workflow
artifact pattern in `examples/workflows/`:

1. **`examples/workflows/cogsbeacon-baseline.yml`** — runs on `push` to `main`, builds the base
   report, and uploads `.cogsbeacon/report.json` as the `cogsbeacon-baseline` artifact (90-day
   retention, `contents: read`).
2. **`examples/workflows/cogsbeacon-auto-baseline.yml`** — runs on `pull_request` with
   `contents: read` and `actions: read`, queries the latest successful `CogsBeacon baseline` run on
   `github.base_ref`, downloads `cogsbeacon-baseline` if present, and passes it to `baseline:`.

## First-run and fork behavior

- **First run (no baseline yet):** if no successful `cogsbeacon-baseline` artifact exists on the
  base branch, `steps.base.outputs.path` is empty and CogsBeacon runs without `--baseline`. Delta
  and margin lines cleanly report `NOT_AVAILABLE` instead of failing the PR.
- **Fork PRs:** both workflows use read-only tokens (`contents: read`, `actions: read`) and never
  use `pull_request_target`. Pair with `examples/workflows/cogsbeacon-comment.yml` (`workflow_run`)
  to post sticky PR comments without checking out PR code.
- **Pinning:** replace `uses: ./` with `uses: Dalecabra/CogsBeacon@<commit SHA of v0.2.0> # v0.2.0` when
  copying these workflows into another repository. Once the tag is published, use

  ```sh
  git ls-remote https://github.com/Dalecabra/CogsBeacon 'refs/tags/v0.2.0^{}' 'refs/tags/v0.2.0'
  ```

  Copy the full commit ID from the `^{}` line for an annotated tag. Otherwise use the tag line.
