# Reviewing CogsBeacon for your company

Answers to what security, legal and finance reviewers usually ask, with the file that backs each one.

| Question | Answer | Check it |
|:--|:--|:--|
| Can we use it commercially? | Yes. It is Apache-2.0, with no fee, seat count or usage limit. Keep `LICENSE` and `NOTICE` if you redistribute it. | [License](../LICENSE), [notice](../NOTICE) |
| Does our data leave our systems? | The CLI opens no network connection and sends no telemetry. The GitHub Action uses the network to fetch or build the tool, move its report artifact and post the comment. | [Security policy](../SECURITY.md), [Action](../action.yml) |
| Does it need provider keys? | No. It reads log, billing and eval files you already have. | [Specification](SPEC.md) |
| Does it keep prompts or responses? | No. Text is hashed in memory or ignored. Reports hold model names, feature tags, trace IDs, hashes and costs. | [Threat model](../THREAT_MODEL.md) |
| Who can read a pull request comment? | Everyone who can read the pull request. It shows costs, model names and feature tags, so keep tags generic. | [Sample comment](sample-comment.md) |
| Can we check a number ourselves? | Yes. `cogsbeacon verify` rebuilds a report from the same inputs and compares the digest. A match proves the report follows from its inputs. It doesn't prove the inputs are complete. | [Verification](SPEC.md) |
| How do we verify a download? | Published release archives have a SHA-256 file and a GitHub build attestation. The installer checks them. | [Installer](../scripts/install.sh), [release workflow](https://github.com/Dalecabra/CogsBeacon/blob/main/.github/workflows/release.yml) |
| What does it depend on? | Rust crates locked in `Cargo.lock`. The ones that ship in the tool are listed with their licenses. CI runs `cargo deny` on every pull request. Bundled prices come from pydantic/genai-prices under MIT. | [Third-party licenses](../THIRD_PARTY_LICENSES.md) |
| Who is behind it? | Swanand Tanavade, a sole proprietor in Mumbai, trading as Dalecabra. There is one maintainer. | [Maintainers](../MAINTAINERS.md) |
| What if maintenance stops? | Your copy keeps working. There is no hosted service, license key or expiry date. You can pass your own price file with `--pricing`, and the license lets you fork it under another name. | [License](../LICENSE), [name policy](../TRADEMARKS.md) |

## What it can't tell you

- **Your exact invoice.** Prices come from a dated public snapshot. Pass `--billing` to compare a
  report with a provider export.
- **Next month's bill.** Monthly and margin figures are estimates from the volume and revenue you
  enter.
- **Much from a few test cases.** With a small eval set, one or two answers swing the result. The demo
  has 12 cases so that you can check it by hand. Add cases before you let a gate block a merge.
- **The newest FOCUS fields.** The FOCUS export follows version 1.2.

## Try it without risk

1. Run `cogsbeacon doctor` on a week of logs and your latest eval results. It checks the files before
   you rely on them.
2. Run `cogsbeacon report` on the same files. Add `--billing` if you have a provider export.
3. Add the Action with `fail-on-gate: "false"`, so that it comments without blocking anyone.
4. Turn on the gates once the numbers match what you expect.

## Paid help

CogsBeacon is complete without a contract. Dalecabra sells time: fixed-price audits, implementation
and part-time engineering. See the [services and prices](https://dalecabra.com/services/) and the
[security and contracting packet](https://dalecabra.com/security/).

Security fixes are free and public. Paying for services doesn't get anyone a fix sooner.
