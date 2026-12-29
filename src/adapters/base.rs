// SPDX-License-Identifier: Apache-2.0
//! Adapter contract and helpers (docs/API.md). Adapters import only from here and `crate::model`.

use crate::error::{Error, Result};
use crate::jsonutil::{parse_decimal, sha256_text};
use crate::model::{Record, Status};
use crate::timeutil::{format_iso_micros, parse_iso};
use rust_decimal::Decimal;
use serde_json::{Map, Value, json};
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
pub use std::sync::Arc;

pub const PREFIX_CHARS: usize = 1024;
pub const HEAD_CHARS: usize = 4096;
pub const MAX_ID_LEN: usize = 200;

pub trait Adapter: Sync {
    fn name(&self) -> &'static str;
    /// false for aggregate billing/usage exports.
    fn request_level(&self) -> bool;
    fn description(&self) -> &'static str;
    /// Planned adapters ship as stubs that return false until their task replaces the file.
    fn built(&self) -> bool {
        true
    }
    /// `head` is the first 4,096 characters of the file. Cheap check, no full parse.
    fn sniff(&self, path: &Path, head: &str) -> bool;
    fn parse(&self, path: &Path) -> Result<Vec<Record>> {
        self.parse_stream(&mut Source::open(path)?)
    }
    /// Built-in readers implement this method. Existing path-only implementations
    /// can still be called with parse(path).
    fn parse_stream(&self, _source: &mut Source) -> Result<Vec<Record>> {
        Err(Error::input("this reader only supports parsing by path"))
    }
}

/// A single buffered open file for detection, parsing and provenance.
pub struct Source {
    pub name: String,
    pub reader: BufReader<HashingFile>,
    pub skipped_lines: usize,
}

pub struct HashingFile {
    file: std::fs::File,
    hash: sha2::Sha256,
}

impl Read for HashingFile {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        use sha2::Digest;
        let n = self.file.read(buf)?;
        self.hash.update(&buf[..n]);
        Ok(n)
    }
}

impl Source {
    pub fn open(path: &Path) -> Result<Self> {
        let file = std::fs::File::open(path).map_err(|e| Error::input(format!("{}: {e}", path.display())))?;
        Ok(Self {
            skipped_lines: 0,
            name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            reader: BufReader::with_capacity(
                16 * 1024,
                HashingFile {
                    file,
                    hash: Default::default(),
                },
            ),
        })
    }

    pub fn head(&mut self) -> Result<String> {
        let text = String::from_utf8_lossy(self.reader.fill_buf()?);
        Ok(text.trim_start_matches('\u{feff}').chars().take(HEAD_CHARS).collect())
    }

    /// Called only after the parser reaches EOF, including trailing whitespace.
    pub fn digest(self) -> String {
        use sha2::Digest;
        crate::jsonutil::hex_lower(self.reader.into_inner().hash.finalize().as_slice())
    }
}

pub fn read_head(path: &Path) -> Result<String> {
    Source::open(path)?.head()
}

fn repr(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "None".to_string(),
        Some(Value::Bool(true)) => "True".to_string(),
        Some(Value::Bool(false)) => "False".to_string(),
        Some(other) => other.to_string(),
    }
}

fn int_to_micros(v: i128, src: &str, line: usize) -> Result<i64> {
    let magnitude = v.unsigned_abs();
    let us: i128 = if magnitude > 100_000_000_000_000_000 {
        v / 1000
    } else if magnitude > 100_000_000_000_000 {
        v
    } else if magnitude > 100_000_000_000 {
        v * 1000
    } else {
        v * 1_000_000
    };
    i64::try_from(us).map_err(|_| Error::adapter(src, line, "timestamp out of range"))
}

/// ISO-8601 (naive = UTC) or epoch seconds/ms/us/ns, as numbers or numeric strings -> UTC microseconds.
pub fn parse_ts(value: Option<&Value>, src: &str, line: usize) -> Result<i64> {
    let ts = parse_timestamp(value, src, line)?;
    use crate::timeutil::{MICROS_PER_DAY, days_from_civil};
    let day = ts.div_euclid(MICROS_PER_DAY);
    if !(days_from_civil(1, 1, 1)..days_from_civil(10000, 1, 1)).contains(&day) {
        return Err(Error::adapter(src, line, "timestamp outside years 0001 to 9999"));
    }
    Ok(ts)
}

