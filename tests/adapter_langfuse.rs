// SPDX-License-Identifier: Apache-2.0
mod common;

use cogsbeacon::adapters::base::Adapter;
use cogsbeacon::adapters::langfuse::ADAPTER;
use cogsbeacon::model::{Record, Status};
use common::{tmpdir, write_rows};
use serde_json::{Value, json};

#[test]
fn contract() {
    common::contract::run("langfuse", true);
}

fn records(rows: &[Value]) -> Vec<Record> {
    let p = write_rows(&tmpdir(), "u.jsonl", rows);
    ADAPTER.parse(&p).expect("observations parse")
}

fn one(extra: Value) -> Record {
    let mut row = json!({
        "id": "obs-1",
        "traceId": "trace-1",
        "type": "GENERATION",
        "startTime": "2026-01-01T00:00:00Z",
        "model": "gpt-4o"
    });
    for (k, v) in extra.as_object().unwrap() {
        row[k] = v.clone();
    }
    records(&[row]).remove(0)
}

#[test]
fn non_generation_observations_are_skipped() {
    let got = records(&[
        json!({"id": "s", "traceId": "t", "type": "SPAN", "startTime": "2026-01-01T00:00:00Z"}),
        json!({"id": "g", "traceId": "t", "type": "GENERATION", "startTime": "2026-01-01T00:00:00Z", "model": "gpt-4o"}),
        json!({"id": "e", "traceId": "t", "type": "EVENT", "startTime": "2026-01-01T00:00:00Z"}),
        json!({"id": "m", "traceId": "t", "type": "EMBEDDING", "startTime": "2026-01-01T00:00:00Z", "model": "text-embedding-3-small"}),
    ]);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].span_id.as_deref(), Some("g"));
    assert_eq!(got[0].source.as_ref(), "langfuse");
}

#[test]
fn usage_details_are_exclusive_buckets() {
    let r = one(json!({
        "usageDetails": {
            "input": 100,
            "output": 40,
            "cache_read_input_tokens": 500,
            "cache_creation_input_tokens": 200,
            "output_reasoning_tokens": 10
        }
    }));
    assert_eq!(r.uncached_input_tokens, 100);
    assert_eq!(r.cache_read_tokens, 500);
    assert_eq!(r.cache_write_tokens, vec![("default".to_string(), 200)]);
    assert_eq!(r.output_tokens, 50);
    assert_eq!(r.reasoning_tokens, 10);

    let canonical = one(json!({"usageDetails": {
        "input": 25,
        "output": 15,
        "input_cached_tokens": 400,
        "input_cache_creation_5m": 300,
        "input_cache_creation_1h": 50,
        "input_cache_creation": 10,
        "output_reasoning_tokens": 5
    }}));
    assert_eq!(canonical.cache_read_tokens, 400);
    assert_eq!(
        canonical.cache_write_tokens,
        vec![
            ("1h".to_string(), 50),
            ("5m".to_string(), 300),
            ("default".to_string(), 10)
        ]
    );
    assert_eq!((canonical.output_tokens, canonical.reasoning_tokens), (20, 5));
}

#[test]
fn error_level_maps_to_error() {
    assert_eq!(one(json!({"level": "ERROR"})).status, Status::Error);
    assert_eq!(one(json!({"level": "DEFAULT"})).status, Status::Unknown);
    assert_eq!(one(json!({})).status, Status::Unknown);
}

#[test]
fn wrapped_pages_cost_total_and_tags_are_read() {
    let page = json!({
        "data": [{
            "id": "g1",
            "traceId": "t1",
            "type": "GENERATION",
            "startTime": "2026-01-01T00:00:00Z",
            "endTime": "2026-01-01T00:00:01Z",
            "model": "gpt-4o",
            "level": "DEFAULT",
            "usageDetails": {"input": 10, "output": 2},
            "costDetails": {"total": 0.0012},
            "tags": ["feature:qa"]
        }],
        "meta": {"cursor": null}
    });
    let p = tmpdir().join("observations.json");
    std::fs::write(&p, serde_json::to_string(&page).unwrap()).unwrap();
    let got = ADAPTER.parse(&p).unwrap();
    assert_eq!(got.len(), 1);
    let r = &got[0];
    assert_eq!(
        r.provider_reported_cost.map(|d| d.to_string()).as_deref(),
        Some("0.0012")
    );
    assert_eq!(r.feature_tag.as_deref(), Some("feature:qa"));
    assert_eq!(r.latency_ms, Some(1000));

    let fallback = one(json!({"totalCost": 0.5}));
    assert_eq!(
        fallback.provider_reported_cost.map(|d| d.to_string()).as_deref(),
        Some("0.5")
    );
}
