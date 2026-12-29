// SPDX-License-Identifier: Apache-2.0
//! Integration tests for `cogsbeacon doctor` (SPEC-CHANGE Y1).

mod common;
use cogsbeacon::cli::execute;
use serde_json::Value;
use std::path::PathBuf;

fn fixture(rel: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(rel)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn doctor_defaults_pass_and_json_is_deterministic() {
    let a = execute(["cogsbeacon", "doctor", "--json"]);
    let b = execute(["cogsbeacon", "doctor", "--json"]);
    assert_eq!(a.code, 0, "stderr: {}", a.err);
    assert_eq!(a.out, b.out, "doctor --json must be deterministic");
    let v: Value = serde_json::from_str(&a.out).expect("valid JSON");
    assert_eq!(v["schema"], "cogsbeacon/doctor@1");
    assert_eq!(v["ok"], true);
    assert_eq!(v["status"], "PASS");
}

#[test]
fn doctor_invalid_config_exits_2() {
    let o = execute(["cogsbeacon", "doctor", "--config", "/nonexistent/cogsbeacon.toml"]);
    assert_eq!(o.code, 2);
    assert!(o.out.contains("FAIL") && o.out.contains("config"));
}

#[test]
fn doctor_placeholder_pricing_fails_with_exit_2() {
    let tmp = common::tmpdir().join("cb_doctor_placeholder.json");
    std::fs::write(
        &tmp,
        r#"{"schema":"cogsbeacon/pricing@1","snapshot":{"id":"placeholder-empty","source":"none","fetched":"2026-01-01"},"currency":"USD","models":[]}"#,
    )
    .expect("write placeholder");
    let o = execute(["cogsbeacon", "doctor", "--pricing", tmp.to_str().unwrap(), "--json"]);
    let _ = std::fs::remove_file(&tmp);
    assert_eq!(o.code, 2);
    let v: Value = serde_json::from_str(&o.out).expect("valid JSON");
    assert_eq!(v["ok"], false);
    assert_eq!(v["status"], "FAIL");
}

#[test]
fn doctor_with_usage_and_evals_preserves_privacy_and_reports_staleness() {
    let usage = fixture("tests/fixtures/adapters/jsonl/input.jsonl");
    let pricing = fixture("tests/fixtures/pricing_test.json");
    let o = execute([
        "cogsbeacon",
        "doctor",
        "--usage",
        &usage,
        "--pricing",
        &pricing,
        "--json",
    ]);
    assert_eq!(o.code, 0, "out: {} err: {}", o.out, o.err);
    assert!(!o.out.contains("CB-SECRET-MARKER"), "secret leaked in doctor output");
    assert!(!o.err.contains("CB-SECRET-MARKER"), "secret leaked in doctor stderr");
    let v: Value = serde_json::from_str(&o.out).expect("valid JSON");
    let ids: Vec<&str> = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["id"].as_str())
        .collect();
    assert!(ids.contains(&"config"));
    assert!(ids.contains(&"pricing"));
    assert!(ids.contains(&"adapters"));
    assert!(ids.contains(&"usage"));
    assert!(ids.contains(&"usage_pricing"));
}
