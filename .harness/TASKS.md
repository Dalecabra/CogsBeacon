# Task board

Status values: TODO, IN PROGRESS (<name>), BLOCKED, DONE. Edit only the Status column of your row.

| ID | Title | Suggested owner | Depends on | Status |
|---|---|---|---|---|
| L0 | First compile: make the core build, pass clippy and tests; create reviewed golden files | lead | - | DONE |
| H0 | Name clearance + competitor check (live) -> docs/NAME_CLEARANCE.md, docs/dev/COMPETITORS.md | mate-1 | L0 | DONE |
| H2a | Adapters: otel, bedrock (+ their sources) | mate-2 | L0 | DONE |
| H2b | Adapters: litellm, langfuse (+ their sources) | mate-3 | L0 | DONE |
| H2c | Adapters: openai_usage, anthropic_usage; eval reader: promptfoo | mate-4 | L0 | DONE |
| H3 | Real pricing snapshot from genai-prices + lock + cross-check | mate-5 | L0 | DONE |
| H4 | GitHub Action, workflows, supply chain, cargo-deny | mate-5 | H3 | DONE |
| H5 | Performance, adversarial and privacy tests | mate-4 | H2a, H2b, H2c | DONE |
| H6 | README, security + licensing docs, demo, sample comment | mate-1 | H0, H3, H4 | DONE |
| H7 | Release gate (lead) | lead | all | DONE |
