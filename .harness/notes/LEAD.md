# Lead notes

CORE-CHANGE requests go here (newest first).

## CORE-CHANGE PR6 (2026-12-29) — verify package exclusions and document the first and later releases

- Regression: The rehearsal accepted a mocked reference/ path and allowed dirty checkouts. The old runbook required a trusted publisher before the first crate version.
- Check clean status and Cargo and grep results separately. Compare three smoke artifacts. Document the owner steps, demo copies, first publish and source provenance.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE PR6 (2026-12-29) — align 0.2.0 versions and document report, adapter and installer behavior

- Regression: git grep found stale 0.1 references including the USD error in src/pricing.rs. scripts/install.sh --dry-run printed v0.1.0.
- Align current examples, plugin versions, docs/SPEC.md, docs/API.md, cost and memory guidance and the dry-run version. Retain historical evidence and external identifiers.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S13 (2026-12-29) — refresh genai-prices at 18b6cbfbea4f and reproduce demo reports

- Regression: pricing.lock pinned 555477bbe2a5. A completed import would leave the showcase copies stale without regeneration.
- Pin the 2026-12-29 snapshot and update the cross-check. Predict the two digests in docs/EXPECTED_NUMBERS.md before scripts/regen_derived.sh. All provider spot checks passed.
- Local gate passed. Basic golden unchanged. Base f7a3fe914360 → 47deb83c9b2c, head bcaf5c08c0fc → 76df7d17242b.

## CORE-CHANGE S13 (2026-12-29) — check and regenerate automated pricing updates and fix site instructions

- Regression: The refresh missed generated files and had no repository guard. The README linked to /site/ and duplicated stale output.
- Update .github/workflows/pricing-refresh.yml, README.md and site/index.html. Document the offline report in docs/SPEC.md. Mock GitHub tests passed for no diff, pass, draft and failed creation.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S13 (2026-12-29) — build an offline four-panel report with reproducible verify commands

- Regression: Both tests in tests/html_contract.rs failed on the old report.
- Move bundled bytes to src/pricing.rs for src/cli.rs and src/html.rs. Add embedded src/report.css and placeholder digests. Validate mobile, keyboard and print offline.
- Local gate passed. Only the four derived HTML files changed.

## CORE-CHANGE S12 (2026-12-29) — document static routing and its accounting limits

- Regression: Tests in tests/routing.rs pin the route, request and format contracts.
- Explain static replay in docs/SPEC.md sections 15 and 16. Include fixture arithmetic, public API usage and the paper citation.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S12 (2026-12-29) — write text, JSON and escaped Markdown simulations

- Regression: `formats_preserve_numbers_and_escape_policy_text` initially saw multiple text lines and unsupported --format.
- Use a shared format enum in src/cli.rs. Show rule shares, caveats and exclusions in src/render.rs. JSON remains available for every --out invocation.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S12 (2026-12-29) — route request records by feature and total input tokens

- Regression: `cargo test --locked --test routing` failed on all initial examples because --route was unknown.
- Share first-match mapping and paired repricing in src/analyze.rs. Validate target providers before loading usage in src/cli.rs. Count matched and changed requests separately and list excluded aggregates.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S11 (2026-12-29) — explain feature attribution and reproducible report histories

- Regression: The tests in tests/features.rs and tests/trend.rs pin the new schema and command behavior.
- Describe scope, circular digest avoidance and sorting in docs/SPEC.md, update docs/API.md and mirror the regenerated demo comment in README.md.
- Local gate passed. No further derived changes.

## CORE-CHANGE S11 (2026-12-29) — attribute waste per feature and qualify reasoning evidence (RF-14)

- Regression: `cargo test --test features` failed on all four initial cases. Two half-microdollar failures also exposed a rounding discrepancy.
- Track contributing records in src/waste.rs and allocate six-place residuals in src/analyze.rs. Render escaped feature rows in src/render.rs and src/html.rs. Clamp OTel reasoning in src/adapters/otel.rs and change only the two approved basic assertions in tests/report.rs.
- Local gate passed. Golden and demo changed only for attribution, reasoning availability and dependent hashes.

## CORE-CHANGE S11 (2026-12-29) — render trend evidence and decimal sparklines

- Regression: `sparkline_geometry_truncation_and_missing_values` found no sparkline on the initial report.
- Render from trend alone in src/render.rs and src/html.rs. Cover two-point and flat coordinates, a single dot, weak evidence and retained text.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S11 (2026-12-29) — bind history to checked reports and distinguish repeated runs

