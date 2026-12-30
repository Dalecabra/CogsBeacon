# Expected numbers for the bundled fixtures (hand-computed)

## Version-only change for 0.2.0

Keep all arithmetic and labels below unchanged. Starting with each 0.1.0 report, remove
`integrity`, set `tool.version` to `0.2.0` and SHA-256 the compact, key-sorted JSON.
For demo head, substitute the new demo base digest before hashing.

| Report | Old digest prefix | Expected SHA-256 |
|---|---|---|
| Basic | `2f9df9274b68` | `d7d2fd73c9edcfb2e94fdf4c29a02bc28323d453131768a6a502bad43b614424` |
| Demo base | `3736f6814362` | `a3e450bf844e481608ca49735031a970318930665feac5d20f0bd0f9df54d161` |
| Demo head | `c877444bcdcd` | `fd9eaa74215c66f25fcda3059a546fec72800e9950ee28542eddb59b4de1790a` |

## Basic fixture

Use this to review the first golden files. If the report disagrees, the report is wrong, not this page.
Fixtures: `tests/fixtures/{usage_basic.jsonl, evals_basic.jsonl, config_basic.toml, pricing_test.json}`.
Rates are fake test rates (acme-large: in 3.00, out 15.00, cache read 0.30, write 5m 3.75 per 1M).

| Quantity | Value | How |
|---|---|---|
| Records / requests | 12 / 12 | |
| Total cost | $0.1044 | rows: 0.003 + 0.006 + 0.001125 + 0.001125 + 0.0135 + 4 x 0.0165 + 0.01365 + 0 (unpriced row excluded) |
| By model | acme/acme-large $0.10215 (97.8%), acme/acme-small $0.00225 (2.2%), globex/globex-free $0 | |
| Unpriced | 1 record: initech/mystery-1, "model not in pricing snapshot" | |
| Window | 2026-01-05 to 2026-01-11 -> 7 days | span 6d 13h 59m, ceil |
| Monthly run rate | $0.4474 (ESTIMATED) | 0.1044 x 30 / 7 |
| Cost per 1k requests | $9.49 | 0.1044 x 1000 / 11 priced requests |
| Effective cost per 1M tokens | $2.48 | 0.1044 x 1e6 / 42,110 priced tokens |
| Cache hit ratio | 19.9% | 8,000 / 40,200 input tokens |
| Reasoning cost share | NOT_AVAILABLE | No priced record has positive reasoning tokens. An omitted counter is indistinguishable from zero. |
| Eval pass rate | 66.7% (2/3) | |
| Cost per successful outcome | $0.012375 (MEASURED, trace_join) | (0.009 + 0.00225 + 0.0135) / 2 |
| Retry duplication | $0.004125, 2 calls, ESTIMATED; measured part $0.003 | key chain k1 (0.003, measured) + hash chain h-same (0.001125, estimated) |
| Failed calls | $0.0135, 1 call, MEASURED | the 4000-token bad_json call |
| Measured waste | $0.0165 = 15.8% of cost | 0.003 + 0.0135 |
| Cache opportunity | $0.01845 to $0.036, 3 calls, ESTIMATED | 15,000 repeat tokens x $3/M = 0.045; x41%, x80%; ceiling 0.0405 |
| Agent loops | $0, ESTIMATED | no trace over 25 calls |
| Output bloat | NOT_AVAILABLE | no feature has 20 calls |
| AI COGS % of revenue | 0.0% (ESTIMATED) | 0.4474 x 100 / 50,000 |
| Gates | max_waste_pct PASS (15.8 <= 50); max_cost_per_success_increase_pct SKIPPED (no baseline) | |
| Verdict / exit code | WARN / 0 | a SKIPPED gate and 1 unpriced record |
| Comment order of waste rows | cache opportunity, failed calls, retried calls, agent loops, then NOT_AVAILABLE rows | sorted by high or cost, NA last |

## S9 — paired repricing and trace coverage

The first two usage rows cost (2,000 × 3 + 200 × 15) / 1,000,000 = 0.009000.
A second passing case without matching usage leaves the denominator at one.
For `acme-large=acme-small`, omit the unpriced row 11 and row 10, whose write
tokens the target cannot price. The paired baseline is 0.104400 − 0.013650 =
0.090750. The target costs (30,000 × 0.25 + 1,700 × 1.25) / 1,000,000 =
0.009625, giving −0.081125 and −89.393939%.

### OTel fixture

