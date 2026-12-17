# H2b Adapters: litellm and langfuse

Spec: SPEC 3, 3.3. Read: AGENTS.md, docs/SPEC.md, docs/API.md, docs/ADAPTER_GUIDE.md (litellm, langfuse),
`src/adapters/jsonl.rs`, `tests/common/contract.rs`, `tests/adapter_jsonl.rs`.
Write: `src/adapters/{litellm,langfuse}.rs`, `tests/adapter_{litellm,langfuse}.rs`, `tests/fixtures/adapters/{litellm,langfuse}/`,
`docs/sources/H2b.md`, `Cargo.toml` (add `csv` only if LiteLLM CSV needs it: `cargo add csv`).

Steps
1. Verify the SpendLogs columns from LiteLLM docs or `schema.prisma` in BerriAI/litellm (fetch at a commit; record the SHA) and
   Langfuse's observation/generation export fields from langfuse.com docs or the public API reference. S-rows. State inclusive vs
   exclusive input.
2. Fixtures (LiteLLM as CSV, Langfuse as JSON array) per the recipe.
3. Replace the stubs, at most 220 lines each. LiteLLM `spend` and Langfuse `costDetails.total` go to `provider_reported_cost` only.
4. Semantic tests: cached tokens from metadata split correctly, `status=failure` -> error, tags -> feature_tag, Langfuse
   non-GENERATION observations skipped.

Accept: `make check` green; contract tests pass for both; every read field has an S-row; `cargo deny check` still passes if H4 is done.
