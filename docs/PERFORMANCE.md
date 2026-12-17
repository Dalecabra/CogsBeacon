# Performance

## v0.1 budget

| Metric | Budget | Worst of 3 runs (1M records) | Result |
|---|---|---|---|
| Full report wall time | <= 60 s | 4.43 s | PASS |
| Peak RSS | <= 1.5 GB | 1,463,599,104 bytes = 1.464 GB = 1.363 GiB | PASS |

The 1M-record run is the `examples/bench.rs` synthetic workload. Peak RSS is below 1.5 GB in
both decimal and binary units; no profiling or `CORE-CHANGE` was needed.

## Machine and build

- Apple M4, arm64, 10 logical CPUs, 24 GiB RAM (25,769,803,776 bytes)
- macOS 27.3 (build 26C60), Darwin kernel 27.3.0
- rustc 1.100.1 (20ddd0171 2026-11-25), cargo 1.100.1 (3acc79c0c 2026-11-05)
- Release profile from `Cargo.toml` (`lto = "thin"`, `codegen-units = 1`)
- Measured 2026-12-17 on the `/Volumes/T9` volume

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

## Samples

| Run | Generate | Report wall time | Peak RSS |
|---|---|---|---|
| 1 | 1.69 s | 4.43 s | 1,400,799,232 bytes (1,335.9 MiB) |
| 2 | 1.60 s | 4.20 s | 1,462,992,896 bytes (1,395.2 MiB) |
| 3 | 1.47 s | 4.24 s | 1,463,599,104 bytes (1,395.8 MiB) |

Report wall time starts immediately before `/usr/bin/time` is spawned and ends when it exits;
generation is timed separately and is not included. Even adding generation, every run is under
6.2 s. Worst observed peak RSS is 1,463,599,104 bytes, comfortably inside the 1.5 GB budget.
