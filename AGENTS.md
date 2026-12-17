# AGENTS.md: rules for every agent in this repo (stable; do not edit during a run)

CogsBeacon is an offline Rust CLI + GitHub Action that reports cost per successful outcome, measured
waste and gross-margin impact on pull requests. Repo: github.com/dalecabra/cogsbeacon (maintainer:
@kakashi3lite). The core engine is written and reviewed; your job is the work in your task card.
Rust stable (edition 2024, MSRV in Cargo.toml), Apache-2.0.

## 1. Read order (identical for every teammate, so the shared prompt prefix stays cacheable)

1. `AGENTS.md` (this file)  2. `docs/SPEC.md`  3. your card `.harness/tasks/<ID>.md`
4. only the files your card lists under **Read**. Adapter authors read `docs/API.md` and
   `docs/ADAPTER_GUIDE.md`, never the core modules.

Do not re-read files you already read this session. Never paste whole files into notes.

## 2. Ownership

* **Frozen core (do not edit):** `src/{lib,main,error,timeutil,jsonutil,model,config,pricing,inputs,analyze,
  waste,compare,gates,render,verify,cli}.rs`, `src/adapters/{mod,base,jsonl}.rs`, `src/evals/{mod,base,jsonl}.rs`,
  `tests/{common/,pricing.rs,waste.rs,report.rs,adapter_jsonl.rs}`, `tests/fixtures/{pricing_test.json,usage_basic.jsonl,
  evals_basic.jsonl,config_basic.toml,adapters/jsonl/}`, `tests/golden/`, `docs/{SPEC,API,EXPECTED_NUMBERS}.md`,
  `AGENTS.md`, `.harness/tasks/`, `scripts/check.sh`, `Makefile`, `Cargo.toml` (cards may add the dependencies they name).
* Core blocked you (bug, missing helper, speed)? Write `CORE-CHANGE <ID>:` in `.harness/notes/LEAD.md` with the
  failing command, the 1-3 line fix and why. Only the lead applies core changes, and only with all tests green.
* Write only the paths in your card's **Write** list. Registries already list every planned adapter and eval
  reader as a stub; you replace your own stub file and never edit a `mod.rs`.

## 3. Non-negotiable rules

1. **Never guess an external fact.** Field names, units, prices, API shapes and benchmark numbers come from an
   official source you fetched this session and recorded in `docs/sources/<ID>.md` (URL, date, quoted names).
   Not confirmable -> write `UNCONFIRMED`, do not depend on it, list it in your note.
2. **No network in `src/`.** No `std::net`, `reqwest`, `ureq`, `hyper`, sockets. Network is allowed only in the
   Action's comment step and in `examples/` tools that build data.
3. **No text kept.** Prompt and response text is hashed with `text_hashes` or ignored; never stored, logged or put
   in error messages. Every adapter fixture contains `CB-SECRET-MARKER` in a text field.
4. **Tests define done.** Never edit a frozen test, golden file or expected value to make code pass.
   `expected.jsonl` is computed by hand from the fixture, not copied from your adapter's output.
5. **Determinism.** No clock, randomness, `HashMap` iteration order, or floats for money. Money is `rust_decimal`.
6. **No panics on input.** No `unwrap()`/`expect()`/indexing on input-derived data in `src/`; return `Error`.
7. **Security.** Pin every third-party action to a full 40-char SHA with a `# vX.Y.Z` comment. Never use
   `pull_request_target`. Pass untrusted values to shell steps only through `env:`.
8. **Dependencies are a liability.** Runtime deps today: serde_json, rust_decimal, sha2, toml, clap. Add one only
   if your card names it. Run `cargo deny check` (see H4) after any dependency change.

## 4. Commands (quiet by default; read only failures)

```
make check                         # fmt, clippy -D warnings, tests, budgets, safety scans, pins; one line each
cargo test --locked -q             # tests only
cargo check -q --message-format short 2>&1 | head -40     # compile loop: fix the FIRST error, rerun
cargo run -q --example dump_records -- ADAPTER FILE        # draft expected.jsonl; verify every value by hand
```

Use `rg -n PATTERN path` and `sed -n 'A,Bp' file` to look at parts of files. Never `cat` a file over 200 lines.
When a command fails, read the first failure only, fix it, rerun.

## 5. Task board protocol

* Board: `.harness/TASKS.md`. Claim a task by changing its status to `IN PROGRESS (<your name>)`. Start only when
  every dependency is `DONE`.
* Done = every **Accept** line in your card passes and `make check` is green. Then set `DONE` and write
  `.harness/notes/<ID>.md` (10 lines max: what shipped, what is UNCONFIRMED, anything the lead must decide).
* Same failure 3 times -> `BLOCKED`, explain in 3 lines in your note, take the next free task.

## 6. Git

Work on `main` in the shared folder. Small commits with the task id: `H2b: add litellm adapter`. Commit only your own
paths (`git add <paths>`, never `git add -A`). Add `Signed-off-by` (`git commit -s`). No force-push, no rewriting
others' commits, **no `git push`, no publishing** (crates.io, Marketplace, releases, tags): the lead stops for the owner.

## 7. Cost and speed

Batch independent reads and web lookups into parallel tool calls. Prefer official docs over blogs. Long runs are cheaper
off-peak; the lead checks the current peak window on DeepSeek's pricing page before spawning.
