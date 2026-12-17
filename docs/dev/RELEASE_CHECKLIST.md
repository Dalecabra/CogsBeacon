# Release checklist v0.1.0

Fill the Evidence column with the command and its one-line result. Unmet lines go under Open.

Evidence was collected by the lead on 2026-12-17 on the owner's Apple M4 / macOS 27.3 machine,
rustc 1.100.1, from this working tree. After the owner's explicit go-ahead ("get it properly
setup") the lead pushed `main`, applied repository settings and ran the scratch-repo E2E; see
.harness/notes/LEAD.md "GitHub setup follow-up".

| # | Requirement | Evidence |
|---|---|---|
| 1 | `make check` green on macOS (owner machine) | `make check` → PASS fmt, clippy, test, deny, budgets, safety, pins; "check: all green"; exit 0. |
| 2 | CI matrix green: ubuntu/macos/windows x stable and MSRV | `gh api repos/Dalecabra/CogsBeacon/actions/runs/50112862686` → success (run_attempt 2): all 6 matrix legs ubuntu/macos/windows × stable/1.85.0 plus "lint and supply chain"; https://github.com/Dalecabra/CogsBeacon/actions/runs/50112862686. First attempt failed on Rust 1.85.0 clippy (fixed in 8e80a3c); the queued macOS 1.85 job was cancelled by GitHub and succeeded on rerun. |
| 3 | Golden report matches docs/EXPECTED_NUMBERS.md; any change explained in CHANGELOG | `cargo test --locked -q --test report golden_files_match` → 1 passed; `git diff --stat 0fd101c HEAD -- tests/golden` → empty (unchanged since the line-by-line L0 review; no CHANGELOG entry needed). |
| 4 | Determinism: two runs, identical sha256 (all fixtures + demo) | `cargo test --locked -q --test privacy_all` → 4 passed (two-process identical report.json/report.md for all fixture inputs); two demo head runs → report.json sha256 5f629d75… and report.md c1e82c4c…, both equal to the committed demo files. |
| 5 | `verify` passes on demo; editing one input byte makes it fail | `cargo run -q --locked -- verify examples/demo/head/report.json --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl --config examples/demo/cogsbeacon.toml --baseline examples/demo/base/report.json` → ok integrity ca2a02935095 … "recomputed report is identical", exit 0; copy with one byte appended to usage-head.jsonl → "FAIL usage: provided files do not match the 1 file(s) recorded in the report", exit 1. |
| 6 | Contract tests pass for every built adapter (list them) | `cargo test --locked -q --test adapter_jsonl --test adapter_otel --test adapter_bedrock --test adapter_litellm --test adapter_langfuse --test adapter_openai_usage --test adapter_anthropic_usage` → 36 passed (6+5+5+5+5+5+5); `cogsbeacon adapters` lists all 7: jsonl, otel, bedrock, litellm, langfuse, openai_usage, anthropic_usage. |
| 7 | Every field read by an adapter has an S-row; UNCONFIRMED list attached | Field scan: all 91 `.get("…")` JSON keys read by the 6 external adapters occur in docs/sources/H2a/H2b/H2c (0 missing); S-rows H2a 21, H2b 52, H2c 57; `jsonl` is core SPEC 3.2. Two UNCONFIRMED rows listed below. |
| 8 | Pricing snapshot: lock file, deterministic importer, 8 spot checks vs provider pages; bundled snapshot is not the placeholder | `cargo test --locked -q --test pricing_snapshot` → 3 passed (8 provider-page spot checks); importer rerun at commit 555477b… → output sha256 1aca2984… == `pricing.lock` output_sha256; snapshot genai-prices-555477bbe2a5, 2,293 models; `grep -c placeholder-empty data/pricing.json` → 0; `cogsbeacon pricing info` prints it. Known stale-conditional finding listed under UNCONFIRMED. |
| 9 | Billing-only input shows NOT_AVAILABLE for retry and failed-call waste | `cargo run -q --locked -- report --usage tests/fixtures/adapters/openai_usage/billing.jsonl --pricing tests/fixtures/pricing_test.json --out /tmp/cb_billing_only` → exit 0; retry_duplication NOT_AVAILABLE and failed_calls NOT_AVAILABLE (all five ledger items NOT_AVAILABLE: "Inputs contain only aggregate billing data"). |
| 10 | Privacy: CB-SECRET-MARKER absent from all outputs | `cargo test --locked -q --test privacy_all` → 4 passed (every adapter fixture, report.json + report.md); `grep -rl CB-SECRET-MARKER examples/demo tests/golden docs/sample-comment.md` → 0 files (marker exists only in the 8 input fixtures). |
| 11 | Markdown injection escaped; comment <= 60,000 chars | `cargo test --locked -q --test privacy_all markdown_injection` → 1 passed; `cargo test --locked -q --test report safety_no_text_escaped_markup_and_size_limit` → 1 passed; docs/sample-comment.md is 3,098 characters (limit 60,000). |
| 12 | 1M records within budget (time, RSS) | `make bench` → records 1,000,000; report wall time 4.38 s (budget 60 s), peak RSS 1,463,566,336 bytes = 1.464 GB (budget 1.5 GB), exit 0; docs/PERFORMANCE.md worst of 3: 4.43 s / 1,463,599,104 bytes. |
| 13 | No network or clock imports in src/ (`scripts/check.sh` safety) | `make check` → PASS safety; grep of `src/` for std::net, reqwest, ureq, hyper, TcpStream, SystemTime, Instant::now, rand:: and VERIFY → 0 matches. |
| 14 | zizmor + actionlint clean; all actions SHA-pinned; no pull_request_target; `cargo deny check` clean | `~/.local/bin/zizmor .` (1.33.1) → "No findings to report. Good job! (1 ignored, 14 suppressed)", exit 0; `~/go/bin/actionlint .github/workflows/*.yml examples/workflows/*.yml` (1.7.12) → exit 0; `cargo deny check` (0.21.0) → advisories ok, bans ok, licenses ok, sources ok; pin scan → 0 unpinned, 0 pull_request_target. |
| 15 | E2E in a scratch repo: comment posted; second push updates the same comment; fork PR posts safely | Scratch repo https://github.com/Dalecabra/cogsbeacon-e2e: PR #1 same-repo → producer run 50118945490 + comment run 50119124421 success, bot comment 7815332483; second push → runs 50119401919 + 50119465175, still 1 comment, same id 7815332483 updated in place (17:53:19 → 17:54:49); fork PR #2 from kakashi3lite/cogsbeacon-e2e:fork-e2e → producer 50119925479 success, comment 50120041006 success, comment 7815468365; comment job steps only download-artifact + validate, no checkout. |
| 16 | Quickstart timed <= 3 min from a clean dir | Clean CARGO_TARGET_DIR: `cargo install --path . --locked` 15.04 s + `cogsbeacon report --usage examples/demo/usage-head.jsonl --evals examples/demo/evals-head.jsonl` 0.32 s = 15.36 s (≤ 180 s), exit 0 (H6 measured 14.48 s). |
| 17 | docs/dev/COMPETITORS.md current; README claims match it | README-vs-COMPETITORS python3 table check → 12/12 rows identical, 0 mismatches; 27/27 relative README links resolve; docs/dev/COMPETITORS.md checked 2026-12-17 over 12 repositories. |
| 18 | Name clearance recorded; owner trademark search noted as owner action | docs/NAME_CLEARANCE.md records the checks and similar name CogBeacon, and says "the owner should run a USPTO/CIPO trademark search before wide promotion"; the own public repo HTTP 200 finding is recorded. |
| 19 | LICENSE verbatim; NOTICE, THIRD_PARTY_LICENSES, SPDX headers, DCO docs present | `cmp LICENSE` with https://www.apache.org/licenses/LICENSE-2.0.txt → identical, 11,358 bytes, sha256 cfc7749b…; SPDX first line 50/50 .rs files; NOTICE and THIRD_PARTY_LICENSES.md present; CONTRIBUTING.md § Developer Certificate of Origin. |
| 20 | Owner settings documented (immutable releases, release environment, crates.io trusted publisher, branch protection) | Documented in .harness/notes/H4.md line 9 and THREAT_MODEL.md line 27, repeated in .harness/notes/LEAD.md. Applied 2026-12-17: immutable releases already enabled; environment `release` (reviewer kakashi3lite, prevent_self_review=true, branch policies main + v*); branch protection main (6 CI legs + "lint and supply chain", strict, CODEOWNERS review + 1 approval, admin bypass); sha_pinning_required; Dependabot alerts + fixes. NOT applied: org "Allow GitHub Actions to create and approve pull requests" (409 org policy) and crates.io trusted publisher (owner). |

