// SPDX-License-Identifier: Apache-2.0
//! Synthetic benchmark for the full report path.
//!
//! Usage:
//!   cargo run --release --example bench -- 1000000
//!
//! The parent writes N synthetic native records to a temp file, then runs
//! `<this binary> --report <usage> <out> <pricing>` under `/usr/bin/time -l` (macOS) or
//! `/usr/bin/time -v` (Linux). The child calls the same `cogsbeacon report` entry point as the CLI.

use serde_json::json;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

fn write_records(path: &Path, n: u64) -> std::io::Result<()> {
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

fn run_report(args: &[String]) -> ! {
    let (Some(usage), Some(out), Some(pricing)) = (args.get(2), args.get(3), args.get(4)) else {
        eprintln!("internal usage: bench --report USAGE OUT PRICING");
        std::process::exit(2);
    };
    let argv = vec![
        "cogsbeacon".to_string(),
        "report".to_string(),
        "--usage".to_string(),
        usage.clone(),
        "--pricing".to_string(),
        pricing.clone(),
        "--out".to_string(),
        out.clone(),
    ];
    let result = cogsbeacon::cli::execute(argv);
    if result.code != 0 {
        eprint!("{}{}", result.out, result.err);
    }
    std::process::exit(result.code);
}

fn peak_rss(stderr: &str) -> Option<u64> {
    if cfg!(target_os = "macos") {
        stderr.lines().find_map(|line| {
            let text = line.trim();
            let value = text.strip_suffix("maximum resident set size")?.trim();
            value.parse::<u64>().ok()
        })
    } else {
        stderr.lines().find_map(|line| {
            let value = line.trim().strip_prefix("Maximum resident set size (kbytes):")?;
            value.trim().parse::<u64>().ok().map(|kb| kb * 1024)
        })
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--report") {
        run_report(&args);
    }
    let Some(n) = args.get(1).and_then(|s| s.parse::<u64>().ok()) else {
        eprintln!("usage: cargo run --release --example bench -- N");
        std::process::exit(2);
    };

    let dir: PathBuf = std::env::temp_dir().join(format!("cogsbeacon-bench-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp benchmark dir");
    let usage = dir.join("usage.jsonl");
    let out = dir.join("out");
    let pricing = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pricing_test.json");

    let generate = Instant::now();
    write_records(&usage, n).expect("write synthetic records");
    let generate = generate.elapsed();

    let flag = if cfg!(target_os = "macos") { "-l" } else { "-v" };
    let exe = std::env::current_exe().expect("bench executable path");
    let start = Instant::now();
    let output = Command::new("/usr/bin/time")
        .arg(flag)
        .arg(&exe)
        .arg("--report")
        .arg(&usage)
        .arg(&out)
        .arg(&pricing)
        .output()
        .expect("/usr/bin/time is available");
    let wall = start.elapsed();

    if !output.status.success() {
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        eprintln!("report exited with {:?}", output.status.code());
        std::process::exit(1);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let rss = peak_rss(&stderr);
    println!("records: {n}");
    println!("generate: {:.2}s", generate.as_secs_f64());
    println!("report wall time: {:.2}s", wall.as_secs_f64());
    match rss {
        Some(bytes) => println!("peak RSS: {:.1} MiB ({bytes} bytes)", bytes as f64 / 1_048_576.0),
        None => println!("peak RSS: unavailable"),
    }
    let _ = std::fs::remove_dir_all(&dir);
    if rss.is_none() {
        eprintln!("could not parse peak RSS from /usr/bin/time {flag} output");
        std::process::exit(1);
    }
}
