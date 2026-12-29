// SPDX-License-Identifier: Apache-2.0
//! OTLP/JSON traces with OpenTelemetry GenAI spans (docs/SPEC.md 3.3).
//!
//! Only input attributes contribute to prompt hashes. Never retain message content.

use super::base::*;
use crate::error::{Error, Result};
use crate::model::{Record, Status};
use serde_json::{Map, Value};
use std::path::Path;

pub struct OtelAdapter;
pub static ADAPTER: OtelAdapter = OtelAdapter;

const IN_KEYS: &[&str] = &["gen_ai.usage.input_tokens", "gen_ai.usage.prompt_tokens"];
const OUT_KEYS: &[&str] = &["gen_ai.usage.output_tokens", "gen_ai.usage.completion_tokens"];
const READ_KEYS: &[&str] = &["gen_ai.usage.cache_read.input_tokens"];
const WRITE_KEYS: &[&str] = &[
    "gen_ai.usage.cache_write.input_tokens",
    "gen_ai.usage.cache_creation.input_tokens",
];
const TEXT_KEYS: &[&str] = &["gen_ai.system_instructions", "gen_ai.input.messages", "gen_ai.prompt"];

impl Adapter for OtelAdapter {
    fn name(&self) -> &'static str {
        "otel"
    }
    fn request_level(&self) -> bool {
        true
    }
    fn description(&self) -> &'static str {
        "OTLP/JSON traces with OpenTelemetry GenAI spans"
    }
    fn sniff(&self, _path: &Path, head: &str) -> bool {
        head.contains("\"resourceSpans\"")
    }
    fn parse_stream(&self, source: &mut Source) -> Result<Vec<Record>> {
        let src = source.name.clone();
        let mut out = Vec::new();
        each_json_stream(&mut source.reader, &src, |line, doc| {
            let Some(resources) = doc.get("resourceSpans").and_then(Value::as_array) else {
                source.skipped_lines += 1;
                return Ok(());
            };
            for span in resources
                .iter()
                .filter_map(|r| r.get("scopeSpans").and_then(Value::as_array))
                .flatten()
                .filter_map(|s| s.get("spans").and_then(Value::as_array))
                .flatten()
            {
                if let Some(record) = span_record(span, &src, line)? {
                    out.push(record);
                }
            }
            Ok(())
        })?;
        Ok(out)
    }
}

/// Decode an OTLP AnyValue (JSON lowerCamelCase form) into a plain JSON value.
fn any_value(v: &Value) -> Value {
    let Some(obj) = v.as_object() else {
        return v.clone();
    };
    for key in ["stringValue", "boolValue", "doubleValue", "bytesValue"] {
        if let Some(x) = obj.get(key) {
            return x.clone();
        }
    }
    if let Some(x) = obj.get("intValue") {
        if let Some(s) = x.as_str() {
            if let Ok(n) = s.parse::<i64>() {
                return Value::from(n);
            }
            if let Ok(n) = s.parse::<u64>() {
                return Value::from(n);
            }
        }
        return x.clone();
    }
    if let Some(a) = obj
        .get("arrayValue")
        .and_then(|x| x.get("values"))
        .and_then(Value::as_array)
    {
        return Value::Array(a.iter().map(any_value).collect());
    }
    if let Some(kv) = obj
        .get("kvlistValue")
        .and_then(|x| x.get("values"))
        .and_then(Value::as_array)
    {
        let mut map = Map::new();
        for pair in kv {
            if let (Some(k), Some(val)) = (pair.get("key").and_then(Value::as_str), pair.get("value")) {
                map.insert(k.to_string(), any_value(val));
            }
        }
        return Value::Object(map);
    }
    Value::Null
}

fn attrs_of(span: &Value) -> Map<String, Value> {
    let mut attrs = Map::new();
    for kv in span.get("attributes").and_then(Value::as_array).into_iter().flatten() {
        if let (Some(k), Some(v)) = (kv.get("key").and_then(Value::as_str), kv.get("value")) {
            attrs.insert(k.to_string(), any_value(v));
        }
    }
    attrs
}

fn str_attr(attrs: &Map<String, Value>, keys: &[&str]) -> Option<Arc<str>> {
    keys.iter().find_map(|key| to_opt_str(attrs.get(*key)))
}

fn num_attr(attrs: &Map<String, Value>, keys: &[&str], src: &str, line: usize) -> Result<u64> {
    for key in keys {
        if let Some(value) = attrs.get(*key) {
            return to_int(Some(value), key, src, line, 0);
        }
    }
    Ok(0)
}