fn parse_timestamp(value: Option<&Value>, src: &str, line: usize) -> Result<i64> {
    match value {
        None | Some(Value::Null) | Some(Value::Bool(_)) => Err(Error::adapter(
            src,
            line,
            format!("missing or invalid timestamp {}", repr(value)),
        )),
        Some(Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                int_to_micros(i128::from(i), src, line)
            } else if let Some(u) = n.as_u64() {
                int_to_micros(i128::from(u), src, line)
            } else {
                let f = n.as_f64().unwrap_or(f64::NAN);
                if !f.is_finite() {
                    return Err(Error::adapter(src, line, "timestamp is not finite"));
                }
                if f.abs() > 1e11 {
                    int_to_micros(f as i128, src, line)
                } else {
                    Ok((f * 1_000_000.0).round_ties_even() as i64)
                }
            }
        }
        Some(Value::String(s)) => {
            let t = s.trim();
            if !t.is_empty() && t.strip_prefix('-').unwrap_or(t).bytes().all(|b| b.is_ascii_digit()) {
                return match t.parse::<i128>() {
                    Ok(i) => int_to_micros(i, src, line),
                    Err(_) => Err(Error::adapter(src, line, "timestamp out of range")),
                };
            }
            parse_iso(t).ok_or_else(|| Error::adapter(src, line, "unparseable timestamp"))
        }
        Some(_) => Err(Error::adapter(src, line, "unsupported timestamp type")),
    }
}

fn int_err(field: &str, src: &str, line: usize, detail: &str) -> Error {
    Error::adapter(src, line, format!("{field} {detail}"))
}

/// Non-negative integer. Missing, null and "" give `default`. Rejects bools, negatives and fractions.
pub fn to_int(value: Option<&Value>, field: &str, src: &str, line: usize, default: u64) -> Result<u64> {
    match value {
        None | Some(Value::Null) => Ok(default),
        Some(Value::String(s)) if s.is_empty() => Ok(default),
        Some(Value::Bool(_)) => Err(int_err(field, src, line, "must be an integer")),
        Some(Value::Number(n)) => {
            if let Some(u) = n.as_u64() {
                Ok(u)
            } else if let Some(i) = n.as_i64() {
                Err(int_err(field, src, line, &format!("is negative ({i})")))
            } else {
                let f = n.as_f64().unwrap_or(f64::NAN);
                if f.is_finite() && f.fract() == 0.0 && f < u64::MAX as f64 {
                    if f < 0.0 {
                        Err(int_err(field, src, line, &format!("is negative ({f})")))
                    } else {
                        Ok(f as u64)
                    }
                } else {
                    Err(int_err(field, src, line, &format!("must be an integer, got {f}")))
                }
            }
        }
        Some(Value::String(s)) => s
            .trim()
            .parse::<u64>()
            .map_err(|_| int_err(field, src, line, "must be a non-negative integer")),
        Some(_) => Err(int_err(field, src, line, "must be an integer")),
    }
}

pub fn to_opt_int(value: Option<&Value>, field: &str, src: &str, line: usize) -> Result<Option<u64>> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.is_empty() => Ok(None),
        v => Ok(Some(to_int(v, field, src, line, 0)?)),
    }
}

pub fn to_decimal(value: Option<&Value>, field: &str, src: &str, line: usize) -> Result<Option<Decimal>> {
    let s = match value {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(s)) if s.is_empty() => return Ok(None),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return Err(Error::adapter(src, line, format!("{field} must be a number"))),
    };
    let d = parse_decimal(&s).ok_or_else(|| Error::adapter(src, line, format!("{field} must be a number")))?;
    if d < Decimal::ZERO {
        return Err(Error::adapter(src, line, format!("{field} must be finite and >= 0")));
    }
    Ok(Some(d))
}

/// Trimmed string (max 200 chars). Strings and integers only; anything else, and empty, gives None.
pub fn to_opt_str(value: Option<&Value>) -> Option<Arc<str>> {
    let raw = match value {
        Some(Value::String(s)) => s.as_str(),
        Some(Value::Number(n)) if n.is_i64() || n.is_u64() => return to_opt_owned_str(n.to_string()),
        _ => return None,
    };
    to_opt_owned_str(raw.to_string())
}

