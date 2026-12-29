// SPDX-License-Identifier: Apache-2.0
//! Reference adapter: the native record format (docs/SPEC.md section 3.2). Every other adapter copies this shape.
//!
//! Request text is accepted only as `input_text`, hashed in memory and dropped.

use super::base::*;
use crate::error::{Error, Result};
use crate::model::{Record, Status};
use serde_json::{Map, Value};
use std::path::Path;

pub const SCHEMA: &str = "cogsbeacon/record@1";

pub fn record_from_native(obj: &Map<String, Value>, src: &str, line: usize, adapter: &str) -> Result<Record> {
    let model = to_opt_str(obj.get("model")).ok_or_else(|| Error::adapter(src, line, "missing 'model'"))?;
    let read = to_int(obj.get("cache_read_tokens"), "cache_read_tokens", src, line, 0)?;
    let writes = cache_writes(obj.get("cache_write_tokens"), src, line)?;
    let write_total = super::base::write_total(&writes, src, line)?;
    let uncached = if obj.contains_key("uncached_input_tokens") {
        let u = to_int(obj.get("uncached_input_tokens"), "uncached_input_tokens", src, line, 0)?;
        if obj.contains_key("input_tokens") {
            let total = to_int(obj.get("input_tokens"), "input_tokens", src, line, 0)?;
            if Some(total) != u.checked_add(read).and_then(|n| n.checked_add(write_total)) {
                return Err(Error::adapter(
                    src,
                    line,
                    "input_tokens != uncached + cache_read + cache_write",
                ));
            }
        }
        u
    } else {
        let total = to_int(obj.get("input_tokens"), "input_tokens", src, line, 0)?;
        uncached_from_inclusive(total, read, write_total, src, line)?
    };
    let mut input_hash = to_opt_str(obj.get("input_hash"));
    let mut prefix_hash = to_opt_str(obj.get("prefix_hash"));
    if let Some(Value::String(text)) = obj.get("input_text") {
        if !text.is_empty() {
            let (a, b) = text_hashes(text);
            input_hash = Some(a.into());
            prefix_hash = Some(b.into());
        }
    }
    let status = if obj.contains_key("status") {
        normalize_status(obj.get("status"))
    } else {
        Status::Unknown
    };
    let mut r = Record::new(parse_ts(obj.get("ts"), src, line)?, model);
    r.provider = Arc::from(
        to_opt_str(obj.get("provider"))
            .map(|s| s.to_lowercase())
            .unwrap_or_default(),
    );
    r.uncached_input_tokens = uncached;
    r.cache_read_tokens = read;
    r.cache_write_tokens = writes;
    r.output_tokens = to_int(obj.get("output_tokens"), "output_tokens", src, line, 0)?;
    r.reasoning_tokens = to_int(obj.get("reasoning_tokens"), "reasoning_tokens", src, line, 0)?;
    r.service_tier = to_opt_str(obj.get("service_tier")).unwrap_or_else(|| Arc::from("default"));
    r.status = status;
    r.request_count = to_int(obj.get("request_count"), "request_count", src, line, 1)?;
    r.aggregate = obj.get("aggregate") == Some(&Value::Bool(true));
    r.trace_id = to_opt_str(obj.get("trace_id"));
    r.span_id = to_opt_str(obj.get("span_id"));
    r.attempt = to_opt_int(obj.get("attempt"), "attempt", src, line)?;
    r.idempotency_key = to_opt_str(obj.get("idempotency_key"));
    r.input_hash = input_hash;
    r.prefix_hash = prefix_hash;
    r.error_type = to_opt_str(obj.get("error_type"));
    r.latency_ms = to_opt_int(obj.get("latency_ms"), "latency_ms", src, line)?;
    r.feature_tag = to_opt_str(obj.get("feature_tag"));
    r.region = to_opt_str(obj.get("region"));
    let cost = if obj.contains_key("provider_reported_cost") {
        obj.get("provider_reported_cost")
    } else {
        obj.get("cost")
    };
    r.provider_reported_cost = to_decimal(cost, "cost", src, line)?;
    r.source = Arc::from(adapter);
    r.line = line;
    Ok(r)
}

pub struct JsonlAdapter;
pub static ADAPTER: JsonlAdapter = JsonlAdapter;

impl Adapter for JsonlAdapter {
    fn name(&self) -> &'static str {
        "jsonl"
    }
    fn request_level(&self) -> bool {
        true // the per-record `aggregate` flag marks billing buckets
    }
    fn description(&self) -> &'static str {
        "Native CogsBeacon records, one JSON object per line (docs/SPEC.md 3.2)"
    }
    fn sniff(&self, _path: &Path, head: &str) -> bool {
        match first_json_line(head) {
            Some(Value::Object(o)) => {
                o.get("schema").and_then(Value::as_str) == Some(SCHEMA)
                    || (o.contains_key("ts")
                        && o.contains_key("model")
                        && (o.contains_key("input_tokens") || o.contains_key("uncached_input_tokens")))
            }
            _ => false,
        }
    }
    fn parse(&self, path: &Path) -> Result<Vec<Record>> {
        let src = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut out = Vec::new();
        each_json(path, &src, |line, v| {
            let Value::Object(obj) = v else {
                return Err(Error::adapter(&src, line, "expected a JSON object"));
            };
            if obj.get("schema").and_then(Value::as_str) == Some(SCHEMA) && !obj.contains_key("model") {
                return Ok(()); // header line
            }
            out.push(record_from_native(&obj, &src, line, "jsonl")?);
            Ok(())
        })?;
        Ok(out)
    }
}
