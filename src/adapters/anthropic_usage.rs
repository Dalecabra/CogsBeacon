// SPDX-License-Identifier: Apache-2.0
//! Anthropic legacy usage_report/messages + cost_report pages and the beta Usage and Cost
//! Analytics API rows. Everything is an aggregate bucket.

use super::base::*;
use crate::error::{Error, Result};
use crate::model::{Record, Status};
use rust_decimal::Decimal;
use serde_json::{Map, Value};
use std::path::Path;

pub struct AnthropicUsageAdapter;
pub static ADAPTER: AnthropicUsageAdapter = AnthropicUsageAdapter;

const SRC: &str = "anthropic_usage";

fn nonempty(v: Option<&Value>) -> Option<Arc<str>> {
    to_opt_str(v).filter(|s| !s.is_empty())
}

fn num(v: Option<&Value>, src: &str, line: usize, default: u64) -> Result<u64> {
    match v {
        None | Some(Value::Null) => Ok(default),
        Some(x) => to_int(Some(x), "token count", src, line, default),
    }
}

fn check_currency(v: Option<&Value>, src: &str, line: usize) -> Result<()> {
    match v {
        None | Some(Value::Null) => Ok(()),
        Some(Value::String(s)) if s.eq_ignore_ascii_case("usd") => Ok(()),
        _ => Err(Error::adapter(src, line, "unsupported or invalid cost currency")),
    }
}

fn cents_to_dollars(v: Option<&Value>, src: &str, line: usize) -> Result<Decimal> {
    let cents = to_decimal(v, "amount", src, line)?.ok_or_else(|| Error::adapter(src, line, "missing 'amount'"))?;
    Ok(cents / Decimal::new(100, 0))
}

