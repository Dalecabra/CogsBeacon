# ![CogsBeacon — Cost per successful outcome](docs/assets/cogsbeacon.svg)

**Did this pull request make a correct answer cheaper?** CogsBeacon joins LLM usage logs
with evaluation results, measures spending on failures and retries, and estimates how a
change affects monthly costs and gross margin. Run the Rust CLI locally or post a report
on every pull request with the GitHub Action.

[**Try the demo**](#quickstart) · [Live demo](https://cogsbeacon.dalecabra.com/demo) · [Sample PR comment](docs/sample-comment.md) · [Set up CI](#github-action) · [For security and legal reviewers](docs/FOR_BUYERS.md) · [Changelog](CHANGELOG.md)

## When lower spend costs more

In the [synthetic support app](examples/demo/README.md), the team switches the triage
model. Usage costs fall, but fewer cases pass. Divide spending on the traces linked to
the evals by the number of passing cases to see what happened.

<!-- demo:start -->
| Measured in the demo | Base | Pull request |
|:--|--:|--:|
| Total usage cost | $1.37 | $1.25 |
| Measured waste | $0.0290 | $0.0260 |
| Cost of traces linked to evals | $0.5100 | $0.4320 |
| **Cost per successful outcome** | $0.0510 | $0.0540 |
| Evals passed | 10 of 12 | 8 of 12 |

Cost per success changed by **+5.9%**. At 200,000 successful outcomes per month,
the estimated change is **+$600.00/month** in AI costs and **-0.24 pts** in gross margin.
The $500.00 monthly increase limit gives a **FAIL** verdict.

[Bundled prices](pricing.lock) cover **2,495 models** as of **2026-12-29**.
<!-- demo:end -->

The [demo settings](examples/demo/cogsbeacon.toml) supply volume, revenue and gate
limits. Change those assumptions to see which decisions depend on them.

## Quickstart

You need Rust 1.85 or newer. This example reads the included files and writes to
`.cogsbeacon/`. It needs no provider credentials.

```sh
git clone https://github.com/Dalecabra/CogsBeacon
cd CogsBeacon
cargo build --release --locked
./target/release/cogsbeacon report \
  --usage examples/demo/usage-head.jsonl \
  --evals examples/demo/evals-head.jsonl
```

Open **`.cogsbeacon/report.html`** in a browser. The self-contained report works offline,
with keyboard navigation, dark mode and a printable view. Use `report.md` for a review
comment and `report.json` for automation.

### Reproduce the pull request

The first example has no gates. Add the checked-in baseline and settings to reproduce
the comparison above. **Exit 1 is expected here.** The monthly cost gate fails and all
three reports are still written.

```sh
./target/release/cogsbeacon report \
  --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl \
  --config examples/demo/cogsbeacon.toml --baseline examples/demo/base/report.json

./target/release/cogsbeacon verify .cogsbeacon/report.json \
  --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl \
  --config examples/demo/cogsbeacon.toml --baseline examples/demo/base/report.json
```

`verify` checks the saved digest and rebuilds the report. A matching result confirms
reproducibility with those inputs. Use `--billing` to compare costs with a provider export.

## Use your own data

Install the CLI from this checkout with `cargo install --path . --locked`. In your
project root, run `cogsbeacon init` to discover supported files and create a commented
`.cogsbeacon.toml`. Review the detected paths, then run the printed command. For explicit
paths, replace the filenames here with yours.

```sh
cogsbeacon doctor --usage logs/usage.jsonl --evals logs/evals.jsonl
cogsbeacon report --usage logs/usage.jsonl --evals logs/evals.jsonl
```

| Input | Supported formats | What you can learn |
|:--|:--|:--|
| Request logs | Native JSONL, OpenTelemetry, Bedrock, LiteLLM, Langfuse | Cost per call, feature breakdown, waste and trace-linked outcomes |
| Aggregate exports | OpenAI organization usage and costs, Anthropic usage | Cost totals and billing comparisons where supported |
| Eval results | Native JSONL, Promptfoo | Pass rate and cost per successful outcome |

Match trace IDs between usage and evals. Check the coverage note when only some traces
join. Aggregate exports cannot identify individual retries. Bedrock invocation logs
leave status unknown. Run `cogsbeacon adapters` for the registered input names.

[Python and Node loggers](examples/sdk/README.md) · [Promptfoo recipe](examples/promptfoo/README.md) · [Configuration](.cogsbeacon.toml.example) · [Agent instructions](SKILL.md) · [Plugin](.claude-plugin/marketplace.json)

### Read the evidence

- **Measured** values come from your records and the selected prices. The waste ledger
  counts billed failures and retries. Use the feature breakdown to find where to investigate.
- **Estimated** values depend on assumptions. Cache opportunities and shorter-output
  estimates stay separate from measured waste. See the [calculation rules](docs/SPEC.md).
- **Not available** means the inputs lack the evidence for a number. For example,
  missing reasoning-token counts cannot establish a zero cost share.

Run `cogsbeacon pricing info` to inspect the snapshot or `cogsbeacon pricing show gpt-4o-mini`
for one model. Rates can differ from invoices. The importer resolves dated conditions at
the fetch date and omits unsupported tiers. See [pricing sources](docs/sources/F1.md)
and the [cross-check](https://github.com/Dalecabra/CogsBeacon/blob/main/docs/dev/PRICING_DIFFS.md).

### Compare runs or try another routing policy

Use `cogsbeacon compare BASE_REPORT HEAD_REPORT` to compare two reports. Add
`--history previous/report.json` to `report` and `verify` for a trend of up to 29 prior
runs plus the current run. Duplicate runs are omitted with a note. Supplying the same
file twice is an input error. Keep the original files for [verification](docs/SPEC.md#121-report-history-spec-change-s11).

Try a static policy with the bundled fixtures. Rules run in order and the first match wins.

```sh
cogsbeacon what-if --usage tests/fixtures/usage_basic.jsonl \
  --pricing tests/fixtures/pricing_test.json \
  --route "feature:support=acme-small" --route "input_tokens<=2000=acme-small" \
  --format markdown --out .cogsbeacon
```

Read `what-if.md` for request shares and `what-if.json` for exclusions. Only calls priced
on both sides contribute to savings. The simulation holds token counts, cache behavior
and pass rates fixed. Evaluate quality on the target model before switching.

Use `cogsbeacon focus --usage FILE --out focus.csv` for a FinOps FOCUS export or
`cogsbeacon share REPORT_JSON` for a compact summary. Review at-sign mentions before posting.

## GitHub Action

1. Copy the [read-only producer](examples/workflows/cogsbeacon.yml) and
   [comment workflow](examples/workflows/cogsbeacon-comment.yml) into `.github/workflows/`.
   Replace the demo paths and use a reviewed full commit ID in place of `uses: ./`.
2. After the release tag exists, resolve `Dalecabra/CogsBeacon@<commit SHA of v0.2.0>`
   with the command below. Use the line ending in `^{}` for an annotated tag.
3. Add a [baseline workflow](docs/AUTO_BASELINE.md) for cost changes and margin impact.
   Configure thresholds in the [settings file](.cogsbeacon.toml.example). Set
   `fail-on-gate: "false"` for an advisory report while calibrating thresholds.

```sh
git ls-remote https://github.com/Dalecabra/CogsBeacon 'refs/tags/v0.2.0^{}' 'refs/tags/v0.2.0'
```

For a new project, `cogsbeacon init --workflows --action-ref COMMIT_SHA` generates both
files. The producer uploads report artifacts. The privileged workflow checks the artifact
and updates one sticky comment without checking out PR code. See [Action inputs and outputs](action.yml).

**Privacy.** The CLI processes logs locally without telemetry. It discards or hashes
prompt and response text. Reports can include model names, hashes and feature tags.
Use non-sensitive feature labels because reviewers can see them in PR comments.
Read the [threat model](THREAT_MODEL.md) before publishing reports.

## Development

Run `make check` for formatting, Clippy, tests and repository checks. Install
`cargo-deny` for the dependency audit. Run `scripts/regen_derived.sh` after changing
report output or pricing to refresh the golden files, demo reports, README figures
and site preview. Review the diff. See [performance and the million-record test](docs/PERFORMANCE.md)
for the 60-second and 1 GB budgets.

| For | Resources |
|:--|:--|
| Contributors | [Contributing](CONTRIBUTING.md) · [Adapter guide](docs/ADAPTER_GUIDE.md) · [Rust API](docs/API.md) |
| Reviewers | [Specification](docs/SPEC.md) · [Worked examples](docs/EXPECTED_NUMBERS.md) · [Sources](docs/SOURCES.md) · [Tool comparison](https://github.com/Dalecabra/CogsBeacon/blob/main/docs/dev/COMPETITORS.md) |
| Maintainers | [Release runbook](docs/RELEASING.md) · [Installer](scripts/install.sh) · [End-to-end checks](docs/E2E_TESTING.md) · [Security](SECURITY.md) · [OpenSSF Scorecard](https://scorecard.dev/viewer/?uri=github.com/Dalecabra/CogsBeacon) |

Release archives have SHA-256 checksums and build attestations. After publication,
use the [installer](scripts/install.sh) to verify them. Preview the download without
installing with `bash scripts/install.sh --dry-run --version 0.2.0`.

## License and support

[Apache-2.0](LICENSE) · [Notice](NOTICE) · [Third-party licenses](THIRD_PARTY_LICENSES.md) · [Name policy](TRADEMARKS.md) · [Security](SECURITY.md)

CogsBeacon is free for commercial use. The license covers the code and not the name, so give
a changed version you distribute a different one. [This page](docs/FOR_BUYERS.md) answers what
security, legal and finance reviewers usually ask.

Dalecabra built CogsBeacon and helps teams act on what it finds. The
[AI & Data Readiness Audit](https://dalecabra.com/services/) takes one week and costs $3,500.
You can [book a free 15-minute call](https://dalecabra.com/book/?lane=fit-call&utm_source=cogsbeacon&utm_medium=readme) first.
