// SPDX-License-Identifier: Apache-2.0
//! Regression tests for the v0.2 hardening review.
mod common;
use common::*;
use serde_json::json;
#[test]
fn share_survives_hostile_report_digest() {
    use cogsbeacon::share::{ShareFormat::*, render_share};
    let mut report = basic_report();
    for hash in ["aééééééé", "BAD`", &"B".repeat(64), ""] {
        report["integrity"]["report_sha256"] = json!(hash);
        for fmt in [Markdown, Text, Json] {
            let s = render_share(&report, fmt).unwrap();
            assert!(s.contains("unverified"), "{fmt:?}");
            assert!(!s.contains("aéé"));
        }
    }
    report["integrity"]["report_sha256"] = json!("0".repeat(64));
    for fmt in [Markdown, Text, Json] {
        assert!(render_share(&report, fmt).unwrap().contains("mismatch"));
    }
    assert!(render_share(&basic_report(), Text).unwrap().contains("verified"));
}

#[test]
fn timestamps_out_of_range_rejected() {
    use cogsbeacon::adapters::base::parse_ts;
    for ts in [
        json!(-62135596801i64),
        json!(-1e30),
        json!("9999-12-31T23:59:59-01:00"),
        json!("0001-01-01T00:00:00+01:00"),
        json!("9223372036854775807000"),
    ] {
        let err = parse_ts(Some(&ts), "log", 42).unwrap_err();
        assert!(err.to_string().contains("log:42"));
    }
    for ts in ["0001-01-01T00:00:00Z", "9999-12-31T23:59:59.999999Z"] {
        assert!(parse_ts(Some(&json!(ts)), "input", 1).is_ok());
    }
}

#[test]
fn token_totals_never_wrap() {
    use cogsbeacon::inputs::load_usage;
    let dir = tmpdir();
    for row in [
        json!({"input_tokens":1e30}),
        json!({"input_tokens":"18446744073709551616"}),
        json!({"input_tokens":u64::MAX, "output_tokens":1}),
        json!({"input_tokens":2,"cache_read_tokens":u64::MAX,"cache_write_tokens":1}),
        json!({"input_tokens":0,"uncached_input_tokens":u64::MAX,"cache_read_tokens":1}),
        json!({"uncached_input_tokens":0,"cache_write_tokens":{"1h":u64::MAX,"5m":1}}),
    ] {
        let mut r = json!({"ts":1767225600,"model":"acme-large"});
        r.as_object_mut().unwrap().extend(row.as_object().unwrap().clone());
        let path = write_rows(&dir, "overflow.jsonl", &[r]);
        assert!(load_usage(&format!("jsonl={}", path.display())).is_err());
    }
    for field in ["input_tokens", "request_count"] {
        let row = json!({"ts":1767225600,"model":"acme-large","input_tokens":1,field:u64::MAX});
        let path = write_rows(&dir, "overflow.jsonl", &[row.clone(), row]);
        let (code, _, _) = run_cli(&[
            "report",
            "--usage",
            path.to_str().unwrap(),
            "--pricing",
            pricing_path().to_str().unwrap(),
            "--out",
            dir.to_str().unwrap(),
        ]);
        assert_eq!(code, 2);
    }
}

#[test]
fn decimal_extremes_do_not_panic() {
    use cogsbeacon::compare::compare;
    use rust_decimal::Decimal;
    let mut a = basic_report();
    let mut b = a.clone();
    a["outcomes"]["value"] = json!(Decimal::MIN.to_string());
    b["outcomes"]["value"] = json!(Decimal::MAX.to_string());
    let cmp = compare(&a, &b, &cfg(None));
    assert_eq!(cmp["cost_per_success"]["label"], "NOT_AVAILABLE");
    let d = tmpdir();
    let row = json!({"model":"acme-large","ts":1767225600,"input_tokens":1,"cost":Decimal::MAX.to_string()});
    let huge = write_rows(&d, "huge.jsonl", &[row.clone(), row]);
    let case = json!({"case_id":"c","pass":true,"cost":Decimal::MAX.to_string()});
    let eval = write_rows(&d, "eval.jsonl", &[case.clone(), case]);
    let normal = fixtures().join("usage_basic.jsonl");
    for (flag, path) in [
        ("--usage", huge.as_path()),
        ("--billing", huge.as_path()),
        ("--evals", eval.as_path()),
    ] {
        let (code, _, err) = run_cli(&[
            "report",
            "--pricing",
            pricing_path().to_str().unwrap(),
            "--usage",
            normal.to_str().unwrap(),
            flag,
            path.to_str().unwrap(),
            "--out",
            d.to_str().unwrap(),
        ]);
        assert_eq!(code, 2, "{flag} {err}");
        assert!(err.contains("overflow"));
    }
}

#[test]
fn extreme_rate_is_an_input_error() {
    let d = tmpdir();
    let p = d.join("rates.json");
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(pricing_path()).unwrap()).unwrap();
    v["models"][0]["input"] = json!(rust_decimal::Decimal::MAX.to_string());
    std::fs::write(&p, v.to_string()).unwrap();
    let (code, _, err) = run_cli(&[
        "report",
        "--usage",
        fixtures().join("usage_basic.jsonl").to_str().unwrap(),
        "--pricing",
        p.to_str().unwrap(),
        "--out",
        d.to_str().unwrap(),
    ]);
    assert_eq!(code, 2);
    assert!(err.contains("overflow"), "{err}");
}

#[test]
fn config_extremes_are_safe() {
    let mut config = cfg(None);
    let usage = fixtures().join("usage_basic.jsonl");
    config.retry_window_seconds = i64::MAX as u64;
    let a = report_for(&[&usage], &[], &config, None, &[]);
    config.retry_window_seconds = u64::MAX;
    let b = report_for(&[&usage], &[], &config, None, &[]);
    for report in [a, b] {
        assert_eq!(report["waste"]["measured_total"], "0.016500");
        let retry = report["waste"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == "retry_duplication")
            .unwrap();
        assert_eq!(retry["cost"], "0.004125");
    }
}

