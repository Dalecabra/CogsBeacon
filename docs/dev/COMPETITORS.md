# Competitor check (H0)

Checked 2026-12-17 (UTC) for the 12 repositories named in `.harness/tasks/H0.md`.
Method: `gh api repos/OWNER/REPO --jq '{stars:.stargazers_count,license:.license.spdx_id,pushed:.pushed_at,archived:.archived}'` per repository, then one README read per repository with `gh api repos/OWNER/REPO/readme -H 'Accept: application/vnd.github.raw' | head -c 6000`. Every Yes/Partial has its quote and URL in [docs/sources/H0.md](../sources/H0.md). All `archived` values were `false`.

## Update 2026-12-30: one more tool

[`metopq/cost-per-outcome`](https://github.com/metopq/cost-per-outcome) (MIT, Python) was created on
2026-12-20, after the check below. It also reports cost per successful outcome. Its
[README at `b29c794`](https://github.com/metopq/cost-per-outcome/blob/b29c794fd8b5cb45b2a756bced45c36b3f817ed1/README.md)
describes a JSONL ledger that already holds the cost and outcome of each run, and a CI gate set with
`--max-cpo`. The README does not mention a price book, readers for provider logs, a comparison with
the base branch, margin impact or report verification. CogsBeacon prices raw token counts, joins them
to separate eval results and compares the pull request with its base.

## Overlaps

- **Cost per successful outcome**: not found in the READMEs checked on 2026-12-17 (first 6,000 bytes of each). `promptfoo/promptfoo-action` reports pass/fail counts and `braintrustdata/eval-action` reports scores and regressions; neither joins them to cost in the README excerpt read.
- **Measured retry waste**: a measured retry-waste ledger was not found in the READMEs checked on 2026-12-17 (first 6,000 bytes of each). `noah-thing/receipt` prints a retry count (`2 retries` in its example) and its `receipt advice` targets `retries that re-send everything for no new output`, with `the dollar saving where it can be computed`. That is advice, not a measured ledger.
- **Gross-margin points**: a revenue-linked margin output was not found in the READMEs checked on 2026-12-17 (first 6,000 bytes of each).
- **Cache-savings overlap**: `noah-thing/receipt` ranks advice `with the dollar saving where it can be computed` and shows a cache saving (`up to ~$12.15 if it cached` in its guide).

## Legend

- **Yes** = the README (or the linked doc named in docs/sources/H0.md) states that the tool does this.
- **Partial** = the limited form described in the column line below.
- **No** = not stated in the 6,000-byte README excerpt read.
- **Data source**: static code / CI traffic / production logs / billing. Billing data and a billing API were not found in the READMEs checked on 2026-12-17 (first 6,000 bytes of each).
- **Retry or failure waste from production logs**: measured wasted spend from retries or failed calls in request-level logs. Partial = retry counts or advice without a measured ledger.
- **Cost per successful outcome**: pass/fail case counts joined to cost, or cost divided by passing cases.
- **Cache-savings opportunity**: a stated dollar or percent saving from cache use. Partial = cache token/rate display without a saving.
- **Gross-margin or finance output**: revenue-linked margin output. Partial = monthly cost projection, budget, or goal only.
- **Offline with no keys**: analysis needs no provider key and no network. Partial = an offline path with a key-based mode, or local computation with a GitHub auth requirement for posting.
- **Verify/reproducible reports**: emits a report hash or a verification mechanism.
- **Fork-safe comment pattern**: README documents a PR-comment workflow that works for fork-origin PRs without a write token on contributor-controlled code. The word "fork" was not found in the READMEs checked on 2026-12-17 (first 6,000 bytes of each). A `pull_request` workflow that requests `pull-requests: write` does not meet this: GitHub makes the fork token read-only. A `pull_request_target` mention counts as Partial when the README also warns about checkout credentials.

## Matrix

| Tool | Data source | Retry or failure waste from production logs | Cost per successful outcome | Cache-savings opportunity | Gross-margin or finance output | Offline with no keys | Verify/reproducible reports | Fork-safe comment pattern | License | Stars | Last push (UTC) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| [AiGanak/llm-cost-action](https://github.com/AiGanak/llm-cost-action) | Static code | No | No | No | Partial | Yes | No | No | MIT | 1 | 2026-11-11T19:04:32Z |
| [rc397/calcis-action](https://github.com/rc397/calcis-action) | Static code | No | No | No | Partial | No | No | No | MIT | 0 | 2026-04-20T10:01:06Z |
| [Jwrede/tokentoll](https://github.com/Jwrede/tokentoll) | Static code | No | No | No | Partial | Partial | No | No | MIT | 4 | 2026-12-14T05:15:15Z |
| [CHERCED-DEV/costo-llm](https://github.com/CHERCED-DEV/costo-llm) | Static code | No | No | No | Partial | Yes | Yes | No | MIT | 0 | 2026-12-10T20:03:02Z |
| [faraa2m/tokenometer](https://github.com/faraa2m/tokenometer) | Static code | No | No | No | No | Partial | No | No | MIT | 1 | 2026-10-18T10:04:19Z |
| [CipherDriftX/plarix-scan](https://github.com/CipherDriftX/plarix-scan) | CI traffic + production logs | No | No | No | Partial | No | No | No | none detected | 2 | 2026-11-24T15:31:09Z |
| [ollieb89/llm-cost-tracker](https://github.com/ollieb89/llm-cost-tracker) | CI traffic (CI logs) | No | No | No | Partial | Yes | No | No | MIT | 0 | 2026-03-22T19:52:13Z |
| [noah-thing/receipt](https://github.com/noah-thing/receipt) | Production logs (agent session logs + proxy traffic) | Partial | No | Yes | Partial | Yes | No | No | MIT | 4 | 2026-10-28T14:55:49Z |
| [SamuelZ12/prtokens](https://github.com/SamuelZ12/prtokens) | Production logs (local agent transcripts) | No | No | No | No | Partial | No | No | MIT | 3 | 2026-06-15T18:09:42Z |
| [promptfoo/promptfoo-action](https://github.com/promptfoo/promptfoo-action) | CI traffic | No | No | No | No | No | No | Partial | MIT | 89 | 2026-12-17T00:32:36Z |
| [braintrustdata/eval-action](https://github.com/braintrustdata/eval-action) | CI traffic | No | No | No | No | No | No | No | MIT | 22 | 2026-12-14T17:05:13Z |
| [mizcausevic-dev/llm-cost-rollup-action](https://github.com/mizcausevic-dev/llm-cost-rollup-action) | repo 404 — not assessed | — | — | — | — | — | — | — | — | — | — |

## CogsBeacon differs because

- **AiGanak/llm-cost-action**: CogsBeacon differs because it prices recorded token usage and joins it to eval outcomes; this tool prices model IDs found in source code and prompt files.
- **rc397/calcis-action**: CogsBeacon differs because it runs offline on recorded usage and evals; this tool estimates prompt files through the Calcis API.
- **Jwrede/tokentoll**: CogsBeacon differs because it reports measured waste and cost per successful outcome; this tool computes static call-site cost deltas.
- **CHERCED-DEV/costo-llm**: CogsBeacon differs because it adds measured retry/failure waste and cost per successful outcome; this tool compares declared budgets, prompt estimates, and eval costs and emits a hashed report.
- **faraa2m/tokenometer**: CogsBeacon differs because it uses recorded token usage and outcomes to report cost per success, waste, and margin; this tool counts prompt tokens and prices them.
- **CipherDriftX/plarix-scan**: CogsBeacon differs because it adds outcome joins, waste categories, and finance figures to a measured per-call cost ledger.
- **ollieb89/llm-cost-tracker**: CogsBeacon differs because it classifies waste and joins cost to successful outcomes; this tool sums logs or supplied token counts against built-in prices.
- **noah-thing/receipt**: CogsBeacon differs because it computes measured retry waste and cost per successful outcome from records and evals and reports margin impact; this tool prints a branch cost receipt with a retry count and advice.
- **SamuelZ12/prtokens**: CogsBeacon differs because it derives metrics from usage records and eval outcomes, not from local agent transcripts attributed to PR commits.
- **promptfoo/promptfoo-action**: CogsBeacon differs because it is offline, reads usage and eval records, and reports cost per success and waste; this tool runs prompt evals in CI and reports pass/fail counts.
- **braintrustdata/eval-action**: CogsBeacon differs because it computes cost per successful outcome and measured waste offline from recorded usage and evals; this tool runs Braintrust evals and posts scores.
- **mizcausevic-dev/llm-cost-rollup-action**: CogsBeacon differs because the repository returned HTTP 404 on 2026-12-17; no README was available to compare.

## Notes

- `mizcausevic-dev/llm-cost-rollup-action`: `gh api repos/mizcausevic-dev/llm-cost-rollup-action` returned HTTP 404; `gh search repos llm-cost-rollup-action` returned no results; a full account repo listing (`users/mizcausevic-dev/repos`, 833 repos) has no name match. A third-party index page (awesome.ecosyste.ms) describes a repository of that name; it is recorded as UNCONFIRMED in docs/sources/H0.md and is not used for the matrix.
- `CipherDriftX/plarix-scan`: GitHub API `license` is `null`; the README excerpt has no license section. Recorded as `none detected`.
- `promptfoo/promptfoo-action`: among the READMEs checked on 2026-12-17 (first 6,000 bytes of each), the only one that lists `pull_request_target` (as a supported event) and warns about checkout configuration and credentials; a fork-safe comment workflow was not found in those READMEs.
- `CHERCED-DEV/costo-llm`: README is in Spanish; the quotes in docs/sources/H0.md are verbatim Spanish.
- `noah-thing/receipt`: the cache-saving sentence and the retry-waste sentence are in the linked `docs/GUIDE.md`; the README itself says `suggest where tokens were wasted`.
