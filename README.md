# CogsBeacon

[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/Dalecabra/CogsBeacon/badge)](https://scorecard.dev/viewer/?uri=github.com/Dalecabra/CogsBeacon)

**Cost per correct answer, on every pull request.**

CogsBeacon is an offline Rust CLI and GitHub Action that reads the LLM usage logs you already have, joins them with your
eval results, and reports three numbers on every PR: **cost per successful outcome**, **projected monthly AI COGS
change**, and **gross-margin impact**. Every number is labeled **Measured**, **Estimated**, or **Not available**.

Zero API keys. Zero telemetry. Zero prompt or response text stored.

- **Using a coding agent?** Point it at [SKILL.md](SKILL.md) (or install via [.claude-plugin/marketplace.json](.claude-plugin/marketplace.json)).
- **Live preview:** [sample report](https://cogsbeacon.dalecabra.com/site/demo) · [landing page](https://cogsbeacon.dalecabra.com/site/) (deployable source: [site/demo.html](site/demo.html), [site/index.html](site/index.html)).

## Quickstart (3 minutes)

One workflow: run `cogsbeacon report`, read the three headline numbers, and act on the top waste fix.

Requires Rust 1.85 or newer (`rust-version` in [Cargo.toml](Cargo.toml)). From the repository root:

```bash
cargo install --path . --locked
cogsbeacon report --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl
```

This prints one summary line and writes three deterministic files to `.cogsbeacon/`:

- `report.json` — machine-readable report with SHA-256 hashes of all inputs, pricing snapshot, and settings
- `report.md` — sticky PR comment Markdown with headline metrics, ranked waste ledger, and collapsible details
- `report.html` — static, zero-JavaScript, zero-network HTML report you can open directly via `file://`

The default run exits `0` (verdict `PASS`: no gates are configured by default). Measured on 2026-12-17 on an Apple M4:
13.75 s for `cargo install --path . --locked` with an empty target directory, 0.73 s for the report.

Add finance settings and a base-branch report as a baseline to compute PR deltas, gross-margin impact, and gates:

```bash
cogsbeacon report --usage examples/demo/usage-base.jsonl --evals examples/demo/evals-base.jsonl \
  --config examples/demo/cogsbeacon.toml --out examples/demo/base
cogsbeacon report --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl \
  --config examples/demo/cogsbeacon.toml --baseline examples/demo/base/report.json --out examples/demo/head
```

The second command exits `1` because the `max_delta_monthly_usd` gate fails (`+$600.00/mo` against a `$500` limit); the
report is still written. `cargo run --quiet --example make_demo` regenerates the demo inputs from constants.

<details open>
<summary>Sample PR comment: head report for the bundled demo (<code>docs/sample-comment.md</code>)</summary>

<!-- cogsbeacon:v1 -->
### cogsbeacon · FAIL

| Metric | Base | This PR | Change | Evidence |
|---|---|---|---|---|
| Cost per successful outcome | $0.0510 | $0.0540 | +5.9% | Measured |
| Projected monthly AI COGS | | | +$600.00/mo | Estimated |
| Gross-margin impact | | | -0.24 pts | Estimated |

**Waste ledger** (measured waste and estimated opportunities are never added together)

| Finding | In window | Per month | Calls | Evidence | Fix |
|---|---|---|---|---|---|
| Repeated prompt prefixes with no cache hits | $0.0735–$0.1434 | $0.3149–$0.6144 | 28 | Estimated | Put the stable system prompt and tools first and enable prompt caching for this model. |
| Outputs far above the norm for their feature | $0.0244 | $0.1046 | 1 | Estimated | Set max\_tokens per feature and ask for structured, shorter outputs. |
| Retried or duplicated calls | $0.0136 | $0.0585 | 3 | Measured | Add idempotency keys, cap retries with backoff, and stop retrying non-retryable errors. |
| Failed calls (billed tokens) | $0.0124 | $0.0531 | 2 | Measured | Validate inputs before calling, set max\_tokens, and fix the top error\_type. |
| Agent runs longer than the step limit | $0.0000 | $0.0000 | 0 | Estimated | Add a step budget and a stop condition to the agent loop. |

Measured waste: $0.0260 (2.1% of cost).

<details><summary>Breakdown, assumptions and inputs</summary>

| Summary | Value | Evidence |
|---|---|---|
| Total cost (window) | $1.25 | Measured |
| Monthly run rate | $5.36 | Estimated |
| Cost per 1k requests | $13.60 | Measured |
| Effective cost per 1M tokens | $5.39 | Measured |
| Cache hit ratio | 19.1% | Measured |
| Reasoning cost share | — | Not available — No priced record reports positive reasoning tokens. Zero and an omitted count cannot be distinguished. |
| Requests | 92 | Measured |
| Eval pass rate | 66.7% (8/12) | Measured |
| Gap vs billed cost | — | Not available — Pass --billing (provider cost export) to reconcile against your bill. |
| AI COGS as % of revenue | 0.0% | Estimated |

| Model | Tier | Cost | Share | Requests |
|---|---|---|---|---|
| anthropic/claude-opus-5-5 | default | $0.9912 | 79.2% | 63 |
| anthropic/claude-opus-4-8 | default | $0.2597 | 20.8% | 29 |

**Assumptions**

- Repeated prompt prefixes with no cache hits: Savings of 41-80% of the input cost of repeat calls (arXiv 2601.06007), capped at the price-book cache-read discount.
- Outputs far above the norm for their feature: Output tokens above the 95th percentile for the same feature and model.
- Retried or duplicated calls: Attempts linked by idempotency\_key or attempt&gt;1.
- Failed calls (billed tokens): Token cost of calls whose status is error, timeout or rate\_limited.
- Agent runs longer than the step limit: Calls after step 25 in a trace (analysis.max\_spans\_per\_trace).

| Gate | Limit | Actual | Result |
|---|---|---|---|
| max\_delta\_monthly\_usd | 500 | 600 | FAIL |
| max\_cost\_per\_success\_increase\_pct | 10 | 5.882353 | PASS |
| max\_waste\_pct | 5 | 2.082459 | PASS |

</details>

<details><summary>By feature</summary>

| Feature | Cost | Share | Requests | Measured waste | Waste % | Largest estimate |
|---|---:|---:|---:|---:|---:|---|
| triage | $0.6840 | 54.7% | 34 | $0.0120 | 1.8% | — |
| summary | $0.3072 | 24.6% | 29 | $0.0128 | 4.2% | Cache $0.0735–$0.1434 |
| chat | $0.2597 | 20.8% | 29 | $0.0012 | 0.5% | — |

</details>

<sub>cogsbeacon 0.2.0 · prices genai-prices-555477bbe2a5 (2026-12-16) · report bcaf5c08c0fc · recompute with <code>cogsbeacon verify report.json</code> and the same inputs · no data left your runner</sub>
<sub>a styled report.html is also written to this run's output directory / CI artifact</sub>

</details>

The 41–80% cache-savings band printed in the sample's assumptions comes from [arXiv 2601.06007](https://arxiv.org/abs/2601.06007);
for independent corroboration, *Tail-Optimized Caching for LLM Inference* ([arXiv 2510.15152](https://arxiv.org/html/2510.15152))
similarly reports 50–90% cost savings via prompt reuse.

## Trust and verification

Other tools' numbers sometimes don't match the real invoice; this one is checkable by you, not trusted on our word.

- **Reproducible reports (`cogsbeacon verify`):** every report records the SHA-256 of each input file, the bundled pricing snapshot, and the settings, plus its own `report_sha256`. Pass `--billing` to reconcile against your provider invoice, and run `verify` to rebuild the report from the same inputs and prove it is byte-identical:

  ```bash
  cogsbeacon verify examples/demo/head/report.json \
    --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl \
    --config examples/demo/cogsbeacon.toml --baseline examples/demo/base/report.json
  ```

- **Build provenance and release attestations:** release archives are built on GitHub-hosted runners across 5 targets, published with SHA-256 checksums and SLSA build-provenance attestations (`actions/attest-build-provenance` in [.github/workflows/release.yml](.github/workflows/release.yml)). [scripts/install.sh](scripts/install.sh) verifies the archive checksum and supports `gh attestation verify` against `Dalecabra/CogsBeacon`.
- **OpenSSF Scorecard and supply-chain posture:** [.github/workflows/scorecard.yml](.github/workflows/scorecard.yml) runs [ossf/scorecard-action](https://github.com/ossf/scorecard-action) with `publish_results: true` on `main` and weekly. Third-party GitHub Actions are SHA-pinned, workflows are checked with `zizmor` and `actionlint`, dependencies are checked with `cargo-deny`, and the PR comment workflow never uses `pull_request_target`.
- **Offline and zero-text:** no API keys, no telemetry, no network calls except posting the PR comment, and prompt/response text is never stored. See [SECURITY.md](SECURITY.md) and [THREAT_MODEL.md](THREAT_MODEL.md).

### Compare recent runs

Add one `--history previous/report.json` per historical report, repeating the same
arguments on `verify`. The report includes up to 29 earlier runs and the current
run. Cost per success is the main series. Monthly run rate is an estimate.
A repeated run is omitted with a note. The same file supplied twice is an error.
Keep the original files to reproduce the report. [History format and digest rules](docs/SPEC.md#121-report-history-spec-change-s11)

The **By feature** table reports measured waste and the largest individual estimate
for each feature. Tags are visible to pull request readers. Use non-sensitive
labels and avoid customer identifiers.

## Evidence labels and known limits

| Label | Meaning |
|---|---|
| **Measured** | Computed directly from fields in your inputs, priced at the bundled snapshot. |
| **Estimated** | Depends on a stated assumption printed next to the number (never summed with measured waste). |
| **Not available** | Your inputs cannot support it; the note names the exact input that would. |

These limits are part of the evidence contract, not footnotes:

- **Request-level logs are required for the waste ledger.** Aggregate billing/usage APIs (`openai_usage`, `anthropic_usage`) count toward cost totals and billing reconciliation only; retry and failed-call waste from them is `NOT_AVAILABLE`.
- **Amazon Bedrock invocation logs have no documented error or status field** ([docs/sources/H2a.md](docs/sources/H2a.md), S-H2a-20): Bedrock records keep `status = unknown`, so status-based waste from them is `NOT_AVAILABLE`.
- **Pricing snapshot limits (F1):** the bundled snapshot is `genai-prices-555477bbe2a5` (fetched 2026-12-16, 2,292 models). `start_date` conditionals are resolved at that fetched date (240 models had an active dated entry: 237 imported at the dated price, one omitted for multiple price tiers, two were already skipped). Future `start_date` entries are ignored, and DeepSeek time-of-day (off-peak) windows use the unconditional off-peak base (peak rates are not imported). Reports whose newest usage is >45 days after the fetched date print `prices were fetched N days before the newest usage`. Details: [docs/sources/F1.md](docs/sources/F1.md), [docs/dev/PRICING_SKIPPED.md](docs/dev/PRICING_SKIPPED.md).
- **OpenTelemetry GenAI conventions are Development-stage** and may rename attributes; the `otel` adapter maintains an alias table.
- **Out of scope:** latency cost, GPU/self-hosted inference, embeddings, and image/audio pricing beyond token rates ([docs/SPEC.md](docs/SPEC.md) section 14).

## Set up your project

Run `cogsbeacon init` in the project root. Review the detected paths, then follow
the printed report command. For CI or to select specific files, supply the paths
explicitly. Use `--out-dir DIR` to scan and configure a different directory.

```sh
cogsbeacon init --non-interactive --usage logs/usage.jsonl --evals logs/evals.jsonl
cogsbeacon doctor --usage logs/usage.jsonl --evals logs/evals.jsonl
cogsbeacon report --usage logs/usage.jsonl --evals logs/evals.jsonl
cogsbeacon verify .cogsbeacon/report.json --usage logs/usage.jsonl --evals logs/evals.jsonl
```

The generated `.cogsbeacon.toml` leaves every option commented out. Large-file
counts cover the scanned header only. Run `doctor` to check the complete inputs.
For a new project, add `--workflows --action-ref COMMIT_SHA` to the initial command
to generate both workflows. Use the full lowercase commit ID of the reviewed
Action. After the release tag exists, obtain it with

```sh
git ls-remote https://github.com/Dalecabra/CogsBeacon 'refs/tags/v0.2.0^{}' 'refs/tags/v0.2.0'
```

Use the line ending in `^{}` if present. Review both workflows before committing.
Back up edited files before using `--force`, which replaces the generated config
and any requested workflows. See [setup options](docs/SPEC.md#155-init-spec-change-s10).

## GitHub Action

Copy [examples/workflows/cogsbeacon.yml](examples/workflows/cogsbeacon.yml) (the `pull_request` producer, read-only
token) and [examples/workflows/cogsbeacon-comment.yml](examples/workflows/cogsbeacon-comment.yml) (the `workflow_run`
comment job, `actions: read` and `pull-requests: write`, no checkout) into `.github/workflows/`. In another
repository, replace `uses: ./` with `uses: dalecabra/cogsbeacon@<40-char commit SHA> # vX.Y.Z`. Action inputs
(`usage`, `evals`, `billing`, `baseline`, `config`, `pricing`, `fail-on-gate`, `comment`, `use-release`) and
outputs are defined in [action.yml](action.yml).

<details>
<summary>Workflow YAML: <code>examples/workflows/cogsbeacon.yml</code> and <code>examples/workflows/cogsbeacon-comment.yml</code></summary>

`examples/workflows/cogsbeacon.yml`:

```yaml
# Fork-safe report producer: the pull_request token is read-only.
# Copy with cogsbeacon-comment.yml. In another repository replace `uses: ./`
# with `uses: dalecabra/cogsbeacon@<40-char commit SHA> # vX.Y.Z`.
name: CogsBeacon

on:
  pull_request:

permissions: {}

jobs:
  cogsbeacon:
    runs-on: ubuntu-latest
    permissions:
      contents: read
    steps:
      - name: Check out the pull request
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false

      - name: Record the pull request head SHA in the report directory
        env:
          PR_HEAD_SHA: ${{ github.event.pull_request.head.sha }}
        run: |
          mkdir -p .cogsbeacon
          printf '%s\n' "$PR_HEAD_SHA" > .cogsbeacon/head-sha.txt

      - name: CogsBeacon
        uses: ./  # zizmor: ignore[self-repository] actionlint 1.7.12 cannot parse GitHub's 2026 $/ self-repository syntax
        with:
          usage: |
            examples/demo/usage-head.jsonl
          evals: |
            examples/demo/evals-head.jsonl
```

`examples/workflows/cogsbeacon-comment.yml`:

```yaml
# Privileged companion to cogsbeacon.yml. It never checks out or executes pull
# request code: it only parses the report artifact and posts its report.md.
name: CogsBeacon comment

on:
  # zizmor: ignore[dangerous-triggers] fork-safe: no checkout or execution of PR code; only a validated artifact is parsed
  workflow_run:
    workflows: ["CogsBeacon"]
    types: [completed]

permissions: {}

jobs:
  comment:
    if: github.event.workflow_run.event == 'pull_request'
    runs-on: ubuntu-latest
    permissions:
      actions: read
      pull-requests: write
    steps:
      - name: Download the report artifact from the triggering run
        uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        with:
          name: cogsbeacon-report
          path: artifact
          run-id: ${{ github.event.workflow_run.id }}
          github-token: ${{ github.token }}

      - name: Validate the artifact and upsert the sticky comment
        shell: bash
        env:
          GH_TOKEN: ${{ github.token }}
          REPO: ${{ github.repository }}
          HEAD_SHA: ${{ github.event.workflow_run.head_sha }}
        run: |
          set -euo pipefail
          python3 - <<'PY'
          import json
          import os
          import re
          import subprocess
          import sys
          from pathlib import Path

          artifact = Path("artifact")
          report_file = artifact / "report.json"
          md_file = artifact / "report.md"
          head_file = artifact / "head-sha.txt"

          def fail(message):
              print(f"cogsbeacon comment: {message}", file=sys.stderr)
              sys.exit(1)

          if not report_file.is_file() or not md_file.is_file():
              fail("artifact is missing report.json or report.md")
          try:
              report = json.loads(report_file.read_text(encoding="utf-8"))
          except Exception as exc:
              fail(f"report.json is not valid JSON: {exc}")
          if not isinstance(report, dict) or report.get("schema") != "cogsbeacon/report@1":
              fail("report.json does not have schema cogsbeacon/report@1")
          marker = "<!-- cogsbeacon:v1 -->"
          body = md_file.read_text(encoding="utf-8")
          if not body.startswith(marker):
              fail("report.md does not start with the cogsbeacon marker")
          if len(body) > 60000:
              fail("report.md is over the 60,000 character limit")
          if not head_file.is_file():
              fail("artifact is missing head-sha.txt")
          head_sha = os.environ["HEAD_SHA"]
          artifact_head = head_file.read_text(encoding="utf-8").strip()
          if not re.fullmatch(r"[0-9a-f]{40}", head_sha) or artifact_head != head_sha:
              fail("artifact head SHA does not match workflow_run.head_sha")

          repo = os.environ["REPO"]

          def gh(*args):
              return subprocess.run(
                  ["gh", *args], check=True, capture_output=True, text=True
              ).stdout

          pages = json.loads(
              gh("api", "--paginate", "--slurp", f"repos/{repo}/pulls?state=open&per_page=100")
          )
          prs = [
              pr
              for page in pages
              for pr in page
              if pr.get("head", {}).get("sha") == head_sha
          ]
          if len(prs) != 1:
              print(
                  f"cogsbeacon comment: expected one open PR for {head_sha}, "
                  f"found {len(prs)}; nothing to do"
              )
              sys.exit(0)
          pr_number = prs[0]["number"]

          comment_pages = json.loads(
              gh(
                  "api",
                  "--paginate",
                  "--slurp",
                  f"repos/{repo}/issues/{pr_number}/comments?per_page=100",
              )
          )
          comments = [comment for page in comment_pages for comment in page]
          sticky = next(
              (
                  comment
                  for comment in comments
                  if comment.get("user", {}).get("login") == "github-actions[bot]"
                  and marker in (comment.get("body") or "")
              ),
              None,
          )
          payload = Path("comment-payload.json")
          payload.write_text(json.dumps({"body": body}), encoding="utf-8")
          if sticky:
              gh(
                  "api",
                  "--method",
                  "PATCH",
                  f"repos/{repo}/issues/comments/{sticky['id']}",
                  "--input",
                  str(payload),
              )
              print(f"cogsbeacon comment: updated sticky comment {sticky['id']} on PR #{pr_number}")
          else:
              gh(
                  "api",
                  "--method",
                  "POST",
                  f"repos/{repo}/issues/{pr_number}/comments",
                  "--input",
                  str(payload),
              )
              print(f"cogsbeacon comment: created sticky comment on PR #{pr_number}")
          PY
```

</details>

See [examples/workflows/bedrock-oidc.yml](examples/workflows/bedrock-oidc.yml) for read-only AWS access with GitHub
OIDC.

## Advanced

### Additional CLI commands

- **Preflight check (`doctor`):** validates config, pricing snapshot freshness, and adapter/reader auto-detection before CI runs:
  `cogsbeacon doctor --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl --config examples/demo/cogsbeacon.toml`
- **Model-swap repricing (`what-if`):** replays usage logs under one or more `--map <from>=<to>` model substitutions against the bundled snapshot:
  `cogsbeacon what-if --usage examples/demo/usage-head.jsonl --map anthropic/claude-opus-5-5=anthropic/claude-opus-4-8`
- **FinOps FOCUS v1.2 export (`focus`):** exports priced usage rows as a 16-column FOCUS v1.2 CSV ([docs/sources/Y3.md](docs/sources/Y3.md)):
  `cogsbeacon focus --usage examples/demo/usage-head.jsonl --out focus.csv`
- **Shareable summary (`share`):** renders a compact, zero-text Markdown, text, or JSON summary from an existing `report.json`:
  `cogsbeacon share examples/demo/head/report.json --format markdown`
- **Compare two reports (`compare`):** prints metric deltas between a base and head `report.json`:
  `cogsbeacon compare examples/demo/base/report.json examples/demo/head/report.json`
- **Inspect pricing (`pricing`):** shows the bundled snapshot provenance (`cogsbeacon pricing info`) or a model's rates (`cogsbeacon pricing show <model>`).
- **List adapters (`adapters`):** prints all registered usage adapters and eval readers (`cogsbeacon adapters`).

### Simulate a static routing policy

Try this example with the synthetic fixture pricing. The first matching rule wins.
Use a final `--map` for calls that match no route.

```sh
cogsbeacon what-if --usage tests/fixtures/usage_basic.jsonl --pricing tests/fixtures/pricing_test.json \
  --route "feature:support=acme-small" --route "input_tokens<=2000=acme-small" \
  --format markdown --out .cogsbeacon
```

Inspect `what-if.md` for matched and changed request shares, then check the
exclusions in `what-if.json`. A missing price never counts as savings. Validate
quality with evals before switching. The estimate reuses token counts, cache
behavior and pass rates even when the target tokenizer differs.

### Supported adapters and pricing snapshot

| Adapter | Source | Level | What it can measure |
|---|---|---|---|
| `otel` | OTLP/JSON traces with OpenTelemetry GenAI spans | request-level | cost, waste ledger, trace-linked outcome cost |
| `bedrock` | Amazon Bedrock model invocation logs (JSON lines or CloudWatch export) | request-level | cost and cache; status stays `unknown` (see limits above) |
| `litellm` | LiteLLM proxy SpendLogs export (CSV or JSON) | request-level | cost, waste ledger, trace-linked outcome cost |
| `langfuse` | Langfuse observations export (GENERATION observations) | request-level | cost, waste ledger, trace-linked outcome cost |
| `openai_usage` | OpenAI organization Usage (completions) and Costs API pages (aggregate) | aggregate | cost totals and billing reconciliation; excluded from the waste ledger |
| `anthropic_usage` | Anthropic usage and cost report pages, legacy and beta Analytics API (aggregate) | aggregate | cost totals and billing reconciliation; excluded from the waste ledger |
| `jsonl` | Native CogsBeacon records, one JSON object per line ([docs/SPEC.md](docs/SPEC.md) §3.2) | request-level | all metrics |

Eval readers: `jsonl` (`{case_id, pass, trace_id?, cost?}`) and `promptfoo` (promptfoo results JSON or JSONL rows).
Pass inputs as `[ADAPTER=]FILE` or `[READER=]FILE`; the format is auto-detected from the first 4,096 characters when
the prefix is omitted.

The bundled snapshot is `data/pricing.json` (`genai-prices-555477bbe2a5`, 2,292 models, fetched 2026-12-16) from
[pydantic/genai-prices at commit 555477b](https://github.com/pydantic/genai-prices/blob/555477bbe2a59fae337d742407d5971dcbca8df7/prices/new_data/v3/data.json)
(MIT). Provenance is recorded in [pricing.lock](pricing.lock) and [docs/sources/H3.md](docs/sources/H3.md); the importer
is [examples/import_genai_prices.rs](examples/import_genai_prices.rs).

### Recipes, workflows, and static site

- **Zero-text SDK loggers:** drop-in Python and Node.js wrappers that emit `jsonl` usage records without storing prompt or response text ([examples/sdk/README.md](examples/sdk/README.md)).
- **Promptfoo evals:** end-to-end Promptfoo recipe and fork-safe workflow ([examples/promptfoo/README.md](examples/promptfoo/README.md), [examples/workflows/cogsbeacon-promptfoo.yml](examples/workflows/cogsbeacon-promptfoo.yml)).
- **Fork-safe auto-baseline:** publish and consume a default-branch baseline artifact without `pull_request_target` ([docs/AUTO_BASELINE.md](docs/AUTO_BASELINE.md), [examples/workflows/cogsbeacon-baseline.yml](examples/workflows/cogsbeacon-baseline.yml), [examples/workflows/cogsbeacon-auto-baseline.yml](examples/workflows/cogsbeacon-auto-baseline.yml)).
- **Fork-PR E2E testing:** consolidated E2E runbook using the owner's fork ([docs/E2E_TESTING.md](docs/E2E_TESTING.md)).
- **Static demo site (`site/`):** zero-JS landing page and sample report, live at [cogsbeacon.dalecabra.com/site/](https://cogsbeacon.dalecabra.com/site/) and [cogsbeacon.dalecabra.com/site/demo](https://cogsbeacon.dalecabra.com/site/demo); source files are [site/index.html](site/index.html) and [site/demo.html](site/demo.html).

### Prebuilt binaries and release rehearsal

Once a release tag (`vX.Y.Z`) is published, [scripts/install.sh](scripts/install.sh) installs the matching 5-target
release archive with SHA-256 verification (and optional `gh attestation verify`):

```bash
bash scripts/install.sh --dry-run --version 0.1.0
```

To rehearse the full release build, packaging, checksums, and binary smoke tests offline before tagging, run
`bash scripts/rehearse_release.sh` (see [docs/RELEASING.md](docs/RELEASING.md)).

### Configuration

See [.cogsbeacon.toml.example](.cogsbeacon.toml.example) and [docs/SPEC.md](docs/SPEC.md) §13. The demo settings are in
[examples/demo/cogsbeacon.toml](examples/demo/cogsbeacon.toml).

## How it compares

Checked 2026-12-17 against the 12 repositories in [docs/dev/COMPETITORS.md](docs/dev/COMPETITORS.md); the full matrix,
definitions, and quotes are there and in [docs/sources/H0.md](docs/sources/H0.md). Cost per successful outcome and
gross-margin points were not found in the READMEs checked on 2026-12-17 (the first 6,000 bytes of each README).
`noah-thing/receipt` is the closest overlap: its example prints a retry count and its `receipt advice` targets retries
that re-send everything and context re-sent without caching, with a dollar saving where it can be computed. That is
advice, not a measured waste ledger, and cost per successful outcome was not found in the READMEs checked on 2026-12-17.

| Tool (2026-12-17) | Cost per successful outcome | Retry/failure waste | Cache-savings opportunity | Gross-margin or finance output | Offline, no keys | Verify/reproducible reports |
|---|---|---|---|---|---|---|
| CogsBeacon | Yes | Yes | Yes | Yes | Yes | Yes |
| [AiGanak/llm-cost-action](https://github.com/AiGanak/llm-cost-action) | No | No | No | Partial | Yes | No |
| [rc397/calcis-action](https://github.com/rc397/calcis-action) | No | No | No | Partial | No | No |
| [Jwrede/tokentoll](https://github.com/Jwrede/tokentoll) | No | No | No | Partial | Partial | No |
| [CHERCED-DEV/costo-llm](https://github.com/CHERCED-DEV/costo-llm) | No | No | No | Partial | Yes | Yes |
| [faraa2m/tokenometer](https://github.com/faraa2m/tokenometer) | No | No | No | No | Partial | No |
| [CipherDriftX/plarix-scan](https://github.com/CipherDriftX/plarix-scan) | No | No | No | Partial | No | No |
| [ollieb89/llm-cost-tracker](https://github.com/ollieb89/llm-cost-tracker) | No | No | No | Partial | Yes | No |
| [noah-thing/receipt](https://github.com/noah-thing/receipt) | No | Partial | Yes | Partial | Yes | No |
| [SamuelZ12/prtokens](https://github.com/SamuelZ12/prtokens) | No | No | No | No | Partial | No |
| [promptfoo/promptfoo-action](https://github.com/promptfoo/promptfoo-action) | No | No | No | No | No | No |
| [braintrustdata/eval-action](https://github.com/braintrustdata/eval-action) | No | No | No | No | No | No |
| `mizcausevic-dev/llm-cost-rollup-action` | — | — | — | — | — | — |

`Partial` is the limited form defined in [docs/dev/COMPETITORS.md](docs/dev/COMPETITORS.md); every Yes or Partial cell
has a README quote and URL in [docs/sources/H0.md](docs/sources/H0.md). Among the READMEs checked on 2026-12-17 (the
first 6,000 bytes of each), `CHERCED-DEV/costo-llm` is the only tool with a report hash and `promptfoo/promptfoo-action`
is the only one that mentions `pull_request_target`, with a checkout-credential caution; a fork-safe comment workflow was
not found in those READMEs. `mizcausevic-dev/llm-cost-rollup-action` returned HTTP 404 on 2026-12-17 and was not
assessed.

## Documentation

- [docs/SPEC.md](docs/SPEC.md) — full specification, formulas, evidence contract, HTML report contract, and future research roadmap
- [docs/ADAPTER_GUIDE.md](docs/ADAPTER_GUIDE.md) & [docs/API.md](docs/API.md) — writing and testing usage adapters and eval readers
- [docs/AUTO_BASELINE.md](docs/AUTO_BASELINE.md) — fork-safe default-branch baseline workflow
- [docs/E2E_TESTING.md](docs/E2E_TESTING.md) — owner-fork end-to-end PR comment testing
- [docs/RELEASING.md](docs/RELEASING.md) — release, Marketplace, crates.io, and static site runbook
- [docs/PERFORMANCE.md](docs/PERFORMANCE.md) — 1M-record memory and throughput benchmarks
- [docs/SOURCES.md](docs/SOURCES.md) — index of verified external sources
- [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md), [THREAT_MODEL.md](THREAT_MODEL.md), [CHANGELOG.md](CHANGELOG.md)

## License and name

Apache-2.0 (see [LICENSE](LICENSE), [NOTICE](NOTICE), and [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)).
**Name and trademarks:** the Apache license does not grant rights to the CogsBeacon name; forks must rename. See
[docs/NAME_CLEARANCE.md](docs/NAME_CLEARANCE.md).

## Production help

Want this wired into production routing, caching, and cost attribution? 1-week AI-COGS Audit, $3,500: [dalecabra.com](https://dalecabra.com)
