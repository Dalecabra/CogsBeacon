# H2b — litellm + langfuse adapters

- Shipped `src/adapters/{litellm,langfuse}.rs`, `tests/adapter_{litellm,langfuse}.rs`, fixtures, `docs/sources/H2b.md` (26 LiteLLM + 26 Langfuse S-rows); added `csv = "1.4.0"` via `cargo add`.
- LiteLLM accepts CSV/JSON rows: prompt_tokens inclusive, split via `metadata.usage_object` / `additional_usage_values` (`prompt_tokens_details.cached_tokens`, cache_creation TTL details); `spend` -> provider_reported_cost only, status success/failure, first request_tag -> feature_tag, request_id -> span_id, session_id -> trace_id (+ optional metadata trace_id).
- Langfuse accepts JSON array, JSONL, and `{data:[...]}` API pages; keeps GENERATION only; usageDetails are exclusive buckets (input/output/cache reads/cache writes incl. TTLs; output_reasoning_tokens added into output_tokens); costDetails.total (fallback totalCost), ERROR level -> error, first tag -> feature_tag.
- Request/response text (`messages`, `response`, `input`, `output`, `statusMessage`, `metadata`) is never read; CB-SECRET-MARKER is present in both fixtures and absent from records. No input_hash/prefix_hash (no text kept).
- Contract + 4 semantic tests per adapter pass. `make check`: fmt, clippy, test, budgets, safety, pins PASS; deny SKIP (needs cargo-deny/deny.toml, H4).
- UNCONFIRMED: none. Lead decisions: none. `litellm.rs` is exactly at the 220-line budget; `#[rustfmt::skip]` keeps three short trait methods plus two const/fn lines compact.
