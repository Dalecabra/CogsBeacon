# Contributing

Contributions are licensed under Apache-2.0 (see [LICENSE](LICENSE)). By contributing you agree
to the Developer Certificate of Origin (DCO) and you sign off each commit.

## Before you write code

Open an issue first for anything bigger than a small fix. CogsBeacon has one owner. Before we merge
code from someone new, we ask them to sign a contributor agreement. You keep the copyright in your
work, and the owner may license it under other terms as well as Apache-2.0. We send the agreement
when your pull request is ready to merge. Bug reports, questions and test cases need no agreement.

## Developer Certificate of Origin

Add a `Signed-off-by:` line to every commit with `git commit -s`:

```bash
git commit -s -m "H2b: add litellm adapter"
```

The sign-off must match the commit author and certifies the
[Developer Certificate of Origin 1.1](https://developercertificate.org/). Check the last commit
with `git log -1 --format=%B`. Do not sign off on behalf of another person.

## Run the checks

Rust 1.85 or newer (edition 2024; `rust-version` in [Cargo.toml](Cargo.toml)).

```bash
make check
```

This runs, in order: `cargo fmt --all -- --check`, `cargo clippy --all-targets --locked -q -- -D
warnings`, `cargo test --locked -q`, `cargo deny check` when `cargo-deny` and `deny.toml` are
present, the adapter line budget (220 non-blank, non-comment lines per adapter/reader file), the
safety scans (no `std::net`, `reqwest`, `ureq`, `hyper`, `TcpStream`, `SystemTime`,
`Instant::now`, or `rand::` in `src/`; no `VERIFY`; no placeholder pricing with `RELEASE=1`), and
the action pin checks (no `pull_request_target`; third-party actions pinned to 40-character
commit SHAs).

Useful single commands:

```bash
cargo test --locked -q
cargo run -q --example dump_records -- ADAPTER FILE
```

## Adapter and fixture rules

- Adapters live in `src/adapters/<name>.rs` and eval readers in `src/evals/<name>.rs`, registered
  in their respective `mod.rs`. `cogsbeacon adapters` lists the registered formats.
- Keep an adapter or reader file at or below 220 non-blank, non-comment lines.
- `sniff` reads at most the first 4,096 characters, is cheap, and must not claim another
  adapter's fixture. The contract tests check every pair.
- Parsing is data-only: no network, no clock, no randomness, no floats for money (use
  `rust_decimal`), no `unwrap()`/`expect()`/indexing on input-derived data; return `Error`.
- Invalid input uses `Error::adapter(source, line, message)` with the line number. Negative or
  non-integer token counts are errors. Unknown statuses map to `unknown`, never `ok`. Use
  `parse_ts` for UTC microseconds and `uncached_from_inclusive` when a source's input count
  includes cache reads and writes.
- Never store, log, or put prompt or response text in errors or reports. Hash it in memory with
  `text_hashes`, or ignore it. Every adapter fixture puts `CB-SECRET-MARKER` in a text field.
- Add fixtures under `tests/fixtures/adapters/<name>/` with an `expected.jsonl`. Compute every
  value by hand from the fixture; `cargo run -q --example dump_records -- ADAPTER FILE` only
  drafts it. Never edit a frozen test, golden file, or expected value to make code pass.
- Every field name, unit, price, or API shape an adapter depends on comes from an official
  source fetched in the same task and recorded in `docs/sources/<task>.md` with URL, date and a
  short quote. If it cannot be confirmed, write `UNCONFIRMED`, do not depend on it, and list it
  in the task note.
- Eval readers yield `EvalCase { case_id, passed, trace_id?, cost? }`. Repeated case ids are
  separate cases.
- Add a runtime dependency only when the task card names it; run `cargo deny check` after any
  dependency change and refresh the crates section of
  [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

## Pull requests

- Keep one change per pull request and prefix commits with the task id, for example
  `H2b: add litellm adapter`.
- Add a [CHANGELOG.md](CHANGELOG.md) line for user-visible changes, update the affected docs and
  sources, and keep `examples/demo/`, `docs/sample-comment.md`, and `site/demo.html` in sync when
  report rendering changes.
- Report suspected vulnerabilities through [SECURITY.md](SECURITY.md), not in a public issue.
- New `.rs` files start with `// SPDX-License-Identifier: Apache-2.0`.
