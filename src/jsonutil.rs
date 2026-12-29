// SPDX-License-Identifier: Apache-2.0
//! Canonical JSON, hashing and decimal formatting shared by every module.
//!
//! Reports are `serde_json::Value` trees whose money values are already 6-dp decimal strings, so the
//! canonical form (sorted keys, no spaces) is the same bytes on every machine.

use crate::error::{Error, Result};
use rust_decimal::{Decimal, RoundingStrategy};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::io::Read;
use std::path::Path;
use std::str::FromStr;

pub fn parse_decimal(s: &str) -> Option<Decimal> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    Decimal::from_str(t).ok().or_else(|| Decimal::from_scientific(t).ok())
}

/// Six decimal places, banker's rounding, negative zero normalized.
pub fn dec_str(d: Decimal) -> String {
    let mut q = d.round_dp_with_strategy(6, RoundingStrategy::MidpointNearestEven);
    if q.is_zero() {
        q = Decimal::ZERO;
    }
    q.rescale(6);
    q.to_string()
}

pub fn dval(d: Decimal) -> Value {
    Value::String(dec_str(d))
}

pub fn oval(d: Option<Decimal>) -> Value {
    d.map_or(Value::Null, dval)
}

/// Parse a report number (string or JSON integer) back into a Decimal. Null and junk give None.
pub fn dec(v: &Value) -> Option<Decimal> {
    match v {
        Value::String(s) => parse_decimal(s),
        Value::Number(n) => parse_decimal(&n.to_string()),
        _ => None,
    }
}

pub(crate) fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub fn sha256_bytes(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    hex_lower(h.finalize().as_slice())
}

pub fn sha256_text(text: &str) -> String {
    sha256_bytes(text.as_bytes())
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut f = std::fs::File::open(path).map_err(|e| Error::input(format!("{}: {e}", path.display())))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex_lower(h.finalize().as_slice()))
}

fn write_str(out: &mut String, s: &str) {
    out.push_str(&serde_json::to_string(s).unwrap_or_else(|_| String::from("\"\"")));
}

fn sorted_keys(m: &serde_json::Map<String, Value>) -> Vec<&String> {
    let mut keys: Vec<&String> = m.keys().collect();
    keys.sort();
    keys
}

pub fn canonical(v: &Value) -> String {
    let mut out = String::new();
    write_canonical(&mut out, v);
    out
}

fn write_canonical(out: &mut String, v: &Value) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&n.to_string()),
        Value::String(s) => write_str(out, s),
        Value::Array(a) => {
            out.push('[');
            for (i, item) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(out, item);
            }
            out.push(']');
        }
        Value::Object(m) => {
            out.push('{');
            for (i, k) in sorted_keys(m).into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_str(out, k);
                out.push(':');
                write_canonical(out, &m[k]);
            }
            out.push('}');
        }
    }
}

/// Indent 2, sorted keys, trailing newline.
pub fn pretty(v: &Value) -> String {
    let mut out = String::new();
    write_pretty(&mut out, v, 0);
    out.push('\n');
    out
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn write_pretty(out: &mut String, v: &Value, depth: usize) {
    match v {
        Value::Array(a) if a.is_empty() => out.push_str("[]"),
        Value::Object(m) if m.is_empty() => out.push_str("{}"),
        Value::Array(a) => {
            out.push_str("[\n");
            for (i, item) in a.iter().enumerate() {
                indent(out, depth + 1);
                write_pretty(out, item, depth + 1);
                out.push_str(if i + 1 < a.len() { ",\n" } else { "\n" });
            }
            indent(out, depth);
            out.push(']');
        }
        Value::Object(m) => {
            out.push_str("{\n");
            let keys = sorted_keys(m);
            for (i, k) in keys.iter().enumerate() {
                indent(out, depth + 1);
                write_str(out, k);
                out.push_str(": ");
                write_pretty(out, &m[*k], depth + 1);
                out.push_str(if i + 1 < keys.len() { ",\n" } else { "\n" });
            }
            indent(out, depth);
            out.push('}');
        }
        other => write_canonical(out, other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn dec_str_rounds_half_even_and_pads() {
        assert_eq!(dec_str(Decimal::new(1, 0)), "1.000000");
        assert_eq!(dec_str(Decimal::new(5, 7)), "0.000000"); // 0.0000005 -> tie to even
        assert_eq!(dec_str(Decimal::new(15, 7)), "0.000002"); // 0.0000015 -> tie to even
        assert_eq!(dec_str(Decimal::new(-4, 8)), "0.000000"); // negative zero normalized
    }

    #[test]
    fn canonical_sorts_keys_and_pretty_matches_layout() {
        let v = json!({"b": [1, {"y": null, "x": true}], "a": "é\n", "e": {}, "f": []});
        assert_eq!(
            canonical(&v),
            "{\"a\":\"é\\n\",\"b\":[1,{\"x\":true,\"y\":null}],\"e\":{},\"f\":[]}"
        );
        assert!(pretty(&v).starts_with("{\n  \"a\": \"é\\n\",\n  \"b\": [\n    1,\n"));
        assert!(pretty(&v).ends_with("\"f\": []\n}\n"));
    }

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256_text("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
