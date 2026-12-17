// SPDX-License-Identifier: Apache-2.0
mod common;

use cogsbeacon::adapters;
use cogsbeacon::adapters::base::record_to_value;
use cogsbeacon::model::Record;
use rust_decimal::Decimal;
use std::path::PathBuf;
use std::str::FromStr;

fn input() -> PathBuf {
    common::fixtures().join("adapters/openai_usage/input.jsonl")
}

fn records() -> Vec<Record> {
    adapters::get("openai_usage")
        .expect("openai_usage is built")
        .parse(&input())
        .expect("fixture parses")
}

#[test]
fn contract() {
    common::contract::run("openai_usage", false);
}

#[test]
fn inclusive_cached_split_and_batch_tier() {
    let records = records();
    assert_eq!(records.len(), 5);
    let first = &records[0];
    assert_eq!(first.uncached_input_tokens, 500);
    assert_eq!(first.cache_read_tokens, 400);
    assert_eq!(
        first.cache_write_tokens,
        vec![("12h".to_string(), 25), ("30m".to_string(), 75)]
    );
    assert_eq!(first.output_tokens, 500);
    assert_eq!(first.request_count, 5);
    assert_eq!(first.service_tier.as_ref(), "default");
    assert_eq!(first.feature_tag.as_deref(), Some("proj_usage_1"));
    assert_eq!(first.provider.as_ref(), "openai");

    let batch = &records[1];
    assert_eq!(batch.service_tier.as_ref(), "batch");
    assert_eq!(batch.uncached_input_tokens, 2000);
    assert_eq!(batch.cache_read_tokens, 0);
    assert!(batch.cache_write_tokens.is_empty());
    assert_eq!(batch.request_count, 2);

    let fully_cached = &records[2];
    assert_eq!(fully_cached.uncached_input_tokens, 0);
    assert_eq!(fully_cached.cache_read_tokens, 800);
    assert_eq!(fully_cached.service_tier.as_ref(), "flex");
    assert!(records.iter().all(|record| record.aggregate));
}

#[test]
fn cost_rows_are_provider_reported_dollars() {
    let records = records();
    let first = &records[3];
    assert_eq!(first.model.as_ref(), "gpt-5.1, input_tokens");
    assert_eq!(first.provider_reported_cost, Some(Decimal::from_str("0.06").unwrap()));
    assert_eq!(first.request_count, 1);
    assert_eq!(first.feature_tag.as_deref(), Some("proj_usage_1"));
    assert_eq!(
        first.uncached_input_tokens + first.cache_read_tokens + first.output_tokens,
        0
    );
    let second = &records[4];
    assert_eq!(second.model.as_ref(), "unknown");
    assert_eq!(second.provider_reported_cost, Some(Decimal::from_str("12.34").unwrap()));
}

#[test]
fn free_text_is_not_kept() {
    let kept: Vec<String> = records().iter().map(record_to_value).map(|v| v.to_string()).collect();
    assert!(!kept.join("\n").contains(common::SECRET));
}

#[test]
fn report_cli_reconciles_against_billing_fixture() {
    let out = common::tmpdir();
    let usage = common::fixtures().join("usage_basic.jsonl");
    let billing = common::fixtures().join("adapters/openai_usage/billing.jsonl");
    let pricing = common::fixtures().join("pricing_test.json");
    let result = common::run_cli(&[
        "report",
        "--usage",
        usage.to_str().expect("usage path"),
        "--billing",
        billing.to_str().expect("billing path"),
        "--pricing",
        pricing.to_str().expect("pricing path"),
        "--out",
        out.to_str().expect("out path"),
    ]);
    assert_eq!(result.0, 0, "report exits 0: {}", result.2);
    let report = std::fs::read_to_string(out.join("report.md")).expect("report.md written");
    let gap = report
        .lines()
        .find(|line| line.contains("Gap vs billed cost"))
        .expect("reconciliation row");
    assert!(!gap.contains("Not available"), "reconciliation is computed: {gap}");
    assert!(gap.contains("%"), "reconciliation shows a gap percentage: {gap}");
}
