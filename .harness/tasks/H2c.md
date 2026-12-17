# H2c Aggregate adapters (openai_usage, anthropic_usage) and the promptfoo eval reader

Spec: SPEC 3.1, 4, 9. Read: AGENTS.md, docs/SPEC.md, docs/API.md, docs/ADAPTER_GUIDE.md (openai_usage, anthropic_usage, promptfoo),
`src/adapters/jsonl.rs`, `src/evals/jsonl.rs`, `tests/common/contract.rs`.
Write: `src/adapters/{openai_usage,anthropic_usage}.rs`, `src/evals/promptfoo.rs`, `tests/adapter_{openai_usage,anthropic_usage}.rs`,
`tests/eval_promptfoo.rs`, `tests/fixtures/adapters/{openai_usage,anthropic_usage}/`, `tests/fixtures/evals/promptfoo/`, `docs/sources/H2c.md`.

Steps
1. Verify from official API references: OpenAI organization Usage (completions) and Costs endpoints; Anthropic usage_report/messages and
   cost_report (legacy) and the beta Usage and Cost Analytics API; promptfoo results JSON (current output version). S-rows, including
   units (cents vs dollars).
2. Aggregate adapters: `request_level() == false`, every record `aggregate = true`, ts = bucket start. Contract tests call
   `run(name, false)`. Put CB-SECRET-MARKER in a free-text field (project name, line-item description) and prove it is not copied
   (ids may become feature_tag only if they are ids, not free text).
3. promptfoo reader: sniff on its results shape; deterministic stable case_id; cost when present.
4. Tests: batch -> service_tier batch; OpenAI inclusive cached split; Anthropic cache creation by TTL; amounts parsed in dollars;
   promptfoo pass/fail counts match the fixture.

Accept: `make check` green; contract tests pass (aggregate variants); at most 220 lines each; S-rows for every field;
`cogsbeacon report --usage <fixture> --billing <openai fixture>` runs and shows reconciliation.
