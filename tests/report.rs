// SPDX-License-Identifier: Apache-2.0
mod common;

use cogsbeacon::analyze::build;
use cogsbeacon::config::{Config, Gates};
use cogsbeacon::html::{esc_html, render_html};
use cogsbeacon::jsonutil::{dec, pretty};
use cogsbeacon::render::{LIMIT, MARKER, render};
use common::*;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::path::Path;

fn d(s: &str) -> Decimal {
    s.parse().unwrap()
}

fn val(v: &Value) -> Decimal {
    dec(v).unwrap_or_else(|| panic!("not a number: {v}"))
}

fn usage() -> std::path::PathBuf {
    fixtures().join("usage_basic.jsonl")
}

fn evals() -> std::path::PathBuf {
    fixtures().join("evals_basic.jsonl")
}

fn cli_report(out: &Path) -> (i32, String, String) {
    run_cli(&[
        "report",
        "--usage",
        usage().to_str().unwrap(),
        "--evals",
        evals().to_str().unwrap(),
        "--config",
        fixtures().join("config_basic.toml").to_str().unwrap(),
        "--pricing",
        pricing_path().to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ])
}

#[test]
fn hand_computed_numbers() {
    let rep = basic_report();
    assert_eq!(val(&rep["summary"]["effective_cost"]["value"]), d("0.1044"));
    assert_eq!(val(&rep["outcomes"]["value"]), d("0.012375"));
    assert_eq!(rep["outcomes"]["method"], "trace_join");
    assert_eq!(val(&rep["waste"]["measured_total"]), d("0.0165"));
    assert_eq!(rep["window"]["days"], 7);
    assert_eq!(rep["summary"]["unpriced_records"], 1);
    assert_eq!(rep["gates"]["verdict"], "WARN");
    assert_eq!(rep["summary"]["reasoning_cost_share_pct"]["label"], "ESTIMATED");
    assert_eq!(val(&rep["summary"]["reasoning_cost_share_pct"]["value"]), d("0"));
    let items = rep["waste"]["items"].as_array().unwrap();
    assert_eq!(items[0]["id"], "cache_opportunity");
    assert_eq!(
        (val(&items[0]["low"]), val(&items[0]["high"])),
        (d("0.01845"), d("0.036"))
    );
}

#[test]
fn reasoning_cost_share_nonzero_and_zero_cost() {
    let dir = tmpdir();
    // acme-large: input $3/M, output $15/M.
    // 1000 in ($0.003) + 1000 out ($0.015) = $0.018; 600 reasoning tokens -> $0.009 -> 50.0%
    let u = write_rows(
        &dir,
        "reasoning.jsonl",
        &[json!({
            "ts": "2026-01-05T10:00:00Z",
            "provider": "acme",
            "model": "acme-large",
            "input_tokens": 1000,
            "output_tokens": 1000,
            "reasoning_tokens": 600,
            "status": "ok"
        })],
    );
    let rep = report_for(&[&u], &[], &Config::default(), None, &[]);
    let rcs = &rep["summary"]["reasoning_cost_share_pct"];
    assert_eq!(rcs["label"], "ESTIMATED");
    assert_eq!(val(&rcs["value"]), d("50"));
    assert!(rcs["note"].as_str().unwrap_or("").contains("no separate rate"));
    let md = render(&rep);
    assert!(md.contains("| Reasoning cost share | 50.0% | Estimated |"));
    // Must appear inside <details>, never in the headline table.
    let details_idx = md.find("<details>").unwrap();
    let rcs_idx = md.find("Reasoning cost share").unwrap();
    assert!(rcs_idx > details_idx);

    // Zero-cost model -> NOT_AVAILABLE
    let u_free = write_rows(
        &dir,
        "free.jsonl",
        &[json!({
            "ts": "2026-01-05T10:00:00Z",
            "provider": "globex",
            "model": "globex-free",
            "input_tokens": 1000,
            "output_tokens": 500,
            "reasoning_tokens": 200,
            "status": "ok"
        })],
    );
    let rep_free = report_for(&[&u_free], &[], &Config::default(), None, &[]);
    assert_eq!(
        rep_free["summary"]["reasoning_cost_share_pct"]["label"],
        "NOT_AVAILABLE"
    );
    assert!(rep_free["summary"]["reasoning_cost_share_pct"]["value"].is_null());
}