#[test]
fn render_tolerates_short_model_key() {
    let mut report = basic_report();
    for key in [json!(null), json!([]), json!(["short"]), json!(["x", "y"])] {
        report["summary"]["by_model"][0]["key"] = key;
        assert!(cogsbeacon::render::render(&report).starts_with(cogsbeacon::render::MARKER));
        assert!(cogsbeacon::html::render_html(&report).contains("Reasoning cost share"));
    }
}

#[test]
fn edited_baseline_is_rejected_everywhere() {
    let d = tmpdir();
    let mut original = basic_report();
    let valid = golden().join("basic/report.json");
    let bad = d.join("edited.json");
    original["summary"]["requests"] = json!(99);
    std::fs::write(&bad, original.to_string()).unwrap();
    let bad = bad.to_str().unwrap();
    let valid = valid.to_str().unwrap();
    for (a, b) in [(bad, valid), (valid, bad)] {
        let (code, _, e) = run_cli(&["compare", a, b]);
        assert_eq!(code, 2);
        assert!(e.contains("integrity"));
    }
    let usage = fixtures().join("usage_basic.jsonl");
    let price = pricing_path();
    let args = [
        "--usage",
        usage.to_str().unwrap(),
        "--pricing",
        price.to_str().unwrap(),
        "--baseline",
        bad,
    ];
    let (code, _, _) = run_cli(&[&["report", "--out", d.to_str().unwrap()][..], &args].concat());
    assert_eq!(code, 2);
    let (code, out, _) = run_cli(&[&["verify", valid][..], &args].concat());
    assert_eq!(code, 1);
    assert!(out.contains("FAIL baseline") && out.contains("integrity"), "{out}");
    let u = cogsbeacon::inputs::load_usage(usage.to_str().unwrap()).unwrap();
    assert!(cogsbeacon::analyze::build(&[u], &[], &[], &book(), &cfg(None), Some(&original)).is_err());
}

#[test]
fn verify_explains_version_mismatch() {
    let mut r = basic_report();
    r["tool"]["version"] = json!("0.0.1");
    r["integrity"]["report_sha256"] = json!(cogsbeacon::analyze::report_hash(&r));
    let p = tmpdir().join("old.json");
    std::fs::write(&p, r.to_string()).unwrap();
    let (code, out, _) = run_cli(&[
        "verify",
        p.to_str().unwrap(),
        "--usage",
        fixtures().join("usage_basic.jsonl").to_str().unwrap(),
        "--pricing",
        pricing_path().to_str().unwrap(),
    ]);
    assert_eq!(code, 1);
    assert!(out.contains("FAIL version"), "{out}");
}

#[test]
fn compare_flags_incomparable_reports() {
    use cogsbeacon::compare::compare;
    let b = basic_report();
    for pointer in [
        "/provenance/pricing/sha256",
        "/provenance/config_sha256",
        "/tool/version",
    ] {
        let mut h = b.clone();
        *h.pointer_mut(pointer).unwrap() = json!("changed");
        let c = compare(&b, &h, &cfg(None));
        assert_eq!(c["cost_per_success"]["label"], "ESTIMATED");
        assert!(c["cost_per_success"]["note"].as_str().unwrap().contains("differ"));
    }
    let c = compare(&b, &b, &cfg(None));
    assert_eq!(c["cost_per_success"]["label"], "MEASURED");
    assert!(c["cost_per_success"].get("note").is_none());
}

#[test]
fn money_and_pct_boundaries() {
    use cogsbeacon::render::{money, pct, pts};
    assert_eq!(money(&json!("0.99995"), false), "$1.00");
    assert_eq!(money(&json!("-0.99995"), true), "-$1.00");
    assert_eq!(money(&json!("0.99994"), false), "$0.9999");
    assert_eq!(pct(&json!("-0.05"), true), "0.0%");
    assert_eq!(pts(&json!("-0.005")), "0.00 pts");
}

#[test]
fn blank_match_prefix_is_rejected() {
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(pricing_path()).unwrap()).unwrap();
    for bad in ["   ", " ab ", " é "] {
        v["models"][0]["match_prefixes"] = json!([bad]);
        assert!(cogsbeacon::pricing::load_pricebook_bytes(v.to_string().as_bytes(), "price").is_err());
    }
}

#[test]
fn window_days_boundaries() {
    let d = tmpdir();
    for (end, days) in [
        ("0001-01-01T22:59:59.999999Z", json!(null)),
        ("0001-01-01T23:00:00Z", json!(1)),
        ("0001-01-02T00:00:00Z", json!(1)),
        ("0001-01-02T00:00:00.000001Z", json!(2)),
        ("9999-01-01T00:00:00.000001Z", json!(3651695)),
    ] {
        let rows = ["0001-01-01", end].map(|ts| json!({"ts":ts,"input_tokens":10,"model":"acme-large"}));
        let p = write_rows(&d, "span.jsonl", &rows);
        assert_eq!(report_for(&[&p], &[], &cfg(None), None, &[])["window"]["days"], days);
    }
}

