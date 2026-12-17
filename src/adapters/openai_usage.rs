// SPDX-License-Identifier: Apache-2.0
//! OpenAI organization Usage (completions) and Costs API pages, aggregate buckets only.
//!
//! Both endpoints page shape: `{"object":"page","data":[{"start_time":..,"results":[...]}]}`.
//! Token results are per-bucket aggregates; cost results carry only provider-reported dollars.

use super::base::*;
use crate::error::{Error, Result};
use crate::model::{Record, Status};
use serde_json::{Map, Value};
use std::path::Path;

pub struct OpenaiUsageAdapter;
pub static ADAPTER: OpenaiUsageAdapter = OpenaiUsageAdapter;

fn present(v: Option<&Value>) -> bool {
    matches!(v, Some(x) if !x.is_null())
}

fn nonempty(v: Option<&Value>) -> Option<String> {
    to_opt_str(v).filter(|s| !s.is_empty())
}

fn opt_int(v: Option<&Value>, field: &str, src: &str, line: usize) -> Result<u64> {
    match v {
        None | Some(Value::Null) => Ok(0),
        Some(x) => to_int(Some(x), field, src, line, 0),
    }
}

fn req_int(v: Option<&Value>, field: &str, src: &str, line: usize) -> Result<u64> {
    if !present(v) {
        return Err(Error::adapter(src, line, "missing required integer field"));
    }
    opt_int(v, field, src, line)
}

fn check_currency(v: Option<&Value>, src: &str, line: usize) -> Result<()> {
    match v {
        None | Some(Value::Null) => Ok(()),
        Some(Value::String(s)) if s.eq_ignore_ascii_case("usd") => Ok(()),
        _ => Err(Error::adapter(src, line, "unsupported or invalid cost currency")),
    }
}

fn cache_writes_of(res: &Map<String, Value>, src: &str, line: usize) -> Result<Vec<(String, u64)>> {
    let m30 = res.get("input_cache_write_30m_tokens");
    let h12 = res.get("input_cache_write_12h_tokens");
    let total = res.get("input_cache_write_tokens");
    if present(m30) && present(h12) {
        let mut out = Vec::new();
        let a = opt_int(m30, "input_cache_write_30m_tokens", src, line)?;
        let b = opt_int(h12, "input_cache_write_12h_tokens", src, line)?;
        if a > 0 {
            out.push(("30m".to_string(), a));
        }
        if b > 0 {
            out.push(("12h".to_string(), b));
        }
        out.sort_by(|x, y| x.0.cmp(&y.0));
        Ok(out)
    } else if present(total) {
        let n = opt_int(total, "input_cache_write_tokens", src, line)?;
        Ok(if n > 0 {
            vec![("default".to_string(), n)]
        } else {
            Vec::new()
        })
    } else {
        Ok(Vec::new())
    }
}

fn usage_record(res: &Map<String, Value>, ts: i64, src: &str, line: usize) -> Result<Record> {
    let input = req_int(res.get("input_tokens"), "input_tokens", src, line)?;
    let cached = opt_int(res.get("input_cached_tokens"), "input_cached_tokens", src, line)?;
    let writes = cache_writes_of(res, src, line)?;
    let write_total: u64 = writes.iter().map(|(_, n)| *n).sum();
    let uncached = uncached_from_inclusive(input, cached, write_total, src, line)?;
    let model = nonempty(res.get("model")).unwrap_or_else(|| "unknown".to_string());
    let mut r = Record::new(ts, model);
    r.provider = "openai".to_string();
    r.uncached_input_tokens = uncached;
    r.cache_read_tokens = cached;
    r.cache_write_tokens = writes;
    r.output_tokens = req_int(res.get("output_tokens"), "output_tokens", src, line)?;
    r.request_count = req_int(res.get("num_model_requests"), "num_model_requests", src, line)?;
    r.service_tier = if res.get("batch") == Some(&Value::Bool(true)) {
        "batch".to_string()
    } else {
        nonempty(res.get("service_tier")).unwrap_or_else(|| "default".to_string())
    };
    r.status = Status::Unknown;
    r.aggregate = true;
    r.feature_tag = nonempty(res.get("project_id"));
    r.source = "openai_usage".to_string();
    r.line = line;
    Ok(r)
}

