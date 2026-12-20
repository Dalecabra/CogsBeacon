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
| X1 | E2E consolidation via owner's fork (`.github/workflows/e2e.yml`, `docs/E2E_TESTING.md`) | mate-1 | H7, F6 | DONE |
| X2 | Release binaries / dist scripts (`scripts/install.sh`, `scripts/rehearse_release.sh`) | mate-2 | F6 | DONE |
| X3 | SDK logging wrappers (Python + Node.js, offline, zero text stored) | mate-3 | L0 | DONE |
| X4 | Promptfoo recipe (`examples/promptfoo/`, `examples/workflows/cogsbeacon-promptfoo.yml`) | mate-4 | H2c, H4 | DONE |
| X5 | Auto baseline workflows & docs (`examples/workflows/cogsbeacon-*baseline.yml`, `docs/AUTO_BASELINE.md`) | mate-5 | H4 | DONE |
| Y1 | `cogsbeacon doctor` (SPEC-CHANGE Y1) | lead | X1–X5 | TODO |
| Y2 | What-if repricing (`cogsbeacon what-if`, SPEC-CHANGE Y2) | lead | Y1 | TODO |
| Y3 | FOCUS export (`cogsbeacon focus`, SPEC-CHANGE Y3) | lead | Y2 | TODO |
| Y4 | Shareable summary (`src/share.rs`, `cogsbeacon share`, SPEC-CHANGE Y4) | lead | Y3 | TODO |
