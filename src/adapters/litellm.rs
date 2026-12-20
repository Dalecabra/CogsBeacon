// SPDX-License-Identifier: Apache-2.0
//! LiteLLM proxy `LiteLLM_SpendLogs` export adapter (CSV or JSON).
//!
//! `prompt_tokens` is inclusive of cache reads and cache writes (docs/sources/H2b.md).
//! Request/response text columns are never read.

use super::base::*;
use crate::error::{Error, Result};
use crate::model::Record;
use serde_json::{Map, Value};
use std::path::Path;

pub struct LitellmAdapter;
pub static ADAPTER: LitellmAdapter = LitellmAdapter;

const COLS: &str = "request_id startTime endTime model custom_llm_provider prompt_tokens completion_tokens \
                    spend status metadata request_tags session_id";
const READ_PATHS: &[&str] = &["prompt_tokens_details.cached_tokens", "cache_read_input_tokens"];
const DETAIL_PATHS: &[&str] = &["prompt_tokens_details.cache_creation_token_details"];
#[rustfmt::skip]
const CREATE_PATHS: &[&str] = &["prompt_tokens_details.cache_creation_tokens", "cache_creation_input_tokens"];
const REASON_PATHS: &[&str] = &["completion_tokens_details.reasoning_tokens"];

fn dig<'a>(map: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let mut parts = path.split('.');
    let mut cur = map.get(parts.next()?)?;
    for key in parts {
        cur = cur.as_object()?.get(key)?;
    }
    Some(cur)
}

#[rustfmt::skip]
fn first_usage<'a>(maps: &[&'a Map<String, Value>], paths: &[&str]) -> Option<&'a Value> {
    paths.iter().find_map(|path| maps.iter().find_map(|map| dig(map, path))).filter(|v| !v.is_null())
}

fn usage_u64(maps: &[&Map<String, Value>], paths: &[&str], src: &str, line: usize) -> Result<u64> {
    match first_usage(maps, paths) {
        Some(v) => to_int(Some(v), "usage", src, line, 0),
        None => Ok(0),
    }
}

fn json_cell(v: Option<&Value>, field: &str, src: &str, line: usize) -> Result<Option<Value>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(None),
        Some(Value::String(s)) => serde_json::from_str(s)
            .map(Some)
            .map_err(|e| Error::adapter(src, line, format!("{field} is not valid JSON: {e}"))),
        Some(other) => Ok(Some(other.clone())),
    }
}

fn record_from_row(obj: &Map<String, Value>, src: &str, line: usize) -> Result<Record> {
    let model = to_opt_str(obj.get("model")).ok_or_else(|| Error::adapter(src, line, "missing 'model'"))?;
    let ts = parse_ts(obj.get("startTime"), src, line)?;
    let metadata = match json_cell(obj.get("metadata"), "metadata", src, line)? {
        Some(Value::Object(m)) => Some(m),
        Some(_) => return Err(Error::adapter(src, line, "metadata must be a JSON object")),
        None => None,
    };
    let meta = metadata.as_ref();
    let usage_maps: Vec<&Map<String, Value>> = ["usage_object", "additional_usage_values"]
        .iter()
        .filter_map(|k| meta.and_then(|m| m.get(*k)).and_then(Value::as_object))
        .collect();
    let read = usage_u64(&usage_maps, READ_PATHS, src, line)?;
    let mut writes: Vec<(String, u64)> = Vec::new();
    if let Some(Value::Object(d)) = first_usage(&usage_maps, DETAIL_PATHS) {
        for (key, ttl) in [("ephemeral_5m_input_tokens", "5m"), ("ephemeral_1h_input_tokens", "1h")] {
            writes.push((ttl.to_string(), to_int(d.get(key), key, src, line, 0)?));
        }
    }
    if writes.iter().all(|(_, n)| *n == 0) {
        let n = usage_u64(&usage_maps, CREATE_PATHS, src, line)?;
        writes.extend((n > 0).then(|| ("default".to_string(), n)));
    }
    writes.retain(|(_, n)| *n > 0);
    writes.sort();
    let prompt = to_int(obj.get("prompt_tokens"), "prompt_tokens", src, line, 0)?;
    let add = |a: u64, e: &(String, u64)| a.checked_add(e.1);
    let write_total = writes
        .iter()
        .try_fold(0u64, add)
        .ok_or_else(|| Error::adapter(src, line, "overflow"))?;
    let uncached = uncached_from_inclusive(prompt, read, write_total, src, line)?;
    let output = to_int(obj.get("completion_tokens"), "completion_tokens", src, line, 0)?;
    let reasoning = usage_u64(&usage_maps, REASON_PATHS, src, line)?;
    if reasoning > output {
        return Err(Error::adapter(src, line, "reasoning_tokens exceed completion_tokens"));
    }
    let given_provider = to_opt_str(obj.get("custom_llm_provider"))
        .unwrap_or_default()
        .to_lowercase();
    let provider = if given_provider.is_empty() {
        model
            .split_once('/')
            .map(|(p, _)| p.trim().to_lowercase())
            .unwrap_or_default()
    } else {
        given_provider
    };
    let extra_trace = meta
        .and_then(|m| m.get("spend_logs_metadata"))
        .and_then(|s| s.get("trace_id"));
    let trace_id = meta
        .and_then(|m| to_opt_str(m.get("trace_id")))
        .or_else(|| extra_trace.and_then(|v| to_opt_str(Some(v))))
        .or_else(|| to_opt_str(obj.get("session_id")));
    let feature_tag = match json_cell(obj.get("request_tags"), "request_tags", src, line)? {
        Some(Value::Array(items)) => items.iter().find_map(|v| to_opt_str(Some(v))),
        _ => None,
    };
    let latency_ms = if to_opt_str(obj.get("endTime")).is_some() {
        parse_ts(obj.get("endTime"), src, line)?
            .checked_sub(ts)
            .filter(|d| *d >= 0)
            .map(|d| (d as u64) / 1000)
    } else {
        None
    };
    let mut r = Record::new(ts, model);
    r.provider = Arc::from(provider);
    r.uncached_input_tokens = uncached;
    r.cache_read_tokens = read;
    r.cache_write_tokens = writes;
    r.output_tokens = output;
    r.reasoning_tokens = reasoning;
    r.status = normalize_status(obj.get("status"));
    r.trace_id = trace_id;
    r.span_id = to_opt_str(obj.get("request_id"));
    r.latency_ms = latency_ms;
    r.feature_tag = feature_tag;
    r.provider_reported_cost = to_decimal(obj.get("spend"), "spend", src, line)?;
    r.source = Arc::from("litellm");
    r.line = line;
    Ok(r)
}

