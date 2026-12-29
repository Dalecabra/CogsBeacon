# CogsBeacon SPEC v0.1 (LOCKED)

This file is the contract. Code, tests and docs follow it. Changes need the lead's approval and a
`SPEC-CHANGE:` line in `.harness/notes/LEAD.md`. Section numbers are stable; task cards cite them.

## 1. Purpose and principles

On every pull request, answer three questions: what does a correct answer cost, how much spend is
pure waste, and what does this change do to AI gross margin?

1. **Never claim what the data cannot prove.** Every number carries an evidence label (section 2).
2. **Offline.** No provider API keys, no telemetry, no network access in `src/`. The only network
   call in the product is the GitHub comment step in the Action.
3. **No text kept.** Prompt and response text is never stored or written. An adapter that sees text
   may hash it in memory (`text_hashes`) and must drop it immediately.
4. **Deterministic.** The same inputs, pricing snapshot and config give byte-identical `report.json`
   and `report.md`. No clock reads, no randomness, `rust_decimal` money, sorted keys.
   Arithmetic rule: multiply first, divide last, one division per expression (exact whenever the
   quotient is representable).
5. **Verifiable.** Reports embed input hashes, the pricing snapshot hash and the config hash.
   `cogsbeacon verify` recomputes the report and must reproduce its hash.

## 2. Evidence labels

| Label | Meaning |
|---|---|
| `MEASURED` | Computed directly from fields present in the inputs (cost = measured tokens x snapshot rates). |
| `ESTIMATED` | Depends on an assumption; the assumption is printed next to the number. |
| `NOT_AVAILABLE` | The inputs cannot support the number; a note says which input would. |

Combined values take the weakest label (MEASURED > ESTIMATED > NOT_AVAILABLE). Measured waste and
estimated opportunity are never summed.

## 3. Usage inputs

### 3.1 Adapters

| Name | Source | request_level | Owner |
|---|---|---|---|
| `jsonl` | Native format (3.2) | yes | core |
| `otel` | OTLP/JSON trace export with OpenTelemetry GenAI spans | yes | H2a |
| `bedrock` | Amazon Bedrock model invocation logs (CloudWatch/S3 JSON) | yes | H2a |
| `litellm` | LiteLLM proxy `LiteLLM_SpendLogs` export (CSV or JSON) | yes | H2b |
| `langfuse` | Langfuse observations/generations export (JSON) | yes | H2b |
| `openai_usage` | OpenAI org Usage API / Costs API JSON pages | no (aggregate) | H2c |
| `anthropic_usage` | Anthropic usage_report/messages and cost_report JSON | no (aggregate) | H2c |

`request_level = false` adapters emit `aggregate = true` records with `request_count`. Aggregate
records count toward cost totals but never toward the waste ledger. Prefer passing them as `--billing`.

### 3.2 Native record (`jsonl`, schema `cogsbeacon/record@1`)

One JSON object per line. An optional first line `{"schema": "cogsbeacon/record@1"}` is skipped.

| Field | Type | Required | Notes |
|---|---|---|---|
| `ts` | ISO-8601 or epoch s/ms/us/ns | yes | Naive ISO means UTC. |
| `model` | string | yes | |
| `provider` | string | no | Lower-cased. |
| `input_tokens` | int | one of | **Inclusive** of cache reads and writes. |
| `uncached_input_tokens` | int | one of | Exclusive. If both are given they must reconcile. |
| `cache_read_tokens` | int | no | |
| `cache_write_tokens` | int or {ttl: int} | no | int means ttl `default`. |
| `output_tokens` | int | no | Includes reasoning tokens. |
| `reasoning_tokens` | int | no | Informational, never priced separately. |
| `service_tier` | string | no | `standard`, `auto`, `on_demand`, empty -> `default` at pricing time. |
| `status` | string or HTTP code | no | Mapped by `normalize_status`; absent -> `unknown`. |
| `trace_id`, `span_id` | string | no | |
| `attempt` | int | no | 1 for the first try. |
| `idempotency_key` | string | no | Same key = same logical operation. |
| `input_hash`, `prefix_hash` | string | no | Or give `input_text`, which is hashed then dropped. |
| `error_type`, `feature_tag`, `region` | string | no | |
| `latency_ms`, `request_count` | int | no | `request_count` defaults to 1. |
| `aggregate` | bool | no | true for billing buckets. |
| `cost` / `provider_reported_cost` | decimal | no | Cross-check only, never used as the price. |

