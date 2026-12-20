// SPDX-License-Identifier: Apache-2.0
mod common;

use cogsbeacon::adapters::base::Adapter;
use cogsbeacon::adapters::bedrock::ADAPTER;
use common::{tmpdir, write_rows};
use serde_json::{Value, json};

#[test]
fn contract() {
    common::contract::run("bedrock", true);
}

fn log(extra: Value) -> Value {
    let mut row = json!({
        "schemaType": "ModelInvocationLog",
        "schemaVersion": "1.0",
        "timestamp": "2026-01-01T00:00:00Z",
        "region": "us-east-1",
        "requestId": "req-t",
        "operation": "Converse",
        "modelId": "m",
        "input": {"inputTokenCount": 10},
        "output": {"outputTokenCount": 5}
    });
    for (k, v) in extra.as_object().unwrap() {
        row[k] = v.clone();
    }
    row
}

fn one(entry: Value) -> Result<cogsbeacon::model::Record, String> {
    let p = write_rows(&tmpdir(), "u.jsonl", &[entry]);
    ADAPTER.parse(&p).map(|mut v| v.remove(0)).map_err(|e| e.to_string())
}

#[test]
fn arn_model_id_uses_last_path_segment() {
    let r = one(log(json!({
        "modelId": "arn:aws:bedrock:us-east-1:123456789012:inference-profile/us.anthropic.claude-sonnet-4-20250514-v1:0"
    })))
    .unwrap();
    assert_eq!(r.model.as_ref(), "us.anthropic.claude-sonnet-4-20250514-v1:0");
    assert_eq!(r.provider.as_ref(), "bedrock");
    let plain = one(log(json!({}))).unwrap();
    assert_eq!(plain.model.as_ref(), "m");
}

#[test]
fn cache_counts_are_exclusive_of_input_and_use_default_ttl() {
    let r = one(log(json!({
        "input": {
            "inputTokenCount": 1000,
            "cacheReadInputTokenCount": 800,
            "cacheWriteInputTokenCount": 100
        },
        "output": {"outputTokenCount": 90}
    })))
    .unwrap();
    assert_eq!((r.uncached_input_tokens, r.cache_read_tokens), (1000, 800));
    assert_eq!(r.cache_write_tokens, vec![("default".to_string(), 100)]);
    assert_eq!(r.output_tokens, 90);
    assert_eq!(r.status.as_str(), "unknown");
    assert_eq!(r.region.as_deref(), Some("us-east-1"));
    assert_eq!(r.span_id.as_deref(), Some("req-t"));
}

#[test]
fn cloudwatch_wrapper_parses_and_irrelevant_lines_skip() {
    let raw = log(json!({"requestId": "raw"}));
    let inner = log(json!({"requestId": "wrapped"}));
    let wrapper = json!({
        "timestamp": 1767225600000u64,
        "message": inner.to_string(),
        "ingestionTime": 1767225601000u64
    });
    let other = json!({"level": "INFO", "message": "not an invocation log"});
    let p = write_rows(&tmpdir(), "u.jsonl", &[raw, wrapper, other]);
    let records = ADAPTER.parse(&p).unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].span_id.as_deref(), Some("raw"));
    assert_eq!(records[1].span_id.as_deref(), Some("wrapped"));

    let bad = tmpdir().join("bad.jsonl");
    std::fs::write(&bad, "{not valid\n").unwrap();
    assert!(ADAPTER.parse(&bad).unwrap_err().to_string().contains(":1:"));
}

#[test]
fn input_body_text_is_hashed_and_dropped() {
    let r = one(log(json!({
        "input": {
            "inputTokenCount": 30,
            "inputBodyJson": {"messages": [{"role": "user", "content": "CB-SECRET-MARKER prompt"}]}
        },
        "output": {
            "outputTokenCount": 7,
            "outputBodyJson": {"output": "CB-SECRET-MARKER answer"}
        }
    })))
    .unwrap();
    assert_eq!(r.input_hash.as_deref().map(str::len), Some(32));
    assert_eq!(r.prefix_hash.as_deref().map(str::len), Some(32));
    assert!(!format!("{r:?}").contains("CB-SECRET-MARKER"));
}