#[test]
fn focus_neutralises_formula_cells() {
    let p = fixtures().join("usage_basic.jsonl");
    let mut inputs = vec![cogsbeacon::inputs::load_usage(p.to_str().unwrap()).unwrap()];
    inputs[0].records.truncate(1);
    for lead in ['=', '+', '-', '@', '\t', '\r'] {
        let field = format!("{lead}value");
        let r = &mut inputs[0].records[0];
        r.provider = field.clone().into();
        r.region = Some(field.clone().into());
        let csv = cogsbeacon::focus::export_focus_csv(&inputs, &book()).unwrap().csv;
        let row = csv::Reader::from_reader(csv.as_bytes())
            .records()
            .next()
            .unwrap()
            .unwrap();
        for field in ["ProviderName", "SkuId", "RegionId"] {
            let column = cogsbeacon::focus::FOCUS_HEADERS
                .iter()
                .position(|name| *name == field)
                .unwrap();
            assert!(row[column].starts_with('\''), "{column}");
        }
        assert_eq!(&row[1], "0.003000");
    }
}
#[test]
fn markdown_payloads_stay_inert() {
    use cogsbeacon::{
        render::esc,
        share::{ShareFormat, render_share},
    };
    let text = "HTTP://abc WWW.domain &commat;name abc://host www.foo";
    let mut report = basic_report();
    report["provenance"]["pricing"]["snapshot_id"] = json!(text);
    for output in [esc(text, 100), render_share(&report, ShareFormat::Markdown).unwrap()] {
        assert!(!output.contains("://"));
        assert!(!output.to_ascii_lowercase().contains("www."));
        assert!(output.contains("&amp;commat;"));
    }
}

#[test]
fn control_and_bidi_chars_neutralised() {
    use cogsbeacon::{
        html::esc_html,
        render::esc,
        share::{ShareFormat, render_share},
    };
    for ch in [
        '\0', '\x1b', '\t', '\r', '\n', '\x7f', '\u{85}', '\u{61c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202e}',
        '\u{2066}', '\u{2069}',
    ] {
        let raw = format!("hi{ch}there");
        let mut report = basic_report();
        report["provenance"]["pricing"]["snapshot_id"] = json!(raw);
        for output in [
            esc_html(&raw),
            esc(&raw, 90),
            render_share(&report, ShareFormat::Text).unwrap(),
            render_share(&report, ShareFormat::Markdown).unwrap(),
        ] {
            assert!(output.contains("hi\u{fffd}there"), "U+{:04X}", ch as u32);
        }
    }
    let (_, _, err) = run_cli(&["report", "--usage", "bad\u{1b}file.jsonl"]);
    assert!(!err.contains('\x1b'));
}

#[test]
fn digest_covers_the_stream_that_was_parsed() {
    use cogsbeacon::adapters::{base::Source, get};
    use cogsbeacon::jsonutil::sha256_bytes;
    let dir = tmpdir();
    let path = dir.join("a.jsonl");
    let data = format!(
        "\u{feff}{{\"ts\":1767225600,\"model\":\"x\",\"input_tokens\":7}}\r\n{}",
        "\r\n".repeat(12000)
    );
    std::fs::write(&path, &data).unwrap();
    let mut source = Source::open(&path).unwrap();
    assert!(source.head().unwrap().starts_with('{'));
    std::fs::rename(&path, dir.join("old")).unwrap();
    std::fs::write(&path, b"replacement").unwrap();
    let rows = get("jsonl").unwrap().parse_stream(&mut source).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].uncached_input_tokens, 7);
    assert_eq!(source.digest(), sha256_bytes(data.as_bytes()));
}

#[test]
fn empty_inputs_never_pass_silently() {
    let d = tmpdir();
    let p = d.join("empty.jsonl");
    std::fs::write(&p, " \n").unwrap();
    let price = pricing_path();
    let run = |usage: &str| {
        run_cli(&[
            "report",
            "--usage",
            usage,
            "--pricing",
            price.to_str().unwrap(),
            "--out",
            d.to_str().unwrap(),
        ])
    };
    let (code, _, e) = run(p.to_str().unwrap());
    assert_eq!(code, 2);
    assert!(e.contains("empty.jsonl") && e.contains("empty input"), "{e}");
    for (format, body, skipped) in [
        ("bedrock", "{}\n{}\n", 2),
        ("otel", "{}", 1),
        ("jsonl", "[]", 0),
        (
            "jsonl",
            "{\"ts\":1767225600,\"model\":\"missing\",\"input_tokens\":2}",
            0,
        ),
    ] {
        std::fs::write(&p, body).unwrap();
        let (code, _, err) = run(&format!("{format}={}", p.display()));
        assert_eq!(code, 0, "{err}");
        let r: serde_json::Value = serde_json::from_slice(&std::fs::read(d.join("report.json")).unwrap()).unwrap();
        assert_eq!(r["gates"]["verdict"], "WARN");
        assert_eq!(r["summary"]["effective_cost"]["label"], "NOT_AVAILABLE");
        assert!(r["summary"]["effective_cost"]["value"].is_null());
        assert_eq!(r["headline"]["cost_per_success"]["label"], "NOT_AVAILABLE");
        assert_eq!(r["summary"]["skipped_lines"].as_u64().unwrap_or(0), skipped);
        assert!(!r["waste"]["items"].to_string().contains("only aggregate"));
    }
    assert!(basic_report()["summary"].get("skipped_lines").is_none());
}

