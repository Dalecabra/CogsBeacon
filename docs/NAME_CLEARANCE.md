# Name clearance: cogsbeacon / CogsBeacon (H0)

Checked 2026-12-17 (UTC) from the repository working copy. Commands are recorded as run; outputs are quoted.

## Results

| Check | Exact command | Result (2026-12-17 UTC) |
|---|---|---|
| crates.io search | `cargo search cogsbeacon --limit 5` | exit 0, 0 bytes on stdout and 0 bytes on stderr (no crate). Control: `cargo search serde --limit 1` returned `serde = "1.0.230"`. |
| crates.io crate | `cargo info cogsbeacon` | exit 101: error: could not find \`cogsbeacon\` in registry \`https://github.com/rust-lang/crates.io-index\` |
| GitHub repo search | `gh search repos cogsbeacon` | 1 result: `Dalecabra/CogsBeacon`, description `Offline Rust CLI and GitHub Action: cost per correct answer, measured LLM waste and gross-margin impact on every pull request. Not a billing API`, `public`, `2026-12-17T15:35:40Z` |
| GitHub repo API | `gh api repos/dalecabra/cogsbeacon` | HTTP 200 (not the expected 404): `full_name: Dalecabra/CogsBeacon`, `private: false`, `created_at: 2026-12-17T15:35:38Z`, `pushed_at: 2026-12-17T15:35:40Z`, `stargazers_count: 0`, `license: null`, `archived: false`, `fork: false`, `default_branch: main` |
| GitHub org API | `gh api orgs/dalecabra` | HTTP 200: `login: Dalecabra`, `type: Organization`, `created_at: 2026-12-16T21:01:22Z`, `public_repos: 1` |
| npm | `npm view cogsbeacon` | exit 1: `npm error code E404`, `404 Not Found - GET https://registry.npmjs.org/cogsbeacon - Not found` |
| PyPI | `curl -s -o /dev/null -w '%{http_code}' https://pypi.org/pypi/cogsbeacon/json` | `404` |
| Web search | queries `"CogsBeacon" software` and `"COGS Beacon" software` | No software product named CogsBeacon or COGS Beacon. Results were Beacon CPG (freight cost), Calculator Beacon, the Beacon memory app, orkes.io workflow docs, and the CogBeacon dataset. |

## Clash finding

- `gh api repos/dalecabra/cogsbeacon` returned **HTTP 200**, not the expected 404. The repository exists, is public, has 0 stars and no license, and was created 2026-12-17T15:35:38Z. It belongs to the `Dalecabra` organization (created 2026-12-16T21:01:22Z, 1 public repo) and its description is the CogsBeacon product description. This is the project's own org/repo, so this is not recorded as a third-party clash. Lead: confirm the repository is intentionally public now.
- No crates.io crate, npm package, or PyPI package named `cogsbeacon`.
- No web result for a software product named CogsBeacon or COGS Beacon.

## Similar names found

| Name | What it is | Occurrences (checked 2026-12-17) |
|---|---|---|
| `CogBeacon` | Academic multi-modal dataset and data-collection software for cognitive fatigue (2019) | `MikeMpapa/CogBeacon-MultiModal_Dataset_for_Cognitive_Fatigue` (public, pushed 2026-07-28T16:07:44Z); `MikeMpapa/CogBeacon-WCST_interface` (public, pushed 2020-03-15T19:45:56Z); paper "CogBeacon: A Multi-Modal Dataset and Data-Collection Platform for Modeling Cognitive Fatigue" |
| `COGS Beacon` | No match found | web search |
| `cogsbeacon` on npm | 404 | `npm view cogsbeacon` |

## Command notes

- `gh auth status` reported the default `kakashi3lite` token invalid; the `gh api` calls above ran unauthenticated. After the checks, further unauthenticated `gh api` calls returned HTTP 403 `API rate limit exceeded`; results above are from the calls that returned.
- `cargo search`, `cargo info`, `gh search`, `npm view`, and `curl` were run in parallel. The `gh api repos/dalecabra/cogsbeacon` call was first run at 16:00:45Z and returned the 200 result recorded above.

This is not a trademark search or legal advice; the owner should run a USPTO/CIPO trademark search before wide promotion.
