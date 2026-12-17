# H2a: otel and bedrock adapters

- Shipped `src/adapters/{otel,bedrock}.rs`, fixtures + `expected.jsonl`, and 5 tests each; source rows S-H2a-01..21 in `docs/sources/H2a.md`.
- otel: inclusive input via `uncached_from_inclusive` (1000/800 -> 200); legacy `gen_ai.system`, prompt/completion, cache_creation aliases parse; status codes + error.type map; message text + span events hashed.
- bedrock: `input.inputTokenCount` is exclusive of cache; cache counts in `input.cacheReadInputTokenCount` / `cacheWriteInputTokenCount`; ARN modelId keeps last path segment; CloudWatch `message` wrapper accepted; `inputBodyJson` hashed, `outputBodyJson` ignored.
- UNCONFIRMED (not read): Bedrock failed calls / error fields; the documented log schema has none, so Bedrock status always stays `unknown`.
- Lead decision: none. `make check` was all green on completion (fmt, clippy, test, budgets, safety, pins; deny skipped).