## Open

None — checklist evidence is complete. Both formerly-open lines are done: #2 CI run 50112862686 is
green and #15 E2E ran in https://github.com/Dalecabra/cogsbeacon-e2e (same-repo PR #1, fork PR #2).

Owner-only remaining actions (not evidence gaps; detail in .harness/notes/LEAD.md):

1. Org setting https://github.com/organizations/Dalecabra/settings/actions → "Allow GitHub Actions
   to create and approve pull requests": the API returned 409 because the organization policy
   blocks it and the token has no admin:org scope. Needed for the weekly pricing-refresh workflow
   to open its PR.
2. crates.io trusted publisher: repository `dalecabra/cogsbeacon`, workflow `release.yml`,
   environment `release` (a crates.io account setting, not a GitHub API).
3. Environment `release` has only reviewer kakashi3lite and prevent_self_review=true; add a
   second reviewer/maintainer (or turn that toggle off) before approving the first tag release.

## UNCONFIRMED

- **S-H2a-20 — Bedrock failed calls / error fields**: the documented invocation-log schema has no
  error/status field and does not say failed invocations are logged. Not read; Bedrock records keep
  status `unknown`; status-based waste from Bedrock is NOT_AVAILABLE (also in README).
- **H0-C36 — mizcausevic-dev/llm-cost-rollup-action**: `gh api repos/…` returned HTTP 404 on
  2026-12-17 and only a third-party index describes it. Not assessed (`—` in docs/dev/COMPETITORS.md), not
  used in any claim.
- **Pricing known limitation (decided, not a guessed fact)** — H3: 238 of 2,293 imported models
  carry an unconditional rate that a later `start_date` conditional already supersedes at the
  snapshot date (e.g. openai/gpt-5.6-luna imports $1/$6, provider page $0.20/$1.20). Kept by the
  literal H3 card rule (lead decision 2026-12-17; do not date-resolve); list in docs/dev/PRICING_SKIPPED.md
  and docs/sources/H3.md Findings. 44 LiteLLM cross-check rows differ by >1% (docs/dev/PRICING_DIFFS.md).
- **H0 repository finding — owner confirmation**: public `Dalecabra/CogsBeacon` exists (HTTP 200,
  created 2026-12-17T15:35:38Z, 0 stars, license null). H0 treated it as the owner's own repo, not
  a third-party clash; no rename was done. Owner to confirm it is intentionally public. `gh auth
  status` reported the default token invalid, so the H0 GitHub API reads were unauthenticated.