### 3.3 Normalization rules (every adapter)

* Timestamps become UTC microseconds (`parse_ts`) and must fall in years 0001 through 9999
  after timezone normalization. Overflowing token, request or cost totals are input errors.
* SPEC-CHANGE S8 keeps detection, parsing and SHA-256 hashing on one opened byte stream.
  Unrecognized Bedrock or OTLP rows contribute to `summary.skipped_lines` only when nonzero.
* `uncached_input_tokens` excludes cache reads and writes. Sources whose input count includes cached
  tokens (OpenAI, OpenTelemetry GenAI, most gateways) MUST use `uncached_from_inclusive`. Test case:
  input 1000 with 800 cache reads -> 200 uncached + 800 read.
* Negative or non-integer token counts return `Error::Adapter` with the line number.
* Unknown status values map to `unknown`, never to `ok`.
* `input_hash` = first 32 hex chars of SHA-256 of the full request input; `prefix_hash` = same over the
  first 1,024 characters. Hash a canonical serialization (JSON with sorted keys and no spaces).

## 4. Eval inputs

Readers yield `EvalCase { case_id, passed, trace_id?, cost? }`. `jsonl` (core) reads
`{case_id|id, pass|passed|success, trace_id?, cost?}`. `promptfoo` (H2c) reads promptfoo's results JSON.
Repeated case ids are separate cases (repeat runs).

## 5. Pricing

### 5.1 Snapshot file (`cogsbeacon/pricing@1`)

```json
{"schema": "cogsbeacon/pricing@1",
 "snapshot": {"id": "genai-prices-<sha12>", "source": "<url>", "fetched": "YYYY-MM-DD"},
 "currency": "USD",
 "tier_multipliers": {"<provider>": {"batch": "0.5"}},
 "models": [{"provider": "p", "model": "m", "aliases": ["m-2026-01-01"], "match_prefixes": ["m-"],
             "service_tier": "default", "input": "3", "output": "15", "cache_read": "0.3",
             "cache_write": {"5m": "3.75", "1h": "6"},
             "long_context": {"threshold": 200000, "input": "6", "output": "22.5"},
             "source_url": "<url>", "checked": "YYYY-MM-DD"}]}
```

Rates are USD per 1M tokens, decimal strings or numbers. `0` is a real price. A missing key means "no
rate". The bundled snapshot is `data/pricing.json` (compiled in); provenance is in `pricing.lock`.

Conditional prices: in a `prices[]` list, an entry with `constraint.start_date` is active when
`start_date <= snapshot.fetched`. The active entry with the latest `start_date` replaces the
unconditional entry for that model. A tie at that latest date, an unknown constraint form, or no
unique active or unconditional entry omits the model (unpriced; listed with the reason in
`docs/dev/PRICING_SKIPPED.md`). Time-of-day constraints (`start_time`/`end_time`) are not resolved by date:
they stay listed as ignored and do not replace the unconditional entry.

Snapshot freshness note: when the newest usage record's UTC date is more than 45 days after
`snapshot.fetched`, the report details include the deterministic sentence
`prices were fetched N days before the newest usage` (N = UTC date difference in whole days, from
data only, never a clock). It is not a gate and adds no output when N <= 45.

### 5.2 Lookup

1. Provider and model are lower-cased and trimmed. Names are tried as given, then the part after the last `/`.
2. If the provider is unknown to the book, the model must be priced under exactly one provider.
3. Exact `(provider, model, tier)` first, then the longest matching `match_prefixes` entry of that tier.
   Otherwise the `default` entry times `tier_multipliers[provider][tier]`. No multiplier -> unpriced.
4. Long context: when `uncached + cache_read + cache_write > threshold`, `long_context` rates override
   the base rates they define.

### 5.3 Cost

`cost = (uncached*input + cache_read*cache_read + sum(write[ttl]*cache_write[ttl]) + output*output) * multiplier / 1e6`.
A cache-write TTL without its own rate uses `cache_write.default`. Any token class with tokens > 0 and no
rate makes the record UNPRICED (excluded from cost, listed with the reason). Never guess.