#[test]
fn diagnostics_keep_input_values_private() {
    let d = tmpdir();
    let p = d.join("private.jsonl");
    let valid = fixtures().join("usage_basic.jsonl");
    let mut bad = Vec::new();
    for (flag, body) in [
        ("--evals", format!(r#"{{"case_id":"c","passed":"{SECRET}"}}"#)),
        (
            "--evals",
            format!(r#"{{"case_id":"c","passed":true,"cost":"{SECRET}"}}"#),
        ),
        (
            "--usage",
            format!(r#"{{"ts":"bad","model":"m","input_tokens":1,"input_text":"{SECRET}"}}"#),
        ),
        ("--config", format!("broken = {SECRET}")),
        (
            "--pricing",
            std::fs::read_to_string(pricing_path())
                .unwrap()
                .replace("\"3.00\"", &format!("\"{SECRET}\"")),
        ),
    ] {
        std::fs::write(&p, body).unwrap();
        let (code, out, err) = run_cli(&[
            "report",
            "--usage",
            valid.to_str().unwrap(),
            flag,
            p.to_str().unwrap(),
            "--out",
            d.to_str().unwrap(),
        ]);
        assert_eq!(code, 2, "{flag}");
        if err.contains(SECRET) || out.contains(SECRET) {
            bad.push(flag);
        }
    }
    assert!(bad.is_empty(), "values echoed by {bad:?}");
}

#[cfg(target_os = "linux")]
mod linux_scale {
    use super::common::{pricing_path, run_cli, tmpdir};
    const BUDGET_BYTES: u64 = 1_000_000_000;

    mod generator {
        include!("../examples/bench/generator.rs");
    }

    #[test]
    #[ignore = "one million native records, run with --release on Linux"]
    fn million_records_stay_within_budget() {
        let d = tmpdir();
        let usage = d.join("scale.jsonl");
        generator::write_records(&usage, 1_000_000).unwrap();
        let start = std::time::Instant::now();
        let (code, _, err) = run_cli(&[
            "report",
            "--usage",
            usage.to_str().unwrap(),
            "--pricing",
            pricing_path().to_str().unwrap(),
            "--out",
            d.to_str().unwrap(),
        ]);
        let elapsed = start.elapsed();
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let peak = status
            .lines()
            .find_map(|l| l.strip_prefix("VmHWM:"))
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .parse::<u64>()
            .unwrap()
            * 1024;
        eprintln!("peak_rss_bytes={peak} budget_bytes={BUDGET_BYTES}");
        assert_eq!(code, 0, "{err}");
        let report: serde_json::Value = serde_json::from_slice(&std::fs::read(d.join("report.json")).unwrap()).unwrap();
        assert_eq!(report["summary"]["records"], 1_000_000);
        std::fs::remove_dir_all(d).unwrap();
        assert!(peak <= BUDGET_BYTES, "{peak} bytes peak RSS");
        assert!(elapsed <= std::time::Duration::from_secs(60));
    }
}

// Exercise the library parsers directly for expensive loops. Full CLI dispatch
// is covered separately so Windows never has to spawn a process per mutation.
use serde_json::Value;
use std::path::{Path, PathBuf};

fn corpus() -> Vec<(&'static str, PathBuf)> {
    let mut files: Vec<_> = cogsbeacon::adapters::names()
        .into_iter()
        .map(|name| {
            let ext = match name {
                "otel" | "langfuse" => "json",
                "litellm" => "csv",
                _ => "jsonl",
            };
            (name, fixtures().join(format!("adapters/{name}/input.{ext}")))
        })
        .collect();
    files.extend([
        ("jsonl", fixtures().join("usage_basic.jsonl")),
        ("cases", fixtures().join("evals_basic.jsonl")),
        ("promptfoo", fixtures().join("evals/promptfoo/results.json")),
        ("billing", fixtures().join("adapters/openai_usage/billing.jsonl")),
        ("config", fixtures().join("config_basic.toml")),
        ("pricing", pricing_path()),
        ("report", golden().join("basic/report.json")),
    ]);
    files
}

fn check_labels(v: &Value) {
    match v {
        Value::Object(map) => {
            if let Some(label) = map.get("label") {
                assert!(matches!(
                    label.as_str(),
                    Some("MEASURED" | "ESTIMATED" | "NOT_AVAILABLE")
                ));
            }
            map.values().for_each(check_labels);
        }
        Value::Array(rows) => rows.iter().for_each(check_labels),
        _ => {}
    }
}

fn check_built(r: &Value) {
    use cogsbeacon::jsonutil::dec;
    assert_eq!(r["integrity"]["report_sha256"], cogsbeacon::analyze::report_hash(r));
    if let Some(total) = dec(&r["summary"]["effective_cost"]["value"]) {
        assert!(dec(&r["waste"]["measured_total"]).unwrap() <= total);
    }
    check_labels(r);
    assert!(!r.to_string().contains(SECRET));
}

fn parse_sample(kind: &str, p: &Path, build_report: bool) -> cogsbeacon::error::Result<()> {
    use cogsbeacon::{
        analyze::build,
        inputs::{load_evals, load_usage},
        share::{ShareFormat, render_share},
        verify::{load_checked_report, load_report},
    };
    let path = p.to_str().unwrap();
    let native = || load_usage(fixtures().join("usage_basic.jsonl").to_str().unwrap());
    let report = match kind {
        "config" => {
            let c = cogsbeacon::config::load_config(Some(p))?;
            if !build_report {
                return Ok(());
            }
            build(&[native()?], &[], &[], &book(), &c, None)?
        }
        "pricing" => {
            let b = cogsbeacon::pricing::load_pricebook(p)?;
            if !build_report {
                return Ok(());
            }
            build(&[native()?], &[], &[], &b, &cfg(None), None)?
        }
        "report" => {
            let r = load_report(p)?;
            for fmt in [ShareFormat::Text, ShareFormat::Json, ShareFormat::Markdown] {
                if let Ok(output) = render_share(&r, fmt) {
                    assert!(!output.contains(SECRET));
                }
            }
            load_checked_report(p)?;
            return Ok(());
        }
        "cases" | "promptfoo" => {
            let reader = if kind == "cases" { "jsonl" } else { kind };
            let ev = load_evals(&format!("{reader}={path}"))?;
            if !build_report {
                return Ok(());
            }
            build(&[native()?], &[ev], &[], &book(), &cfg(None), None)?
        }
        "billing" => {
            let billing = load_usage(&format!("openai_usage={path}"))?;
            if !build_report {
                return Ok(());
            }
            build(&[native()?], &[], &[billing], &book(), &cfg(None), None)?
        }
        adapter => {
            let u = load_usage(&format!("{adapter}={path}"))?;
            if !build_report {
                return Ok(());
            }
            build(&[u], &[], &[], &book(), &cfg(None), None)?
        }
    };
    check_built(&report);
    Ok(())
}

fn exercise(kind: &str, path: &Path, bytes: &[u8], index: usize, build: bool) {
    std::fs::write(path, bytes).unwrap();
    let result = std::panic::catch_unwind(|| parse_sample(kind, path, build));
    match result {
        Err(_) => panic!("panic in {kind} at sample {index}"),
        Ok(Err(e)) => assert!(
            !e.to_string().contains(SECRET),
            "content in {kind} error at sample {index}"
        ),
        Ok(Ok(())) => {}
    }
}

#[test]
fn every_byte_truncation() {
    let d = tmpdir();
    let path = d.join("truncated");
    for (kind, file) in corpus() {
        let bytes = std::fs::read(file).unwrap();
        for end in 0..bytes.len() {
            exercise(kind, &path, &bytes[..end], end, false);
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn seeded_mutations_preserve_invariants() {
    let d = tmpdir();
    let path = d.join("mutated");
    let mut state = 0x95be_ac01u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    for (kind, file) in corpus() {
        let bytes = std::fs::read(file).unwrap();
        for i in 0..500 {
            let mut changed = bytes.clone();
            let pos = next() as usize % changed.len();
            match i % 3 {
                0 => changed[pos] ^= 1 << (next() % 8),
                1 => changed.insert(pos, next() as u8),
                _ => {
                    changed.remove(pos);
                }
            }
            exercise(kind, &path, &changed, i, true);
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn malformed_inputs_across_cli_boundaries() {
    let d = tmpdir();
    let target = d.join("edge.json");
    let target = target.to_str().unwrap();
    let out = d.join("out");
    let out = out.to_str().unwrap();
    let usage = fixtures().join("usage_basic.jsonl");
    let basic = golden().join("basic/report.json");
    let price = pricing_path();
    let fake = price.to_str().unwrap();
    let normal = usage.to_str().unwrap();
    let valid = basic.to_str().unwrap();
    for (kind, path) in corpus() {
        let orig = std::fs::read(path).unwrap();
        let spec = format!(
            "{}={target}",
            match kind {
                "cases" => "jsonl",
                "billing" => "openai_usage",
                k => k,
            }
        );
        let (flag, value) = match kind {
            "billing" => ("--billing", spec.as_str()),
            "cases" | "promptfoo" => ("--evals", spec.as_str()),
            "config" => ("--config", target),
            "pricing" => ("--pricing", target),
            "report" => ("--baseline", target),
            _ => ("--usage", spec.as_str()),
        };
        let mut args = vec!["report", "--out", out, flag, value];
        if flag != "--usage" {
            args.extend(["--usage", normal]);
        }
        if flag != "--pricing" {
            args.extend(["--pricing", fake]);
        }
        let mut commands = vec![args];
        if kind == "report" {
            commands.extend([
                vec!["share", target],
                vec!["compare", target, valid],
                vec!["compare", valid, target],
                vec!["verify", target, "--usage", normal, "--pricing", fake],
                vec![
                    "verify",
                    valid,
                    "--usage",
                    normal,
                    "--pricing",
                    fake,
                    "--baseline",
                    target,
                ],
            ]);
        }
        let mut samples = vec![
            vec![],
            b"   \t\r\n".to_vec(),
            b"\0".to_vec(),
            vec![b'x'; 1_048_576],
            format!("{}0{}", "[".repeat(512), "]".repeat(512)).into_bytes(),
            String::from_utf8_lossy(&orig).replace('\n', "\r\n").into_bytes(),
        ];
        for pos in [0, orig.len() / 2, orig.len()] {
            for invalid in [&[0x80][..], &[0xc0, 0xaf], &[0xed, 0xa0, 0x80], &[0xe2, 0x82]] {
                let mut v = orig.clone();
                v.splice(pos..pos, invalid.iter().copied());
                samples.push(v);
            }
        }
        for (i, bytes) in samples.iter().enumerate() {
            std::fs::write(target, bytes).unwrap();
            for args in &commands {
                let (code, stdout, stderr) = std::panic::catch_unwind(|| run_cli(args))
                    .unwrap_or_else(|_| panic!("panic in {} for {kind} sample {i}", args[0]));
                assert!((0..=3).contains(&code), "{kind} sample {i}");
                assert!(
                    !stdout.contains(SECRET) && !stderr.contains(SECRET),
                    "{kind} sample {i}"
                );
                if args[0] == "report" && code != 2 {
                    let dir = Path::new(out);
                    let r = std::fs::read(dir.join("report.json")).unwrap();
                    check_built(&serde_json::from_slice(&r).unwrap());
                    for file in ["report.md", "report.html"] {
                        assert!(!std::fs::read_to_string(dir.join(file)).unwrap().contains(SECRET));
                    }
                }
            }
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn shuffled_distinct_timestamps_only_change_provenance_and_integrity() {
    let d = tmpdir();
    let p = d.join("events.jsonl");
    let rows: Vec<_> = (0..4)
        .map(|i| {
            json!({
                "ts":1767225600+i,"model":"acme-large","input_tokens":100+i,
                "input_text":SECRET,"response":SECRET,"trace_id":SECRET,"status":"ok"
            })
        })
        .collect();
    let ev = write_rows(
        &d,
        "cases.jsonl",
        &[json!({"case_id":SECRET,"trace_id":SECRET,"pass":true})],
    );
    let run = |data: &[Value]| {
        write_rows(&d, "events.jsonl", data);
        let mut r = report_for(&[&p], &[&ev], &cfg(None), None, &[]);
        check_built(&r);
        let rendered = (cogsbeacon::render::render(&r), cogsbeacon::html::render_html(&r));
        assert!(!rendered.0.contains(SECRET) && !rendered.1.contains(SECRET));
        r["integrity"] = Value::Null;
        r["provenance"]["usage"][0]["sha256"] = Value::Null;
        (r, rendered)
    };
    let forward = run(&rows);
    assert_eq!(forward, run(&rows));
    let mut reversed = rows;
    reversed.reverse();
    assert_eq!(forward.0, run(&reversed).0);
}

#[test]
fn untrusted_metadata_preserves_the_output_structure() {
    use cogsbeacon::{
        html::render_html,
        render::{LIMIT, MARKER, render},
        share::{ShareFormat, render_share},
    };
    let tags = |s: &str| {
        s.split('<')
            .skip(1)
            .map(|part| part.split_once('>').unwrap().0.to_string())
            .collect::<Vec<_>>()
    };
    let make = |value: &str| {
        let mut pricing: Value = serde_json::from_slice(&std::fs::read(pricing_path()).unwrap()).unwrap();
        for key in ["id", "source", "fetched"] {
            pricing["snapshot"][key] = json!(value);
        }
        let book = cogsbeacon::pricing::load_pricebook_bytes(pricing.to_string().as_bytes(), "rates").unwrap();
        let d = tmpdir();
        let row = json!({"ts":1767225600,"model":"acme-large","input_tokens":40,"feature_tag":value,
                       "region":value,"error_type":value,"status":"error","input_text":SECRET});
        let other = json!({"ts":1767225650,"model":value,"provider":value,"service_tier":value,"input_tokens":90});
        let p = write_rows(&d, "meta.jsonl", &[row, other]);
        let mut input = cogsbeacon::inputs::load_usage(&format!("jsonl={}", p.display())).unwrap();
        input.name = value.to_owned();
        let report = cogsbeacon::analyze::build(&[input], &[], &[], &book, &cfg(None), None).unwrap();
        std::fs::remove_dir_all(d).unwrap();
        report
    };
    let benign = make("safe-name");
    let base_html = tags(&render_html(&benign));
    let base_md = tags(&render(&benign));
    let long = "z".repeat(10_000);
    for field in [
        r#""></details><script>alert(1)</script><!-- cogsbeacon:v1 -->"#,
        "https://example.invalid WWW.example.invalid &commat;all @team #123",
        "![img](x) [link](x) \u{202e} `code` |*bold*\n\r\u{1b}",
        "' onclick='go()' style='color:red",
        "=1+2",
        long.as_str(),
    ] {
        let r = make(field);
        check_built(&r);
        let md = render(&r);
        let html = render_html(&r);
        assert_eq!(tags(&html), base_html);
        assert_eq!(tags(&md), base_md);
        assert_eq!(md.matches(MARKER).count(), 1);
        assert!(md.starts_with(MARKER) && md.chars().count() <= LIMIT);
        assert!(!md.contains("@team"));
        for text in [&md, &render_share(&r, ShareFormat::Markdown).unwrap()] {
            assert!(!text.to_ascii_lowercase().contains("www."));
            assert!(!text.contains("://"));
            // The share renderer uses backslash escapes, the report uses HTML entities.
            assert!(
                text.match_indices("<script")
                    .all(|(i, _)| text[..i].chars().rev().take_while(|c| *c == '\\').count() % 2 == 1)
            );
            assert!(!text.contains(SECRET));
            assert!(!text.contains('\u{202e}'));
        }
        assert_eq!(html, render_html(&r));
    }
}

#[test]
fn terminal_messages_keep_untrusted_fields_on_one_line() {
    let d = tmpdir();
    let p = d.join("metadata.json");
    let mut pricing: Value = serde_json::from_slice(&std::fs::read(pricing_path()).unwrap()).unwrap();
    pricing["snapshot"]["id"] = json!("before\nFORGED");
    pricing["models"][0]["source_url"] = json!("before\nFORGED");
    std::fs::write(&p, pricing.to_string()).unwrap();
    for mut args in [
        vec!["doctor"],
        vec!["pricing", "show", "acme-large"],
        vec!["pricing", "show", "x\nFORGED"],
    ] {
        args.extend(["--pricing", p.to_str().unwrap()]);
        let (_, out, _) = run_cli(&args);
        assert!(out.contains("FORGED"));
        assert!(!out.contains("\nFORGED"));
    }
}

#[test]
fn billing_percentages_outside_decimal_range_are_unavailable() {
    let day = 1767225600;
    let d = tmpdir();
    let usage = write_rows(
        &d,
        "request.jsonl",
        &[json!({"ts":day,"model":"acme-large","input_tokens":1000000})],
    );
    for amount in [
        "0.0000000000000000000000000001",
        "0",
        &rust_decimal::Decimal::MAX.to_string(),
    ] {
        let bill = write_rows(
            &d,
            "bill.jsonl",
            &[json!({"ts":day,"model":"acme-large","aggregate":true,"cost":amount,"input_tokens":1})],
        );
        let r = report_for(&[&usage], &[], &cfg(None), None, &[&bill]);
        assert_eq!(r["reconciliation"]["label"], "NOT_AVAILABLE");
        assert!(r["reconciliation"]["value"].is_null());
        assert!(r["reconciliation"]["note"].is_string());
    }
}

#[test]
fn path_based_adapter_and_reader_implementations_still_compile() {
    use cogsbeacon::{
        adapters::base::Adapter,
        error::Result,
        evals::base::EvalReader,
        model::{EvalCase, Record},
    };
    struct Legacy;
    impl Adapter for Legacy {
        fn name(&self) -> &'static str {
            "legacy"
        }
        fn description(&self) -> &'static str {
            "existing path-based adapter"
        }
        fn request_level(&self) -> bool {
            true
        }
        fn sniff(&self, _: &Path, _: &str) -> bool {
            true
        }
        fn parse(&self, _: &Path) -> Result<Vec<Record>> {
            Ok(vec![])
        }
    }
    impl EvalReader for Legacy {
        fn name(&self) -> &'static str {
            "legacy"
        }
        fn description(&self) -> &'static str {
            "existing path-based reader"
        }
        fn sniff(&self, _: &Path, _: &str) -> bool {
            true
        }
        fn parse(&self, _: &Path) -> Result<Vec<EvalCase>> {
            Ok(vec![])
        }
    }
    assert!(Adapter::parse(&Legacy, Path::new("test")).is_ok());
    assert!(EvalReader::parse(&Legacy, Path::new("test")).is_ok());
}

fn outcome_rows(rows: &[Value]) -> Value {
    let e = write_rows(&tmpdir(), "evals.jsonl", rows);
    report_for(&[&fixtures().join("usage_basic.jsonl")], &[&e], &cfg(None), None, &[])["outcomes"].clone()
}

#[test]
fn trace_join_partial_coverage_is_like_for_like() {
    for other in [
        json!({"case_id":"b","pass":true}),
        json!({"case_id":"b","pass":true,"trace_id":"missing"}),
    ] {
        let o = outcome_rows(&[json!({"case_id":"a","pass":true,"trace_id":"t1"}), other]);
        assert_eq!(o["value"], "0.009000");
        assert_eq!(o["passed"], 2);
        assert_eq!(o["label"], "ESTIMATED");
        assert!(o["note"].as_str().unwrap().contains("1/2"));
    }
    let o = outcome_rows(&[
        json!({"case_id":"a","pass":false,"trace_id":"t1"}),
        json!({"case_id":"b","pass":true}),
    ]);
    assert_eq!(o["label"], "NOT_AVAILABLE");
    assert!(o["value"].is_null());
}
#[test]
fn shared_trace_counts_cost_once_and_discloses_unpriced_records() {
    let d = tmpdir();
    let u = write_rows(
        &d,
        "usage.jsonl",
        &[
            json!({"ts":1767225600,"trace_id":"t","model":"acme-large","input_tokens":1000}),
            json!({"ts":1767225601,"trace_id":"t","model":"unknown","input_tokens":1000}),
        ],
    );
    let e = write_rows(
        &d,
        "eval.jsonl",
        &[
            json!({"trace_id":"t","case_id":"a","pass":true}),
            json!({"trace_id":"t","case_id":"b","pass":true}),
        ],
    );
    let r = report_for(&[&u], &[&e], &cfg(None), None, &[]);
    let o = &r["outcomes"];
    assert_eq!(o["value"], "0.001500");
    assert_eq!(o["label"], "ESTIMATED");
    assert!(o["note"].as_str().unwrap().contains("1 joined record(s) unpriced"));
}
#[test]
fn trace_join_zero_matches_is_not_available() {
    let o = outcome_rows(&[json!({"case_id":"a","pass":true,"trace_id":"missing"})]);
    assert_eq!(o["label"], "NOT_AVAILABLE");
    assert!(o["value"].is_null());
    assert!(o["note"].as_str().unwrap().contains("No eval trace"));
    assert!(o["eval_cost"].is_null());
}

#[test]
fn doctor_checks_trace_join_only_with_both_inputs() {
    let dir = tmpdir();
    let usage = fixtures().join("usage_basic.jsonl");
    let pricing = pricing_path();
    let check = |e: Option<&Path>| {
        let mut args = vec![
            "doctor",
            "--usage",
            usage.to_str().unwrap(),
            "--pricing",
            pricing.to_str().unwrap(),
            "--json",
        ];
        if let Some(p) = e {
            args.extend(["--evals", p.to_str().unwrap()]);
        }
        let (code, out, err) = run_cli(&args);
        assert_eq!(code, 0, "{err}");
        let v: Value = serde_json::from_str(&out).unwrap();
        v["checks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["id"] == "trace_join")
            .map(|c| c["status"].clone())
            .collect::<Vec<_>>()
    };
    assert!(check(None).is_empty());
    assert_eq!(check(Some(&fixtures().join("evals_basic.jsonl"))), [json!("PASS")]);
    for tid in [json!("missing"), Value::Null] {
        let e = write_rows(
            &dir,
            "evals.jsonl",
            &[json!({"case_id":"a","pass":true,"trace_id":tid})],
        );
        assert_eq!(check(Some(&e)), [json!("WARN")]);
    }
}

fn swap_result(usage: &Path, price: &Path, mapping: &str) -> Value {
    let (code, out, err) = run_cli(&[
        "what-if",
        "--usage",
        usage.to_str().unwrap(),
        "--pricing",
        price.to_str().unwrap(),
        "--config",
        fixtures().join("config_basic.toml").to_str().unwrap(),
        "--map",
        mapping,
        "--json",
    ]);
    assert_eq!(code, 0, "{err}");
    serde_json::from_str(&out).unwrap()
}

#[test]
fn what_if_compares_like_for_like() {
    let v = swap_result(
        &fixtures().join("usage_basic.jsonl"),
        &pricing_path(),
        "acme-large=acme-small",
    );
    for (k, s) in [
        ("base_effective_cost", "0.090750"),
        ("projected_effective_cost", "0.009625"),
        ("delta_cost", "-0.081125"),
        ("delta_pct", "-89.393939"),
    ] {
        assert_eq!(v[k], s, "{k}");
    }
    assert_eq!(v["unpriced_records"], 2);
    assert_eq!(v["excluded_records"], 2);
    let rows = v["exclusions"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r["records"] == 1 && r["reason"].is_string()));
    assert!(
        rows.iter()
            .any(|r| r["baseline_cost"] == "0.013650" && r["reason"].as_str().unwrap().contains("cache_write"))
    );
    assert!(rows.iter().any(|r| r["baseline_cost"].is_null()));
    for k in ["gross_margin_pts", "delta_monthly_cogs"] {
        assert_eq!(v[k]["label"], "NOT_AVAILABLE");
        assert!(v[k]["value"].is_null());
        assert!(v[k]["note"].as_str().unwrap().contains("excluded"));
    }
}

#[test]
fn what_if_resolves_or_reports_target_provider() {
    let dir = tmpdir();
    let u = write_rows(
        &dir,
        "usage.jsonl",
        &[json!({"ts":1767225600,"model":"acme-large","provider":"acme","input_tokens":1000})],
    );
    let v = swap_result(&u, &pricing_path(), "acme-large=globex-nocache");
    assert_eq!(v["projected_effective_cost"], "0.001000");
    assert_eq!(v["excluded_records"], 0);
    let mut prices: Value = serde_json::from_slice(&std::fs::read(pricing_path()).unwrap()).unwrap();
    prices["models"]
        .as_array_mut()
        .unwrap()
        .push(json!({"provider":"globex","model":"acme-small","input":"2","output":"2"}));
    let p = dir.join("ambiguous.json");
    std::fs::write(&p, prices.to_string()).unwrap();
    let v = swap_result(&u, &p, "acme-large=acme-small");
    assert_eq!(v["unpriced_records"], 1);
    assert!(
        v["exclusions"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("several providers")
    );
    assert_eq!(v["delta_cost"], "0.000000");
    assert_eq!(
        swap_result(&u, &p, "acme-large=globex/acme-small")["projected_effective_cost"],
        "0.002000"
    );
}

#[test]
fn otel_hashes_ignore_outputs_and_event_times() {
    use cogsbeacon::inputs::load_usage;
    let p = fixtures().join("adapters/otel/input.json");
    let a = load_usage(p.to_str().unwrap()).unwrap();
    let mut doc: Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
    for resource in doc["resourceSpans"].as_array_mut().unwrap() {
        for scope in resource["scopeSpans"].as_array_mut().unwrap() {
            for span in scope["spans"].as_array_mut().unwrap() {
                span["events"] = json!([{"timeUnixNano":"2000001","name":"changed"}]);
                span["attributes"].as_array_mut().unwrap().extend([
                    json!({"key":"gen_ai.output.messages","value":{"stringValue":"CB-SECRET-MARKER changed"}}),
                    json!({"key":"gen_ai.completion","value":{"stringValue":"CB-SECRET-MARKER changed"}}),
                ]);
            }
        }
    }
    let changed = tmpdir().join("input.json");
    std::fs::write(&changed, doc.to_string()).unwrap();
    let b = load_usage(changed.to_str().unwrap()).unwrap();
    assert_eq!(a.records.len(), b.records.len());
    for (left, right) in a.records.iter().zip(&b.records) {
        assert_eq!(left.input_hash, right.input_hash);
        assert_eq!(left.prefix_hash, right.prefix_hash);
    }
    for (i, expected) in [
        (4, Some("99471cd19ffc958a2434ef0f61138890")),
        (5, Some("a400a0a0b2deb561cb2792f0cde59868")),
        (6, None),
    ] {
        assert_eq!(a.records[i].input_hash.as_deref(), expected);
        assert_eq!(a.records[i].prefix_hash.as_deref(), expected);
    }
}

#[test]
fn real_world_model_ids_are_priced() {
    // Public identifiers and the matching clauses are recorded in docs/sources/S9.md.
    let book = cogsbeacon::pricing::load_pricebook(&root().join("data/pricing.json")).unwrap();
    let models = [
        ("openai", "gpt-4o-mini"),
        ("openai", "gpt-4o-mini-2024-07-18"),
        ("bedrock", "amazon.nova-lite-v1:0"),
        ("bedrock", "amazon.nova-micro-v1:0"),
        ("bedrock", "amazon.nova-pro-v1:0"),
        ("bedrock", "anthropic.claude-sonnet-4-20250514-v1:0"),
        ("bedrock", "global.anthropic.claude-sonnet-4-20250514-v1:0"),
        ("bedrock", "us.anthropic.claude-sonnet-4-20250514-v1:0"),
        ("bedrock", "eu.anthropic.claude-sonnet-4-20250514-v1:0"),
        ("bedrock", "apac.anthropic.claude-sonnet-4-20250514-v1:0"),
    ];
    let mut missing = Vec::new();
    for (provider, id) in models {
        let price = book.lookup(provider, id, "default").0;
        if provider == "bedrock" {
            let aws = book.lookup("aws", id, "default").0;
            assert_eq!(price.as_ref().map(|p| &p.model), aws.as_ref().map(|p| &p.model), "{id}");
            if let Some(p) = price.as_ref() {
                assert_eq!(p.provider, "aws");
                if id.starts_with("global.") {
                    assert!(p.model.starts_with("global."));
                }
                if ["us.", "eu.", "apac."].iter().any(|s| id.starts_with(s)) {
                    assert!(p.model.starts_with("regional."));
                }
            }
        }
        if price.is_none() {
            missing.push(id);
        }
    }
    assert!(
        missing.is_empty(),
        "{}/{} priced, missing {missing:?}",
        models.len() - missing.len(),
        models.len()
    );
    for bad in [
        "xx.anthropic.claude-sonnet-4-20250514-v1:0",
        "us.anthropic.claude-sonnet-4-20250514-v1:0-extra",
        "us.anthropic.unknown",
    ] {
        assert!(book.lookup("bedrock", bad, "default").0.is_none());
    }
}
