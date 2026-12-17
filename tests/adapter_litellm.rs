// SPDX-License-Identifier: Apache-2.0
mod common;

use cogsbeacon::adapters::base::Adapter;
use cogsbeacon::adapters::litellm::ADAPTER;
use cogsbeacon::model::{Record, Status};
use common::{SECRET, tmpdir, write_rows};
use serde_json::{Value, json};

#[test]
fn contract() {
    common::contract::run("litellm", true);
}

fn parse(rows: &[Value]) -> Vec<Record> {
    let p = write_rows(&tmpdir(), "u.jsonl", rows);
    ADAPTER.parse(&p).expect("rows parse")
}

fn one(extra: Value) -> Record {
    let mut row = json!({
        "request_id": "r1",
        "startTime": "2026-01-01T00:00:00Z",
        "model": "gpt-4o",
        "custom_llm_provider": "openai",
        "status": "success"
    });
    for (k, v) in extra.as_object().unwrap() {
        row[k] = v.clone();
    }
    parse(&[row]).remove(0)
}

#[test]
fn cached_tokens_from_metadata_are_split() {
    let openai = one(json!({
        "prompt_tokens": 1000,
        "completion_tokens": 10,
        "metadata": {"usage_object": {"prompt_tokens_details": {"cached_tokens": 800}}}
    }));
    assert_eq!((openai.uncached_input_tokens, openai.cache_read_tokens), (200, 800));

    let anthropic = one(json!({
        "prompt_tokens": 1000,
        "completion_tokens": 10,
        "metadata": {"additional_usage_values": {"prompt_tokens_details": {
            "cached_tokens": 600,
            "cache_creation_tokens": 300,
            "cache_creation_token_details": {
                "ephemeral_5m_input_tokens": 200,
                "ephemeral_1h_input_tokens": 100
            }
        }}}
    }));
    assert_eq!(anthropic.uncached_input_tokens, 100);
    assert_eq!(anthropic.cache_read_tokens, 600);
    assert_eq!(
        anthropic.cache_write_tokens,
        vec![("1h".to_string(), 100), ("5m".to_string(), 200)]
    );

    let csv_shaped = one(json!({
        "prompt_tokens": 100,
        "completion_tokens": 1,
        "metadata": "{\"usage_object\":{\"cache_read_input_tokens\":60}}"
    }));
    assert_eq!(
        (csv_shaped.uncached_input_tokens, csv_shaped.cache_read_tokens),
        (40, 60)
    );
}

#[test]
fn failure_status_maps_to_error() {
    assert_eq!(one(json!({"status": "failure"})).status, Status::Error);
    assert_eq!(one(json!({"status": "success"})).status, Status::Ok);
    assert_eq!(one(json!({"status": ""})).status, Status::Unknown);
}

#[test]
fn first_request_tag_becomes_feature_tag() {
    let r = one(json!({"request_tags": ["feature:chat", "tenant:acme"]}));
    assert_eq!(r.feature_tag.as_deref(), Some("feature:chat"));
    assert_eq!(one(json!({"request_tags": []})).feature_tag, None);
}

#[test]
fn json_export_rows_keep_fields_and_drop_text() {
    let p = tmpdir().join("spend.json");
    let rows = json!([{
        "request_id": "r1",
        "startTime": "2026-01-01T00:00:00Z",
        "endTime": "2026-01-01T00:00:02Z",
        "model": "gpt-4o",
        "custom_llm_provider": "openai",
        "prompt_tokens": 10,
        "completion_tokens": 5,
        "spend": 0.25,
        "status": "success",
        "metadata": {"usage_object": {"prompt_tokens_details": {"cached_tokens": 4}}},
        "request_tags": ["sdk"],
        "session_id": "trace-9",
        "messages": [{"role": "user", "content": "CB-SECRET-MARKER hello"}]
    }]);
    std::fs::write(&p, serde_json::to_string(&rows).unwrap()).unwrap();
    let got = ADAPTER.parse(&p).unwrap();
    assert_eq!(got.len(), 1);
    let r = &got[0];
    assert_eq!((r.uncached_input_tokens, r.cache_read_tokens), (6, 4));
    assert_eq!(r.provider_reported_cost.map(|d| d.to_string()).as_deref(), Some("0.25"));
    assert_eq!(r.latency_ms, Some(2000));
    assert_eq!(r.trace_id.as_deref(), Some("trace-9"));
    assert_eq!(r.feature_tag.as_deref(), Some("sdk"));
    assert!(!format!("{r:?}").contains(SECRET));
}
