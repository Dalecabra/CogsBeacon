// SPDX-License-Identifier: Apache-2.0
//! Verify the distinction between the digest of a run and that of its complete report.
mod common;
use common::*;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn make(dir: &Path, n: u64, history: &[&Path]) -> (PathBuf, Value) {
    let u = write_rows(
        dir,
        &format!("u{n}.jsonl"),
        &[json!({"ts":1767225600+n,"trace_id":"t","model":"acme-large","input_tokens":n*1000})],
    );
    let e = write_rows(dir, "e.jsonl", &[json!({"case_id":"a","pass":true,"trace_id":"t"})]);
    let dest = dir.join(format!("r{n}-{}", history.len()));
    let p = pricing_path();
    let mut args = vec![
        "report",
        "--pricing",
        p.to_str().unwrap(),
        "--usage",
        u.to_str().unwrap(),
        "--evals",
        e.to_str().unwrap(),
        "--out",
        dest.to_str().unwrap(),
    ];
    for h in history {
        args.extend(["--history", h.to_str().unwrap()]);
    }
    let (code, _, err) = run_cli(&args);
    assert_eq!(code, 0, "{err}");
    let file = dest.join("report.json");
    let r = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    (file, r)
}

fn verify_history(file: &Path, dir: &Path, n: u64, history: &[&Path]) -> (i32, String, String) {
    let u = dir.join(format!("u{n}.jsonl"));
    let e = dir.join("e.jsonl");
    let p = pricing_path();
    let mut args = vec![
        "verify",
        "--pricing",
        p.to_str().unwrap(),
        "--usage",
        u.to_str().unwrap(),
        "--evals",
        e.to_str().unwrap(),
    ];
    for h in history {
        args.extend(["--history", h.to_str().unwrap()]);
    }
    args.push(file.to_str().unwrap());
    run_cli(&args)
}
fn hash(r: &Value) -> &Value {
    &r["integrity"]["report_sha256"]
}

#[test]
fn current_point_uses_plain_run_digest_and_history_keeps_file_digest() {
    let dir = tmpdir();
    let (a, plain_a) = make(&dir, 17, &[]);
    let (plain, plain_b) = make(&dir, 18, &[]);
    assert!(plain_a.get("trend").is_none() && plain_a["provenance"].get("history").is_none());
    let (b, with_a) = make(&dir, 18, &[&a]);
    let t = &with_a["trend"];
    assert_eq!(t["points"][0]["report_sha256"], *hash(&plain_a));
    assert_eq!(t["points"][1]["report_sha256"], *hash(&plain_b));
    assert_ne!(hash(&with_a), hash(&plain_b));
    assert_eq!(t["cost_per_success_change_pct"], "5.882353");
    assert_eq!(t["label"], "MEASURED");
    assert_eq!(verify_history(&b, &dir, 18, &[&a]).0, 0);
    assert_eq!(verify_history(&b, &dir, 18, &[&a, &a]).0, 2);
    assert_eq!(verify_history(&b, &dir, 18, &[]).0, 1);
    let (c, with_b) = make(&dir, 19, &[&b]);
    assert_eq!(with_b["trend"]["points"][0]["report_sha256"], *hash(&with_a));
    assert_eq!(with_b["provenance"]["history"][0]["report_sha256"], *hash(&with_a));
    let wrong = verify_history(&c, &dir, 19, &[&plain]);
    assert_eq!(wrong.0, 1);
    assert!(wrong.1.contains("FAIL history"));
    assert_eq!(verify_history(&c, &dir, 19, &[&b]).0, 0);
}

#[test]
fn duplicate_runs_are_omitted_and_duplicate_files_rejected() {
    let d = tmpdir();
    let (a, _) = make(&d, 17, &[]);
    let (b, _) = make(&d, 18, &[]);
    let (b2, _) = make(&d, 18, &[&a]);
    let (c, v) = make(&d, 18, &[&b, &a, &b2]);
    assert_eq!(v["trend"]["points"].as_array().unwrap().len(), 2);
    assert_eq!(v["provenance"]["history"].as_array().unwrap().len(), 1);
    assert_eq!(v["trend"]["cost_per_success_change_pct"], "5.882353");
    assert!(v["trend"]["note"].as_str().unwrap().contains("2 duplicate"));
    assert_eq!(verify_history(&c, &d, 18, &[&a, &b2, &b]).0, 0);
    let (next, v) = make(&d, 19, &[&b, &b2]);
    assert_eq!(v["trend"]["points"].as_array().unwrap().len(), 2);
    assert!(v["trend"]["note"].as_str().unwrap().contains("1 duplicate"));
    assert_eq!(verify_history(&next, &d, 19, &[&b2, &b]).0, 0);
    let (code, _, err) = run_cli(&[
        "report",
        "--usage",
        d.join("u19.jsonl").to_str().unwrap(),
        "--history",
        a.to_str().unwrap(),
        "--history",
        a.to_str().unwrap(),
    ]);
    assert_eq!(code, 2);
    assert!(err.contains("history"));
}

#[test]
fn cap_and_sort_apply_before_history_verification() {
    let d = tmpdir();
    let files = (1..=32).map(|n| make(&d, n, &[]).0).collect::<Vec<_>>();
    let mut paths = files.iter().map(PathBuf::as_path).collect::<Vec<_>>();
    let (c, v) = make(&d, 33, &paths);
    assert_eq!(v["trend"]["points"].as_array().unwrap().len(), 30);
    assert_eq!(v["trend"]["points"][0]["cost_per_success"], "0.012000");
    assert_eq!(v["provenance"]["history"].as_array().unwrap().len(), 29);
    paths.reverse();
    assert_eq!(verify_history(&c, &d, 33, &paths).0, 0);
    assert_eq!(verify_history(&c, &d, 33, &paths[..29]).0, 0);
    let (early, v) = make(&d, 1, &[paths[0]]);
    assert_eq!(v["trend"]["label"], "ESTIMATED");
    assert!(v["trend"]["note"].as_str().unwrap().contains("after"));
    let bad = d.join("bad.json");
    let mut edited = v;
    edited["window"]["end"] = Value::Null;
    fs::write(&bad, edited.to_string()).unwrap();
    assert_eq!(verify_history(&early, &d, 1, &[&bad]).0, 1);
    edited["integrity"]["report_sha256"] = json!(cogsbeacon::analyze::report_hash(&edited));
    fs::write(&bad, edited.to_string()).unwrap();
    assert_eq!(verify_history(&early, &d, 1, &[&bad]).0, 1);
}
