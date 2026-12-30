# Promptfoo + CogsBeacon Recipe

Run Promptfoo evaluations and compute **cost per successful outcome**, measured waste, and
gross-margin impact offline on every pull request.

## How outcome joining works (`docs/SPEC.md` §8)

CogsBeacon reads Promptfoo's v3 JSON (`results.results[]`) or JSONL output via
`--evals promptfoo=<file>`. The available evidence determines the method.

1. If cases carry trace IDs, `trace_join` divides the cost of matched usage by matched
   passing cases. Each record contributes once. Complete, fully priced joins are measured.
   Partial coverage is estimated. With no matched pass or no priced usage the cost is unavailable.
2. If there are no traced cases and every case has a reported cost, `eval_reported`
   divides those costs by all passing cases.
3. Otherwise `whole_run` estimates cost per success from the entire run. Both fallback
   methods need at least one passing case.

## Try the bundled sample locally

```sh
cogsbeacon report \
  --usage examples/promptfoo/sample-usage.jsonl \
  --evals promptfoo=examples/promptfoo/sample-results.json \
  --out /tmp/cb-promptfoo-demo
```

## Wiring into your own Promptfoo suite

1. Export Promptfoo results as JSON (`promptfoo eval -c promptfooconfig.yaml -o eval-results.json`).
2. Emit request-level usage logs (via OpenTelemetry, LiteLLM, Langfuse, or the zero-text SDK
   wrappers under `examples/sdk/`) with matching `trace_id` values.
3. Copy `examples/workflows/cogsbeacon-promptfoo.yml` (and `examples/workflows/cogsbeacon-comment.yml`
   for fork-safe sticky PR comments) into `.github/workflows/`.
