# Sources (index of docs/sources/*)

Every external schema, field name, price or API shape the code depends on is listed in
`docs/sources/<TASK>.md`, one row per item: ID, topic, official URL, access date, a quote of at
most two lines, and what uses it. If an item could not be confirmed, the row says `UNCONFIRMED`
and the adapter does not depend on it. This index was built by H7 from the files below on
2026-12-17; the per-task files are the evidence, this page is only the map.

| File | Covers | Rows | IDs | Used by | UNCONFIRMED |
|---|---|---|---|---|---|
| [H0.md](sources/H0.md) | Name clearance checks and 12-repository competitor check | 46 | H0-N01–H0-N10 (10), H0-C01–H0-C36 (36) | `docs/NAME_CLEARANCE.md`, `docs/dev/COMPETITORS.md` | 1 — H0-C36 |
| [H2a.md](sources/H2a.md) | `otel`, `bedrock` adapters | 21 | S-H2a-01–S-H2a-21 (13 otel, 8 bedrock) | `src/adapters/otel.rs`, `src/adapters/bedrock.rs` | 1 — S-H2a-20 |
| [H2b.md](sources/H2b.md) | `litellm`, `langfuse` adapters | 52 | L-01–L-26 (26), F-01–F-26 (26) | `src/adapters/litellm.rs`, `src/adapters/langfuse.rs` | 0 |
| [H2c.md](sources/H2c.md) | `openai_usage`, `anthropic_usage` adapters, `promptfoo` eval reader | 57 | S-H2C-01–S-H2C-57 (19 openai_usage, 31 anthropic_usage, 7 promptfoo) | `src/adapters/openai_usage.rs`, `src/adapters/anthropic_usage.rs`, `src/evals/promptfoo.rs` | 0 |
| [H3.md](sources/H3.md) | genai-prices download, v3 schema, 8 provider-page spot checks, tier multiplier, LiteLLM cross-check | 14 + 8 spot-check rows | S-H3-01–S-H3-14 | `examples/import_genai_prices.rs`, `pricing.lock`, `tests/pricing_snapshot.rs`, `THIRD_PARTY_LICENSES.md`, `docs/dev/PRICING_DIFFS.md` | 0 (findings below) |
| [H4.md](sources/H4.md) | GitHub Actions, artifact/attestation, release, CodeQL/Scorecard, cargo-deny, zizmor/actionlint, cargo-dist evaluation | 26 | S-H4-01–S-H4-26 | `action.yml`, `.github/workflows/*.yml`, `examples/workflows/*.yml`, `deny.toml` | 0 |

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

- **H3 pricing snapshot — stale unconditional entries.** 238 of the 2,293 imported models have a
  later `start_date` conditional that is already active at the snapshot date; the literal H3 card
  rule takes the unconditional standard price (lead decision 2026-12-17: do not date-resolve).
  Examples and the full list: `docs/dev/PRICING_SKIPPED.md` ("Stale unconditional entries"),
  [H3.md](sources/H3.md) Findings, `docs/dev/PRICING_DIFFS.md`.
- **H3 DeepSeek time windows.** The unconditional off-peak base is imported; peak-time prices are
  not (listed in `docs/dev/PRICING_SKIPPED.md`).
- **H3 LiteLLM cross-check.** 203 matched model ids, 726 fields compared, 44 rows differ by >1%
  (`docs/dev/PRICING_DIFFS.md`, pinned LiteLLM commit in the file).
- **H0 repository finding.** `gh api repos/dalecabra/cogsbeacon` returned HTTP 200: the public
  repository exists in the project's own org (created 2026-12-17, 0 stars, no license). H0 treated
  it as the owner's repository, not a third-party clash; no rename was done. The owner should
  confirm it is intentionally public. `gh auth status` reported the default token invalid, so
  those API reads were unauthenticated.