fn cache_creation(v: Option<&Value>, src: &str, line: usize) -> Result<Vec<(String, u64)>> {
    let Some(m) = v.and_then(Value::as_object) else {
        if v.is_none_or(Value::is_null) {
            return Ok(Vec::new());
        }
        return Err(Error::adapter(src, line, "'cache_creation' must be an object"));
    };
    let five = num(m.get("ephemeral_5m_input_tokens"), src, line, 0)?;
    let one = num(m.get("ephemeral_1h_input_tokens"), src, line, 0)?;
    let mut out = Vec::new();
    if five > 0 {
        out.push(("5m".to_string(), five));
    }
    if one > 0 {
        out.push(("1h".to_string(), one));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn base_record(ts: i64, model: Option<Arc<str>>, tier: Option<Arc<str>>, line: usize) -> Record {
    let mut r = Record::new(ts, model.unwrap_or_else(|| Arc::from("unknown")));
    r.provider = Arc::from("anthropic");
    r.service_tier = tier.unwrap_or_else(|| Arc::from("default"));
    r.status = Status::Unknown;
    r.aggregate = true;
    r.source = Arc::from(SRC);
    r.line = line;
    r
}

fn legacy_usage(res: &Map<String, Value>, ts: i64, src: &str, line: usize) -> Result<Record> {
    let mut r = base_record(ts, nonempty(res.get("model")), nonempty(res.get("service_tier")), line);
    r.uncached_input_tokens = num(res.get("uncached_input_tokens"), src, line, 0)?;
    r.cache_read_tokens = num(res.get("cache_read_input_tokens"), src, line, 0)?;
    r.cache_write_tokens = cache_creation(res.get("cache_creation"), src, line)?;
    r.output_tokens = num(res.get("output_tokens"), src, line, 0)?;
    r.feature_tag = nonempty(res.get("workspace_id"));
    Ok(r)
}

fn beta_usage(row: &Map<String, Value>, ts: i64, src: &str, line: usize) -> Result<Record> {
    let usage = row
        .get("usage")
        .and_then(Value::as_object)
        .ok_or_else(|| Error::adapter(src, line, "missing 'usage' object"))?;
    let group = row.get("group").and_then(Value::as_object);
    let mut r = base_record(
        ts,
        group.and_then(|g| nonempty(g.get("model"))),
        group.and_then(|g| nonempty(g.get("service_tier"))),
        line,
    );
    r.uncached_input_tokens = num(usage.get("uncached_input_tokens"), src, line, 0)?;
    r.cache_read_tokens = num(usage.get("cache_read_input_tokens"), src, line, 0)?;
    r.cache_write_tokens = cache_creation(usage.get("cache_creation"), src, line)?;
    r.output_tokens = num(usage.get("output_tokens"), src, line, 0)?;
    r.request_count = num(usage.get("requests"), src, line, 1)?;
    r.feature_tag = group.and_then(|g| nonempty(g.get("workspace_id")));
    Ok(r)
}

fn legacy_cost(res: &Map<String, Value>, ts: i64, src: &str, line: usize) -> Result<Record> {
    check_currency(res.get("currency"), src, line)?;
    let dollars = cents_to_dollars(res.get("amount"), src, line)?;
    let mut r = base_record(ts, nonempty(res.get("model")), nonempty(res.get("service_tier")), line);
    r.provider_reported_cost = Some(dollars);
    r.feature_tag = nonempty(res.get("workspace_id"));
    Ok(r)
}

fn beta_cost(row: &Map<String, Value>, ts: i64, src: &str, line: usize) -> Result<Record> {
    let cost = row
        .get("cost")
        .and_then(Value::as_object)
        .ok_or_else(|| Error::adapter(src, line, "missing 'cost' object"))?;
    check_currency(cost.get("currency"), src, line)?;
    let dollars = cents_to_dollars(cost.get("amount"), src, line)?;
    let group = row.get("group").and_then(Value::as_object);
    let mut r = base_record(
        ts,
        group.and_then(|g| nonempty(g.get("model"))),
        group.and_then(|g| nonempty(g.get("service_tier"))),
        line,
    );
    r.provider_reported_cost = Some(dollars);
    r.request_count = num(cost.get("requests"), src, line, 1)?;
    r.feature_tag = group.and_then(|g| nonempty(g.get("workspace_id")));
    Ok(r)
}

fn page_records(obj: &Map<String, Value>, src: &str, line: usize, out: &mut Vec<Record>) -> Result<()> {
    let data = obj
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::adapter(src, line, "expected an Anthropic report page with 'data'"))?;
    for entry in data {
        let bucket = entry
            .as_object()
            .ok_or_else(|| Error::adapter(src, line, "report row must be an object"))?;
        let ts = parse_ts(bucket.get("starting_at"), src, line)?;
        match bucket.get("results") {
            Some(Value::Array(results)) => {
                for item in results {
                    let res = item
                        .as_object()
                        .ok_or_else(|| Error::adapter(src, line, "result must be an object"))?;
                    if res.contains_key("amount") {
                        out.push(legacy_cost(res, ts, src, line)?);
                    } else if res.contains_key("uncached_input_tokens")
                        || res.contains_key("output_tokens")
                        || res.contains_key("cache_creation")
                    {
                        out.push(legacy_usage(res, ts, src, line)?);
                    } else {
                        return Err(Error::adapter(src, line, "unrecognized legacy usage result"));
                    }
                }
            }
            Some(_) => return Err(Error::adapter(src, line, "'results' must be an array")),
            None => {
                if bucket.get("usage").is_some() {
                    out.push(beta_usage(bucket, ts, src, line)?);
                } else if bucket.get("cost").is_some() {
                    out.push(beta_cost(bucket, ts, src, line)?);
                } else {
                    return Err(Error::adapter(src, line, "unrecognized Anthropic report row"));
                }
            }
        }
    }
    Ok(())
}

fn is_anthropic_page(obj: &Map<String, Value>) -> bool {
    let Some(Value::Array(data)) = obj.get("data") else {
        return false;
    };
    for entry in data {
        if entry.get("starting_at").is_none() {
            continue;
        }
        let legacy = entry.get("results").is_some_and(Value::is_array);
        let beta = entry.get("usage").is_some_and(Value::is_object) || entry.get("cost").is_some_and(Value::is_object);
        if legacy || beta {
            return true;
        }
    }
    false
}

impl Adapter for AnthropicUsageAdapter {
    fn name(&self) -> &'static str {
        "anthropic_usage"
    }
    fn request_level(&self) -> bool {
        false
    }
    fn description(&self) -> &'static str {
        "Anthropic usage and cost report pages, legacy and beta Analytics API (aggregate)"
    }
    fn sniff(&self, _path: &Path, head: &str) -> bool {
        if let Some(Value::Object(obj)) = first_json_line(head) {
            if is_anthropic_page(&obj) {
                return true;
            }
        }
        head.contains("\"starting_at\"")
            && (head.contains("\"results\"") || head.contains("\"usage\"") || head.contains("\"cost\""))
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
