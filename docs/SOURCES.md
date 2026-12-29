# Sources (index of docs/sources/*)

Every external schema, field name, price or API shape the code depends on is listed in
`docs/sources/<TASK>.md`, one row per item: ID, topic, official URL, access date, a quote of at
most two lines, and what uses it. If an item could not be confirmed, the row says `UNCONFIRMED`
and the adapter does not depend on it. The dated per-task files preserve the evidence at the time of each change.
For the bundled snapshot, see [pricing.lock](../pricing.lock). The S13 rows record the 0.2.0
refresh. Older model counts and comparison results below describe previous snapshots.

| File | Covers | Rows | IDs | Used by | UNCONFIRMED |
|---|---|---|---|---|---|
| [H0.md](sources/H0.md) | Name clearance checks and 12-repository competitor check | 46 | H0-N01–H0-N10 (10), H0-C01–H0-C36 (36) | `docs/NAME_CLEARANCE.md`, `docs/dev/COMPETITORS.md` | 1 — H0-C36 |
| [H2a.md](sources/H2a.md) | `otel`, `bedrock` adapters | 21 | S-H2a-01–S-H2a-21 (13 otel, 8 bedrock) | `src/adapters/otel.rs`, `src/adapters/bedrock.rs` | 1 — S-H2a-20 |
| [H2b.md](sources/H2b.md) | `litellm`, `langfuse` adapters | 52 | L-01–L-26 (26), F-01–F-26 (26) | `src/adapters/litellm.rs`, `src/adapters/langfuse.rs` | 0 |
| [H2c.md](sources/H2c.md) | `openai_usage`, `anthropic_usage` adapters, `promptfoo` eval reader | 57 | S-H2C-01–S-H2C-57 (19 openai_usage, 31 anthropic_usage, 7 promptfoo) | `src/adapters/openai_usage.rs`, `src/adapters/anthropic_usage.rs`, `src/evals/promptfoo.rs` | 0 |
| [H3.md](sources/H3.md) | genai-prices download, v3 schema, 8 provider-page spot checks, tier multiplier, LiteLLM cross-check | 14 + 8 spot-check rows | S-H3-01–S-H3-14 | `examples/import_genai_prices.rs`, `pricing.lock`, `tests/pricing_snapshot.rs`, `THIRD_PARTY_LICENSES.md`, `docs/dev/PRICING_DIFFS.md` | 0 (findings below) |
| [H4.md](sources/H4.md) | GitHub Actions, artifact/attestation, release, CodeQL/Scorecard, cargo-deny, zizmor/actionlint, cargo-dist evaluation | 26 | S-H4-01–S-H4-26 | `action.yml`, `.github/workflows/*.yml`, `examples/workflows/*.yml`, `deny.toml` | 0 |
| [F1.md](sources/F1.md) | conditional price resolution at the fetched date, 20 provider-page spot checks, freshness rule | 26 | S-F1-01–S-F1-26 | `examples/import_genai_prices.rs`, `tests/pricing_snapshot.rs`, `docs/SPEC.md` 5.1 | 0 |
| [F2.md](sources/F2.md) | `sha2` 0.11 and `toml` 1.2.3 changelogs, MSRV notes | 4 | S-F2-01–S-F2-04 | `Cargo.toml`, `Cargo.lock`, `src/jsonutil.rs` | 0 |
| [F6.md](sources/F6.md) | immutable/draft releases, action context fields, release tooling, yanking | 10 | S-F6-01–S-F6-10 | `.github/workflows/release.yml`, `scripts/use_release.sh`, `docs/RELEASING.md` | 0 |
| [Y3.md](sources/Y3.md) | FinOps FOCUS v1.2 Cost and Usage column names and semantics | 16 | S-Y3-01–S-Y3-16 | `src/focus.rs` | 0 |
| [S2.md](sources/S2.md) | Claude Code `SKILL.md` frontmatter and `.claude-plugin/marketplace.json` schema | 7 | S-S2-01–S-S2-07 | `SKILL.md`, `.claude-plugin/marketplace.json` | 0 |
| [PR6.md](sources/PR6.md) | First publication, Marketplace and attribution | 4 | S-PR6-01–S-PR6-04 | Release runbook | 0 |
| [S13.md](sources/S13.md) | Local HTML and refresh workflow and snapshot | 8 | S-S13-01–S-S13-08 | HTML and pricing | 0 |
| [S12.md](sources/S12.md) | Static policy motivation | 1 | S-S12-01 | what-if | 0 |
| [S11.md](sources/S11.md) | Reasoning token accounting | 1 | S-S11-01 | OTel and report | 0 |
| [S10.md](sources/S10.md) | Project setup | 2 | S-S10-01–S-S10-02 | init | 0 |
| [S9.md](sources/S9.md) | Input identity and price lookup | 5 | S-S9-01–S-S9-05 | OTel, Bedrock and pricing | 0 |
| [S8.md](sources/S8.md) | Defensive output handling | 3 | S-S8-01–S-S8-03 | FOCUS and renderers | 0 |
| [PR0.md](sources/PR0.md) | Rust compatibility | 1 | S-PR0-01 | Dependabot | 0 |

The native `jsonl` adapter and `jsonl` eval reader are the core's own contract and are defined
in [SPEC.md](SPEC.md) sections 3.2 and 4, not in an external source file.

## UNCONFIRMED rows

- **S-H2a-20 — Bedrock failed calls / error fields.** The documented invocation-log schema has no
  error or status field and does not say failed invocations are logged. No such field is read;
  every Bedrock record keeps status `unknown`, so status-based waste from Bedrock is
  NOT_AVAILABLE. Also listed in `README.md` ("What this does not measure").
- **H0-C36 — `mizcausevic-dev/llm-cost-rollup-action`.** `gh api repos/...` returned HTTP 404 on
  2026-12-17 (account listing 833 repos, no name match); only a third-party index describes it.
  Recorded as UNCONFIRMED and not used: the competitor matrix row is `—` / not assessed.

## Findings attached to confirmed rows (not UNCONFIRMED)

- **F1 pricing snapshot (resolved 2026-12-18).** `start_date` conditionals are resolved at the
  fetched date: 240 models had an active dated entry, 237 imported at the dated price, one omitted
  for multiple price tiers and two were already skipped. `PRICING_SKIPPED.md` lists the resolved
  entries and omissions; the H3 "stale unconditional" finding is kept only as the 2026-12-17
  history in [H3.md](sources/H3.md).
- **F1 DeepSeek time windows.** Time-of-day (off-peak) constraints are not date-resolvable; the
  unconditional off-peak base is imported and peak-time prices are not (listed in
  `docs/dev/PRICING_SKIPPED.md`).
- **F1 LiteLLM cross-check (rerun 2026-12-18).** 203 matched model ids, 727 fields compared, 21
  rows differ by >1% (`docs/dev/PRICING_DIFFS.md`, pinned LiteLLM commit in the file).
- **H0 repository finding.** `gh api repos/dalecabra/cogsbeacon` returned HTTP 200: the public
  repository exists in the project's own org (created 2026-12-17, 0 stars, no license). H0 treated
  it as the owner's repository, not a third-party clash; no rename was done. The owner asked for
  the GitHub setup on 2026-12-17, turning it into the live repo; `gh auth status` reported the
  default token invalid, so the H0 API reads were unauthenticated.
