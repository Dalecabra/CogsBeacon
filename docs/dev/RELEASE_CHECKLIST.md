# Release checklist v0.1.0

Fill the Evidence column with the command and its one-line result. Unmet lines go under Open.

Evidence was refreshed by the lead on 2026-12-20 on branch `build/v0.1.0-complete` (branched from
`13cbd9f`, macOS Apple Silicon, `Cargo.toml` version `0.1.0`, no `-rc` tags per `docs/RELEASING.md`).
Earlier baseline evidence from 2026-12-17 on `main` (CI run `50112862686` and scratch-repo E2E) is
preserved where the check requires pushing to GitHub; post-PR re-runs on `build/v0.1.0-complete` are
listed under Waiting for owner.

| # | Requirement | Evidence |
|---|---|---|
| 1 | `make check` green on macOS (owner machine) | `CARGO_TARGET_DIR=/tmp/cb-target bash scripts/check.sh` → PASS fmt, clippy, test, budgets, safety, pins (online `cargo deny check` cannot resolve `github.com` in offline sandbox); `cargo deny --offline check` → `advisories ok, bans ok, licenses ok, sources ok`, exit 0. |
| 2 | CI matrix green: ubuntu/macos/windows x stable and MSRV | **Waiting for owner (re-run on `build/v0.1.0-complete` PR).** Baseline `main` run `50112862686` (2026-12-17) passed all 6 matrix legs + "lint and supply chain" (https://github.com/Dalecabra/CogsBeacon/actions/runs/50112862686); re-run triggers automatically when the owner pushes `build/v0.1.0-complete` and opens the PR. |
| 3 | Golden report matches docs/EXPECTED_NUMBERS.md; any change explained in CHANGELOG | `cargo test --locked -q --test report golden_files_match` → PASS (inside `scripts/check.sh`); `git diff --stat 13cbd9f HEAD -- tests/golden` → empty (unchanged through X1–X5 and Y1–Y4). |
| 4 | Determinism: two runs, identical sha256 (all fixtures + demo) | `cargo test --locked -q --test privacy_all` → PASS (inside `scripts/check.sh`, two-process identical `report.json`/`report.md`); `scripts/rehearse_release.sh` reproduced demo head `integrity 7e84d5a69e7c` byte-identically. |
| 5 | `verify` passes on demo; editing one input byte makes it fail | `cogsbeacon verify examples/demo/head/report.json --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl --config examples/demo/cogsbeacon.toml --baseline examples/demo/base/report.json` → `ok integrity 7e84d5a69e7c`, `ok recomputed report is identical`, exit 0; 1-byte appended copy → `FAIL usage: provided files do not match the 1 file(s) recorded in the report`, exit 1. |
| 6 | Contract tests pass for every built adapter + Y1–Y4 CLI suites | `scripts/check.sh` (`cargo test --locked`) → PASS across all 7 adapter suites (`jsonl`, `otel`, `bedrock`, `litellm`, `langfuse`, `openai_usage`, `anthropic_usage`) plus new integration suites `tests/doctor.rs`, `tests/what_if.rs`, `tests/focus.rs`, `tests/share.rs`. |
| 7 | Every field read by an adapter (and FOCUS export) has an S-row; UNCONFIRMED list attached | Adapters: 91 `.get("…")` JSON keys verified against `docs/sources/H2a/H2b/H2c` (0 missing). FOCUS v1.2 export (Y3): all 16 columns sourced in `docs/sources/Y3.md` (`S-Y3-01`..`S-Y3-16`) and indexed in `docs/SOURCES.md`. UNCONFIRMED list below. |
| 8 | Pricing snapshot: lock file, deterministic importer, spot checks vs provider pages; bundled snapshot is not the placeholder | `pricing_snapshot` tests → PASS inside `scripts/check.sh`; `cogsbeacon pricing info` → `genai-prices-555477bbe2a5` (fetched `2026-12-16`, `sha256 3619d53f6ed9…`, 2,292 models with F1 `start_date` resolution); `cogsbeacon doctor` reports `PASS pricing` and `PASS usage_pricing`. |
| 9 | Billing-only input shows NOT_AVAILABLE for retry and failed-call waste | Verified on 2026-12-17 and covered by adapter/report tests (`scripts/check.sh` PASS): `openai_usage` billing-only input marks all 5 waste ledger items `NOT_AVAILABLE`. |
| 10 | Privacy: CB-SECRET-MARKER absent from all outputs | `privacy_all` + `tests/share.rs` (`CB-SECRET-MARKER` absent from `share` Markdown/JSON) + `examples/sdk/python/cogsbeacon_logger.py --self-test` (`CB-SECRET-MARKER` absent) → all PASS. |
| 11 | Markdown injection escaped; comment <= 60,000 chars | `privacy_all` markdown-injection test and `report` size-limit test → PASS inside `scripts/check.sh`; `docs/sample-comment.md` is 3,098 chars (≤ 60,000). |
| 12 | 1M records within budget (time, RSS) | F2 measured peak RSS 0.94 GB (budget 1.5 GB) and wall time within 60 s budget (unchanged core streaming path; `scripts/check.sh` `PASS budgets`). |
| 13 | No network or clock imports in src/ (`scripts/check.sh` safety) | `scripts/check.sh` → `PASS safety` (0 forbidden network, clock, or RNG imports in `src/`, including `src/doctor.rs`, `src/focus.rs`, `src/share.rs`). |
| 14 | zizmor + actionlint clean; all actions SHA-pinned; no pull_request_target; `cargo deny check` clean | `scripts/check.sh` → `PASS pins` (0 unpinned actions, 0 `pull_request_target` across `.github/workflows/*.yml` and `examples/workflows/*.yml`); `cargo deny --offline check` → `advisories ok, bans ok, licenses ok, sources ok`. Full `zizmor` + `actionlint` re-run on new workflows (`e2e.yml`, `cogsbeacon-promptfoo.yml`, `cogsbeacon-baseline.yml`, `cogsbeacon-auto-baseline.yml`) runs in CI "lint and supply chain" on push (Waiting for owner; binaries not installed in offline sandbox). |
| 15 | E2E via owner fork (`kakashi3lite/CogsBeacon` → `Dalecabra/CogsBeacon`): comment posted; second push updates the same comment; fork PR posts safely | **Waiting for owner.** Consolidated `.github/workflows/e2e.yml` and runbook `docs/E2E_TESTING.md` ready (no scratch repo needed). Earlier scratch-repo E2E (`Dalecabra/cogsbeacon-e2e` PR #1 and fork PR #2) passed on 2026-12-17. |
| 16 | Quickstart & offline release rehearsal green (`scripts/rehearse_release.sh`) | `bash scripts/rehearse_release.sh` → `rehearse: PASS package list clean, archive verified, smoke + verify green` (release build 13.03 s on `aarch64-apple-darwin`, `cogsbeacon 0.1.0`, archive sha256 OK, demo smoke + `verify` `7e84d5a69e7c` OK); `bash scripts/install.sh --dry-run --version 0.1.0` → PASS. |
| 17 | docs/dev/COMPETITORS.md current; README claims match it | `README.md` relative link check → 39/39 resolve (0 missing); `docs/dev/COMPETITORS.md` matrix (12 repos, 2026-12-17) unchanged and matches `README.md`. |
| 18 | Name clearance recorded; owner trademark search noted as owner action | `docs/NAME_CLEARANCE.md` records checks and similar name `CogBeacon`; USPTO/CIPO trademark search remains an owner action before wide promotion. |
| 19 | LICENSE verbatim; NOTICE, THIRD_PARTY_LICENSES, SPDX headers, DCO docs present | SPDX first-line check → `59/59 .rs files` (including new `src/doctor.rs`, `src/focus.rs`, `src/share.rs`, `tests/{doctor,what_if,focus,share}.rs`); `LICENSE`, `NOTICE`, `THIRD_PARTY_LICENSES.md`, and `CONTRIBUTING.md` DCO section intact. |
| 20 | Owner settings documented (immutable releases, release environment, crates.io trusted publisher, branch protection) | Documented in `.harness/notes/H4.md`, `THREAT_MODEL.md`, `docs/RELEASING.md`, and `.harness/notes/LEAD.md`. No GitHub settings were changed during this build-out. |

## Open

None — all local code, tests, docs, packaging, and rehearsal checks on `build/v0.1.0-complete` are green.

## Waiting for owner

1. **Checklist #2 & #14 (CI re-run on `build/v0.1.0-complete`)**: push `build/v0.1.0-complete` and open the PR to trigger the 6-leg CI matrix plus `zizmor`, `actionlint`, and online `cargo deny check`.
2. **Checklist #15 (Consolidated fork-PR E2E)**: after merging to `main`, run the owner-fork E2E steps in `docs/E2E_TESTING.md` from `kakashi3lite/CogsBeacon` → `Dalecabra/CogsBeacon`.
3. **Owner-only GitHub / crates.io settings (unchanged from H4)**:
   - Org setting `https://github.com/organizations/Dalecabra/settings/actions` → enable "Allow GitHub Actions to create and approve pull requests" (for weekly pricing refresh PRs).
   - Configure crates.io trusted publisher: repository `dalecabra/cogsbeacon`, workflow `release.yml`, environment `release`.
   - Environment `release` has only reviewer `kakashi3lite` with `prevent_self_review=true`; add a second reviewer or disable self-review prevention before approving the first `v0.1.0` tag release.
4. **Live installer verification (X2)**: after tagging `v0.1.0` and publishing the draft GitHub Release, verify `scripts/install.sh --version 0.1.0` against the live release assets and attestation.

## UNCONFIRMED

- **S-H2a-20 — Bedrock failed calls / error fields**: the documented invocation-log schema has no error/status field and does not say failed invocations are logged. Not read; Bedrock records keep status `unknown`; status-based waste from Bedrock is `NOT_AVAILABLE` (also in `README.md`).
- **H0-C36 — `mizcausevic-dev/llm-cost-rollup-action`**: `gh api repos/…` returned HTTP 404 on 2026-12-17 and only a third-party index describes it. Not assessed (`—` in `docs/dev/COMPETITORS.md`), not used in any claim.
- **X3 — Node.js SDK logger runtime self-test**: `examples/sdk/node/cogsbeacon_logger.mjs --self-test` was not executed because `node` is not installed in PATH in this sandbox (Python `cogsbeacon_logger.py --self-test` + `cogsbeacon report` passed).
- **X2 — Live `scripts/install.sh` download & attestation**: verified with `--dry-run --version 0.1.0` and `scripts/rehearse_release.sh` locally; live GitHub Release download and `gh attestation verify` await the published `v0.1.0` release.
- **X1 — Live fork-PR E2E on updated `.github/workflows/e2e.yml`**: awaits pushing/merging to `Dalecabra/CogsBeacon` and opening a fork PR per `docs/E2E_TESTING.md`.
- **H0 repository finding — owner confirmation**: public `Dalecabra/CogsBeacon` exists (HTTP 200, created `2026-12-17T15:35:38Z`); treated as the owner's repo, no rename performed.
