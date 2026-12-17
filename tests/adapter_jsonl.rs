// SPDX-License-Identifier: Apache-2.0
mod common;

use cogsbeacon::adapters::base::Adapter;
use cogsbeacon::adapters::base::parse_ts;
use cogsbeacon::adapters::jsonl::ADAPTER;
use common::{tmpdir, write_rows};
use serde_json::{Value, json};

#[test]
fn contract() {
    common::contract::run("jsonl", true);
}

fn one(extra: Value) -> Result<cogsbeacon::model::Record, String> {
    let mut row = json!({"ts": "2026-01-01T00:00:00Z", "model": "m"});
    for (k, v) in extra.as_object().unwrap() {
        row[k] = v.clone();
    }
    let p = write_rows(&tmpdir(), "u.jsonl", &[row]);
    ADAPTER.parse(&p).map(|mut v| v.remove(0)).map_err(|e| e.to_string())
}

#[test]
fn inclusive_input_is_split() {
    let r = one(json!({"input_tokens": 1000, "cache_read_tokens": 800})).unwrap();
    assert_eq!((r.uncached_input_tokens, r.cache_read_tokens), (200, 800));
    let w = one(json!({"input_tokens": 1000, "cache_read_tokens": 100, "cache_write_tokens": {"5m": 300}})).unwrap();
    assert_eq!(w.uncached_input_tokens, 600);
}

#[test]
fn bad_numbers_are_rejected_with_a_line_number() {
    assert!(one(json!({"uncached_input_tokens": 10, "input_tokens": 11})).is_err());
    assert!(one(json!({"input_tokens": 10, "cache_read_tokens": 11})).is_err());
    assert!(one(json!({"input_tokens": -1})).unwrap_err().contains(":1:"));
    assert!(one(json!({"input_tokens": 1.5})).is_err());
}

#[test]
fn text_is_hashed_and_dropped() {
    let r = one(json!({"input_tokens": 1, "input_text": "secret words"})).unwrap();
    assert_eq!(r.input_hash.as_deref().map(str::len), Some(32));
    assert!(!format!("{r:?}").contains("secret"));
}

#[test]
fn bad_json_reports_the_line() {
    let p = tmpdir().join("u.jsonl");
    std::fs::write(
        &p,
        "{\"ts\":\"2026-01-01T00:00:00Z\",\"model\":\"m\",\"input_tokens\":1}\n{oops\n",
    )
    .unwrap();
    assert!(ADAPTER.parse(&p).unwrap_err().to_string().contains(":2:"));
}

#[test]
fn timestamps_in_every_supported_shape_agree() {
    let at = |v: Value| parse_ts(Some(&v), "x", 1).unwrap();
    let want = at(json!("2026-01-01T05:30:00+05:30"));
    for v in [
        json!(1_767_225_600),
        json!(1_767_225_600_000i64),
        json!(1_767_225_600_000_000i64),
        json!(1_767_225_600_000_000_000i64),
        json!("2026-01-01T00:00:00"),
        json!("1767225600"),
    ] {
        assert_eq!(at(v.clone()), want, "{v}");
    }
    assert!(parse_ts(Some(&json!("yesterday")), "x", 1).is_err());
    assert!(parse_ts(None, "x", 1).is_err());
}