## 6. Summary metrics

`effective_cost` (MEASURED), `monthly_run_rate` (ESTIMATED, window scaled to 30 days),
`cost_per_1k_requests`, `effective_cost_per_1m_tokens` (FOCUS-style), `cache_hit_ratio_pct`
(cache_read / all input tokens), `reasoning_cost_share_pct` (ESTIMATED: reasoning-token-attributable
cost divided by `effective_cost`, where reasoning tokens are billed as output tokens with no separate
rate and attributed at each model's effective output rate x tier multiplier; NOT_AVAILABLE when
`effective_cost` is zero or no priced call reports positive reasoning tokens (S11). This cannot distinguish an omitted counter from zero. Shown in `report.md`'s details block, never the headline — motivated by
test-time compute scaling in arXiv:2604.01411 and adaptive reasoning-compute allocation in
arXiv:2604.14853), breakdowns by model+tier, feature and UTC day, `unpriced` list,
`provider_reported` cross-check. Window: `analysis.window_days` if set; else ceil(span / 24h) when
span >= 23 hours; else no projection (NOT_AVAILABLE).

When no records can be priced, effective cost and monthly projections are NOT_AVAILABLE.
A record with an explicit zero rate still counts as priced. This distinction also applies to
the cost-per-success headline.

### 6.1 Feature attribution (SPEC-CHANGE S11)

Each priced `summary.by_feature` row keeps its key, cost, request count and share.
A measured retry or failure belongs to the feature of the discarded or failed
record. Cache savings belong to each repeat, while excess output and calls beyond
the trace limit belong to the call that incurred them. A missing tag is displayed
as `(untagged)`. Aggregate-only rows have no request-level waste evidence.

`measured_waste` reconciles to the ledger. The largest rounding residuals receive
one microdollar of adjustment, with ties broken in tag order. `measured_waste_pct`
uses unrounded costs and is null for zero cost. `largest_estimated` is null or the
single highest estimated amount for this feature, ranked by its upper bound or
point cost. It contains `id`, `cost`, `low` and `high`. Point estimates have null
bounds. Overlapping estimates are never added. For retry, only the estimate in
excess of the measured component is eligible.

## 7. Waste ledger

Only non-aggregate records. Categories are evaluated in this order; a record counted under
retry_duplication is never counted under failed_calls.

* **7.1 retry_duplication.** Chains: records sharing `idempotency_key` (any time gap), or, without a
  key, sharing `(trace_id or "", input_hash, provider, model)` split where consecutive calls are more
  than `retry_window_seconds` apart. A hash chain only counts if a call before the last failed
  (error/timeout/rate_limited) or any call has `attempt > 1`. Waste = every call in the chain except the
  last `ok` call (all calls if none succeeded). MEASURED for key or attempt chains, ESTIMATED for inferred
  chains; `measured_part` carries the measured share. NOT_AVAILABLE if no record has a key or hash.
* **7.2 failed_calls.** Token cost of error/timeout/rate_limited calls not already in 7.1. MEASURED.
  NOT_AVAILABLE if no record has a known status. The note shows status coverage when partial.
* **7.3 cache_opportunity.** Groups by `(provider, model, tier, prefix_hash)` of calls with zero cache
  reads and `uncached >= cache_min_input_tokens`; groups need `cache_min_repeats` calls. For the repeat
  calls (all but the first): range = [low, high] x their input cost, each capped at
  tokens x (input - cache_read rate). Defaults 41%-80% (arXiv:2601.06007; see also *Tail-Optimized
  Caching for LLM Inference*, https://arxiv.org/html/2510.15152, reporting 50%-90% cost savings via
  prompt reuse). ESTIMATED.
* **7.4 output_bloat.** Per `(feature_tag, provider, model)` with >= `bloat_min_group` calls: output
  tokens above the nearest-rank p95, priced at the output rate. ESTIMATED.
* **7.5 agent_loops.** Calls after step `max_spans_per_trace` within a trace. ESTIMATED.

`measured_total` = sum of `measured_part`. `measured_pct_of_cost` = measured_total / effective_cost.
Monthly figures scale by 30 / window days. Ledger order: not-available last, then by high (or cost)
descending, then id.

