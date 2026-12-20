# Changelog

## Unreleased (v0.2.0-dev)

- Static offline HTML report (`SPEC-CHANGE S7`): added `src/html.rs`; `cogsbeacon report` now writes a deterministic, zero-JavaScript, zero-network `report.html` (verdict badge, three headline stat blocks, ranked waste ledger with inline-SVG bars, native `<details>` breakdowns, HTML-escaped with dedicated `esc_html()`). `report.md` footer adds one line pointing to `report.html` in the output directory / CI artifact; golden `tests/golden/basic/report.html` added and `tests/golden/basic/report.md` footer updated.
- Reasoning-token cost share (`SPEC-CHANGE S4`): added `summary.reasoning_cost_share_pct` (`ESTIMATED`, reasoning tokens attributed at each model's effective output rate with no separate rate; `NOT_AVAILABLE` when total cost is zero), surfaced in `report.md`'s `<details>` block (never the headline). Golden fixture `tests/golden/basic/report.{json,md}` updated: `reasoning_cost_share_pct` added (`before`: absent; `after`: `0.000000` / `0.0%` `ESTIMATED` on `usage_basic.jsonl`, `report_sha256` `7f3c316f1a1f` → `2f9df9274b68`; all other metrics unchanged).

## 0.1.0 (unreleased)

- Core engine: pricing with cache TTLs, service tiers, long-context bands and prefix matching; cost per successful outcome; waste ledger with evidence labels; base vs head comparison; gates; deterministic report and `verify`.
- Adapters: `jsonl` native records, `otel` (OTLP/JSON GenAI spans), `bedrock`, `litellm`, `langfuse`; aggregate usage adapters `openai_usage` and `anthropic_usage`. Eval readers: `jsonl` and `promptfoo`.
- Bundled pricing snapshot `genai-prices-555477bbe2a5` from pydantic/genai-prices (2,292 models), resolving `start_date` price conditionals at the 2026-12-16 fetched date, with `pricing.lock`, a weekly refresh workflow, and a LiteLLM cross-check.
- GitHub Action (`action.yml`), fork-safe workflows (`examples/workflows/`), SHA-pinned third-party actions, zizmor/actionlint/cargo-deny checks, release provenance and checksums.
- Security and contributor docs: `SECURITY.md`, `THREAT_MODEL.md`, `CONTRIBUTING.md`, `THIRD_PARTY_LICENSES.md`, SPDX headers on every Rust source file.
- Deterministic demo under `examples/demo/` and a rendered sample comment in `docs/sample-comment.md`.
- Deployment note: `openai_usage` and `anthropic_usage` are aggregate inputs; they contribute cost totals and billing reconciliation, never the waste ledger.
- Pricing snapshot: `start_date` conditionals resolved at the fetched date (240 models had an active dated entry; 237 imported at the dated price, one omitted for multiple tiers); 20 provider-page spot checks; deterministic freshness note when the newest usage is >45 days newer than the snapshot.
- Memory: peak RSS at 1,000,000 synthetic records cut to 0.94 GB (was 1.46 GB); golden files, demo reports and verify hashes byte-identical. Panic audit completed with no input-reachable hit.
- Release prep: release tag must equal `v` + the Cargo.toml version (no `-rc` prerelease tags; see `docs/RELEASING.md`); per-OS archive smoke tests; GitHub Release created as a draft with manual publish; the Action's `use-release` verifies the tag SHA and falls back to build from source; `cargo package` excludes `docs/dev/`; verified installer (`scripts/install.sh`) and offline rehearsal script (`scripts/rehearse_release.sh`).
- Dependencies: `sha2` 0.11 (digest v0.11 hex helper) and `toml` 1.2.3; Dev docs moved to `docs/dev/`; README "Status and known limits" and qualified competitor wording; `docs/SOURCES.md` extended with F1/F2/F6 and Y3 sources.
- Workflows & recipes (X1, X3, X4, X5): consolidated fork-safe E2E workflow (`.github/workflows/e2e.yml`) and owner-fork runbook (`docs/E2E_TESTING.md`); zero-text Python and Node.js SDK loggers (`examples/sdk/`); Promptfoo eval recipe and fork-safe workflow (`examples/promptfoo/`, `examples/workflows/cogsbeacon-promptfoo.yml`); fork-safe auto-baseline workflows and guide (`examples/workflows/cogsbeacon-baseline.yml`, `examples/workflows/cogsbeacon-auto-baseline.yml`, `docs/AUTO_BASELINE.md`).
- CLI additions (SPEC-CHANGE Y1–Y4): `cogsbeacon doctor` preflight diagnostics (`src/doctor.rs`), `cogsbeacon what-if` offline model-swap repricing, `cogsbeacon focus` FinOps FOCUS v1.2 CSV export (`src/focus.rs`, 16 columns sourced in `docs/sources/Y3.md`), and `cogsbeacon share` compact zero-text Markdown/JSON summary (`src/share.rs`).
