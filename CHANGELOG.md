# Changelog

## 0.1.0 (unreleased)

- Core engine: pricing with cache TTLs, service tiers, long-context bands and prefix matching; cost per successful outcome; waste ledger with evidence labels; base vs head comparison; gates; deterministic report and `verify`.
- Adapters: `jsonl` native records, `otel` (OTLP/JSON GenAI spans), `bedrock`, `litellm`, `langfuse`; aggregate usage adapters `openai_usage` and `anthropic_usage`. Eval readers: `jsonl` and `promptfoo`.
- Bundled pricing snapshot `genai-prices-555477bbe2a5` from pydantic/genai-prices (2,293 models), with `pricing.lock`, a weekly refresh workflow, and a LiteLLM cross-check.
- GitHub Action (`action.yml`), fork-safe workflows (`examples/workflows/`), SHA-pinned third-party actions, zizmor/actionlint/cargo-deny checks, release provenance and checksums.
- Security and contributor docs: `SECURITY.md`, `THREAT_MODEL.md`, `CONTRIBUTING.md`, `THIRD_PARTY_LICENSES.md`, SPDX headers on every Rust source file.
- Deterministic demo under `examples/demo/` and a rendered sample comment in `docs/sample-comment.md`.
- Deployment note: `openai_usage` and `anthropic_usage` are aggregate inputs; they contribute cost totals and billing reconciliation, never the waste ledger.