Independently decode the OTLP values, order present pairs by system instructions,
input messages and legacy prompt, then encode compact UTF-8 JSON with sorted object
keys. Take the first 32 hex digits of SHA-256. The inputs fit in a single prefix.
Both hashes on each of the three affected records have these values.

| Record | Before | After | Calculation |
|---|---|---|---|
| 5 | `27de0aa6aabe61303b5464429acd3d78` | `99471cd19ffc958a2434ef0f61138890` | 219 bytes of system and messages pairs |
| 6 | `6510c2cd4d32dfcfe549b8d3ad729a1b` | `a400a0a0b2deb561cb2792f0cde59868` | 52 bytes of legacy prompt pair |
| 7 | `ce896dc4ca01230ed4e462ef1aa9bd08` | null | Events only, no input attributes |

## S11 — attribution on the basic fixture

| Feature | Cost | Share % | Priced requests | Measured waste | Measured % | Largest estimate |
|---|---:|---:|---:|---:|---:|---|
| support | 0.079650 | 76.293103 | 5 | 0.000000 | 0.000000 | cache 0.018450–0.036000 |
| extract | 0.013500 | 12.931034 | 1 | 0.013500 | 100.000000 | none |
| chat | 0.009000 | 8.620690 | 2 | 0.003000 | 33.333333 | none |
| search | 0.002250 | 2.155172 | 2 | 0.000000 | 0.000000 | retry 0.001125 |
| (untagged) | 0.000000 | 0.000000 | 1 | 0.000000 | unavailable | none |
| Total | 0.104400 | 100.000000 | 11 | 0.016500 | 15.804598 | |

Chat's first attempt costs 1,000 × 3 / 1,000,000. Extract's failed call costs
(4,000 × 3 + 100 × 15) / 1,000,000. Together they account for all measured
waste. The estimated part of retry is 0.004125 − 0.003000 = 0.001125 in search.
Support's three repeated prefixes cost 15,000 × 3 / 1,000,000 = 0.045000
before applying the 41% and 80% savings bounds. Estimates can overlap.

For a synthetic trend from 0.0510 to 0.0540 the change is
100 × 0.003 / 0.051 = 5.882353%. With four pixels of padding the coordinates
on a 240 × 40 canvas are `4.0,36.0 236.0,4.0`. The demo has no historical inputs.

## S12 — static repricing on the basic fixture

Both policies omit row 11 because it lacks a baseline price. Shares use all 12
request-level calls as the denominator, including unpriced requests.

| Policy | Matched | Changed | Paired baseline | Projection | Delta | Delta % |
|---|---:|---:|---:|---:|---:|---:|
| `--route "feature:support=acme-small"` | 5 (41.666667%) | 5 | 0.090750 | 0.030250 | −0.060500 | −66.666667 |
| `--route "input_tokens<=2000=acme-small"` | 6 (50.000000%) | 4 | 0.104400 | 0.0961875 | −0.0082125 | −7.866379 |

The first policy also excludes the 0.013650 cache-write row. The four remaining
support calls change from 4 × 0.016500 to 4 × 0.001375. For the second policy
two matched calls already use the target. The two chat calls fall from 0.009000
to 0.000750 and row 12 rises from zero to 0.0000375. The projected amount and
delta round independently to 0.096188 and −0.008212 at six decimal places.

## S13 — HTML verification commands

The HTML redesign alone changes no arithmetic or report digest. The basic
fixture uses a non-default config and a custom price book. The demo head
uses its non-default config, a baseline and bundled prices. Neither uses
billing or history.

```text
cogsbeacon verify report.json --usage jsonl=usage_basic.jsonl --evals jsonl=evals_basic.jsonl --config CONFIG_FILE --pricing PRICING_FILE
cogsbeacon verify report.json --usage jsonl=usage-head.jsonl --evals jsonl=evals-head.jsonl --baseline BASELINE_REPORT --config CONFIG_FILE
```

### S13 snapshot refresh

Both demo models retain the same USD rates per million tokens. Opus 4.8 uses 5 input,
25 output, 0.5 cache read and 6.25 default cache write. Opus 5.5 uses 4, 20, 0.2 and 5
respectively. Base and head therefore remain 1.366925 and 1.250925 USD. The basic fixture
uses separate pricing. To predict the new demo digests independently, replace only the pricing
metadata in each previous report, recompute the base digest under §12, and substitute it into
the head baseline before hashing the head. For snapshot `genai-prices-18b6cbfbea4f` the
expected prefixes are `47deb83c9b2c` and `76df7d17242b`.
