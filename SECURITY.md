# Security policy

## Reporting a vulnerability

Use GitHub private vulnerability reporting:

<https://github.com/dalecabra/cogsbeacon/security/advisories/new>

Do not open a public issue for a suspected vulnerability. Include the affected version, the input
or workflow that reproduces it, and the expected and observed result. Do not include prompt text,
response text, API keys, or other secrets in the report.

The maintainers will use the private advisory to confirm the report, agree on a fix, and publish
an advisory.

## Supported versions

| Version | Supported |
|---|---|
| 0.2.x | Yes |
| earlier | No |

Security fixes land on `main` and in the latest 0.2.x release. They are free and public. Paying for
Dalecabra's services does not get anyone a fix sooner.

## What CogsBeacon never does

- Makes network calls from `src/`. The library and CLI open no sockets and use no provider API
  or API key. Network access is used only by the GitHub Action's comment step and by repository
  workflows for GitHub APIs and artifacts.
- Reads or asks for model-provider credentials.
- Stores, logs or returns prompt or response text. `input_text` is hashed in memory and dropped;
  reports and error messages carry hashes, counts, and labels.
- Sends telemetry.
- Uses `pull_request_target`. The producer workflow runs on `pull_request` with
  `contents: read`; the comment workflow runs on `workflow_run`, never checks out pull request
  code, and parses only a validated artifact.
- Executes code from input files. Adapters parse data only.
- Infers retries or failed calls from aggregate billing data. Aggregate records never enter the
  waste ledger.
- Uses floating action tags. Every third-party `uses:` in this repository is pinned to a
  40-character commit SHA with a version comment, and `scripts/check.sh` rejects a pin violation.

See [THREAT_MODEL.md](THREAT_MODEL.md) for assets, trust boundaries, and residual risks.
