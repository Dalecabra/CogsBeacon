<!-- cogsbeacon:v1 -->
### cogsbeacon · WARN

| Metric | Base | This PR | Change | Evidence |
|---|---|---|---|---|
| Cost per successful outcome | — | $0.0124 | — | Measured |
| Projected monthly AI COGS | | | — | Not available — Pass --baseline &lt;base report.json&gt; to compare with the base branch. |
| Gross-margin impact | | | — | Not available — Needs --baseline and finance.monthly\_revenue\_usd. |

**Waste ledger** (measured waste and estimated opportunities are never added together)

| Finding | In window | Per month | Calls | Evidence | Fix |
|---|---|---|---|---|---|
| Repeated prompt prefixes with no cache hits | $0.0184–$0.0360 | $0.0791–$0.1543 | 3 | Estimated | Put the stable system prompt and tools first and enable prompt caching for this model. |
| Failed calls (billed tokens) | $0.0135 | $0.0579 | 1 | Measured | Validate inputs before calling, set max\_tokens, and fix the top error\_type. |
| Retried or duplicated calls | $0.0041 | $0.0177 | 2 | Estimated | Add idempotency keys, cap retries with backoff, and stop retrying non-retryable errors. |
| Agent runs longer than the step limit | $0.0000 | $0.0000 | 0 | Estimated | Add a step budget and a stop condition to the agent loop. |
| Outputs far above the norm for their feature | — | — | — | Not available | Needs feature\_tag on at least 20 calls per feature and model. |

Measured waste: $0.0165 (15.8% of cost).

<details><summary>Breakdown, assumptions and inputs</summary>

| Summary | Value | Evidence |
|---|---|---|
| Total cost (window) | $0.1044 | Measured |
| Monthly run rate | $0.4474 | Estimated |
| Cost per 1k requests | $9.49 | Measured |
| Effective cost per 1M tokens | $2.48 | Measured |
| Cache hit ratio | 19.9% | Measured |
| Reasoning cost share | — | Not available — No priced record reports positive reasoning tokens. Zero and an omitted count cannot be distinguished. |
| Requests | 12 | Measured |
| Eval pass rate | 66.7% (2/3) | Measured |
| Gap vs billed cost | — | Not available — Pass --billing (provider cost export) to reconcile against your bill. |
| AI COGS as % of revenue | 0.0% | Estimated |

| Model | Tier | Cost | Share | Requests |
|---|---|---|---|---|
| acme/acme-large | default | $0.1022 | 97.8% | 8 |
| acme/acme-small | default | $0.0022 | 2.2% | 2 |
| globex/globex-free | default | $0.0000 | 0.0% | 1 |

**Unpriced:** 1 record(s) excluded from cost.

- initech/mystery-1 (default): model not in pricing snapshot, 1 record(s)

**Assumptions**

- Repeated prompt prefixes with no cache hits: Savings of 41-80% of the input cost of repeat calls (arXiv 2601.06007), capped at the price-book cache-read discount.
- Failed calls (billed tokens): Token cost of calls whose status is error, timeout or rate\_limited.
- Retried or duplicated calls: Calls with identical input\_hash in the same trace within 120s after a failure are treated as retries.
- Agent runs longer than the step limit: Calls after step 25 in a trace (analysis.max\_spans\_per\_trace).
- Outputs far above the norm for their feature: Needs feature\_tag on at least 20 calls per feature and model.

| Gate | Limit | Actual | Result |
|---|---|---|---|
| max\_cost\_per\_success\_increase\_pct | 10 | — | SKIPPED |
| max\_waste\_pct | 50 | 15.804598 | PASS |

</details>

<details><summary>By feature</summary>

| Feature | Cost | Share | Requests | Measured waste | Waste % | Largest estimate |
|---|---:|---:|---:|---:|---:|---|
| support | $0.0796 | 76.3% | 5 | $0.0000 | 0.0% | Cache $0.0184–$0.0360 |
| extract | $0.0135 | 12.9% | 1 | $0.0135 | 100.0% | — |
| chat | $0.0090 | 8.6% | 2 | $0.0030 | 33.3% | — |
| search | $0.0022 | 2.2% | 2 | $0.0000 | 0.0% | Retry $0.0011 |
| (untagged) | $0.0000 | 0.0% | 1 | $0.0000 | — | — |

</details>

<sub>cogsbeacon 0.2.0 · prices test-fixture-0001 (2026-01-01) · report 049267852dc6 · recompute with <code>cogsbeacon verify report.json</code> and the same inputs · no data left your runner</sub>
<sub>a styled report.html is also written to this run's output directory / CI artifact</sub>
