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
#[path = "../examples/bench/generator.rs"]
mod generator;

#[cfg(target_os = "linux")]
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
    assert_eq!(code, 0, "{err}");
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
    eprintln!("1M records: {elapsed:?}, {peak} bytes peak RSS");
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(d.join("report.json")).unwrap()).unwrap();
    assert_eq!(report["summary"]["records"], 1_000_000);
    std::fs::remove_dir_all(d).unwrap();
    assert!(peak <= 1_000_000_000, "{peak} bytes peak RSS");
    assert!(elapsed <= std::time::Duration::from_secs(60));
}
