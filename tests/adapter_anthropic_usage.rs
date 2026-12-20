// SPDX-License-Identifier: Apache-2.0
mod common;

use cogsbeacon::adapters;
use cogsbeacon::adapters::base::record_to_value;
use cogsbeacon::model::Record;
use rust_decimal::Decimal;
use std::path::PathBuf;
use std::str::FromStr;

fn input() -> PathBuf {
    common::fixtures().join("adapters/anthropic_usage/input.jsonl")
}

fn records() -> Vec<Record> {
    adapters::get("anthropic_usage")
        .expect("anthropic_usage is built")
        .parse(&input())
        .expect("fixture parses")
}

#[test]
fn contract() {
    common::contract::run("anthropic_usage", false);
}

#[test]
fn cache_creation_is_split_by_ttl() {
    let records = records();
    assert_eq!(records.len(), 7);
    let first = &records[0];
    assert_eq!(first.model.as_ref(), "claude-sonnet-4-5");
    assert_eq!(first.uncached_input_tokens, 1500);
    assert_eq!(first.cache_read_tokens, 800);
    assert_eq!(
        first.cache_write_tokens,
        vec![("1h".to_string(), 200), ("5m".to_string(), 300)]
    );
    assert_eq!(first.output_tokens, 400);
    assert_eq!(first.request_count, 1);
    assert_eq!(first.service_tier.as_ref(), "standard");
    assert_eq!(first.feature_tag.as_deref(), Some("wrkspc_abc"));
    assert_eq!(first.provider.as_ref(), "anthropic");

    let batch = &records[1];
    assert_eq!(batch.service_tier.as_ref(), "batch");
    assert!(batch.cache_write_tokens.is_empty());
    assert_eq!(batch.uncached_input_tokens, 1000);
    assert!(records.iter().all(|record| record.aggregate));
}

#[test]
fn cost_amounts_are_cents_converted_to_dollars() {
    let records = records();
    let first = &records[2];
    assert_eq!(first.model.as_ref(), "claude-opus-4-1");
    assert_eq!(first.service_tier.as_ref(), "standard");
    assert_eq!(first.provider_reported_cost, Some(Decimal::from_str("1.2345").unwrap()));
    assert_eq!(first.feature_tag.as_deref(), Some("wrkspc_abc"));
    assert_eq!(
        first.uncached_input_tokens + first.cache_read_tokens + first.output_tokens,
        0
    );
    let second = &records[3];
    assert_eq!(second.model.as_ref(), "unknown");
    assert_eq!(second.provider_reported_cost, Some(Decimal::from_str("0.50").unwrap()));
}

#[test]
fn beta_usage_keeps_requests_and_cost_units() {
    let records = records();
    let beta = &records[4];
    assert_eq!(beta.model.as_ref(), "claude-opus-5-5");
    assert_eq!(beta.service_tier.as_ref(), "batch");
    assert_eq!(beta.request_count, 12);
    assert_eq!(beta.uncached_input_tokens, 1000);
    assert_eq!(beta.cache_read_tokens, 200);
    assert_eq!(
        beta.cache_write_tokens,
        vec![("1h".to_string(), 50), ("5m".to_string(), 150)]
    );
    assert_eq!(beta.output_tokens, 700);
    assert_eq!(beta.feature_tag.as_deref(), Some("wrkspc_beta"));

    let missing = &records[5];
    assert_eq!(missing.model.as_ref(), "unknown");
    assert_eq!(missing.service_tier.as_ref(), "default");
    assert_eq!(missing.request_count, 1);

    let beta_cost = &records[6];
    assert_eq!(beta_cost.model.as_ref(), "claude-opus-5-5");
    assert_eq!(beta_cost.service_tier.as_ref(), "batch");
    assert_eq!(beta_cost.request_count, 12);
    assert_eq!(
        beta_cost.provider_reported_cost,
        Some(Decimal::from_str("412.8").unwrap())
    );
    assert_eq!(beta_cost.output_tokens, 0);
}

#[test]
fn free_text_is_not_kept() {
    let kept: Vec<String> = records().iter().map(record_to_value).map(|v| v.to_string()).collect();
    assert!(!kept.join("\n").contains(common::SECRET));
}
