// SPDX-License-Identifier: Apache-2.0
//! Regenerate the deterministic demo inputs in `examples/demo/`.
//!
//! Run from the repository root:
//!
//! ```text
//! cargo run --quiet --example make_demo
//! ```
//!
//! The data is fixed: seven days (2026-12-01 to 2026-12-07), three features, two models from the
//! bundled pricing snapshot, retries linked by idempotency keys, a cached support prompt, a
//! repeated summary prefix that is not cached, and a few failed calls. The base and head eval
//! runs trace the same 12 triage cases; head switches `triage` from claude-opus-4-8 to the
//! cheaper claude-opus-5-5 and passes 8 of 12 cases instead of 10.

use cogsbeacon::jsonutil::canonical;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::PathBuf;

const PROVIDER: &str = "anthropic";
const MODEL_PREMIUM: &str = "claude-opus-4-8";
const MODEL_CHEAPER: &str = "claude-opus-5-5";
const SUPPORT_PREFIX: &str = "8f2c-support-prompt-v3";
const SUMMARY_PREFIX: &str = "7b31-summary-prompt-v2";

const DEMO_TOML: &str = "\
[analysis]
window_days = 7

[finance]
monthly_revenue_usd = 250000
monthly_successes = 200000
monthly_requests = 1200000

[gates]
max_delta_monthly_usd = 500
max_cost_per_success_increase_pct = 10
max_waste_pct = 5
";

struct Rec {
    ts: String,
    model: &'static str,
    feature: &'static str,
    trace: String,
    uncached: u64,
    cache_read: u64,
    cache_write: u64,
    output: u64,
    status: &'static str,
    attempt: Option<u64>,
    key: Option<String>,
    error: Option<&'static str>,
    prefix: Option<&'static str>,
    latency: u64,
}

impl Rec {
    fn new(ts: String, trace: String, feature: &'static str, model: &'static str, latency: u64) -> Self {
        Self {
            ts,
            model,
            feature,
            trace,
            uncached: 0,
            cache_read: 0,
            cache_write: 0,
            output: 0,
            status: "ok",
            attempt: None,
            key: None,
            error: None,
            prefix: None,
            latency,
        }
    }

    fn value(&self) -> Value {
        let mut m = Map::new();
        m.insert("ts".to_string(), json!(self.ts));
        m.insert("provider".to_string(), json!(PROVIDER));
        m.insert("model".to_string(), json!(self.model));
        m.insert("feature_tag".to_string(), json!(self.feature));
        m.insert("trace_id".to_string(), json!(self.trace));
        m.insert("span_id".to_string(), json!(format!("s-{}", self.trace)));
        m.insert("status".to_string(), json!(self.status));
        m.insert("uncached_input_tokens".to_string(), json!(self.uncached));
        m.insert("output_tokens".to_string(), json!(self.output));
        m.insert("latency_ms".to_string(), json!(self.latency));
        if self.cache_read > 0 {
            m.insert("cache_read_tokens".to_string(), json!(self.cache_read));
        }
        if self.cache_write > 0 {
            m.insert("cache_write_tokens".to_string(), json!(self.cache_write));
        }
        if let Some(attempt) = self.attempt {
            m.insert("attempt".to_string(), json!(attempt));
        }
        if let Some(key) = &self.key {
            m.insert("idempotency_key".to_string(), json!(key));
        }
        if let Some(error) = self.error {
            m.insert("error_type".to_string(), json!(error));
        }
        if let Some(prefix) = self.prefix {
            m.insert("prefix_hash".to_string(), json!(prefix));
        }
        Value::Object(m)
    }
}