## 8. Outcomes, comparison, finance

* **Cost per successful outcome** (SPEC-CHANGE S9). When any eval case has a trace ID,
  sum each matching priced usage record once, including costs of failures, and divide
  by passing cases with matched usage. Overall `passed`, `cases` and pass rate still cover
  all cases. This `trace_join` is MEASURED only if every case matches and every joined
  record has a price. Partial coverage is ESTIMATED with matched cases and unpriced
  records in the note. No matched trace, no priced usage or no matched passes gives
  NOT_AVAILABLE. With no traced cases, use the eval tool's reported costs if complete
  (`eval_reported`, MEASURED), otherwise the entire run (`whole_run`, ESTIMATED).
  Both divide by all passing cases and require at least one pass.
* **Comparison** (`--baseline base/report.json`): base vs head, read from the quantized (6 dp) report
  values. `delta_monthly_cogs` = delta cost per success x `finance.monthly_successes`, else delta
  cost per 1k requests x `finance.monthly_requests` / 1000 (ESTIMATED). `gross_margin_pts` =
  -delta_monthly_cogs x 100 / `finance.monthly_revenue_usd` (ESTIMATED; negative = margin falls).
* **Headline** = those three numbers. Without a baseline, delta and margin are NOT_AVAILABLE.
* `ai_cogs_pct_of_revenue` = monthly run rate x 100 / monthly revenue (ESTIMATED).

Comparisons across different pricing digests, config digests or tool versions carry a note
and downgrade available cost deltas to ESTIMATED. Missing or unrepresentable results stay
NOT_AVAILABLE.

## 9. Reconciliation

`--billing` files (aggregate) are compared per UTC day with request-level cost on overlapping days:
gap % = (request-level - billed) x 100 / billed. Billed amount = `provider_reported_cost` if present, else
priced tokens. Billing data is never used to infer retries or failures.

A zero billed total or an unrepresentable percentage makes the gap NOT_AVAILABLE.

## 10. Gates, verdict, exit codes

Gates (config `[gates]`): `max_delta_monthly_usd`, `max_cost_per_success_increase_pct`, `max_waste_pct`,
`fail_on_unpriced`. A configured gate that cannot be evaluated is SKIPPED. Verdict: FAIL if any gate
fails; WARN if any gate SKIPPED, any record is unpriced or no usage records were found. Otherwise PASS. Exit codes: `0` PASS/WARN, `1` gate
failed (and `verify` mismatch), `2` input/config/pricing error, `3` unpriced records with
`fail_on_unpriced` (takes precedence over 1).

## 11. PR comment (`report.md`)

First line is the marker `<!-- cogsbeacon:v1 -->`. Then the verdict, the headline table, the top-5 waste
ledger, a breakdown and a second collapsed feature table, and a footer with version, snapshot, report hash, the verify command, and a
line pointing to `report.html` in the output directory / CI artifact. No sales copy. All input-derived
text is escaped (`|`, `<`, `>`, backticks, brackets, `*`, `_`, `#`, `@`, backslash). Hard limit 60,000
characters. Drop details first, then truncate. The optional trend line follows the
headline table. The feature table includes the ten highest-cost rows and one
remainder row. Tags are visible to pull request readers and must be non-sensitive.

SPEC-CHANGE S8 replaces control and bidirectional formatting characters with U+FFFD before
display, escapes ampersands in Markdown and breaks URL autolinking with U+200B. The separate
`share` renderer retains backslash-style Markdown escapes. Its at-sign mentions can remain live.

### 11.1 Static HTML report (`report.html`, SPEC-CHANGE S7 and S13)

Whenever `cogsbeacon report` writes to `--out` (default `.cogsbeacon`), it also writes `report.html`
alongside `report.json` and `report.md`. It is a deterministic, offline, zero-JavaScript, zero-network
HTML5 page using system fonts, inline CSS only, inline SVG bars sized by Decimal dollar amount, and native
`<details>/<summary>` elements for collapsible breakdowns (no `<script>` tag, no external fonts, no CDN
links). Every input-derived string passes through `esc_html()` (`&`, `<`, `>`, `"`, `'`), never Markdown
escaping. `report.html` is never embedded in the PR comment or job summary; `report.md`'s footer directs
readers to the output directory / CI artifact.

