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