- Regression: The new chain, sorting and cap tests in tests/trend.rs failed when --history was unknown.
- Add src/trend.rs and connect it through src/lib.rs, src/analyze.rs, src/cli.rs and src/verify.rs. Use the plain report digest for the current point. Compare retained history and the rebuilt trend during verification.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S10 (2026-12-29) — document project setup and annotated tag pins

- Regression: The child-process tests in tests/init.rs exercise discovery, refusals and the complete verify flow.
- Document S10 in docs/SPEC.md, README.md, CHANGELOG.md and docs/sources/S10.md. No Action or workflow template edits.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S10 (2026-12-29) — scaffold the pinned producer and byte-identical companion

- Regression: `workflow_templates_only_change_at_the_documented_lines` failed on the missing --workflows flag.
- In src/init.rs validate the commit and paths, check every destination before writing and apply only the documented edits to the embedded producer. Added tests for both pin rules and overwrite refusal.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S10 (2026-12-29) — detect usage and eval files and write a commented project config

- Regression: The three initial tests in tests/init.rs failed with an unknown subcommand.
- Register init in src/lib.rs and src/cli.rs. Use registry detection, a bounded scan, a terminal-only prompt and preflight checks in src/init.rs.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S9 (2026-12-29) — document trace coverage and paired what-if totals

- Regression: `cargo test --test hardening` originally exposed five incorrect measurements or missing diagnostics.
- Update docs/SPEC.md sections 8, 14 and 15 with the trace, input hashing, regional price and paired repricing contracts. See docs/sources/S9.md.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S9 / RF-08 (2026-12-29) — look up complete geographic Bedrock model IDs

- Regression: `real_world_model_ids_are_priced` priced 7/10, missing the US, EU and APAC Sonnet 4 profiles.
- In src/pricing.rs try exact AWS regional keys after ordinary lookup. All 10 now resolve. The provider alias hypothesis was dropped because every Bedrock result matched AWS before this change.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S9 / RF-05 (2026-12-29) — derive OpenTelemetry hashes only from input attributes

- Regression: `otel_hashes_ignore_outputs_and_event_times` changed a null input hash when only output or events changed.
- In src/adapters/otel.rs serialize ordered input pairs. Record the independent calculation in docs/EXPECTED_NUMBERS.md and change only both hash fields on rows 5–7 of the OTel expectation.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S9 / RF-04 (2026-12-29) — compare only records priced under both models

- Regression: `what_if_compares_like_for_like` gave 0.104400 on the left and `what_if_resolves_or_reports_target_provider` incorrectly returned zero.
- In src/analyze.rs price paired records, group exclusions and resolve bare targets without carrying the source provider. Show exclusions in src/cli.rs and withhold finance if coverage differs.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S9 / RF-02 (2026-12-29) — identify absent trace joins in reports and doctor

- Regression: `trace_join_zero_matches_is_not_available` and `doctor_checks_trace_join_only_with_both_inputs` failed.
- In src/analyze.rs withhold the cost when no eval trace matches. Share coverage with src/doctor.rs and warn unless every case joins priced usage.
- Local gate passed. No golden or demo changes.

## CORE-CHANGE S9 / RF-01 (2026-12-29) — divide joined cost by matched passes

- Regression: `trace_join_partial_coverage_is_like_for_like` measured 0.004500 instead of 0.009000.
- In src/analyze.rs count every matched case and each joined record once. Keep run-wide pass statistics and qualify incomplete coverage.
- Local gate passed. No golden or demo changes.

## SPEC-CHANGE S8 / CORE-CHANGE S8 (2026-12-29) — hardening contracts

- Document the regression cases in `tests/hardening.rs` in SPEC sections 3, 6, 8–12 and 15 and the new reader entry point in API. No golden, fixture or demo edits.
- RF-26 had fixed shared paths in the doctor, focus and share tests. Each now uses the common temporary-directory helper with no assertion changes.
- The million-record macOS benchmark before/after release overflow checks was 3.73 s / 949,272,576 bytes and 3.59 s / 941,342,720 bytes. The isolated Linux ARM64 Rust 1.85.0 scale run took 4.42 s and peaked at 946,176,000 bytes.
- RF-24 retains ceiling days. S11 will use cost per success for the primary trend. Share mentions can still be live (D1).