The S13 layout follows the system colour scheme. Four labelled radio buttons switch panels
with the arrow keys. All panels remain readable in print or without styles. A meta element sets
`Content-Security-Policy` to `default-src 'none'; style-src 'unsafe-inline'`. No pricing source
URL is rendered. The Verify panel lists input digests and a reproducible command. It emits
usage, evals, billing, baseline, config, pricing and history flags in that order, omitting unused
inputs and default config and pricing. Only names matching `[A-Za-z0-9._-]+` appear literally.
Replace the uppercase placeholders with local paths matching the listed digests. Baseline and
history digests identify reports. The final report digest covers the complete report under §12.

## 12. Determinism and verify

Inputs are ordered by SHA-256, records by `(ts, input sha256, line)`. `report_sha256` = SHA-256 of the
canonical JSON (sorted keys, no spaces, decimals as 6-dp strings) of the report without `integrity`.
`verify` checks: (1) the recorded hash matches the body, (2) provided files match the recorded hashes,
(3) the pricing snapshot and config hashes match, (4) the baseline matches, (5) a rebuild reproduces the
hash. Paths are recorded as basenames only.

SPEC-CHANGE S8 requires `cogsbeacon/report@1` and a 64-character lowercase hexadecimal
digest equal to the canonical body hash for baselines and both `compare` inputs. Invalid
comparison inputs exit 2. For `verify`, edited reports, changed baselines and version
mismatches exit 1 and name the failed check. Integrity precedes the version check.

### 12.1 Report history (SPEC-CHANGE S11)

Use `--history FILE` once per previous report, on both `report` and `verify`. With
no flag, neither `trend` nor `provenance.history` is written. Validate every report
schema and integrity digest and require a valid window end. Passing the same file
digest twice is an input error. Sort by window end, then by file digest.

A run is identified by its last trend point's digest if present, otherwise by its
integrity digest. Ignore runs identical to the current run or an earlier retained
run, recording the count in `trend.note`. Keep the latest 29 distinct prior runs.
Only these files appear in `provenance.history`, each with its own
`report_sha256`, in series order. A prior point always uses its file's complete
integrity digest, including any history that file carried.

The final point is the current run. **Its digest is the hash of this run without
history, not the final `integrity.report_sha256`.** Including a report's own final
digest in its hashed body would create a circular reference. Hash the complete
report after appending the points. Verification repeats selection, checks the
retained file digests and trend, then checks the complete report digest.

Each point includes `window_end`, `cost_per_success` and `monthly_run_rate`. Missing
metrics are null. The cost change compares the current cost with the most recent
available previous value. Missing evidence or an undefined percentage is
NOT_AVAILABLE. Use the weakest cost evidence. Differing snapshot, config or tool
version, or a later history window, downgrades measured comparisons to ESTIMATED.
The monthly series is an estimate and can move when a window crosses a day boundary.
Charts use decimal coordinates. A single value is a dot and equal values form
a horizontal line.

## 13. Config (`.cogsbeacon.toml`, unknown keys are errors)

```toml
[analysis]
retry_window_seconds = 120
cache_min_input_tokens = 1024
cache_min_repeats = 3
cache_savings_low = 0.41
cache_savings_high = 0.80
bloat_min_group = 20
max_spans_per_trace = 25
# window_days = 7

[finance]            # all optional; enables the finance lines
# monthly_revenue_usd = 250000
# monthly_successes = 400000
# monthly_requests = 1200000

[gates]              # all optional
# max_delta_monthly_usd = 500
# max_cost_per_success_increase_pct = 10
# max_waste_pct = 5
# fail_on_unpriced = false
```

## 14. What v0.1 does not measure

* Retries or failures from billing/usage APIs (they are aggregates without request ids or status).
* Latency cost, GPU/self-hosted inference, embeddings and image/audio pricing beyond token rates.
* The OpenTelemetry GenAI conventions are "Development" stage and may be renamed; the `otel` adapter
  keeps an alias table. S9 hashes the present input attributes as compact JSON
  pairs in order (`gen_ai.system_instructions`, `gen_ai.input.messages`, `gen_ai.prompt`).
  Output attributes and span events do not affect input identity. Absent input means no hashes.
