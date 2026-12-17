# Release checklist v0.1.0

Fill the Evidence column with the command and its one-line result. Unmet lines go under Open.

| # | Requirement | Evidence |
|---|---|---|
| 1 | `make check` green on macOS (owner machine) | |
| 2 | CI matrix green: ubuntu/macos/windows x stable and MSRV | |
| 3 | Golden report matches docs/EXPECTED_NUMBERS.md; any change explained in CHANGELOG | |
| 4 | Determinism: two runs, identical sha256 (all fixtures + demo) | |
| 5 | `verify` passes on demo; editing one input byte makes it fail | |
| 6 | Contract tests pass for every built adapter (list them) | |
| 7 | Every field read by an adapter has an S-row; UNCONFIRMED list attached | |
| 8 | Pricing snapshot: lock file, deterministic importer, 8 spot checks vs provider pages; bundled snapshot is not the placeholder | |
| 9 | Billing-only input shows NOT_AVAILABLE for retry and failed-call waste | |
| 10 | Privacy: CB-SECRET-MARKER absent from all outputs | |
| 11 | Markdown injection escaped; comment <= 60,000 chars | |
| 12 | 1M records within budget (time, RSS) | |
| 13 | No network or clock imports in src/ (`scripts/check.sh` safety) | |
| 14 | zizmor + actionlint clean; all actions SHA-pinned; no pull_request_target; `cargo deny check` clean | |
| 15 | E2E in a scratch repo: comment posted; second push updates the same comment; fork PR posts safely | |
| 16 | Quickstart timed <= 3 min from a clean dir | |
| 17 | COMPETITORS.md current; README claims match it | |
| 18 | Name clearance recorded; owner trademark search noted as owner action | |
| 19 | LICENSE verbatim; NOTICE, THIRD_PARTY_LICENSES, SPDX headers, DCO docs present | |
| 20 | Owner settings documented (immutable releases, release environment, crates.io trusted publisher, branch protection) | |

## Open

## UNCONFIRMED
