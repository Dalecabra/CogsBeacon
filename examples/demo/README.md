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
- `base/report.json`, `base/report.md`, `head/report.json`, `head/report.md`: reports rendered by the
  CLI. `head/report.md` is copied to `docs/sample-comment.md`.

Regenerate the inputs from constants:

```bash
cargo run --quiet --example make_demo
```

Render the reports:

```bash
cogsbeacon report --usage examples/demo/usage-base.jsonl --evals examples/demo/evals-base.jsonl \
  --config examples/demo/cogsbeacon.toml --out examples/demo/base
cogsbeacon report --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl \
  --config examples/demo/cogsbeacon.toml --baseline examples/demo/base/report.json --out examples/demo/head
cp examples/demo/head/report.md docs/sample-comment.md
```

Check that the reports reproduce:

```bash
cogsbeacon verify examples/demo/head/report.json \
  --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl \
  --config examples/demo/cogsbeacon.toml --baseline examples/demo/base/report.json
```