* After ordinary lookup fails, an AWS or Bedrock Anthropic profile with a US, EU or
  APAC prefix can use the exact corresponding AWS regional key. Global profiles are
  distinct. See [S9](sources/S9.md).

## 15. Extended CLI subcommands

### 15.1 `doctor` (SPEC-CHANGE Y1)

`cogsbeacon doctor [--config FILE] [--pricing FILE] [--usage ...] [--evals ...] [--billing ...] [--json]`
runs offline, deterministic preflight checks over configuration, pricing snapshot (failing on
`placeholder-empty` or zero models), adapter/eval registries, and any supplied inputs (unpriced
model counts, known-status coverage, and >45-day snapshot staleness warning). Exit codes: `0`
PASS/WARN, `2` FAIL. Never outputs prompt or response text.

When usage and evals are both supplied, `trace_join` reports PASS only for full,
priced case coverage. Missing traces or incomplete pricing give WARN (S9).

### 15.2 `what-if` (SPEC-CHANGE Y2)

`cogsbeacon what-if --usage FILE [--route CONDITION=TARGET] [--map FROM=TO] [--evals ...] [--billing ...] [--config ...] [--pricing ...] [--out DIR] [--format text|json|markdown] [--json]`

Provide at least one route or map. A map-only comparison keeps the
`cogsbeacon/what-if@1` schema. Each
`FROM=TO` rule accepts `model` or `provider/model` (case-insensitive), remapping matching records
while keeping token counts, timestamps, status, and hashes unchanged. All projected deltas are
labeled `ESTIMATED` with the explicit assumption that token counts and pass rates remain constant.
S9 resolves bare targets only when the price book identifies a single provider.
Unknown or ambiguous targets remain unpriced. Both effective costs and the delta
use only records priced on both sides. `unpriced_records` counts unpriced projected
records. `excluded_records` counts the union of records missing either price.
`exclusions` groups these by reason, record count and baseline cost (null if absent).
Monthly and margin projections are NOT_AVAILABLE when the priced populations differ.
Exit codes: `0` success, `2` invalid mapping or input/pricing error.

**Static policy (SPEC-CHANGE S12).** With a route, the schema is
`cogsbeacon/what-if@2`. Split each rule on the last equals sign.
`--route "feature:support=acme-small"` matches an exact feature tag.
`--route "feature:(untagged)=acme-small"` selects missing tags.
`--route "input_tokens<=2000=acme-small"` includes uncached input, cache reads and
cache writes. The first matching route wins. Maps apply only to unmatched calls.
Resolve each route target against the price book before evaluating requests.
Unknown targets are errors, and ambiguous models require an explicit provider.

Only request-level calls can be routed. The `routes` array reports matched and
changed request counts and percentage shares of all request-level calls, including
unpriced calls. Aggregate rows are counted in `excluded_aggregate_records` and
`exclusions`. No excluded cost is booked as savings. Cost projections carry
forward token counts, cache behavior and pass rate. Different tokenizers and
quality can invalidate these assumptions. Validate with evals before switching.
This is a user-specified static policy motivated by [Lai et al.](sources/S12.md).
It makes no quality prediction and implements none of the paper's algorithms.

Text output is a single line. `--json` selects JSON and conflicts with explicit
text or Markdown. `--out DIR` always writes `what-if.json`. Markdown mode also
writes `what-if.md`. The examples in [Expected numbers](EXPECTED_NUMBERS.md)
use only fake fixture prices.

### 15.3 `focus` (SPEC-CHANGE Y3)

`cogsbeacon focus --usage FILE [--usage ...] [--pricing FILE] [--out FILE]` exports priced usage
records as a deterministic FinOps FOCUS v1.2 CSV (16 columns, every column verified in
`docs/sources/Y3.md`: `BillingCurrency`, `BilledCost`, `EffectiveCost`, `ChargeCategory`,
`ChargePeriodStart`, `ChargePeriodEnd`, `ConsumedQuantity`, `ConsumedUnit`, `PricingQuantity`,
`PricingUnit`, `ProviderName`, `ServiceCategory`, `ServiceName`, `SkuId`, `RegionId`, `Tags`).
Costs are `rust_decimal` (6 dp, USD), timestamps are UTC ISO-8601, unpriced records are skipped
and counted, and prompt/response text is never emitted.

