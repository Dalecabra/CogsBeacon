// SPDX-License-Identifier: Apache-2.0
mod common;

use cogsbeacon::adapters::base::Adapter;
use cogsbeacon::adapters::otel::ADAPTER;
use common::{tmpdir, write_rows};
use serde_json::{Value, json};

#[test]
fn contract() {
    common::contract::run("otel", true);
}

fn s(key: &str, value: &str) -> Value {
    json!({"key": key, "value": {"stringValue": value}})
}

fn i(key: &str, value: u64) -> Value {
    json!({"key": key, "value": {"intValue": value.to_string()}})
}

fn span(attrs: Vec<Value>) -> Value {
    json!({
        "traceId": "4bf92f3577b34da6a3ce929d0e0e4736",
        "spanId": "00f067aa0ba902b7",
        "name": "chat m",
        "kind": 3,
        "startTimeUnixNano": "1767225600000000000",
        "endTimeUnixNano": "1767225601250000000",
        "attributes": attrs
    })
}

fn one(span: Value) -> Result<cogsbeacon::model::Record, String> {
    let doc = json!({"resourceSpans": [{"scopeSpans": [{"spans": [span]}]}]});
    let p = write_rows(&tmpdir(), "u.jsonl", &[doc]);
    ADAPTER.parse(&p).map(|mut v| v.remove(0)).map_err(|e| e.to_string())
}

#[test]
fn inclusive_split_and_deprecated_aliases() {
    let r = one(span(vec![
        s("gen_ai.provider.name", "openai"),
        s("gen_ai.request.model", "gpt-4o"),
        i("gen_ai.usage.input_tokens", 1000),
        i("gen_ai.usage.cache_read.input_tokens", 800),
        i("gen_ai.usage.output_tokens", 100),
    ]))
    .unwrap();
    assert_eq!((r.uncached_input_tokens, r.cache_read_tokens), (200, 800));
    assert_eq!(r.provider.as_ref(), "openai");
    assert_eq!(r.model.as_ref(), "gpt-4o");
    assert_eq!(r.latency_ms, Some(1250));
    assert_eq!(r.status.as_str(), "ok");

    let old = one(span(vec![
        s("gen_ai.system", "anthropic"),
        s("gen_ai.request.model", "claude-x"),
        i("gen_ai.usage.prompt_tokens", 300),
        i("gen_ai.usage.completion_tokens", 50),
        i("gen_ai.usage.cache_creation.input_tokens", 100),
        i("gen_ai.usage.cache_read.input_tokens", 50),
        s("cogsbeacon.feature", "summarize"),
    ]))
    .unwrap();
    assert_eq!(old.provider.as_ref(), "anthropic");
    assert_eq!((old.uncached_input_tokens, old.cache_read_tokens), (150, 50));
    assert_eq!(old.cache_write_tokens, vec![("default".to_string(), 100)]);
    assert_eq!(old.output_tokens, 50);
    assert_eq!(old.feature_tag.as_deref(), Some("summarize"));
    assert_eq!(old.status.as_str(), "ok");
}

#[test]
fn error_spans_map_status_and_error_type() {
    let error = span(vec![
        s("gen_ai.provider.name", "openai"),
        s("gen_ai.request.model", "gpt-4o-mini"),
        i("gen_ai.usage.input_tokens", 500),
        s("error.type", "invalid_request_error"),
    ]);
    let mut error = error;
    error["status"] = json!({"code": 2});
    let r = one(error).unwrap();
    assert_eq!(r.status.as_str(), "error");
    assert_eq!(r.error_type.as_deref(), Some("invalid_request_error"));

    let mut timed = span(vec![
        s("gen_ai.provider.name", "openai"),
        s("gen_ai.request.model", "gpt-4o-mini"),
        i("gen_ai.usage.input_tokens", 10),
        s("error.type", "deadline_exceeded"),
    ]);
    timed["status"] = json!({"code": "STATUS_CODE_ERROR"});
    let t = one(timed).unwrap();
    assert_eq!(t.status.as_str(), "timeout");
    assert_eq!(t.error_type.as_deref(), Some("deadline_exceeded"));
}

#[test]
fn text_is_hashed_and_dropped() {
    let r = one(span(vec![
        s("gen_ai.request.model", "gpt-4o"),
        i("gen_ai.usage.input_tokens", 10),
        s("gen_ai.input.messages", "CB-SECRET-MARKER prompt text"),
    ]))
    .unwrap();
    assert_eq!(r.input_hash.as_deref().map(str::len), Some(32));
    assert_eq!(r.prefix_hash.as_deref().map(str::len), Some(32));
    assert!(!format!("{r:?}").contains("CB-SECRET-MARKER"));
}

#[test]
fn jsonl_documents_skip_irrelevant_spans_and_reject_bad_json() {
    let good = json!({"resourceSpans": [{"scopeSpans": [{"spans": [span(vec![
        s("gen_ai.request.model", "gpt-4o"),
        i("gen_ai.usage.input_tokens", 10),
    ])]}]}]});
    let no_model = json!({"resourceSpans": [{"scopeSpans": [{"spans": [span(vec![
        i("gen_ai.usage.input_tokens", 10),
    ])]}]}]});
    let no_usage = json!({"resourceSpans": [{"scopeSpans": [{"spans": [span(vec![
        s("gen_ai.request.model", "gpt-4o"),
    ])]}]}]});
    let p = write_rows(&tmpdir(), "u.jsonl", &[good, no_model, no_usage]);
    assert_eq!(ADAPTER.parse(&p).unwrap().len(), 1);

    let bad = tmpdir().join("bad.jsonl");
    std::fs::write(&bad, "{\"resourceSpans\":[]}\n{oops\n").unwrap();
    assert!(ADAPTER.parse(&bad).unwrap_err().to_string().contains(":2:"));
}
