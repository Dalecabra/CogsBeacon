// SPDX-License-Identifier: Apache-2.0
//! Shared deterministic workload for the benchmark and Linux scale test.
use serde_json::json;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

pub fn write_records(path: &Path, n: u64) -> std::io::Result<()> {
    let file = File::create(path)?;
    let mut out = BufWriter::new(file);
    let features = ["chat", "search", "extract", "support", "other"];
    for i in 0..n {
        let cached = if i % 7 == 0 { (500 + i % 9000) / 2 } else { 0 };
        let input = 500 + i % 9000;
        let status = match i % 23 {
            0 => "error",
            1 => "timeout",
            2 => "rate_limited",
            _ => "ok",
        };
        let mut record = json!({
            "ts": 1_767_225_600_i64 + i as i64,
            "provider": "acme",
            "model": if i % 5 == 0 { "acme-small" } else { "acme-large" },
            "uncached_input_tokens": input - cached,
            "cache_read_tokens": cached,
            "output_tokens": 40 + i % 700,
            "reasoning_tokens": i % 20,
            "status": status,
            "trace_id": format!("trace-{}", i / 6),
            "span_id": format!("span-{i}"),
            "feature_tag": features[(i as usize) % features.len()],
            "input_hash": format!("{:032x}", (i / 4) % 50_000),
            "prefix_hash": format!("{:032x}", (i / 32) % 2_000),
            "latency_ms": i % 1200,
            "service_tier": if i % 17 == 0 { "batch" } else { "default" }
        });
        if i % 11 == 0 {
            record["cache_write_tokens"] = json!({"5m": 128});
        }
        if status != "ok" {
            record["error_type"] = json!(status);
        }
        if i % 101 == 0 {
            record["idempotency_key"] = json!(format!("op-{}", i / 101));
        }
        serde_json::to_writer(&mut out, &record)?;
        out.write_all(b"\n")?;
    }
    out.flush()
}