## CORE-CHANGE S8 / RF-23 (2026-12-29) — retain compatibility for path-based reader implementations

- Regression: `cargo test --locked --test hardening path_based_adapter_and_reader_implementations_still_compile` failed before the fix.
- The compile test for existing trait implementers failed with E0046. Make streaming opt-in for external adapters and readers. All registered implementations parse the opened stream.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-11 (2026-12-29) — mark undefined and overflowing billing gaps unavailable

- Regression: `cargo test --locked --test hardening billing_percentages_outside_decimal_range_are_unavailable` failed before the fix.
- In analyze.rs retain reconciliation totals but distinguish zero billed amounts and percentage overflow from a measured gap.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-19 (2026-12-29) — separate terminal line breaks from user metadata

- Regression: `cargo test --locked --test hardening terminal_messages_keep_untrusted_fields_on_one_line` failed before the fix.
- Sanitize individual output path, verification, pricing and diagnostic fields before joining terminal lines in cli.rs and doctor.rs.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-20 (2026-12-29) — MSRV lint

- Rust 1.85.0 clippy flagged the rounded sign comparisons in render.rs. Match the ordering once and preserve the zero-sign rule.

## CORE-CHANGE S8 / privacy (2026-12-29) — keep rejected values out of parser diagnostics

- Regression: `cargo test --locked --test hardening diagnostics_keep_input_values_private` failed before the fix.
- The hardening matrix exposed value echoes in numeric fields, eval flags and TOML diagnostics. Report field names or the TOML line without reproducing the rejected material.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-15 (2026-12-29) — distinguish unavailable costs from zero-priced calls

- Regression: `cargo test --locked --test hardening empty_inputs_never_pass_silently` failed before the fix.
- Show the empty filename, distinguish an empty ledger from aggregate data, count unrecognized Bedrock and OTLP rows and warn when no record can be priced. Configured failure gates still take precedence.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-23 (2026-12-29) — hash the same byte stream used by adapters and eval readers

- Regression: `cargo test --locked --test hardening digest_covers_the_stream_that_was_parsed` failed before the fix.
- Introduce a buffered hashing source for detection and parsing, including CSV. Keep path-based entry points as wrappers.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-19 (2026-12-29) — neutralize control and bidirectional formatting characters

- Regression: `cargo test --locked --test hardening control_and_bidi_chars_neutralised` failed before the fix.
- Apply one display-character filter at text boundaries, including Markdown, HTML, share, CLI diagnostics and FOCUS. Leave raw bytes for report hashing unchanged.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-12 (2026-12-29) — break autolinks and escape entities in Markdown

- Regression: `cargo test --locked --test hardening markdown_payloads_stay_inert` failed before the fix.
- Apply a shared autolink breaker to both Markdown renderers and keep their distinct at-sign handling.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-07 (2026-12-29) — neutralize spreadsheet prefixes in FOCUS metadata

- Regression: `cargo test --locked --test hardening focus_neutralises_formula_cells` failed before the fix.
- Prefix formula-like provider, SKU and region cells in focus.rs. Record the FOCUS convention in SPEC section 15.3.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-18 (2026-12-29) — compute window ceilings and p95 ranks with integers

- Regression: `cargo test --locked --test hardening window_days_boundaries` failed before the fix.
- Use unsigned microsecond ceiling division in analyze.rs. Use n minus floor(n/20) for the nearest-rank p95 in waste.rs.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-22 (2026-12-29) — check normalized pricing prefixes

- Regression: `cargo test --locked --test hardening blank_match_prefix_is_rejected` failed before the fix.
- Count trimmed characters when validating match prefixes in pricing.rs.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-20 (2026-12-29) — format money and percentage signs after rounding

- Regression: `cargo test --locked --test hardening money_and_pct_boundaries` failed before the fix.
- Use the four-place rounded magnitude to choose precision and the rounded value for signs in render.rs.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-13 (2026-12-29) — qualify comparisons across pricing, configuration or version changes

- Regression: `cargo test --locked --test hardening compare_flags_incomparable_reports` failed before the fix.
- Check both provenance hashes and tool version in compare.rs. Preserve unavailable results and add a note to affected comparison cells.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-16 (2026-12-29) — explain version mismatch before rebuilding

- Regression: `cargo test --locked --test hardening verify_explains_version_mismatch` failed before the fix.
- Verify the tool version after body integrity and direct the user to the matching binary.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-03 (2026-12-29) — validate stored reports before comparison