fn to_opt_owned_str(raw: String) -> Option<Arc<str>> {
    let s: String = raw.trim().chars().take(MAX_ID_LEN).collect();
    if s.is_empty() { None } else { Some(Arc::from(s)) }
}

/// Generic status mapping. Adapters with richer semantics should map explicitly first.
pub fn normalize_status(value: Option<&Value>) -> Status {
    let s = match value {
        Some(Value::String(s)) => s.trim().to_lowercase(),
        Some(Value::Number(n)) if n.is_i64() || n.is_u64() => n.to_string(),
        _ => return Status::Unknown,
    };
    let three_digits = s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit());
    let first = s.as_bytes().first().copied().unwrap_or(b' ');
    match s.as_str() {
        "ok" | "success" | "succeeded" | "completed" | "complete" | "status_code_ok" | "200" => return Status::Ok,
        _ => {}
    }
    if three_digits && first == b'2' {
        return Status::Ok;
    }
    match s.as_str() {
        "timeout" | "timed_out" | "deadline_exceeded" | "408" | "504" => Status::Timeout,
        "rate_limited"
        | "ratelimited"
        | "throttled"
        | "throttling"
        | "throttlingexception"
        | "too_many_requests"
        | "429"
        | "resource_exhausted" => Status::RateLimited,
        "error" | "failed" | "failure" | "status_code_error" | "exception" | "cancelled" | "canceled" => Status::Error,
        _ if three_digits && (first == b'4' || first == b'5') => Status::Error,
        _ => Status::Unknown,
    }
}

/// (input_hash, prefix_hash). Call, keep the hashes, drop the text immediately.
pub fn text_hashes(text: &str) -> (String, String) {
    let full = sha256_text(text)[..32].to_string();
    let prefix: String = text.chars().take(PREFIX_CHARS).collect();
    (full, sha256_text(&prefix)[..32].to_string())
}

/// For sources whose input count INCLUDES cached tokens (OpenAI, OTel GenAI, most gateways).
pub fn uncached_from_inclusive(
    total_input: u64,
    cache_read: u64,
    cache_write: u64,
    src: &str,
    line: usize,
) -> Result<u64> {
    total_input
        .checked_sub(cache_read)
        .and_then(|n| n.checked_sub(cache_write))
        .ok_or_else(|| Error::adapter(src, line, "cached tokens exceed input tokens"))
}

pub(crate) fn write_total(writes: &[(String, u64)], src: &str, line: usize) -> Result<u64> {
    writes
        .iter()
        .try_fold(0u64, |a, (_, n)| a.checked_add(*n))
        .ok_or_else(|| Error::adapter(src, line, "cache write token overflow"))
}

/// Accepts an integer (ttl "default") or {ttl: tokens}. Drops zero entries; sorted.
pub fn cache_writes(value: Option<&Value>, src: &str, line: usize) -> Result<Vec<(String, u64)>> {
    let mut items: Vec<(String, u64)> = match value {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::String(s)) if s.is_empty() => return Ok(Vec::new()),
        Some(Value::Object(m)) => {
            let mut v = Vec::new();
            for (k, x) in m {
                v.push((
                    k.clone(),
                    to_int(Some(x), &format!("cache_write_tokens.{k}"), src, line, 0)?,
                ));
            }
            v
        }
        other => vec![(
            "default".to_string(),
            to_int(other, "cache_write_tokens", src, line, 0)?,
        )],
    };
    items.retain(|(_, n)| *n > 0);
    items.sort();
    Ok(items)
}

/// Calls `f(line, object)` for each record of a JSON array, one JSON document, or JSONL.
///
/// JSONL is streamed one line at a time so a large file is never held in memory alongside the
/// parsed records. Arrays and multi-line single documents still take the whole-document path.
pub fn each_json(path: &Path, src: &str, f: impl FnMut(usize, Value) -> Result<()>) -> Result<()> {
    each_json_stream(&mut Source::open(path)?.reader, src, f)
}

