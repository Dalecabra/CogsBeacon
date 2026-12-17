// SPDX-License-Identifier: Apache-2.0
//! Langfuse observations export adapter (GENERATION observations only).
//!
//! Langfuse `usageDetails` are mutually exclusive buckets: `input` excludes cache
//! buckets and `output` excludes `output_reasoning_tokens` (docs/sources/H2b.md).

use super::base::*;
use crate::error::{Error, Result};
use crate::model::{Record, Status};
use serde_json::{Map, Value};
use std::path::Path;

pub struct LangfuseAdapter;
pub static ADAPTER: LangfuseAdapter = LangfuseAdapter;

/// (usageDetails key, cache-write TTL bucket)
const CACHE_WRITES: [(&str, &str); 8] = [
    ("cache_creation_input_tokens", "default"),
    ("input_cache_creation", "default"),
    ("input_cache_write", "default"),
    ("input_cache_write_tokens", "default"),
    ("input_cache_creation_5m", "5m"),
    ("input_cache_creation_1h", "1h"),
    ("input_cache_write_30m_tokens", "30m"),
    ("input_cache_write_12h_tokens", "12h"),
];

fn usage_int(usage: Option<&Map<String, Value>>, key: &str, src: &str, line: usize) -> Result<u64> {
    match usage.and_then(|u| u.get(key)) {
        Some(v) if !v.is_null() => to_int(Some(v), key, src, line, 0),
        _ => Ok(0),
    }
}

fn record_from_obs(o: &Map<String, Value>, src: &str, line: usize) -> Result<Option<Record>> {
    let Some(kind) = to_opt_str(o.get("type")) else {
        return Ok(None);
    };
    if !kind.eq_ignore_ascii_case("GENERATION") {
        return Ok(None);
    }
    let model = to_opt_str(o.get("model")).ok_or_else(|| Error::adapter(src, line, "missing 'model'"))?;
    let ts = parse_ts(o.get("startTime"), src, line)?;
    let usage = o.get("usageDetails").and_then(Value::as_object);
    let mut read = usage_int(usage, "input_cached_tokens", src, line)?;
    for key in ["cache_read_input_tokens", "input_cache_read"] {
        let n = usage_int(usage, key, src, line)?;
        read = read
            .checked_add(n)
            .ok_or_else(|| Error::adapter(src, line, "cache read token overflow"))?;
    }
    let mut writes: Vec<(String, u64)> = Vec::new();
    for (key, ttl) in CACHE_WRITES {
        let n = usage_int(usage, key, src, line)?;
        if n == 0 {
            continue;
        }
        if let Some((_, total)) = writes.iter_mut().find(|(t, _)| t == ttl) {
            *total = total
                .checked_add(n)
                .ok_or_else(|| Error::adapter(src, line, "cache write token overflow"))?;
        } else {
            writes.push((ttl.to_string(), n));
        }
    }
    writes.sort();
    let base_output = usage_int(usage, "output", src, line)?;
    let reasoning = usage_int(usage, "output_reasoning_tokens", src, line)?;
    let output = base_output
        .checked_add(reasoning)
        .ok_or_else(|| Error::adapter(src, line, "output token overflow"))?;
    let status = if to_opt_str(o.get("level")).is_some_and(|l| l.eq_ignore_ascii_case("ERROR")) {
        Status::Error
    } else {
        Status::Unknown
    };
    let cost_field = o
        .get("costDetails")
        .and_then(Value::as_object)
        .and_then(|c| c.get("total"));
    let mut cost = to_decimal(cost_field, "costDetails.total", src, line)?;
    if cost.is_none() {
        cost = to_decimal(o.get("totalCost"), "totalCost", src, line)?;
    }
    let feature_tag = match o.get("tags") {
        Some(Value::Array(tags)) => tags.iter().find_map(|t| to_opt_str(Some(t))),
        _ => None,
    };
    let latency_ms = if to_opt_str(o.get("endTime")).is_some() {
        parse_ts(o.get("endTime"), src, line)?
            .checked_sub(ts)
            .filter(|d| *d >= 0)
            .map(|d| (d as u64) / 1000)
    } else {
        None
    };
    let mut r = Record::new(ts, model);
    r.uncached_input_tokens = usage_int(usage, "input", src, line)?;
    r.cache_read_tokens = read;
    r.cache_write_tokens = writes;
    r.output_tokens = output;
    r.reasoning_tokens = reasoning;
    r.status = status;
    r.trace_id = to_opt_str(o.get("traceId"));
    r.span_id = to_opt_str(o.get("id"));
    r.latency_ms = latency_ms;
    r.feature_tag = feature_tag;
    r.provider_reported_cost = cost;
    r.source = "langfuse".to_string();
    r.line = line;
    Ok(Some(r))
}

fn peek_object(head: &str) -> Option<Map<String, Value>> {
    let trimmed = head.trim_start();
    let body = trimmed.strip_prefix('[').unwrap_or(trimmed).trim_start();
    let value = serde_json::Deserializer::from_str(body)
        .into_iter::<Value>()
        .next()?
        .ok()?;
    match value {
        Value::Object(o) => Some(o),
        _ => None,
    }
}

fn peek_observation(head: &str) -> Option<Map<String, Value>> {
    let o = peek_object(head)?;
    if o.contains_key("type") {
        return Some(o);
    }
    match o.get("data") {
        Some(Value::Array(rows)) => match rows.first() {
            Some(Value::Object(first)) => Some(first.clone()),
            _ => None,
        },
        _ => None,
    }
}

impl Adapter for LangfuseAdapter {
    fn name(&self) -> &'static str {
        "langfuse"
    }
    fn request_level(&self) -> bool {
        true
    }
    fn description(&self) -> &'static str {
        "Langfuse observations export (GENERATION observations)"
    }
    fn sniff(&self, _path: &Path, head: &str) -> bool {
        let Some(o) = peek_observation(head) else {
            return false;
        };
        let Some(kind) = o.get("type").and_then(Value::as_str) else {
            return false;
        };
        !kind.trim().is_empty() && o.contains_key("traceId") && o.contains_key("startTime")
    }
    fn parse(&self, path: &Path) -> Result<Vec<Record>> {
        let src = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut out = Vec::new();
        each_json(path, &src, |line, v| {
            let Value::Object(o) = v else {
                return Err(Error::adapter(&src, line, "expected a JSON object"));
            };
            if !o.contains_key("type") {
                if let Some(Value::Array(rows)) = o.get("data") {
                    for (i, row) in rows.iter().enumerate() {
                        let Value::Object(obs) = row else {
                            return Err(Error::adapter(&src, i + 1, "expected an observation object"));
                        };
                        if let Some(r) = record_from_obs(obs, &src, i + 1)? {
                            out.push(r);
                        }
                    }
                    return Ok(());
                }
            }
            if let Some(r) = record_from_obs(&o, &src, line)? {
                out.push(r);
            }
            Ok(())
        })?;
        Ok(out)
    }
}