#[test]
fn golden_files_match() {
    let rep = basic_report();
    let (json_path, md_path, html_path) = (
        golden().join("basic/report.json"),
        golden().join("basic/report.md"),
        golden().join("basic/report.html"),
    );
    if std::env::var("COGSBEACON_UPDATE_GOLDEN").is_ok() {
        std::fs::create_dir_all(golden().join("basic")).unwrap();
        std::fs::write(&json_path, pretty(&rep)).unwrap();
        std::fs::write(&md_path, render(&rep)).unwrap();
        std::fs::write(&html_path, render_html(&rep)).unwrap();
    }
    let want_json = std::fs::read_to_string(&json_path)
        .expect("golden missing: run once with COGSBEACON_UPDATE_GOLDEN=1, review against docs/EXPECTED_NUMBERS.md");
    assert_eq!(pretty(&rep), want_json);
    assert_eq!(render(&rep), std::fs::read_to_string(&md_path).unwrap());
    assert_eq!(render_html(&rep), std::fs::read_to_string(&html_path).unwrap());
}

#[test]
fn html_report_offline_escaped_and_deterministic() {
    let rep = basic_report();
    let html1 = render_html(&rep);
    let html2 = render_html(&rep);
    assert_eq!(html1, html2);
    assert!(!html1.to_lowercase().contains("<script"));
    assert!(!html1.contains("http://"));
    assert!(!html1.contains("https://"));
    assert!(html1.contains("badge-warn"));
    assert!(html1.contains("Reasoning cost share"));
    assert!(html1.contains("<svg "));
    assert!(html1.contains("<details "));
    assert_eq!(esc_html("a&b<c>d\"e'f"), "a&amp;b&lt;c&gt;d&quot;e&#39;f");

    // Hostile input-derived strings must be HTML-escaped, never Markdown backslash-escaped.
    let dir = tmpdir();
    let u = write_rows(
        &dir,
        "evil.jsonl",
        &[json!({
            "ts": "2026-01-05T10:00:00Z",
            "provider": "acme",
            "status": "error",
            "error_type": "<img src=x onerror=alert(1)>",
            "feature_tag": "feat'\"&<>",
            "model": "bad_<script>alert(1)</script>",
            "input_tokens": 100
        })],
    );
    let evil_rep = report_for(&[&u], &[], &Config::default(), None, &[]);
    let evil_html = render_html(&evil_rep);
    assert!(!evil_html.to_lowercase().contains("<script"));
    assert!(!evil_html.contains("<img "));
    assert!(evil_html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));

    // CLI writes report.html alongside report.json and report.md.
    let out_dir = tmpdir();
    assert_eq!(cli_report(&out_dir).0, 0);
    assert!(out_dir.join("report.json").is_file());
    assert!(out_dir.join("report.md").is_file());
    assert!(out_dir.join("report.html").is_file());
    assert_eq!(std::fs::read_to_string(out_dir.join("report.html")).unwrap(), html1);
}

#[test]
fn deterministic_and_order_independent() {
    assert_eq!(basic_report()["integrity"], basic_report()["integrity"]);
    let dir = tmpdir();
    let text = std::fs::read_to_string(usage()).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let (a, b) = (dir.join("a.jsonl"), dir.join("b.jsonl"));
    std::fs::write(&a, lines[..5].join("\n") + "\n").unwrap();
    std::fs::write(&b, lines[5..].join("\n") + "\n").unwrap();
    let ev = evals();
    let c = cfg(Some("config_basic.toml"));
    let one = report_for(&[&a, &b], &[&ev], &c, None, &[]);
    let two = report_for(&[&b, &a], &[&ev], &c, None, &[]);
    assert_eq!(one["integrity"], two["integrity"]);
}