fn ts(day: u32, hour: u32, minute: u32, second: u32) -> String {
    format!("2026-12-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn build(head: bool) -> Vec<Value> {
    let triage_model = if head { MODEL_CHEAPER } else { MODEL_PREMIUM };
    let triage_out = if head { 300 } else { 250 };
    let triage_eval_out = if head { 600 } else { 500 };
    let mut out = Vec::new();

    for day in 1..=7u32 {
        // chat: four calls a day against one cacheable support prompt.
        for (i, (hour, minute)) in [(9u32, 0u32), (10, 30), (12, 15), (16, 45)].into_iter().enumerate() {
            let trace = format!("chat-{day}-{i}");
            let mut r = Rec::new(
                ts(day, hour, minute, 0),
                trace.clone(),
                "chat",
                MODEL_PREMIUM,
                420 + i as u64 * 35,
            );
            r.prefix = Some(SUPPORT_PREFIX);
            match i {
                0 => {
                    r.uncached = 260;
                    r.cache_write = 1800;
                    r.output = 210;
                    out.push(r.value());
                }
                _ if day == 2 && i == 1 => {
                    r.uncached = 70;
                    r.cache_read = 1800;
                    r.output = 0;
                    r.status = "rate_limited";
                    r.error = Some("rate_limit");
                    r.attempt = Some(1);
                    r.key = Some("chat-2026-12-02-1030".to_string());
                    out.push(r.value());
                    let mut retry = Rec::new(
                        ts(day, hour, minute, 5),
                        trace,
                        "chat",
                        MODEL_PREMIUM,
                        420 + i as u64 * 35,
                    );
                    retry.prefix = Some(SUPPORT_PREFIX);
                    retry.uncached = 70;
                    retry.cache_read = 1800;
                    retry.output = 205;
                    retry.attempt = Some(2);
                    retry.key = Some("chat-2026-12-02-1030".to_string());
                    out.push(retry.value());
                }
                _ => {
                    r.uncached = 70;
                    r.cache_read = 1800;
                    r.output = 205;
                    out.push(r.value());
                }
            }
        }

        // triage: three calls a day; head moves this feature to the cheaper model.
        for (i, (hour, minute)) in [(9u32, 30u32), (13, 30), (17, 30)].into_iter().enumerate() {
            let trace = format!("triage-{day}-{i}");
            let mut r = Rec::new(
                ts(day, hour, minute, 0),
                trace.clone(),
                "triage",
                triage_model,
                510 + i as u64 * 40,
            );
            if day == 4 && i == 1 {
                r.uncached = 1500;
                r.output = 0;
                r.status = "timeout";
                r.error = Some("upstream_timeout");
                r.attempt = Some(1);
                r.key = Some("triage-2026-12-04-1330".to_string());
                out.push(r.value());
                let mut retry = Rec::new(
                    ts(day, hour, minute, 8),
                    trace,
                    "triage",
                    triage_model,
                    510 + i as u64 * 40,
                );
                retry.uncached = 1500;
                retry.output = triage_out;
                retry.attempt = Some(2);
                retry.key = Some("triage-2026-12-04-1330".to_string());
                out.push(retry.value());
            } else if day == 6 && i == 2 {
                r.uncached = 1500;
                r.output = 0;
                r.status = "error";
                r.error = Some("validation_error");
                out.push(r.value());
            } else {
                r.uncached = 1500;
                r.output = triage_out;
                out.push(r.value());
            }
        }

        // summary: four calls a day against one repeated prefix that is never cached.
        for (i, (hour, minute)) in [(8u32, 30u32), (11, 30), (14, 30), (18, 30)].into_iter().enumerate() {
            let trace = format!("summary-{day}-{i}");
            let mut r = Rec::new(
                ts(day, hour, minute, 0),
                trace.clone(),
                "summary",
                MODEL_CHEAPER,
                360 + i as u64 * 30,
            );
            r.prefix = Some(SUMMARY_PREFIX);
            if day == 3 && i == 2 {
                r.uncached = 1600;
                r.output = 0;
                r.status = "timeout";
                r.error = Some("gateway_timeout");
                out.push(r.value());
            } else if day == 5 && i == 1 {
                r.uncached = 1600;
                r.output = 0;
                r.status = "error";
                r.error = Some("worker_crashed");
                r.attempt = Some(1);
                r.key = Some("summary-2026-12-05-1130".to_string());
                out.push(r.value());
                let mut retry = Rec::new(
                    ts(day, hour, minute, 6),
                    trace,
                    "summary",
                    MODEL_CHEAPER,
                    360 + i as u64 * 30,
                );
                retry.prefix = Some(SUMMARY_PREFIX);
                retry.uncached = 1600;
                retry.output = 180;
                retry.attempt = Some(2);
                retry.key = Some("summary-2026-12-05-1130".to_string());
                out.push(retry.value());
            } else {
                r.uncached = 1600;
                r.output = if day == 6 && i == 3 { 1400 } else { 180 };
                out.push(r.value());
            }
        }
    }

    // The eval run: 12 traced triage cases on day 7.
    for i in 1..=12u32 {
        let trace = format!("triage-eval-{i:02}");
        let mut r = Rec::new(
            ts(7, 20, (i - 1) * 3, 0),
            trace,
            "triage",
            triage_model,
            800 + i as u64 * 10,
        );
        r.uncached = 6000;
        r.output = triage_eval_out;
        out.push(r.value());
    }

    out.sort_by(|a, b| {
        let ta = a.get("ts").and_then(Value::as_str).unwrap_or_default();
        let tb = b.get("ts").and_then(Value::as_str).unwrap_or_default();
        ta.cmp(tb)
    });
    out
}

fn write_lines(path: &PathBuf, rows: &[Value], header: bool) -> std::io::Result<()> {
    let mut out = String::new();
    if header {
        out.push_str("{\"schema\":\"cogsbeacon/record@1\"}\n");
    }
    for row in rows {
        out.push_str(&canonical(row));
        out.push('\n');
    }
    fs::write(path, out)
}

fn evals(head: bool) -> Vec<Value> {
    let passed_through = if head { 8 } else { 10 };
    (1..=12u32)
        .map(|i| {
            json!({
                "case_id": format!("triage-eval-{i:02}"),
                "pass": i <= passed_through,
                "trace_id": format!("triage-eval-{i:02}"),
            })
        })
        .collect()
}

fn main() -> std::io::Result<()> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/demo");
    fs::create_dir_all(&dir)?;
    write_lines(&dir.join("usage-base.jsonl"), &build(false), true)?;
    write_lines(&dir.join("usage-head.jsonl"), &build(true), true)?;
    write_lines(&dir.join("evals-base.jsonl"), &evals(false), false)?;
    write_lines(&dir.join("evals-head.jsonl"), &evals(true), false)?;
    fs::write(dir.join("cogsbeacon.toml"), DEMO_TOML)?;
    eprintln!("wrote demo inputs to {}", dir.display());
    Ok(())
}
