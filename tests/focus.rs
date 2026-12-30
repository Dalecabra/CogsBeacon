// SPDX-License-Identifier: Apache-2.0
//! Integration tests for `cogsbeacon focus` (SPEC-CHANGE Y3).

mod common;
use cogsbeacon::cli::execute;
use cogsbeacon::focus::FOCUS_HEADERS;
use rust_decimal::Decimal;
use serde_json::Value;
use std::path::PathBuf;

fn fixture(rel: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(rel)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn focus_export_matches_report_total_and_is_deterministic() {
    let usage = fixture("examples/demo/usage-head.jsonl");
    let a = execute(["cogsbeacon", "focus", "--usage", &usage]);
    let b = execute(["cogsbeacon", "focus", "--usage", &usage]);
    assert_eq!(a.code, 0, "stderr: {}", a.err);
    assert_eq!(a.out, b.out, "FOCUS CSV must be deterministic");

    let mut rdr = csv::Reader::from_reader(a.out.as_bytes());
    let headers: Vec<&str> = rdr.headers().unwrap().iter().collect();
    assert_eq!(headers, FOCUS_HEADERS);

    let mut sum = Decimal::ZERO;
    let mut rows = 0usize;
    for rec in rdr.records() {
        let rec = rec.unwrap();
        assert_eq!(&rec[0], "USD");
        assert_eq!(&rec[3], "Usage");
        assert_eq!(&rec[1], &rec[2]); // BilledCost == EffectiveCost
        let c: Decimal = rec[2].parse().unwrap();
        sum += c;
        rows += 1;
    }
    assert!(rows > 0);

    // Compare against report.json effective_cost
    let out_dir = common::tmpdir().join("cb_focus_cmp_test");
    let _ = std::fs::remove_dir_all(&out_dir);
    let rep = execute([
        "cogsbeacon",
        "report",
        "--usage",
        &usage,
        "--out",
        out_dir.to_str().unwrap(),
    ]);
    assert_eq!(rep.code, 0, "stderr: {}", rep.err);
    let rep_json: Value = serde_json::from_str(&std::fs::read_to_string(out_dir.join("report.json")).unwrap()).unwrap();
    let _ = std::fs::remove_dir_all(&out_dir);
    let expected: Decimal = rep_json["summary"]["effective_cost"]["value"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(sum.round_dp(6), expected.round_dp(6));
}

#[test]
fn focus_export_writes_file_and_preserves_privacy() {
    let usage = fixture("tests/fixtures/adapters/jsonl/input.jsonl");
    let pricing = fixture("tests/fixtures/pricing_test.json");
    let out_file = common::tmpdir().join("cb_focus_privacy.csv");
    let _ = std::fs::remove_file(&out_file);
    let o = execute([
        "cogsbeacon",
        "focus",
        "--usage",
        &usage,
        "--pricing",
        &pricing,
        "--out",
        out_file.to_str().unwrap(),
    ]);
    assert_eq!(o.code, 0, "stderr: {}", o.err);
    let csv_text = std::fs::read_to_string(&out_file).unwrap();
    let _ = std::fs::remove_file(&out_file);
    assert!(!csv_text.contains("CB-SECRET-MARKER"));
    assert!(!o.out.contains("CB-SECRET-MARKER"));
    assert!(!o.err.contains("CB-SECRET-MARKER"));
}