#[test]
fn verify_passes_detects_edits_and_changed_inputs() {
    let dir = tmpdir();
    assert_eq!(cli_report(&dir).0, 0);
    let report = dir.join("report.json");
    let args = |r: &Path, u: &Path| -> Vec<String> {
        [
            "verify",
            r.to_str().unwrap(),
            "--usage",
            u.to_str().unwrap(),
            "--evals",
            evals().to_str().unwrap(),
            "--config",
            fixtures().join("config_basic.toml").to_str().unwrap(),
            "--pricing",
            pricing_path().to_str().unwrap(),
        ]
        .map(String::from)
        .to_vec()
    };
    let run = |a: Vec<String>| run_cli(&a.iter().map(String::as_str).collect::<Vec<_>>());
    let (code, out, _) = run(args(&report, &usage()));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("identical"));

    let mut data: Value = serde_json::from_str(&std::fs::read_to_string(&report).unwrap()).unwrap();
    data["summary"]["effective_cost"]["value"] = json!("0.000001");
    let edited = dir.join("edited.json");
    std::fs::write(&edited, data.to_string()).unwrap();
    let (code, out, _) = run(args(&edited, &usage()));
    assert_eq!(code, 1);
    assert!(out.contains("integrity"));

    let changed = dir.join("usage.jsonl");
    let mut bytes = std::fs::read(usage()).unwrap();
    bytes.push(b'\n');
    std::fs::write(&changed, bytes).unwrap();
    let (code, out, _) = run(args(&report, &changed));
    assert_eq!(code, 1);
    assert!(out.contains("FAIL usage"));
}

fn pair(head_tokens: u64, gates: Gates) -> Value {
    let config = Config {
        monthly_successes: Some(100_000),
        monthly_revenue_usd: Some(d("50000")),
        gates,
        ..Config::default()
    };
    let dir = tmpdir();
    let mut row = json!({"ts": "2026-01-05T10:00:00Z", "provider": "acme", "model": "acme-large", "input_tokens": 1000, "status": "ok", "trace_id": "t1"});
    let ev = write_rows(
        &dir,
        "e.jsonl",
        &[json!({"case_id": "c", "pass": true, "trace_id": "t1"})],
    );
    let base_u = write_rows(&dir, "b.jsonl", &[row.clone()]);
    let base = report_for(&[&base_u], &[&ev], &config, None, &[]);
    row["input_tokens"] = json!(head_tokens);
    let head_u = write_rows(&dir, "h.jsonl", &[row]);
    report_for(&[&head_u], &[&ev], &config, Some(&base), &[])
}

#[test]
fn comparison_margin_and_gates() {
    let rep = pair(2000, Gates::default());
    let h = &rep["headline"];
    assert_eq!(val(&h["cost_per_success"]["delta_pct"]), d("100"));
    assert_eq!(val(&h["delta_monthly_cogs"]["value"]), d("300"));
    assert_eq!(val(&h["gross_margin_pts"]["value"]), d("-0.6"));
    assert_eq!(rep["gates"]["verdict"], "PASS");

    let breach = pair(
        2000,
        Gates {
            max_cost_per_success_increase_pct: Some(d("10")),
            ..Gates::default()
        },
    );
    assert_eq!(
        (
            breach["gates"]["verdict"].as_str(),
            breach["gates"]["exit_code"].as_i64()
        ),
        (Some("FAIL"), Some(1))
    );

    let skipped = report_for(
        &[&usage()],
        &[&evals()],
        &Config {
            gates: Gates {
                max_delta_monthly_usd: Some(d("1")),
                ..Gates::default()
            },
            ..Config::default()
        },
        None,
        &[],
    );
    assert_eq!(skipped["gates"]["verdict"], "WARN");
    let unpriced = report_for(
        &[&usage()],
        &[&evals()],
        &Config {
            gates: Gates {
                fail_on_unpriced: true,
                ..Gates::default()
            },
            ..Config::default()
        },
        None,
        &[],
    );
    assert_eq!(unpriced["gates"]["exit_code"], 3);
}

#[test]
fn outcomes_methods() {
    let none = report_for(&[&usage()], &[], &Config::default(), None, &[]);
    assert_eq!(none["outcomes"]["label"], "NOT_AVAILABLE");
    let dir = tmpdir();
    let whole = write_rows(
        &dir,
        "w.jsonl",
        &[
            json!({"case_id": "a", "pass": true}),
            json!({"case_id": "b", "pass": false}),
        ],
    );
    let o = &report_for(&[&usage()], &[&whole], &Config::default(), None, &[])["outcomes"];
    assert_eq!(
        (o["label"].as_str(), o["method"].as_str(), val(&o["value"])),
        (Some("ESTIMATED"), Some("whole_run"), d("0.1044"))
    );
    let rep = write_rows(
        &dir,
        "r.jsonl",
        &[
            json!({"case_id": "a", "pass": true, "cost": "0.02"}),
            json!({"case_id": "b", "pass": true, "cost": "0.04"}),
        ],
    );
    let o = &report_for(&[&usage()], &[&rep], &Config::default(), None, &[])["outcomes"];
    assert_eq!(
        (o["method"].as_str(), val(&o["value"])),
        (Some("eval_reported"), d("0.03"))
    );
    let zero = write_rows(
        &dir,
        "z.jsonl",
        &[json!({"case_id": "a", "pass": false, "trace_id": "t1"})],
    );
    let o = &report_for(&[&usage()], &[&zero], &Config::default(), None, &[])["outcomes"];
    assert_eq!(
        (o["label"].as_str(), o["value"].is_null()),
        (Some("NOT_AVAILABLE"), true)
    );
}

