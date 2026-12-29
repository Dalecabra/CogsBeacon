// SPDX-License-Identifier: Apache-2.0
mod common;
use cogsbeacon::{html::render_html, jsonutil::dec, render::render};
use common::*;
use rust_decimal::Decimal;
use serde_json::{Value, json};

fn row<'a>(r: &'a Value, key: &str) -> &'a Value {
    r["summary"]["by_feature"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["key"][0] == key)
        .unwrap()
}

#[test]
fn measured_parts_sum_and_estimates_are_local() {
    let r = basic_report();
    let sum: Decimal = r["summary"]["by_feature"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| dec(&v["measured_waste"]))
        .sum();
    assert_eq!(Some(sum), dec(&r["waste"]["measured_total"]));
    for (name, cost, pct) in [
        ("chat", "0.003000", "33.333333"),
        ("extract", "0.013500", "100.000000"),
        ("search", "0.000000", "0.000000"),
        ("support", "0.000000", "0.000000"),
    ] {
        assert_eq!(row(&r, name)["measured_waste"], cost);
        assert_eq!(row(&r, name)["measured_waste_pct"], pct);
    }
    assert_eq!(row(&r, "(untagged)")["measured_waste"], "0.000000");
    assert!(row(&r, "(untagged)")["measured_waste_pct"].is_null());
    assert_eq!(
        row(&r, "support")["largest_estimated"],
        json!({"id":"cache_opportunity","low":"0.018450","high":"0.036000","cost":"0.036000"})
    );
    assert_eq!(
        row(&r, "search")["largest_estimated"],
        json!({"id":"retry_duplication","low":null,"high":null,"cost":"0.001125"})
    );
    for name in ["chat", "extract", "(untagged)"] {
        assert!(row(&r, name)["largest_estimated"].is_null());
    }
}

#[test]
fn cross_feature_cache_cost_follows_repeats_and_aggregates_are_unavailable() {
    let mut rows:Vec<Value>=["origin","x","y"].iter().enumerate().map(|(i,tag)|json!({"ts":1767225600+i,"model":"acme-large","provider":"acme","feature_tag":tag,"input_tokens":5000,"prefix_hash":"same","status":"ok"})).collect();
    rows.push(json!({"ts":1767225700,"model":"acme-large","aggregate":true,"feature_tag":"bill","input_tokens":500,"request_count":7}));
    let u = write_rows(&tmpdir(), "u.jsonl", &rows);
    let r = report_for(&[&u], &[], &cfg(None), None, &[]);
    assert_eq!(row(&r, "x")["largest_estimated"]["high"], "0.012000");
    assert_eq!(row(&r, "y")["largest_estimated"]["low"], "0.006150");
    assert!(row(&r, "origin")["largest_estimated"].is_null());
    assert!(row(&r, "bill")["measured_waste"].is_null());
}

#[test]
fn ten_features_and_the_rest_are_escaped() {
    let mut rows=(0..12).map(|i|json!({"ts":1767225600+i,"model":"acme-large","input_tokens":1000+i,"feature_tag":format!("feature-{i}")})).collect::<Vec<Value>>();
    rows.push(json!({"ts":1767225640,"model":"acme-large","input_tokens":9000,"feature_tag":"@team|<demo>"}));
    let u = write_rows(&tmpdir(), "u.jsonl", &rows);
    let r = report_for(&[&u], &[], &cfg(None), None, &[]);
    let md = render(&r);
    let html = render_html(&r);
    assert_eq!(md.matches("<details>").count(), 2);
    assert!(!md.contains("@team"));
    for s in [&md, &html] {
        assert!(s.contains("By feature") && s.contains("Other (3)") && s.contains("feature-11"));
        assert!(!s.contains("<demo>") && !s.contains("feature-0"));
    }
}

#[test]
fn otel_reasoning_is_clamped_and_unreported_reasoning_is_unavailable() {
    let mut spans: Value =
        serde_json::from_slice(&std::fs::read(fixtures().join("adapters/otel/input.json")).unwrap()).unwrap();
    let span = &mut spans["resourceSpans"][0]["scopeSpans"][0]["spans"][0];
    span["attributes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"key":"gen_ai.usage.reasoning.output_tokens","value":{"intValue":"99999999"}}));
    let p = tmpdir().join("otel.json");
    std::fs::write(&p, spans.to_string()).unwrap();
    let input = cogsbeacon::inputs::load_usage(p.to_str().unwrap()).unwrap();
    let first = &input.records[0];
    assert!(first.output_tokens > 0);
    assert_eq!(first.reasoning_tokens, first.output_tokens);
    let r = basic_report();
    assert_eq!(r["summary"]["reasoning_cost_share_pct"]["label"], "NOT_AVAILABLE");
    assert!(r["summary"]["reasoning_cost_share_pct"]["value"].is_null());
}

#[test]
fn measured_microdollars_still_reconcile_after_rounding() {
    let rows = ["a", "b"]
        .map(|tag| json!({"ts":1767225600,"model":"acme-small","input_tokens":2,"status":"error","feature_tag":tag}));
    let file = write_rows(&tmpdir(), "micro.jsonl", &rows);
    let r = report_for(&[&file], &[], &cfg(None), None, &[]);
    let sum: Decimal = r["summary"]["by_feature"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| dec(&v["measured_waste"]))
        .sum();
    assert_eq!(r["waste"]["measured_total"], "0.000001");
    assert_eq!(Some(sum), dec(&r["waste"]["measured_total"]));
}