fn cost_record(res: &Map<String, Value>, ts: i64, src: &str, line: usize) -> Result<Record> {
    let amount = res
        .get("amount")
        .and_then(Value::as_object)
        .ok_or_else(|| Error::adapter(src, line, "missing 'amount' object"))?;
    check_currency(amount.get("currency"), src, line)?;
    let value = to_decimal(amount.get("value"), "amount.value", src, line)?
        .ok_or_else(|| Error::adapter(src, line, "missing 'amount.value'"))?;
    let model = nonempty(res.get("line_item")).unwrap_or_else(|| "unknown".to_string());
    let mut r = Record::new(ts, model);
    r.provider = "openai".to_string();
    r.request_count = 1;
    r.status = Status::Unknown;
    r.aggregate = true;
    r.provider_reported_cost = Some(value);
    r.feature_tag = nonempty(res.get("project_id"));
    r.source = "openai_usage".to_string();
    r.line = line;
    Ok(r)
}

fn page_records(obj: &Map<String, Value>, src: &str, line: usize, out: &mut Vec<Record>) -> Result<()> {
    let data = obj
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::adapter(src, line, "expected an OpenAI API page with 'data'"))?;
    for bucket in data {
        let bucket = bucket
            .as_object()
            .ok_or_else(|| Error::adapter(src, line, "bucket must be an object"))?;
        let ts = parse_ts(bucket.get("start_time"), src, line)?;
        let Some(results) = bucket.get("results").and_then(Value::as_array) else {
            continue;
        };
        for res in results {
            let res = res
                .as_object()
                .ok_or_else(|| Error::adapter(src, line, "result must be an object"))?;
            match res.get("object").and_then(Value::as_str) {
                Some("organization.usage.completions.result") => out.push(usage_record(res, ts, src, line)?),
                Some("organization.costs.result") => out.push(cost_record(res, ts, src, line)?),
                Some(_) => return Err(Error::adapter(src, line, "unsupported OpenAI usage result object")),
                None => return Err(Error::adapter(src, line, "result is missing 'object'")),
            }
        }
    }
    Ok(())
}

fn is_openai_page(obj: &Map<String, Value>) -> bool {
    if obj.get("object").and_then(Value::as_str) != Some("page") {
        return false;
    }
    let Some(Value::Array(data)) = obj.get("data") else {
        return false;
    };
    for bucket in data {
        let Some(results) = bucket.get("results").and_then(Value::as_array) else {
            continue;
        };
        for res in results {
            if let Some(kind) = res.get("object").and_then(Value::as_str) {
                if kind.starts_with("organization.usage.") || kind == "organization.costs.result" {
                    return true;
                }
            }
        }
    }
    false
}

impl Adapter for OpenaiUsageAdapter {
    fn name(&self) -> &'static str {
        "openai_usage"
    }
    fn request_level(&self) -> bool {
        false
    }
    fn description(&self) -> &'static str {
        "OpenAI organization Usage (completions) and Costs API pages (aggregate)"
    }
    fn sniff(&self, _path: &Path, head: &str) -> bool {
        if let Some(Value::Object(obj)) = first_json_line(head) {
            if is_openai_page(&obj) {
                return true;
            }
        }
        head.contains("\"organization.usage.completions.result\"") || head.contains("\"organization.costs.result\"")
    }
    fn parse(&self, path: &Path) -> Result<Vec<Record>> {
        let src = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut out = Vec::new();
        each_json(path, &src, |line, value| {
            let Value::Object(obj) = value else {
                return Err(Error::adapter(&src, line, "expected a JSON object"));
            };
            page_records(&obj, &src, line, &mut out)
        })?;
        Ok(out)
    }
}
