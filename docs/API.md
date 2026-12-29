# API for adapter and reader authors

Read this instead of the core source. Import only from `crate::model`, `crate::error` and
`crate::adapters::base` (adapters) or `crate::evals::base` (eval readers).

## Types

```rust
// crate::model
use std::sync::Arc;
pub struct Record {            // build with Record::new(ts_micros, model) then set fields
    pub ts: i64,               // UTC microseconds since epoch
    pub provider: Arc<str>,      // lower-case, "" if unknown
    pub model: Arc<str>,
    pub uncached_input_tokens: u64, pub cache_read_tokens: u64,
    pub cache_write_tokens: Vec<(String, u64)>,   // sorted (ttl, tokens), no zeros; use cache_writes()
    pub output_tokens: u64, pub reasoning_tokens: u64,   // reasoning is INSIDE output
    pub service_tier: Arc<str>,  // "default" unless the source says otherwise
    pub status: Status,        // Ok | Error | Timeout | RateLimited | Unknown
    pub request_count: u64,    // 1 per call; the bucket count for aggregates
    pub aggregate: bool,
    pub trace_id: Option<Arc<str>>, pub span_id: Option<Arc<str>>, pub attempt: Option<u64>,
    pub idempotency_key: Option<Arc<str>>, pub input_hash: Option<Arc<str>>, pub prefix_hash: Option<Arc<str>>,
    pub error_type: Option<Arc<str>>, pub latency_ms: Option<u64>,
    pub feature_tag: Option<Arc<str>>, pub region: Option<Arc<str>>,
    pub provider_reported_cost: Option<Decimal>,   // cross-check only
    pub source: Arc<str>,        // adapter name
    pub line: usize,           // 1-based record position in the file
}
pub struct EvalCase { pub case_id: String, pub passed: bool, pub trace_id: Option<String>, pub cost: Option<Decimal>, pub source: String }
// crate::error
pub enum Error { Input, Adapter{source,line,message}, Pricing, Config, Lookup }   // Error::adapter(src, line, msg)
pub type Result<T> = std::result::Result<T, Error>;
```

## Adapter trait (`crate::adapters::base::Adapter`)

```rust
pub struct LitellmAdapter;
pub static ADAPTER: LitellmAdapter = LitellmAdapter;
impl Adapter for LitellmAdapter {
    fn name(&self) -> &'static str { "litellm" }          // registry key and Record.source
    fn request_level(&self) -> bool { true }              // false for aggregate billing exports
    fn description(&self) -> &'static str { "LiteLLM proxy SpendLogs export (CSV or JSON)" }
    // `built()` defaults to true; delete the `built` override from the stub when you replace it.
    fn sniff(&self, path: &Path, head: &str) -> bool { /* first 4,096 chars; cheap, no full parse */ }
    fn parse_stream(&self, source: &mut Source) -> Result<Vec<Record>> { /* consume through EOF */ }
}
```

All seven v0.2 usage adapters (`jsonl`, `otel`, `bedrock`, `litellm`, `langfuse`, `openai_usage`,
`anthropic_usage`) and two eval readers (`jsonl`, `promptfoo`) are implemented and registered in
`src/adapters/mod.rs` and `src/evals/mod.rs`. New adapters implement `Adapter` (`pub static ADAPTER`)
and register in `src/adapters/mod.rs`; eval readers implement `EvalReader` (`pub static READER`).

Built-in adapters and eval readers implement `parse_stream`. The path-based `parse` entry
point opens a `Source` for them. Existing implementations overriding `parse` can still be
called directly by path. For the registry, parse `source.reader` to EOF so provenance covers
the same bytes. Use `source.head()?` to inspect the prefix without consuming it. Bedrock and
OTLP increment `source.skipped_lines` for unrecognized input rows. The loader passes this
count through `LoadedInput.skipped_lines` (use 0 for constructed inputs).

## Helpers (`crate::adapters::base`)

| Function | Use |
|---|---|
| `Error::adapter(src, line, msg)` | Any invalid input. Always include the line. |
| `parse_ts(Option<&Value>, src, line) -> Result<i64>` | ISO-8601 or epoch s/ms/us/ns, numbers or numeric strings. |
| `to_int(Option<&Value>, field, src, line, default)`, `to_opt_int` | Non-negative ints; rejects bools, negatives, fractions. |
| `to_decimal(...)`, `to_opt_str(Option<&Value>)` | Optional decimal / trimmed string (max 200 chars). |
| `normalize_status(Option<&Value>) -> Status` | Generic map (ok/2xx, timeout/408/504, 429/throttled, error/4xx/5xx). Map source-specific values first. |
| `uncached_from_inclusive(total, read, write, src, line)` | Use whenever the source input count includes cached tokens. |
| `cache_writes(Option<&Value>, src, line)` | int or {ttl: n} -> sorted vec without zeros. |
| `text_hashes(&str) -> (input_hash, prefix_hash)` | Hash, keep the hashes, drop the text. |
| `each_json_stream(&mut source.reader, src, \|line, Value\| ...)` | Calls you for each record of a JSON array, one document, or JSONL. |
| `first_json_line(head) -> Option<Value>` | For `sniff` on JSONL-like formats. |
| `record_to_value(&Record) -> Value` | Stable form used by `expected.jsonl`. |
| `read_head(path)` | First 4,096 chars (used by detection). |

`crate::evals::base::to_bool(&Value, field, src, line)` parses pass/fail values.

## Rules

* Never store request or response text anywhere, including error messages.
* CSV adapters: use the `csv` crate already declared in `Cargo.toml`; line numbers are data rows
  starting at 2.
* Keep each adapter at or below 220 non-blank, non-comment lines (`scripts/check.sh` enforces it).
* `sniff` must not claim another adapter's fixture (the contract test checks every pair).
* No `unwrap()` or `expect()` on input-derived data; return `Error::adapter`.

## Optional report history

`analyze::build` and `verify::verify` retain their existing signatures.
`analyze::build_with_history` takes the same six arguments followed by a slice of
checked reports. Load each with `verify::load_checked_report`.
`verify::verify_with_history` takes the report path and the slice of history paths
as a pair in its first argument. Its remaining arguments are unchanged.
See [the history contract](SPEC.md#121-report-history-spec-change-s11) for how
repeated runs and digests are handled.

## Routing

Resolve each rule using `analyze::parse_route(spec, book)` before loading logs.
Pass the resulting slice as the final argument to `analyze::build_what_if_routes`
after the same six arguments accepted by `analyze::build_what_if`. Use the same
price book for parsing and simulation. The original entry point remains map-only.
