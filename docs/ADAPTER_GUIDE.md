# Adapter guide: mappings to implement

Every line marked **VERIFY** must be confirmed in `docs/sources/<ID>.md` (official URL, date accessed,
quoted field names) before code depends on it. If a field cannot be confirmed, the adapter does not use
it and the gap is listed under "Known limits" in the README.

## Test fixture recipe (all adapters)

1. Build `tests/fixtures/adapters/<name>/input.<ext>` from the official example shape: 5-15 records
   covering an ok call, an error call, cached tokens (if the source has them), a missing optional field,
   a non-UTC timestamp if the format allows, and one text field containing `CB-SECRET-MARKER`.
2. Write `expected.jsonl` by hand (one `record_to_value` object per record). Double-check every token
   number against the input; the contract test compares exactly. `cargo run --example dump_records --
   <adapter> <file>` prints a draft, which you then verify by hand.
3. `tests/adapter_<name>.rs`: `mod common; #[test] fn contract() { common::contract::run("<name>", true); }`
   plus 2-4 semantic tests for the tricky mappings below.

## otel (H2a): OTLP/JSON traces

* Shape: `{"resourceSpans":[{"resource":{"attributes":[...]},"scopeSpans":[{"spans":[...]}]}]}`; also accept
  JSONL with one such object per line. Attribute values are `{"stringValue"|"intValue"|"doubleValue"|"boolValue"}`;
  in OTLP/JSON `intValue` is a string and times are nanosecond strings. **VERIFY**
* Keep only spans that have a model attribute and token usage. Others are skipped, not errors.
* provider: `gen_ai.provider.name`, alias `gen_ai.system`. model: `gen_ai.response.model`, else
  `gen_ai.request.model`. **VERIFY both names and the alias.**
* tokens: `gen_ai.usage.input_tokens` (**may include cached tokens**), `gen_ai.usage.output_tokens`, cache
  read/creation attributes. **VERIFY exact cache attribute names**; keep an alias list per field so renamed
  attributes still parse. Use `uncached_from_inclusive`.
* status: span `status.code` 2 / `STATUS_CODE_ERROR` -> error; `error.type` attribute -> error_type; a
  timeout-like `error.type` -> timeout. Unset status with no error -> ok. **VERIFY codes.**
* trace_id/span_id from the span; latency = (end - start) ns / 1e6; ts = start time.
* feature_tag: span attribute `cogsbeacon.feature`, else `gen_ai.agent.name`, else none.
* Text: if message content attributes or events exist, hash the canonical JSON and drop. **VERIFY names.**

## bedrock (H2a): model invocation logs

* JSON lines or CloudWatch export; fields like `timestamp`, `requestId`, `modelId`, `region`, `operation`,
  `input.inputTokenCount`, `output.outputTokenCount`, cache token counts, `input.inputBodyJson`,
  `output.outputBodyJson`, error fields. **VERIFY every name, and whether failed calls are logged at all**
  (if not, status stays `unknown` and the README says so).
* provider `bedrock`; model = `modelId` as logged (inference-profile ARNs: keep the last path segment).
* Are Bedrock token counts inclusive or exclusive of cache? **VERIFY** and pick the matching helper.
* Hash `inputBodyJson` (canonical JSON) for `input_hash` / `prefix_hash`, then drop it.

## litellm (H2b): LiteLLM_SpendLogs export

* CSV or JSON rows. Expected columns include `request_id`, `startTime`, `endTime`, `model`,
  `custom_llm_provider` or provider in `model`, `prompt_tokens`, `completion_tokens`, `spend`, `status`,
  `metadata` (JSON with cache/usage details), `request_tags`, `cache_hit`. **VERIFY all.**
* `spend` -> `provider_reported_cost` (LiteLLM's own estimate; never used as the price).
* `prompt_tokens` inclusive of cached tokens? **VERIFY.** Cached counts may sit in metadata usage
  objects. **VERIFY the path.**
* First `request_tags` entry -> feature_tag. `request_id` -> span_id; trace from metadata if present.

## langfuse (H2b): observations export

* JSON array or JSONL of observations; keep `type == "GENERATION"`. Fields `id`, `traceId`, `startTime`,
  `endTime`, `model`, `usageDetails` (input, output, cache keys), `costDetails`, `level` (`ERROR`),
  `statusMessage`, `metadata`. **VERIFY names and whether usageDetails.input is inclusive.**
* `costDetails.total` -> provider_reported_cost. `level == ERROR` -> error.

## openai_usage (H2c): aggregate

* Usage API completions page: `{"object":"page","data":[{"start_time":..,"results":[{...}]}]}` with
  `input_tokens` (inclusive), `input_cached_tokens`, cache-write fields by TTL, `output_tokens`,
  `num_model_requests`, `model`, `batch`, `service_tier`, `project_id`. **VERIFY.**
* `batch: true` -> service_tier `batch`. request_count = `num_model_requests`. aggregate = true.
* Costs API page: results with `amount.value`, `line_item`, `project_id`. One aggregate record per result,
  model = line_item, zero tokens, provider_reported_cost = amount. **VERIFY.**

## anthropic_usage (H2c): aggregate

* usage_report/messages buckets with `results[]`: `uncached_input_tokens`, `cache_read_input_tokens`,
  `cache_creation` (5m / 1h), `output_tokens`, `model`, `service_tier`, `context_window`. Uncached is
  already exclusive. **VERIFY names, and whether the legacy endpoint or the beta Analytics API shape is
  what users export today; support both if cheap.**
* cost_report results: amount and currency units. **VERIFY whether amounts are in cents.**
* aggregate = true; request_count from the source if present, otherwise 1 per result (say so in the README).

## promptfoo (H2c): eval reader

* `promptfoo eval -o results.json` output. Per result: success flag, test/case identity, cost, token
  usage, any trace id. **VERIFY the current output version's field paths.**
* case_id = stable id from test index + prompt index (or description), passed = success, cost = per-result
  cost when present.