#[test]
fn billing_reconciliation() {
    let dir = tmpdir();
    let bill = write_rows(
        &dir,
        "bill.jsonl",
        &[
            json!({"ts": "2026-01-05T00:00:00Z", "provider": "acme", "model": "acme-large",
        "input_tokens": 0, "aggregate": true, "request_count": 4, "cost": "0.02"}),
        ],
    );
    let rec = &report_for(&[&usage()], &[], &Config::default(), None, &[&bill])["reconciliation"];
    assert_eq!(rec["days"], json!(["2026-01-05"]));
    assert_eq!(val(&rec["request_level_cost"]), d("0.01125"));
    assert_eq!(val(&rec["value"]), d("-43.75"));
}

#[test]
fn safety_no_text_escaped_markup_and_size_limit() {
    let rep = basic_report();
    assert!(!(pretty(&rep) + &render(&rep)).contains("secret prompt"));
    let dir = tmpdir();
    let u = write_rows(
        &dir,
        "u.jsonl",
        &[json!({"ts": "2026-01-05T10:00:00Z", "provider": "acme", "status": "ok",
        "model": "x|<script>alert(1)</script>](http://evil)@team", "input_tokens": 1})],
    );
    let md = render(&report_for(&[&u], &[], &Config::default(), None, &[]));
    assert!(!md.contains("<script>"));
    for (i, _) in md.match_indices("](") {
        assert!(md[..i].ends_with('\\'), "unescaped ]( at byte {i} would form a link");
    }
    assert!(!md.contains("@team"));
    let rows: Vec<Value> = (0..3000).map(|i| json!({"ts": "2026-01-05T10:00:00Z", "provider": "p", "model": format!("model-{i:05}-{}", "x".repeat(70)), "input_tokens": 1})).collect();
    let big = render(&report_for(
        &[&write_rows(&dir, "big.jsonl", &rows)],
        &[],
        &Config::default(),
        None,
        &[],
    ));
    assert!(big.chars().count() <= LIMIT);
    assert!(big.starts_with(MARKER));
}

#[test]
fn duplicate_files_are_rejected() {
    let u = usage();
    let c = cogsbeacon::inputs::load_usage(u.to_str().unwrap()).unwrap();
    let d2 = cogsbeacon::inputs::load_usage(u.to_str().unwrap()).unwrap();
    assert!(build(&[c, d2], &[], &[], &book(), &Config::default(), None).is_err());
}

#[test]
fn cli_errors_and_listings() {
    let (code, _, err) = run_cli(&[
        "report",
        "--usage",
        "nope.jsonl",
        "--pricing",
        pricing_path().to_str().unwrap(),
    ]);
    assert_eq!(code, 2);
    assert!(err.contains("not found"));
    let dir = tmpdir();
    let bad = dir.join("c.toml");
    std::fs::write(&bad, "[gates]\nmax_wast_pct = 5\n").unwrap();
    let (code, _, err) = run_cli(&[
        "report",
        "--usage",
        usage().to_str().unwrap(),
        "--pricing",
        pricing_path().to_str().unwrap(),
        "--config",
        bad.to_str().unwrap(),
    ]);
    assert_eq!(code, 2);
    assert!(err.contains("unknown key"));
    let (code, _, _) = run_cli(&[
        "report",
        "--usage",
        usage().to_str().unwrap(),
        "--usage",
        usage().to_str().unwrap(),
        "--pricing",
        pricing_path().to_str().unwrap(),
    ]);
    assert_eq!(code, 2);
    let (code, out, _) = run_cli(&["adapters"]);
    assert_eq!(code, 0);
    assert!(out.contains("jsonl"));
    let (code, out, _) = run_cli(&[
        "pricing",
        "show",
        "acme-small",
        "--pricing",
        pricing_path().to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    assert!(out.contains("priority"));
}