fn nanos(value: Option<&Value>, field: &str, src: &str, line: usize) -> Result<u64> {
    let parsed = match value {
        Some(Value::Number(n)) => n.as_u64(),
        Some(Value::String(s)) => s.trim().parse::<u64>().ok(),
        _ => None,
    };
    parsed.ok_or_else(|| Error::adapter(src, line, format!("invalid or missing {field}")))
}

fn span_status(span: &Value, attrs: &Map<String, Value>) -> (Status, Option<Arc<str>>) {
    if let Some(err) = to_opt_str(attrs.get("error.type")) {
        let low = err.to_lowercase();
        let timeout = ["timeout", "timed_out", "deadline"].iter().any(|t| low.contains(t));
        let status = if timeout { Status::Timeout } else { Status::Error };
        return (status, Some(err));
    }
    let code = span.get("status").and_then(|s| s.get("code"));
    let status = match code {
        None | Some(Value::Null) => Status::Ok,
        Some(Value::Number(n)) => match n.as_i64() {
            Some(0) | Some(1) => Status::Ok,
            Some(2) => Status::Error,
            _ => Status::Unknown,
        },
        Some(Value::String(s)) => match s.trim() {
            "STATUS_CODE_UNSET" | "STATUS_CODE_OK" => Status::Ok,
            "STATUS_CODE_ERROR" => Status::Error,
            _ => Status::Unknown,
        },
        _ => Status::Unknown,
    };
    (status, None)
}

fn content_hashes(attrs: &Map<String, Value>) -> Option<(String, String)> {
    // The outer order is semantic. The inner object keys are sorted by serde_json.
    let pairs: Vec<_> = TEXT_KEYS
        .iter()
        .filter_map(|&key| attrs.get(key).map(|v| (key, v)))
        .collect();
    if pairs.is_empty() {
        return None;
    }
    Some(text_hashes(&serde_json::to_string(&pairs).ok()?))
}

fn span_record(span: &Value, src: &str, line: usize) -> Result<Option<Record>> {
    let attrs = attrs_of(span);
    let Some(model) = str_attr(&attrs, &["gen_ai.response.model", "gen_ai.request.model"]) else {
        return Ok(None);
    };
    let has_usage = [IN_KEYS, OUT_KEYS, READ_KEYS, WRITE_KEYS]
        .into_iter()
        .flatten()
        .any(|key| attrs.contains_key(*key));
    if !has_usage {
        return Ok(None);
    }
    let input_total = num_attr(&attrs, IN_KEYS, src, line)?;
    let read = num_attr(&attrs, READ_KEYS, src, line)?;
    let write = num_attr(&attrs, WRITE_KEYS, src, line)?;
    let uncached = uncached_from_inclusive(input_total, read, write, src, line)?;
    let output = num_attr(&attrs, OUT_KEYS, src, line)?;
    let (status, error_type) = span_status(span, &attrs);
    let start = nanos(span.get("startTimeUnixNano"), "startTimeUnixNano", src, line)?;
    let end = match span.get("endTimeUnixNano") {
        Some(value) if !value.is_null() => Some(nanos(Some(value), "endTimeUnixNano", src, line)?),
        _ => None,
    };
    let ts = i64::try_from(start / 1_000).map_err(|_| Error::adapter(src, line, "startTimeUnixNano out of range"))?;
    let mut r = Record::new(ts, model);
    r.provider = Arc::from(
        str_attr(&attrs, &["gen_ai.provider.name", "gen_ai.system"])
            .map(|s| s.to_lowercase())
            .unwrap_or_default(),
    );
    r.uncached_input_tokens = uncached;
    r.cache_read_tokens = read;
    if write > 0 {
        r.cache_write_tokens = vec![("default".to_string(), write)];
    }
    r.output_tokens = output;
    r.reasoning_tokens = num_attr(&attrs, &["gen_ai.usage.reasoning.output_tokens"], src, line)?.min(output);
    r.status = status;
    r.trace_id = to_opt_str(span.get("traceId"));
    r.span_id = to_opt_str(span.get("spanId"));
    r.error_type = error_type;
    r.latency_ms = end.map(|e| e.saturating_sub(start) / 1_000_000);
    r.feature_tag = str_attr(&attrs, &["cogsbeacon.feature", "gen_ai.agent.name"]);
    if let Some((input_hash, prefix_hash)) = content_hashes(&attrs) {
        r.input_hash = Some(input_hash.into());
        r.prefix_hash = Some(prefix_hash.into());
    }
    r.source = Arc::from("otel");
    r.line = line;
    Ok(Some(r))
}
