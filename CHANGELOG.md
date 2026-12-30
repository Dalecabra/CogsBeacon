# Changelog

## [0.2.0] - 2026-12-30

- `NOTICE` and `MAINTAINERS.md` name the legal owner. Added a [name policy](TRADEMARKS.md) and a
  [page for company reviewers](docs/FOR_BUYERS.md). The crate license table matches `Cargo.lock`
  again, and the landing page opens with the demo result.
- **SPEC-CHANGE S13** replaces the single HTML page layout with four keyboard-accessible
  panels, dark mode, print styles and a Verify command with input digests. HTML changes for
  the basic and both demo reports. The layout leaves JSON, Markdown and report digests intact.
- Pricing refreshes rebuild the demo, run checks and open a draft on failure. The workflow
  supersedes older matching bot PRs after opening a replacement. Site examples now start
  from a clone and link to the generated sample and pricing metadata.
- Bundled pricing moves from `genai-prices-555477bbe2a5` (2,292 models, 2026-12-16)
  to `genai-prices-18b6cbfbea4f` (2,495 models, 2026-12-29). The demo base digest changes
  `f7a3fe914360` → `47deb83c9b2c` and head `bcaf5c08c0fc` → `76df7d17242b`.
  Demo costs and the basic golden digest stay unchanged.
- **SPEC-CHANGE S12** adds first-match `--route` policies, per-rule shares and Markdown output
  in `what-if@2`. Map-only runs retain `@1`. The fixture support route compares 0.090750 →
  0.030250. The 2,000-input-token route compares 0.104400 → 0.096188.
- **SPEC-CHANGE S11** shows measured waste and the largest individual estimate by feature.
  Feature tags now appear in pull request comments. Use non-sensitive tags. On the basic
  fixture, measured waste remains 0.016500 (chat 0.003000, extract 0.013500). The estimate
  for search is 0.001125. Reasoning share changes from estimated 0% to unavailable when
  no priced call reports a positive count. OTel now reads and caps reasoning tokens.
- Repeat `--history` on report and verify for an optional 30-run trend. Duplicate runs are
  omitted. The basic digest changes `d7d2fd73c9ed` → `049267852dc6`, demo base
  `a3e450bf844e` → `f7a3fe914360` and demo head `fd9eaa74215c` → `bcaf5c08c0fc`.
- **SPEC-CHANGE S10** adds `init` for bounded discovery, commented configuration and optional
  workflows pinned to a reviewed commit. It checks all destinations before writing.
  Existing report output and digests stay unchanged.
- **SPEC-CHANGE S9** changes partial trace coverage from measured 0.004500 to estimated
  0.009000 in the partial-join fixture. With zero matched passes the cost is unavailable.
  It matches trace costs and passes, reports missing joins and compares paired
  prices. The fixture map now compares 0.090750 → 0.009625 (−89.393939%) in place of
  0.104400 → 0.009625 (−90.780651%). The basic report and demo remain unchanged.
- OTel fixture input and prefix hashes on rows 5–7 change together. Messages
  `27de0aa6aabe61303b5464429acd3d78` → `99471cd19ffc958a2434ef0f61138890`, prompt
  `6510c2cd4d32dfcfe549b8d3ad729a1b` → `a400a0a0b2deb561cb2792f0cde59868`, events
  `ce896dc4ca01230ed4e462ef1aa9bd08` → null.
- AWS regional lookup now covers all three missed Bedrock profiles in the S9 corpus (7/10 → 10/10).
- **SPEC-CHANGE S8** validates report hashes before comparison, identifies verify version mismatches,
  checks arithmetic ranges and hashes the bytes parsed. Zero priced records now give WARN and
  unavailable costs instead of a possible PASS with a measured zero. Explicit failure gates still win.
- Show skipped Bedrock and OTLP rows and flag comparisons with differing pricing, configuration or
  versions. An undefined reconciliation percentage is now unavailable. Suppress malformed share
  digests and display integrity status in all formats. Neutralize control characters, automatic
  Markdown links and formula-like FOCUS fields. The share command retains its at-sign escaping.
- Display `$1.00` for a value rounding up from `0.99995`, and `0.0%` / `0.00 pts` for tiny negative
  values rounding to zero. The basic and demo report bytes and digests are unchanged by S8.

- Updated the tool version from `0.1.0` to `0.2.0` and added tests for reproducible demo reports and showcase copies. All metrics stayed the same. Digest prefixes changed for the basic report (`2f9df9274b68` → `d7d2fd73c9ed`), demo base (`3736f6814362` → `a3e450bf844e`) and demo head (`c877444bcdcd` → `fd9eaa74215c`).

- Surface simplification & trust docs (S1, S2, S3, S5, S6): simplified `README.md` and `cogsbeacon --help` to lead with the single `cogsbeacon report` workflow and moved secondary commands under `## Advanced`; added root `SKILL.md` and `.claude-plugin/marketplace.json` with verified Claude Code schema sources (`docs/sources/S2.md`); added `## Trust and verification` with OpenSSF Scorecard badge, build-attestation story, and `cogsbeacon verify`; added *Tail-Optimized Caching for LLM Inference* (`arXiv:2510.15152`, 50–90% savings) alongside `arXiv:2601.06007` in `README.md` and `docs/SPEC.md` §7.3; added `docs/SPEC.md` §16 future research roadmap citing EcoAgent-Bench (`arXiv:2608.05519`) and *Three Types of Cost-Aware LLM Routing* (`arXiv:2612.07500`).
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