- Regression: `cargo test --locked --test hardening edited_baseline_is_rejected_everywhere` failed before the fix.
- Check the schema and canonical body hash in verify.rs for CLI comparisons and baselines, including direct calls to analyze::build.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-21 (2026-12-29) — skip incomplete model keys in Markdown

- Regression: `cargo test --locked --test hardening render_tolerates_short_model_key` failed before the fix.
- Use slice pattern matching in render.rs for malformed model rows.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-17 (2026-12-29) — saturate retry windows at the timestamp limit

- Regression: `cargo test --locked --test hardening config_extremes_are_safe` failed before the fix.
- Use saturating conversion in waste.rs. Compare item totals separately from the notes that name different configured seconds.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-11 (2026-12-29) — handle decimal overflow across report calculations

- Regression: `cargo test --locked --test hardening decimal_extremes_do_not_panic` failed before the fix.
- Checked aggregate, price, estimate and comparison operations report invalid inputs or unavailable metrics instead of overflowing.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-10 (2026-12-29) — reject overflowing token and request totals

- Regression: `cargo test --locked --test hardening token_totals_never_wrap` failed before the fix.
- Check cache components during parsing, validate each loaded record and fold summary counters with checked addition. Enable release overflow checks in Cargo.toml.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-09 (2026-12-29) — bound timestamps to the supported UTC calendar

- Regression: `cargo test --locked --test hardening timestamps_out_of_range_rejected` failed before the fix.
- Validate normalized timestamps in adapters/base.rs and guard time differences in analyze.rs and waste.rs.
- Targeted checks passed. No golden changes.

## CORE-CHANGE S8 / RF-06 (2026-12-29) — validate share digests and show integrity in every format

- Regression: `cargo test --locked --test hardening share_survives_hostile_report_digest` failed before the fix.
- In analyze.rs classify missing or malformed digests as unverified and suppress the original. Use checked prefixes in share.rs.
- Targeted checks passed. No golden changes.

## CORE-CHANGE PR0 (2026-12-29) — independent digest expectations

- The pending version-only reports needed independent checks before committing. Recorded the expected digests in `docs/EXPECTED_NUMBERS.md` using the old JSON bodies and new version, with base before head.
- All three digests matched and no financial values changed.

## CORE-CHANGE PR0 (2026-12-29): regenerate tests/golden and derived demo files

- Change: regenerated `tests/golden/basic/report.{json,md,html}`, `examples/demo/{base,head}/report.{json,md,html}`, `docs/sample-comment.md`, and `site/demo.html` with `scripts/regen_derived.sh`. Only `tool.version`, `integrity.report_sha256`, and `provenance.baseline.report_sha256` changed.
- Result: basic golden digest `2f9df9274b68...` -> `d7d2fd73c9ed...` matches the predicted value; demo base `3736f6814362...` -> `a3e450bf844e...`; demo head `c877444bcdcd...` -> `fd9eaa74215c...`. `tests/derived_sync.rs` now checks showcase copies and six-file demo reproduction.

## CORE-CHANGE PR0 (2026-12-29): bump package version to 0.2.0

- Change: `Cargo.toml` package version `0.1.0` -> `0.2.0`; one unlocked `cargo check` changed only the `cogsbeacon` version line in `Cargo.lock`. Owner-approved version-first step so digests recorded by later PRs stay final.
- Result: no dependency change; gate green.

## Owner override for v0.2.0 (2026-12-29)

- The owner (@kakashi3lite) authorises, for the v0.2.0 build on kakashi3lite/CogsBeacon only: work on
  branches instead of main, git push to the fork, and changes to the frozen core listed in AGENTS.md
  section 2. AGENTS.md itself is unchanged.
- Still forbidden: any write to Dalecabra/CogsBeacon, tags, GitHub Releases, crates.io, the Marketplace.
- Each frozen-core change has its own CORE-CHANGE entry above this one. SPEC-CHANGE identifiers S8 to S13.

## SPEC-CHANGE S7 (2026-12-20): static offline HTML report (`src/html.rs`, `report.html`)

- SPEC 11.1: added `src/html.rs` (`render_html`, `esc_html`) so `cogsbeacon report` writes an offline, deterministic, zero-JavaScript, zero-network `report.html` alongside `report.json` and `report.md`. Uses inline CSS, system font stack, inline SVG bars sized by Decimal dollar amount, and native `<details>/<summary>`. Added footer line to `report.md` pointing to the output directory / CI artifact. Added golden file `tests/golden/basic/report.html` and HTML escaping/determinism tests in `tests/report.rs`.

