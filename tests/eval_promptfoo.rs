// SPDX-License-Identifier: Apache-2.0
mod common;

use cogsbeacon::evals;
use rust_decimal::Decimal;
use std::str::FromStr;

fn fixture() -> std::path::PathBuf {
    common::fixtures().join("evals/promptfoo/results.json")
}

#[test]
fn reads_results_and_counts_pass_fail() {
    let path = fixture();
    assert_eq!(evals::detect(&path).expect("detected").name(), "promptfoo");
    let reader = evals::get("promptfoo").expect("promptfoo is built");
    let cases = reader.parse(&path).expect("fixture parses");
    assert_eq!(cases.len(), 4);
    assert_eq!(cases.iter().filter(|case| case.passed).count(), 2);
    assert_eq!(cases.iter().filter(|case| !case.passed).count(), 2);
    let ids: Vec<&str> = cases.iter().map(|case| case.case_id.as_str()).collect();
    assert_eq!(
        ids,
        ["test0:prompt0", "test1:prompt0", "test0:prompt1", "test1:prompt1"]
    );
    assert!(cases.iter().all(|case| case.source == "promptfoo"));
    assert_eq!(cases[0].cost, Some(Decimal::from_str("0.0012").unwrap()));
    assert_eq!(cases[0].trace_id.as_deref(), Some("trace-001"));
    assert_eq!(cases[1].cost, Some(Decimal::from_str("0.0005").unwrap()));
    assert_eq!(cases[1].trace_id, None);
    assert_eq!(cases[2].cost, None);
    assert_eq!(cases[3].cost, Some(Decimal::from_str("0.0003").unwrap()));
    assert_eq!(cases[3].trace_id.as_deref(), Some("trace-004"));
    assert!(!format!("{cases:?}").contains(common::SECRET));
}

#[test]
fn reads_jsonl_result_rows() {
    let path = common::tmpdir().join("results.jsonl");
    let body = concat!(
        "{\"testIdx\":0,\"promptIdx\":0,\"success\":true,\"cost\":0.002}\n",
        "{\"testIdx\":1,\"promptIdx\":0,\"success\":false}\n"
    );
    std::fs::write(&path, body).expect("write rows");
    assert_eq!(evals::detect(&path).expect("detected").name(), "promptfoo");
    let cases = evals::get("promptfoo")
        .expect("promptfoo is built")
        .parse(&path)
        .expect("rows parse");
    assert_eq!(cases.len(), 2);
    assert_eq!(cases[0].case_id, "test0:prompt0");
    assert!(cases[0].passed);
    assert_eq!(cases[0].cost, Some(Decimal::from_str("0.002").unwrap()));
    assert!(!cases[1].passed);
    assert_eq!(cases[1].cost, None);
}

#[test]
fn does_not_claim_native_eval_fixture() {
    let native = common::fixtures().join("evals_basic.jsonl");
    assert_eq!(evals::detect(&native).expect("detected").name(), "jsonl");
}

#[test]
fn pretty_printed_full_export_is_detected_and_parsed() {
    let value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture()).expect("fixture text")).expect("fixture JSON");
    let path = common::tmpdir().join("results.pretty.json");
    std::fs::write(&path, serde_json::to_string_pretty(&value).expect("pretty JSON")).expect("write pretty");
    assert_eq!(evals::detect(&path).expect("detected").name(), "promptfoo");
    let cases = evals::get("promptfoo")
        .expect("promptfoo is built")
        .parse(&path)
        .expect("pretty export parses");
    assert_eq!(cases.len(), 4);
    assert_eq!(cases.iter().filter(|case| case.passed).count(), 2);
}
