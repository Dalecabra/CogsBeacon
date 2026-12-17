# H2a Adapters: otel and bedrock

Spec: SPEC 3, 3.3. Read: AGENTS.md, docs/SPEC.md, docs/API.md, docs/ADAPTER_GUIDE.md (otel, bedrock),
`src/adapters/jsonl.rs` (worked example), `tests/common/contract.rs`, `tests/adapter_jsonl.rs`.
Write: `src/adapters/{otel,bedrock}.rs`, `tests/adapter_{otel,bedrock}.rs`, `tests/fixtures/adapters/{otel,bedrock}/`, `docs/sources/H2a.md`.

Steps
1. Verify every **VERIFY** item for otel and bedrock from official sources, in parallel: open-telemetry/semantic-conventions-genai
   (gen-ai spans + attribute registry incl. deprecated names), the OTLP/JSON encoding spec, the AWS Bedrock "model invocation
   logging" user guide (log schema example). Record each as an S-row in docs/sources/H2a.md. Decide inclusive vs exclusive input
   counts from the docs; write the decision in one line per adapter.
2. Fixtures per the ADAPTER_GUIDE recipe, shaped exactly like the official examples.
3. Replace each stub file (delete its `built()` override). At most 220 non-blank non-comment lines each; helpers from `base` only.
   Irrelevant spans or log lines are skipped; malformed JSON returns `Error::adapter`.
4. Semantic tests: inclusive-count split (input 1000, cache read 800 -> 200 uncached), deprecated attribute alias still parses,
   error span -> status error with error_type, ARN model id -> model name.

Accept: `make check` green; contract tests pass for both; every field the code reads has an S-row; UNCONFIRMED items are not read.
