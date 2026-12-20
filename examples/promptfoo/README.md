# Promptfoo + CogsBeacon Recipe

Run Promptfoo evaluations and compute **cost per successful outcome**, measured waste, and
gross-margin impact offline on every pull request.

## How outcome joining works (`docs/SPEC.md` §8)

CogsBeacon reads Promptfoo's v3 JSON (`results.results[]`) or JSONL output via
`--evals promptfoo=<file>` and joins costs in order of preference:
1. **`trace_join` (`MEASURED`)**: usage records whose `trace_id` matches Promptfoo's `traceId`.
2. **`eval_reported` (`MEASURED`)**: Promptfoo's own `cost` field when no traces join.
3. **`whole_run` (`ESTIMATED`)**: total usage cost divided by passing cases.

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