fn parse_csv(path: &Path, src: &str) -> Result<Vec<Record>> {
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_path(path)
        .map_err(|e| Error::input(format!("{src}: {e}")))?;
    let headers = rdr
        .headers()
        .map_err(|e| Error::adapter(src, 1, format!("invalid CSV header: {e}")))?
        .clone();
    let names: Vec<&str> = headers
        .iter()
        .map(|h| h.trim().trim_start_matches('\u{feff}'))
        .collect();
    if !names.contains(&"request_id") || !names.contains(&"prompt_tokens") {
        return Err(Error::adapter(
            src,
            1,
            "not a LiteLLM SpendLogs CSV: missing request_id or prompt_tokens column",
        ));
    }
    let mut idx: Vec<Option<usize>> = Vec::new();
    for col in COLS.split_whitespace() {
        idx.push(names.iter().position(|h| *h == col));
    }
    let mut out = Vec::new();
    for (i, row) in rdr.records().enumerate() {
        let line = i + 2;
        let row = row.map_err(|e| Error::adapter(src, line, format!("invalid CSV row: {e}")))?;
        let mut obj = Map::new();
        for (col, pos) in COLS.split_whitespace().zip(&idx) {
            let Some(p) = *pos else { continue };
            if let Some(cell) = row.get(p) {
                obj.insert(col.to_string(), Value::String(cell.to_string()));
            }
        }
        out.push(record_from_row(&obj, src, line)?);
    }
    Ok(out)
}

fn parse_json(path: &Path, src: &str) -> Result<Vec<Record>> {
    let mut out = Vec::new();
    each_json(path, src, |line, v| {
        let Value::Object(o) = v else {
            return Err(Error::adapter(src, line, "expected a JSON object"));
        };
        out.push(record_from_row(&o, src, line)?);
        Ok(())
    })?;
    Ok(out)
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

impl Adapter for LitellmAdapter {
    #[rustfmt::skip]
    fn name(&self) -> &'static str { "litellm" }
    #[rustfmt::skip]
    fn request_level(&self) -> bool { true }
    #[rustfmt::skip]
    fn description(&self) -> &'static str { "LiteLLM proxy SpendLogs export (CSV or JSON)" }
    fn sniff(&self, _path: &Path, head: &str) -> bool {
        let h = head.trim_start();
        if h.starts_with('[') || h.starts_with('{') {
            return peek_object(h).is_some_and(|o| {
                o.contains_key("request_id") && o.contains_key("prompt_tokens") && o.contains_key("startTime")
            });
        }
        let first = h.lines().next().unwrap_or("");
        first.contains("request_id") && first.contains("prompt_tokens") && first.contains("startTime")
    }
    fn parse(&self, path: &Path) -> Result<Vec<Record>> {
        let src = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let head = read_head(path)?;
        let h = head.trim_start();
        if h.starts_with('[') || h.starts_with('{') {
            parse_json(path, &src)
        } else {
            parse_csv(path, &src)
        }
    }
}
