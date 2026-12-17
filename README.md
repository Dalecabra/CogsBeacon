# CogsBeacon

**Cost per correct answer, on every pull request.** An offline command line tool and GitHub Action that reads the LLM
usage logs you already have, joins them with your eval results, and comments three numbers on the PR: cost per
successful outcome, projected monthly AI COGS change, and gross-margin impact. Every number is labeled Measured,
Estimated or Not available.

<!-- H6: inline docs/sample-comment.md here inside a <details open> block -->

## Quickstart (3 minutes)

```bash
cogsbeacon report --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl
```

<!-- H6: install instructions, base -> head example with --baseline, then the two workflow files from examples/workflows/ -->

## What it reads

<!-- H6: table from `cogsbeacon adapters`: adapter, source, request-level or aggregate, what it can measure -->

## Evidence labels

| Label | Meaning |
|---|---|
| Measured | Computed from fields in your inputs, priced at the bundled snapshot. |
| Estimated | Depends on a stated assumption, printed next to the number. |
| Not available | Your inputs cannot support it; the note says which input would. |

## What this does not measure

- Retries and failed calls from billing or usage APIs: those reports are totals with no request ids or status. Use request-level logs.
- OpenTelemetry GenAI conventions are still in "Development" status and may rename attributes; the `otel` adapter keeps an alias table.
<!-- H6: add UNCONFIRMED items from docs/sources and .harness notes -->

## Verify a report

```bash
cogsbeacon verify .cogsbeacon/report.json --usage usage.jsonl --evals evals.jsonl
```

Reports record the SHA-256 of every input, the pricing snapshot and the settings. `verify` rebuilds the report and checks
it is byte-identical.

## Privacy and security

No API keys. No telemetry. No network calls except posting the PR comment. Prompt and response text is never stored.
See [SECURITY.md](SECURITY.md) and [THREAT_MODEL.md](THREAT_MODEL.md).

## How it compares

<!-- H6: short, factual table from COMPETITORS.md, including overlaps -->

## Configuration

See [.cogsbeacon.toml.example](.cogsbeacon.toml.example) and [docs/SPEC.md](docs/SPEC.md).

## License and name

Apache-2.0 (see LICENSE and NOTICE). The license does not grant rights to the CogsBeacon name.

## Production help

Want this wired into production routing, caching and cost attribution? 1-week AI-COGS Audit, $3,500: [dalecabra.com](https://dalecabra.com)