pub fn each_json_stream(
    reader: &mut dyn BufRead,
    src: &str,
    mut f: impl FnMut(usize, Value) -> Result<()>,
) -> Result<()> {
    let mut line = String::new();
    let mut line_no = 0usize;
    let mut acc = String::new();
    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| Error::input(format!("{src}: {e}")))?;
        if n == 0 {
            return Ok(());
        }
        line_no += 1;
        if line_no == 1 {
            if let Some(rest) = line.strip_prefix('\u{feff}') {
                line = rest.to_string();
            }
        }
        if line.trim().is_empty() {
            acc.push_str(&line);
            continue;
        }
        let stripped = line.trim_start();
        if stripped.starts_with('[') {
            acc.push_str(&line);
            reader
                .read_to_string(&mut acc)
                .map_err(|e| Error::input(format!("{src}: {e}")))?;
            let items: Vec<Value> = serde_json::from_str(&acc)
                .map_err(|e| Error::adapter(src, e.line().max(1), format!("invalid JSON: {e}")))?;
            for (i, v) in items.into_iter().enumerate() {
                f(i + 1, v)?;
            }
            return Ok(());
        }
        if stripped.starts_with('{') {
            if let Ok(whole) = serde_json::from_str::<Value>(&line) {
                // One object at EOF is the "single JSON document" path and keeps line 1; a
                // JSONL stream keeps each record's real line number (blank lines included).
                let no_more = reader
                    .fill_buf()
                    .map(|b| b.iter().all(|c| c.is_ascii_whitespace()))
                    .unwrap_or(false);
                f(if no_more { 1 } else { line_no }, whole)?;
                return each_json_line_stream(reader, line_no, src, &mut f);
            }
            acc.push_str(&line);
            reader
                .read_to_string(&mut acc)
                .map_err(|e| Error::input(format!("{src}: {e}")))?;
            if let Ok(whole) = serde_json::from_str::<Value>(&acc) {
                return f(1, whole);
            }
            for (i, raw) in acc.lines().enumerate() {
                if raw.trim().is_empty() {
                    continue;
                }
                let v: Value = serde_json::from_str(raw)
                    .map_err(|e| Error::adapter(src, i + 1, format!("invalid JSON line: {e}")))?;
                f(i + 1, v)?;
            }
            return Ok(());
        }
        let v: Value =
            serde_json::from_str(&line).map_err(|e| Error::adapter(src, line_no, format!("invalid JSON line: {e}")))?;
        f(line_no, v)?;
        return each_json_line_stream(reader, line_no, src, &mut f);
    }
}

fn each_json_line_stream(
    reader: &mut dyn BufRead,
    mut line_no: usize,
    src: &str,
    f: &mut impl FnMut(usize, Value) -> Result<()>,
) -> Result<()> {
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| Error::input(format!("{src}: {e}")))?;
        if n == 0 {
            return Ok(());
        }
        line_no += 1;
        if line.trim().is_empty() {
            continue;
        }
        let v: Value =
            serde_json::from_str(&line).map_err(|e| Error::adapter(src, line_no, format!("invalid JSON line: {e}")))?;
        f(line_no, v)?;
    }
}

pub fn first_json_line(head: &str) -> Option<Value> {
    let line = head.lines().find(|l| !l.trim().is_empty())?;
    serde_json::from_str(line).ok()
}

/// Stable, fully explicit form used by `expected.jsonl` fixtures and `scripts/dump_records`.
pub fn record_to_value(r: &Record) -> Value {
    let mut writes = Map::new();
    for (k, n) in &r.cache_write_tokens {
        writes.insert(k.clone(), json!(n));
    }
    json!({
        "ts": format_iso_micros(r.ts),
        "provider": r.provider.as_ref(),
        "model": r.model.as_ref(),
        "uncached_input_tokens": r.uncached_input_tokens,
        "cache_read_tokens": r.cache_read_tokens,
        "cache_write_tokens": Value::Object(writes),
        "output_tokens": r.output_tokens,
        "reasoning_tokens": r.reasoning_tokens,
        "service_tier": r.service_tier.as_ref(),
        "status": r.status.as_str(),
        "request_count": r.request_count,
        "aggregate": r.aggregate,
        "trace_id": r.trace_id.as_deref(),
        "span_id": r.span_id.as_deref(),
        "attempt": r.attempt,
        "idempotency_key": r.idempotency_key.as_deref(),
        "input_hash": r.input_hash.as_deref(),
        "prefix_hash": r.prefix_hash.as_deref(),
        "error_type": r.error_type.as_deref(),
        "latency_ms": r.latency_ms,
        "feature_tag": r.feature_tag.as_deref(),
        "region": r.region.as_deref(),
        "provider_reported_cost": r.provider_reported_cost.map(|d| d.to_string()),
        "source": r.source.as_ref(),
    })
}
