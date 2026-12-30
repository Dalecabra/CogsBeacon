<!-- cogsbeacon:v1 -->
### cogsbeacon · FAIL

| Metric | Base | This PR | Change | Evidence |
|---|---|---|---|---|
| Cost per successful outcome | $0.0510 | $0.0540 | +5.9% | Measured |
| Projected monthly AI COGS | | | +$600.00/mo | Estimated |
| Gross-margin impact | | | -0.24 pts | Estimated |

**Waste ledger** (measured waste and estimated opportunities are never added together)

| Finding | In window | Per month | Calls | Evidence | Fix |
|---|---|---|---|---|---|
| Repeated prompt prefixes with no cache hits | $0.0735–$0.1434 | $0.3149–$0.6144 | 28 | Estimated | Put the stable system prompt and tools first and enable prompt caching for this model. |
| Outputs far above the norm for their feature | $0.0244 | $0.1046 | 1 | Estimated | Set max\_tokens per feature and ask for structured, shorter outputs. |
| Retried or duplicated calls | $0.0136 | $0.0585 | 3 | Measured | Add idempotency keys, cap retries with backoff, and stop retrying non-retryable errors. |
| Failed calls (billed tokens) | $0.0124 | $0.0531 | 2 | Measured | Validate inputs before calling, set max\_tokens, and fix the top error\_type. |
| Agent runs longer than the step limit | $0.0000 | $0.0000 | 0 | Estimated | Add a step budget and a stop condition to the agent loop. |

Measured waste: $0.0260 (2.1% of cost).

<details><summary>Breakdown, assumptions and inputs</summary>

| Summary | Value | Evidence |
|---|---|---|
| Total cost (window) | $1.25 | Measured |
| Monthly run rate | $5.36 | Estimated |
| Cost per 1k requests | $13.60 | Measured |
| Effective cost per 1M tokens | $5.39 | Measured |
| Cache hit ratio | 19.1% | Measured |
| Reasoning cost share | — | Not available — No priced record reports positive reasoning tokens. Zero and an omitted count cannot be distinguished. |
| Requests | 92 | Measured |
| Eval pass rate | 66.7% (8/12) | Measured |
| Gap vs billed cost | — | Not available — Pass --billing (provider cost export) to reconcile against your bill. |
| AI COGS as % of revenue | 0.0% | Estimated |

| Model | Tier | Cost | Share | Requests |
|---|---|---|---|---|
| anthropic/claude-opus-5-5 | default | $0.9912 | 79.2% | 63 |
| anthropic/claude-opus-4-8 | default | $0.2597 | 20.8% | 29 |

**Assumptions**

- Repeated prompt prefixes with no cache hits: Savings of 41-80% of the input cost of repeat calls (arXiv 2601.06007), capped at the price-book cache-read discount.
- Outputs far above the norm for their feature: Output tokens above the 95th percentile for the same feature and model.
- Retried or duplicated calls: Attempts linked by idempotency\_key or attempt&gt;1.
- Failed calls (billed tokens): Token cost of calls whose status is error, timeout or rate\_limited.
- Agent runs longer than the step limit: Calls after step 25 in a trace (analysis.max\_spans\_per\_trace).

| Gate | Limit | Actual | Result |
|---|---|---|---|
| max\_delta\_monthly\_usd | 500 | 600 | FAIL |
| max\_cost\_per\_success\_increase\_pct | 10 | 5.882353 | PASS |
| max\_waste\_pct | 5 | 2.082459 | PASS |

</details>

<details><summary>By feature</summary>

| Feature | Cost | Share | Requests | Measured waste | Waste % | Largest estimate |
|---|---:|---:|---:|---:|---:|---|
| triage | $0.6840 | 54.7% | 34 | $0.0120 | 1.8% | — |
| summary | $0.3072 | 24.6% | 29 | $0.0128 | 4.2% | Cache $0.0735–$0.1434 |
| chat | $0.2597 | 20.8% | 29 | $0.0012 | 0.5% | — |

</details>

<sub>cogsbeacon 0.2.0 · prices genai-prices-18b6cbfbea4f (2026-12-29) · report 76df7d17242b · recompute with <code>cogsbeacon verify report.json</code> and the same inputs · no data left your runner</sub>
<sub>a styled report.html is also written to this run's output directory / CI artifact</sub>
