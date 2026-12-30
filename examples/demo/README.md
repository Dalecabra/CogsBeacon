# CogsBeacon demo data

Synthetic data for a fictional support app. No real usage, prompts, or responses are present; the only
text-like fields are hashes and tags.

- `usage-base.jsonl`, `usage-head.jsonl`: 92 request-level native records each, from 2026-12-01 to
  2026-12-07, `anthropic` models `claude-opus-4-8` and `claude-opus-5-5`, features `chat`, `triage`
  and `summary`.
- `chat` (4 calls/day) sends one cacheable support prompt: the first call of each day writes 1,800
  cache tokens and the next three read them.
- `summary` (4 calls/day) shares a prefix that is never cached; that is the cache-savings opportunity.
- `triage` (3 calls/day) is on `claude-opus-4-8` in base and on the cheaper `claude-opus-5-5` in
  head. Head gives it 20% more output tokens.
- Retries linked by `idempotency_key`: chat day 2 (rate limited), triage day 4 (timeout), summary
  day 5 (worker error). Standalone failures: triage day 6 (`error`) and summary day 3 (`timeout`).
- One summary call on day 6 has 1,400 output tokens, above the feature/model p95.
- `evals-base.jsonl` and `evals-head.jsonl`: the same 12 traced triage cases (`triage-eval-01` ...
  `triage-eval-12`). Base passes 10; head passes 8 (it loses cases 09 and 10).
- `cogsbeacon.toml`: demo settings: 7-day window, finance volume/revenue, and three gates.
- Both `base/` and `head/` contain `report.json`, `report.md` and `report.html`.
  The head Markdown is mirrored to `docs/sample-comment.md` and the HTML to
  `site/demo.html`. The checked-in example uses a baseline and no history.

## Reproduce the demo

Run from the repository root with the locked dependencies. The first command is
only needed to rebuild the synthetic inputs from their constants.

```bash
cargo run --locked --quiet --example make_demo
scripts/regen_derived.sh
```

The script also rebuilds the basic golden files, the sample comment and the site demo.
The head intentionally fails the monthly cost gate and still writes all three files.
Open `examples/demo/head/report.html` locally to inspect the comparison.

Verify the head independently with the same release binary.

```bash
target/release/cogsbeacon verify examples/demo/head/report.json \
  --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl \
  --config examples/demo/cogsbeacon.toml --baseline examples/demo/base/report.json
```