## SPEC-CHANGE S4 (2026-12-20): reasoning-token cost share (`reasoning_cost_share_pct`)

- SPEC 6: added `summary.reasoning_cost_share_pct` (`ESTIMATED`, reasoning-token-attributable cost / `effective_cost`, attributed at each model's effective output rate × tier multiplier because reasoning tokens are billed as output with no separate rate; `NOT_AVAILABLE` when `effective_cost == 0`). Surfaced in `report.md`'s `<details>` block (never headline). Cited `arXiv:2604.01411` and `arXiv:2604.14853`. Golden `tests/golden/basic/report.{json,md}` updated (`report_sha256` `7f3c316f1a1f` -> `2f9df9274b68`, value `0.000000` / `0.0%` matching `docs/EXPECTED_NUMBERS.md`).

## SPEC-CHANGE Y4 (2026-12-20): shareable summary (`src/share.rs`, `cogsbeacon share`)

- SPEC 15.4: added offline, deterministic `cogsbeacon share <REPORT_JSON> [--format markdown|text|json] [--out FILE]` (`src/share.rs`, `src/cli.rs` `Cmd::Share`, `src/analyze.rs` `extract_share_summary`). Escapes input-derived Markdown, verifies report hash, omits local paths and prompt/response text, caps output at 16,000 chars. Golden files unchanged.

## SPEC-CHANGE Y3 (2026-12-20): FOCUS export (`cogsbeacon focus`)

- SPEC 15.3: added offline, deterministic FinOps FOCUS v1.2 CSV export (`src/focus.rs`, `src/cli.rs` `Cmd::Focus`, `src/analyze.rs` `priced_usage`). Emits 16 verified FOCUS v1.2 columns grounded in `docs/sources/Y3.md` (S-Y3-01..S-Y3-16) using the existing `csv` crate (no new dependencies). Golden files unchanged.

## SPEC-CHANGE Y2 (2026-12-20): what-if repricing (`cogsbeacon what-if`)

- SPEC 15.2: added offline, deterministic `cogsbeacon what-if --usage ... --map FROM=TO` (`src/analyze.rs` helpers `parse_model_mapping`, `remap_usage`, `build_what_if`; `src/cli.rs` `Cmd::WhatIf`). Projects base vs remapped effective cost, monthly COGS delta, and gross margin impact under the explicit `ESTIMATED` assumption of constant token counts and pass rates. Golden files unchanged.

## SPEC-CHANGE Y1 (2026-12-20): `cogsbeacon doctor`

- SPEC 15.1: added offline, deterministic `cogsbeacon doctor` (`src/doctor.rs`, `src/cli.rs`, `src/analyze.rs` helpers `price_records` and `price_staleness_days`). Validates config, pricing snapshot (rejecting placeholder/empty), adapters/evals registry, and optional usage/evals/billing inputs (unpriced counts, status coverage, >45-day staleness warning). Exit 0 on PASS/WARN, 2 on FAIL. Golden files unchanged.

## CORE-CHANGE F3 (2026-12-18): memory headroom — approved and applied by lead

- Failing measurement: `./target/release/examples/bench 1000000` → 1,450,164,224 bytes peak RSS (1.45 GB) after F1/F2; target <= 1.0 GB. Pre-change profile: 289 `sample <bench --report pid> 2 5` samples dominated by JSON parsing/allocations; memory-by-phase showed the whole-file JSONL buffer, per-record `String`s and `Priced` group vectors.
- Changes: JSONL streamed line-by-line from `BufReader` (`adapters/base.rs`); `Record` string fields `Arc<str>` + per-load interning and `shrink_to_fit` (`model.rs`, `inputs.rs`); waste-ledger groups hold `usize` indices with `Arc<str>` keys, capacity-1 group vectors, reused hash-group vectors, and no request-level copy when all records are request-level (`waste.rs`); `price_all` preallocates (`analyze.rs`). No behavior or output change.
- After: worst of 3 runs 3.98 s, 941,539,328 bytes = 0.942 GB = 897.9 MiB (budget 1.0 GB PASS); see docs/PERFORMANCE.md.
- Proof of identity: before/after sha256 equal for tests/golden/basic/report.{json,md} and examples/demo/{base,head}/report.{json,md} (6 files); `verify` exits 0 with `integrity ca2a02935095` and `recomputed report is identical`; `make check` green.

## SPEC-CHANGE F1 (2026-12-18): conditional prices resolved at the snapshot date + freshness note

- SPEC 5.1: in a `prices[]` list, entries with `constraint.start_date` are resolved at the snapshot's `fetched` date — the active entry with the latest `start_date <= fetched` replaces the unconditional entry. A tie at the latest date, an unknown constraint form, or no unique active/unconditional entry omits the model (unpriced; listed with the reason in docs/dev/PRICING_SKIPPED.md). Time-of-day constraints (`start_time`/`end_time`) are not date-resolvable and stay listed as ignored (they do not replace the unconditional entry).
- SPEC 5.1: when the newest usage record's UTC date is more than 45 days after `snapshot.fetched`, the report details carry the deterministic sentence `prices were fetched N days before the newest usage` (N = UTC date difference in whole days; dates from data only, never a clock). Not a gate; no output change when N <= 45.

## GitHub setup follow-up (lead, 2026-12-17, after owner said "get it properly setup")

- Pushed `main` to https://github.com/Dalecabra/CogsBeacon (origin changed from the bundle to the GitHub URL). The repo had no refs before the push. Commits: `b26eac6` (H7), then `8e80a3c` (MSRV fix). No tags, releases or publications were created.
- First CI run `50109904997` failed on Rust 1.85.0 clippy in the ubuntu and windows jobs; fixed as CORE-CHANGE H7-CI above (commit `8e80a3c`). CI run `50112862686` (attempt 2) is **success**: all six matrix legs (ubuntu/macos/windows × stable/1.85.0) plus "lint and supply chain" — https://github.com/Dalecabra/CogsBeacon/actions/runs/50112862686. GitHub cancelled the queued macOS 1.85 job after ~18 minutes; `gh run rerun 50112862686 --failed` then succeeded. Checklist #2 is now DONE.
- Settings applied via API after the go-ahead: immutable releases was already enabled (`enabled: true`, `enforced_by_owner: false`); environment `release` with required reviewer kakashi3lite, `prevent_self_review: true` and deployment branch policies `main` + `v*`; branch protection on `main` with strict required checks = the six CI legs + "lint and supply chain", CODEOWNERS review + 1 approval, `enforce_admins: false` (admin bypass; the lead's direct push succeeded), no force-push/deletion; `sha_pinning_required: true`; Dependabot vulnerability alerts + automated security fixes enabled.
- NOT applied — org policy: "Allow GitHub Actions to create and approve pull requests". `PUT repos/Dalecabra/CogsBeacon/actions/permissions/workflow` returned 409 "The organization does not allow GitHub Actions to create or approve pull requests". The token scopes are gist/repo/workflow (no admin:org) although kakashi3lite's org membership role is admin. Owner must toggle https://github.com/organizations/Dalecabra/settings/actions → "Allow GitHub Actions to create and approve pull requests". Until then the weekly pricing-refresh workflow cannot open its PR.
- NOT applied — crates.io trusted publisher (crates.io account, not a GitHub API): repository `dalecabra/cogsbeacon`, workflow `release.yml`, environment `release`.
- Environment `release` has only reviewer kakashi3lite and `prevent_self_review: true`; with one org member the first publish-crate deployment cannot be approved. Add a second reviewer/maintainer or turn that toggle off before tagging v0.1.0.
- Dependabot (from `dependabot.yml`) opened PRs #1 (sha2 0.10.9→0.11.0) and #2 (toml 0.9.12→1.2.3) on the repo. They are automatic, unreviewed, unmerged and not part of the release. Their checks are red on the pre-fix MSRV base and have not been re-run since the fix; PR #1 is a breaking 0.x minor bump (needs code migration), PR #2 has green stable legs but old red MSRV checks. Left for the owner.
- E2E (#15) DONE on scratch repo https://github.com/Dalecabra/cogsbeacon-e2e (public, created for this test; workflows pinned to `dalecabra/cogsbeacon@8e80a3c…`):
  - Same-repo PR #1 (https://github.com/Dalecabra/cogsbeacon-e2e/pull/1): push 1 producer run 50118945490 success + comment run 50119124421 success → one github-actions bot comment id 7815332483 starting `<!-- cogsbeacon:v1 -->` (3,061 chars). Second push: producer 50119401919 + comment 50119465175 → still exactly one marker comment, same id 7815332483, updated_at 17:53:19 → 17:54:49; log "updated sticky comment 7815332483 on PR #1".
  - Fork PR #2 (https://github.com/Dalecabra/cogsbeacon-e2e/pull/2; head repo kakashi3lite/cogsbeacon-e2e, branch fork-e2e): producer run 50119925479 success from the fork, comment run 50120041006 success → bot comment id 7815468365. The comment job ran only "Download the report artifact" + "Validate the artifact and upsert the sticky comment"; the workflow has no checkout step (only actions/download-artifact).
- After this follow-up, .harness/notes/LEAD.md and docs/dev/RELEASE_CHECKLIST.md updates were committed and pushed (a0ab44d); its main CI run 50120318942 is success, CodeQL and Scorecard success too. The checklist #2 evidence cites the earlier 8e80a3c CI run 50112862686, also success.

## CORE-CHANGE H7-CI (2026-12-17) — approved and applied by lead

- Failing command: `cargo +1.85.0 clippy --all-targets --locked -q -- -D warnings` — CI run 50109904997, jobs "ubuntu-latest / Rust 1.85.0" and "windows-latest / Rust 1.85.0" failed on the first push; reproduced locally on rustc 1.85.0.
- Fix 1: `src/waste.rs:162` `if !is_key && !(prior_failure || has_attempt)` → `if !(*is_key || prior_failure || has_attempt)` (clippy::nonminimal_bool on Rust 1.85; the clippy suggestion without the deref did not type-check). Behaviour identical.
- Fix 2: `tests/common/mod.rs:58` and `tests/privacy_all.rs:68` replaced `map(|x| format!(...)).collect()` with an equivalent fold/loop (clippy::format_collect on Rust 1.85); no assertion or expected value changed.
- After: `cargo +1.85.0 test --locked -q` → all green; `make check` → all green; golden unchanged (`git diff --stat 0fd101c HEAD -- tests/golden` empty). Commit: `core: fix Rust 1.85 clippy lints (CORE-CHANGE H7-CI)`.

## H7 release gate (lead, 2026-12-17; historical — see GitHub setup follow-up above)

- CORE-CHANGE requests: none were filed during the run. No core change was applied in H7; the
  golden files are unchanged since the L0 review (`git diff --stat 0fd101c HEAD -- tests/golden` is
  empty), so CHANGELOG needs no golden entry. No SPEC-CHANGE.
- Checklist: 18 of 20 lines have evidence in `docs/dev/RELEASE_CHECKLIST.md`; #2 (CI matrix green) and #15
  (E2E on GitHub) are "Waiting for owner" because pushing is a hard stop for the lead. The 20
  requirement is documented but the settings themselves are still for the owner to enable.
  (Superseded by the GitHub setup follow-up above: #2 and #15 are now DONE and most settings are applied.)
- Decisions carried through: H3 stale conditional prices — keep the literal card rule (take the
  unconditional `prices` entry; do not date-resolve). 238 of 2,293 imported models have a later
  `start_date` entry already active at the snapshot date; list in `docs/dev/PRICING_SKIPPED.md`, sources in
  `docs/sources/H3.md` Findings. H0: `gh api repos/dalecabra/cogsbeacon` returned HTTP 200 — the
  public repo exists in the project's own org, created 2026-12-17T15:35:38Z, 0 stars, license
  null, description matches the product; treated as the owner's own repo, not a third-party clash,
  so no rename and H6 proceeded. Owner to confirm it is intentionally public. `gh auth status`
  reported the default token invalid, so H0's API reads were unauthenticated. At H7
  `git ls-remote https://github.com/Dalecabra/CogsBeacon.git` returned no refs (empty repo).
- UNCONFIRMED: see `docs/dev/RELEASE_CHECKLIST.md` — S-H2a-20 (Bedrock failed calls / error fields; status
  stays `unknown`) and H0-C36 (mizcausevic-dev/llm-cost-rollup-action repo 404, only a third-party
  index describes it; not assessed).
- `git log --oneline | head -40` = 12 commits, L0 → H0 → H2a → H2c → H2b → H3 → H5 → H4 → H6 x2;
  all task commits signed off with DCO. `git status` is clean after the H7 commit.
- Not fixed (non-blocking): cargo 1.100 prints a `redundant_homepage` manifest warning for
  `Cargo.toml`; it is not a clippy warning and `make check` is green.

### Owner settings to enable (from H4's note)

1. Settings → Releases → enable **immutable releases**.
2. Create environment **`release`** with required reviewers (prevent self-review) and limit its
   deployment branches/tags to `main` / `v*`.
3. crates.io **trusted publisher**: repository `dalecabra/cogsbeacon`, workflow `release.yml`,
   environment `release`.
4. **Branch protection / ruleset** on `main` requiring the CI checks and CODEOWNERS review.
5. Settings → Actions → General → enable **"Allow GitHub Actions to create and approve pull
   requests"** (the weekly pricing-refresh workflow opens PRs), and allow workflow read/write as
   org policy permits.

### Push commands (superseded — the lead pushed after the owner go-ahead; kept as history)

The local `origin` is the bundle file; the GitHub repo is public and empty. No tags exist.

```sh
cd /Volumes/T9/GG/CurrentProjects/CogsBeacon
git remote set-url origin https://github.com/dalecabra/cogsbeacon.git
git push -u origin main
# alternative transport: git remote set-url origin git@github.com:dalecabra/cogsbeacon.git
```

After the owner settings above are enabled, a release is a separate owner action (tag `v0.1.0`;
the release workflow triggers on `v*`). The lead did not tag or publish anything.

### E2E steps for checklist line 15 (owner; scratch repo, after the push)

Examples already in the repo: `examples/workflows/cogsbeacon.yml` (producer), 
`examples/workflows/cogsbeacon-comment.yml` (privileged comment writer), `examples/demo/usage-head.jsonl`
and `examples/demo/evals-head.jsonl`.

1. Create a **public** scratch repo (e.g. `Dalecabra/cogsbeacon-e2e`) with Actions enabled, and
   clone it. Let `CB` be this checkout and `SHA=$(git -C "$CB" rev-parse HEAD)` (the pushed main
   commit). Copy the two example workflows to `.github/workflows/` and the two demo inputs to
   `examples/demo/`. In `cogsbeacon.yml` replace the self-reference line
   `uses: ./  # zizmor: ignore[...]` with `uses: dalecabra/cogsbeacon@<40-char SHA>  # v0.1.0`
   (substitute `$SHA`; a full 40-char SHA, because the action has no tag yet). Commit on `main` and push: the `workflow_run`
   companion must exist on the default branch before PR runs.
2. Branch `e2e-1`, change one demo byte or add a note, push and open PR #1 (same repo/owner).
   Expected: the `CogsBeacon` `pull_request` run completes, uploads the `cogsbeacon-report`
   artifact and the `CogsBeacon comment` `workflow_run` run posts one `github-actions[bot]`
   comment starting `<!-- cogsbeacon:v1 -->`. Check:
   `gh pr view 1 --comments`; count bot comments whose body starts with the marker = 1.
3. Push a second commit to `e2e-1`. Wait for both runs, then list comments again: still exactly
   one marker comment and its body/id is the same comment (the script PATCHes the sticky comment
   found by marker + bot author). Record both run URLs.
4. Fork the scratch repo to a second account or org you control, push a branch there and open a
   PR into the scratch repo. Expected: the producer `pull_request` run gets the fork's read-only
   token and completes; the `workflow_run` companion runs in the base repo, downloads the artifact
   by `run-id`, validates schema/marker/size/head-SHA, then posts the comment; the writer never
   checks out PR code (no `checkout` step in `cogsbeacon-comment.yml`). Confirm the marker comment
   appears on the fork PR and the comment-job log only runs the validation script.
5. Record the three run URLs, the PR/comment ids and the fork PR URL in docs/dev/RELEASE_CHECKLIST.md #15,
   and only then mark #15 done. (Tests 1-3 need no second account; step 4 does.)

### H7 evidence notes

- Field coverage (#7): a python3 scan of the six external adapters' `.get("key")` literals against
  `docs/sources/H2a/H2b/H2c` found 91 keys, 0 missing; S-row counts are 21 / 52 / 57.
- README-vs-COMPETITORS (#17): a python3 parse of the README comparison table and the
  `docs/dev/COMPETITORS.md` matrix mapped the six shared columns for all 12 tools: 12/12 identical; all 27
  relative README links resolve.
- Evidence was collected on the working tree at 2026-12-17 with rustc 1.100.1 / cargo 1.100.1,
  Apple M4, macOS 27.3. `make check` was re-run last and is all green (fmt, clippy, test, deny,
  budgets, safety, pins).
