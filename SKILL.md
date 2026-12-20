---
name: cogsbeacon
description: Run offline LLM cost-per-successful-outcome, measured waste ledger, and gross-margin impact reports on usage logs and eval results using the CogsBeacon CLI. Use when the user asks to measure AI COGS, check LLM retry/failure/cache waste, verify a CogsBeacon report, or wire CogsBeacon into CI.
---

# CogsBeacon

Offline Rust CLI and GitHub Action that computes cost per successful outcome, measured LLM waste,
and gross-margin impact from local usage logs and eval results — with zero API keys, zero network
calls, and zero prompt/response text stored.

## Primary workflow (3 minutes)

1. Run a report on usage logs and eval results:

```bash
cogsbeacon report --usage <USAGE_FILE> --evals <EVALS_FILE>
```

2. Read the three headline numbers in `.cogsbeacon/report.md` (or open `.cogsbeacon/report.html` locally):
   - **Cost per successful outcome** (`MEASURED` when trace-joined)
   - **Projected monthly AI COGS** (`ESTIMATED`, requires `--baseline`)
   - **Gross-margin impact** (`ESTIMATED`, requires `--baseline` and `finance.monthly_revenue_usd`)
3. Read the top fix in the **Waste ledger** (measured waste and estimated opportunities are never summed).

## Verification

Recompute any `report.json` from the same inputs to prove it is byte-identical:

```bash
cogsbeacon verify .cogsbeacon/report.json --usage <USAGE_FILE> --evals <EVALS_FILE>
```

## Advanced commands

- `cogsbeacon doctor` — offline preflight check on config, pricing snapshot freshness, and input detection
- `cogsbeacon what-if --usage <FILE> --map <FROM>=<TO>` — offline model-swap repricing (`ESTIMATED`)
- `cogsbeacon focus --usage <FILE> --out focus.csv` — FinOps FOCUS v1.2 CSV export
- `cogsbeacon share <REPORT_JSON>` — compact, zero-text shareable summary (Markdown, text, or JSON)
- `cogsbeacon adapters` / `cogsbeacon pricing info` / `cogsbeacon pricing show <MODEL>`

## Safety rules

- Never pass or commit prompt/response text to reports; CogsBeacon hashes or drops text in memory.
- Never use `pull_request_target` in CI workflows; use the fork-safe `pull_request` + `workflow_run` pair in `examples/workflows/`.