Under SPEC-CHANGE S8, the exporter prefixes a single quote on ProviderName, SkuId and
RegionId cells starting with an equals sign, plus, minus, at sign, tab, CR or LF. This
reduces the risk of spreadsheet formula execution when opening an export. Re-saving the
CSV in a spreadsheet may undo that protection.

### 15.4 `share` (SPEC-CHANGE Y4)

`cogsbeacon share <REPORT_JSON> [--format markdown|text|json] [--out FILE]` renders a compact,
deterministic, privacy-safe summary (`schema: cogsbeacon/share@1` in JSON mode) from a validated
`cogsbeacon/report@1` file. Includes verdict, headline metrics with evidence labels, top-3 waste
items, top-3 models, pricing snapshot ID, and integrity verification status. All input-derived text
is escaped in Markdown, local file paths are omitted, and output is capped at 16,000 characters.

For a report with the expected schema, `share` can still render an edited body. Every format
shows `verified`, `mismatch` or `unverified` (missing or malformed digest). JSON also keeps
`integrity_verified` and emits null for an invalid `report_sha256`.

### 15.5 `init` (SPEC-CHANGE S10)

`cogsbeacon init [--out-dir DIR] [--non-interactive] [--usage PATH] [--evals PATH] [--workflows --action-ref SHA] [--force]`

The directory defaults to the current project. With no input flags, inspect JSON,
JSONL, NDJSON and log files in sorted order up to six directories below the root.
Skip symbolic links, `.git`, `target`, `node_modules` and `.cogsbeacon`. Only the
initial buffer (up to 16 KiB) is sampled. For a complete input the count comes from
its reader. Larger files show only the number of complete JSON records in the
header. Use `doctor` for full validation. Supplying either input flag replaces
automatic discovery. Repeat flags for multiple files.

Use relative paths containing ASCII letters, digits, dots, underscores, hyphens and
slashes. Backslash separators become forward slashes. Parent traversal is rejected.
The command reports paths, formats and counts and suggests a report command.
Only an interactive terminal prompts for confirmation. Redirected input and
`--non-interactive` use the selected files without prompting.

The output is a fully commented `.cogsbeacon.toml` with the default configuration
digest. Paths stay out of the config. The optional workflow pair requires a usage
file and a full lowercase 40-character commit SHA. The producer uses these paths
and the pinned upstream Action. The companion is copied unchanged. Preflight checks
all destinations before writing. Only `--force` replaces regular files. Refusals
exit 2. See [S10](sources/S10.md) for terminal and annotated-tag details.

## 16. Future research roadmap (not built in v0.2)

These two research-grounded directions are documented for future consideration and are intentionally
not implemented in the current release:

1. **Economic-consistency waste signal (EcoAgent-Bench, https://arxiv.org/abs/2608.05519).**
   EcoAgent-Bench (*Evaluating Economic Decision-Making in Budget-Constrained LLM Agents*, Wu et al.,
   Aug 2026) introduces an economic-consistency diagnostic — the minimum accuracy across
   upgrade-oriented and save-oriented task families — exposing one-sided escalation or over-spending
   policies hidden by plain average accuracy. **Why not built now:** computing economic consistency
   requires task-family labels (upgrade vs. save strata) and per-action budget/evidence metadata that
   standard request logs and `evals` files (`{case_id, pass, trace_id}`) do not carry. Adding it
   today would either guess task strata (violating SPEC section 1.1) or force a custom eval schema.
2. **Aggregate-cost-routing mode for `what-if` (*Three Types of Cost-Aware LLM Routing*, https://arxiv.org/abs/2612.07500).**
   Lai et al. (Dec 2026) distinguish marginal-cost routing (MCR), individual-cost routing (ICR), and
   aggregate-cost routing (ACR), where ACR allocates a shared total budget across queries to maximize
   quality gain. **Why not built now:** ACR requires per-query quality predictors across candidate
   models to decide which queries receive the larger model under a shared budget. CogsBeacon is an
   offline log analyzer. The paper motivates the user-specified static policy in
   section 15.2. S12 only replays fixed rules. The paper's quality predictors
   and budget optimization remain outside the simulator.
