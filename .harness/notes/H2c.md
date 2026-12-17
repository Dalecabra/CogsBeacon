# H2c — aggregate adapters + promptfoo

- Shipped `src/adapters/openai_usage.rs`, `src/adapters/anthropic_usage.rs`, `src/evals/promptfoo.rs`; all accept single documents or JSONL rows/pages.
- OpenAI: inclusive `input_tokens` via `uncached_from_inclusive`; 30m/12h cache-write TTLs (total-only falls back to `default`); `batch` -> tier `batch`; Costs rows are zero-token aggregates with `provider_reported_cost` = `amount.value` USD and model = `line_item`.
- Anthropic: `uncached_input_tokens` is already exclusive; cache creation split 5m/1h; `service_tier` and `workspace_id` mapped; legacy and beta cost amounts are cents (`/100`) -> `provider_reported_cost`; beta `requests` drives `request_count`, legacy defaults to 1 per result.
- `project_id` / `workspace_id` -> `feature_tag` (ids only). `CB-SECRET-MARKER` in OpenAI synthetic `project_name` and Anthropic `cost_report.description` is ignored and absent from records.
- Fixtures: OpenAI 5 records, Anthropic 7 records, promptfoo 4 cases (2 pass / 2 fail). Tests: 5 openai, 5 anthropic, 4 promptfoo, all passing.
- Reconciliation check: `cargo run -q -- report --usage tests/fixtures/usage_basic.jsonl --billing tests/fixtures/adapters/openai_usage/billing.jsonl --pricing tests/fixtures/pricing_test.json --out /tmp/recon` exits 0 and shows `Gap vs billed cost | -96.8% | Measured`.
- UNCONFIRMED: none. Lead decision: Anthropic still documents both legacy `[Legacy]` and beta Analytics APIs, so both shapes are accepted (57 S-rows in `docs/sources/H2c.md`).
- `make check` green after H2b landed: fmt, clippy, test, budgets, safety, pins; deny SKIP is the existing script state.
