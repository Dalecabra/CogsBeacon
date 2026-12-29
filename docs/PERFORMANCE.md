# Performance

## Release budget

The budget applies to 1,000,000 records. One GB means 1,000,000,000 bytes.
Run `make bench` on the host. On Linux, run the peak-memory test alone in a fresh
process so another test cannot contribute to its high-water mark.

```sh
cargo test --release --locked --test hardening million_records_stay_within_budget -- --ignored --nocapture
```

Require exit 0, exactly one passing test and `peak_rss_bytes` within the printed budget.
Compare benchmark runs with other benchmark runs and test peaks with other test peaks.

### Historical measurements after F3

| Metric | Budget | Worst of 3 runs after F3 (1M records) | Result |
|---|---|---|---|
| Full report wall time | <= 60 s | 3.98 s | PASS |
| Peak RSS | <= 1.0 GB | 941,539,328 bytes = 0.942 GB = 897.9 MiB | PASS |

The 1M-record run is the `examples/bench.rs` synthetic workload. F3 (CORE-CHANGE F3 in
`.harness/notes/LEAD.md`) brought peak RSS from 1,463,599,104 bytes (1.464 GB) to 941,539,328
bytes (0.942 GB), inside the 1.0 GB target. No golden file, demo report or verify hash changed.

## Machine and build

- Apple M4, arm64, 10 logical CPUs, 24 GiB RAM (25,769,803,776 bytes)
- macOS 27.3 (build 26C60), Darwin kernel 27.3.0
- rustc 1.100.1 (20ddd0171 2026-11-25), cargo 1.100.1 (3acc79c0c 2026-11-05)
- Release profile from `Cargo.toml` (`lto = "thin"`, `codegen-units = 1`)
- Measured 2026-12-17 for the pre-F3 baseline and 2026-12-18 for the F3 runs on `/Volumes/T9`

## Command

```sh
cargo build --release --example bench
./target/release/examples/bench 1000000
# or: cargo run --release --example bench -- 1000000
```

The parent process writes the records to a temp file, then runs the same report entry point
(`cogsbeacon::cli::execute` in a child process) under `/usr/bin/time -l` on macOS. The
`maximum resident set size` line is parsed as bytes; on Linux the bench uses `/usr/bin/time -v`
and multiplies the `Maximum resident set size (kbytes)` value by 1024. The exact child shape is
`/usr/bin/time -l <bench> --report <usage.jsonl> <out> <pricing>` (macOS).
The temp files are removed after each run.

The workload is 1,000,000 synthetic native records: epoch-second `ts` increasing from 1767225600,
provider `acme`, models `acme-large`/`acme-small` (4:1), five cycling `feature_tag` values,
`trace_id` every 6 records, unique `span_id`, varying `input_hash`/`prefix_hash`, cache reads every
7th record, a `5m` cache write every 11th, error/timeout/rate_limited statuses every 23rd record,
and the `batch` tier every 17th record. Records are priced with `tests/fixtures/pricing_test.json`
so every token class goes through pricing and the full report path.

## Samples after F3

| Run | Report wall time | Peak RSS |
|---|---|---|
| 1 | 3.98 s | 897,597,440 bytes (856.0 MiB) |
| 2 | 3.84 s | 940,998,656 bytes (897.4 MiB) |
| 3 | 3.83 s | 941,539,328 bytes (897.9 MiB) |

Report wall time starts immediately before `/usr/bin/time` is spawned and ends when it exits;
generation is timed separately and is not included.

Pre-F3 baseline (2026-12-17, same machine): worst of 3 runs 4.43 s and 1,463,599,104 bytes
(1,395.8 MiB); individual runs were 1,400,799,232, 1,462,992,896 and 1,463,599,104 bytes.

## F3 memory profile (2026-12-18, pre-change)

`sample <bench --report pid> 2 5` on a debug-symbol release build; 289 samples, top 15
top-of-stack lines:

| Count | Symbol |
|---:|---|
| 36 | `_platform_memcmp` |
| 33 | `_xzm_xzone_malloc_tiny` |
| 29 | `read` |
| 20 | `_platform_memmove` |
| 17 | `_dyld_start` |
| 15 | `BTreeMap<String, Value>::insert` (serde_json Value) |
| 14 | `_xzm_free_main` |
| 13 | `BTreeMap<String, Value>::get` |
| 11 | `serde_json::Value::deserialize` (StrRead) |
| 11 | `String::from_iter<Take<Chars>>` |
| 11 | `mach_absolute_time` |
| 9 | `deduplicated_symbol` (malloc) |
| 9 | `DYLD-STUB$$memcmp` |
| 9 | `serde_json::read::SliceRead::skip_to_escape` |
| 8 | `serde_json::de::MapAccess::next_key_seed::has_next_key` |

The profile is dominated by JSON parsing, byte comparison/copy and small allocations. The
memory-by-phase measurement showed the whole-file JSONL text buffer, per-record `String`
allocations and the waste ledger's `Priced` group vectors were the largest contributors.

## F3 changes (output-identical)

- `src/adapters/base.rs`: JSONL is read line by line from a `BufReader`; a large file is never held
  in memory next to the parsed records. Arrays and multi-line single documents keep the old path.
- `src/model.rs` / `src/inputs.rs`: `Record` string fields are `Arc<str>` and are interned per
  loaded usage file; records are shrunk to fit after parsing.
- `src/waste.rs`: ledger groups store `usize` indices instead of 40-byte `Priced` values, use
  shared `Arc<str>` keys and capacity-1 group vectors, and reuse hash-group vectors instead of
  copying them. `ledger` no longer copies all request-level records when none are aggregate.
- `src/analyze.rs`: `price_all` preallocates its ordering vector to the known record count.

Before/after sha256 are identical (checked with `sha256sum` before and after F3):

| File | sha256 |
|---|---|
| `tests/golden/basic/report.json` | `990cebce5b46c4defb575b358e2f1df4284d6ce17092d13c407f1c9dd88641e7` |
| `tests/golden/basic/report.md` | `be1b333b6d16b02854553332d4a99285d6880d0e1738fe7d2357bb17fa652cbd` |
| `examples/demo/base/report.json` | `15c5a9a00b48559417a0791f1c6f432cc4c6feb531ec81d156426d295026c505` |
| `examples/demo/base/report.md` | `da02d7533512be8b5324bc838cc1f4d81f9546dd91047a2c31b7f9b31d108866` |
| `examples/demo/head/report.json` | `5f629d75d0305d6776f248cee8277a954aeeb6d0fa0326e2cd1dd31657e892da` |
| `examples/demo/head/report.md` | `c1e82c4c57867031477f94958e70f58ebfebceff6a9f3a3fe057291b1a693212` |

`cogsbeacon verify examples/demo/head/report.json ...` still prints
`ok   integrity ca2a02935095` and `ok   recomputed report is identical`.
