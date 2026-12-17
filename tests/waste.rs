// SPDX-License-Identifier: Apache-2.0
mod common;

use cogsbeacon::config::Config;
use cogsbeacon::jsonutil::dec;
use common::{report_for, tmpdir, write_rows};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::collections::HashMap;

fn d(s: &str) -> Decimal {
    s.parse().unwrap()
}

/// Row `i` is i seconds after 10:00:00. Pass overrides; a null value removes the key.
fn row(i: u32, mods: Value) -> Value {
    let mut r = json!({"ts": format!("2026-01-05T10:{:02}:{:02}Z", i / 60, i % 60), "provider": "acme", "model": "acme-large",
        "input_tokens": 1000, "output_tokens": 0, "status": "ok"});
    for (k, v) in mods.as_object().unwrap() {
        if v.is_null() {
            r.as_object_mut().unwrap().remove(k);
        } else {
            r[k] = v.clone();
        }
    }
    r
}

fn items(rows: Vec<Value>, config: Config) -> HashMap<String, Value> {
    let dir = tmpdir();
    let p = write_rows(&dir, "u.jsonl", &rows);
    let rep = report_for(&[&p], &[], &config, None, &[]);
    rep["waste"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["id"].as_str().unwrap().to_string(), i.clone()))
        .collect()
}

fn money(v: &Value) -> Decimal {
    dec(v).unwrap()
}

#[test]
fn retries_by_idempotency_key_are_measured() {
    let w = &items(
        vec![
            row(0, json!({"status": "error", "idempotency_key": "k"})),
            row(1, json!({"status": "error", "idempotency_key": "k"})),
            row(2, json!({"idempotency_key": "k"})),
        ],
        Config::default(),
    )["retry_duplication"];
    assert_eq!(w["label"], "MEASURED");
    assert_eq!(
        (w["calls"].as_u64(), money(&w["cost"]), money(&w["measured_part"])),
        (Some(2), d("0.006"), d("0.006"))
    );
    let dup = &items(
        vec![
            row(0, json!({"idempotency_key": "k"})),
            row(1, json!({"idempotency_key": "k"})),
        ],
        Config::default(),
    )["retry_duplication"];
    assert_eq!(dup["calls"], 1);
}

#[test]
fn hash_retries_need_a_prior_failure_and_a_short_gap() {
    let sampled = &items(
        vec![row(0, json!({"input_hash": "h"})), row(1, json!({"input_hash": "h"}))],
        Config::default(),
    )["retry_duplication"];
    assert_eq!(sampled["calls"], 0);
    let retried = &items(
        vec![
            row(0, json!({"input_hash": "h", "status": "timeout"})),
            row(1, json!({"input_hash": "h"})),
        ],
        Config::default(),
    )["retry_duplication"];
    assert_eq!(
        (retried["calls"].as_u64(), retried["label"].as_str()),
        (Some(1), Some("ESTIMATED"))
    );
    assert_eq!(money(&retried["measured_part"]), Decimal::ZERO);
    let far = &items(
        vec![
            row(0, json!({"input_hash": "h", "status": "error"})),
            row(200, json!({"input_hash": "h"})),
        ],
        Config::default(),
    )["retry_duplication"];
    assert_eq!(far["calls"], 0);
}

#[test]
fn attempt_field_upgrades_to_measured_and_all_failed_attempts_count() {
    let w = &items(
        vec![
            row(0, json!({"input_hash": "h", "status": "error", "attempt": 1})),
            row(1, json!({"input_hash": "h", "attempt": 2})),
        ],
        Config::default(),
    )["retry_duplication"];
    assert_eq!(w["label"], "MEASURED");
    let all = &items(
        vec![
            row(0, json!({"idempotency_key": "k", "status": "error"})),
            row(1, json!({"idempotency_key": "k", "status": "error"})),
        ],
        Config::default(),
    )["retry_duplication"];
    assert_eq!(all["calls"], 2);
    assert_eq!(
        items(vec![row(0, json!({}))], Config::default())["retry_duplication"]["label"],
        "NOT_AVAILABLE"
    );
}

#[test]
fn failed_calls_are_not_double_counted() {
    let w = items(
        vec![
            row(0, json!({"status": "error", "idempotency_key": "k"})),
            row(1, json!({"idempotency_key": "k"})),
            row(2, json!({"status": "error"})),
        ],
        Config::default(),
    );
    assert_eq!(w["retry_duplication"]["calls"], 1);
    assert_eq!(w["failed_calls"]["calls"], 1);
    assert_eq!(
        items(vec![row(0, json!({"status": null}))], Config::default())["failed_calls"]["label"],
        "NOT_AVAILABLE"
    );
    let partial = &items(
        vec![row(0, json!({"status": "error"})), row(1, json!({"status": null}))],
        Config::default(),
    )["failed_calls"];
    assert!(partial["note"].as_str().unwrap().contains("50.0%"));
    let ranked = &items(
        vec![
            row(0, json!({"status": "error", "error_type": "b"})),
            row(1, json!({"status": "error", "error_type": "a"})),
            row(2, json!({"status": "error", "error_type": "a"})),
        ],
        Config::default(),
    )["failed_calls"];
    assert_eq!(ranked["top_error_types"][0], json!({"error_type": "a", "calls": 2}));
}

#[test]
fn cache_opportunity_range_and_ceiling() {
    let repeats = |n: u32, tokens: u64| {
        (0..n)
            .map(|i| row(i, json!({"prefix_hash": "p", "input_tokens": tokens})))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        items(repeats(2, 5000), Config::default())["cache_opportunity"]["calls"],
        0
    );
    assert_eq!(
        items(repeats(5, 500), Config::default())["cache_opportunity"]["calls"],
        0
    );
    let w = &items(repeats(3, 5000), Config::default())["cache_opportunity"];
    assert_eq!((money(&w["low"]), money(&w["high"])), (d("0.0123"), d("0.024")));
    let cfg = Config {
        cache_savings_low: d("0.95"),
        cache_savings_high: Decimal::ONE,
        ..Config::default()
    };
    assert_eq!(
        money(&items(repeats(3, 5000), cfg)["cache_opportunity"]["high"]),
        d("0.027")
    );
    let hits: Vec<Value> = (0..4)
        .map(|i| {
            row(
                i,
                json!({"prefix_hash": "p", "input_tokens": 5000, "cache_read_tokens": 4000}),
            )
        })
        .collect();
    assert_eq!(items(hits, Config::default())["cache_opportunity"]["calls"], 0);
}

#[test]
fn output_bloat_and_loops() {
    let mut rows: Vec<Value> = (0..19)
        .map(|i| row(i, json!({"feature_tag": "f", "output_tokens": 100})))
        .collect();
    rows.push(row(19, json!({"feature_tag": "f", "output_tokens": 1100})));
    let w = &items(rows, Config::default())["output_bloat"];
    assert_eq!((w["calls"].as_u64(), money(&w["cost"])), (Some(1), d("0.015")));
    let looped = items(
        (0..4).map(|i| row(i, json!({"trace_id": "t"}))).collect(),
        Config {
            max_spans_per_trace: 3,
            ..Config::default()
        },
    );
    assert_eq!(
        (
            looped["agent_loops"]["calls"].as_u64(),
            looped["agent_loops"]["traces_over_limit"].as_u64()
        ),
        (Some(1), Some(1))
    );
}

#[test]
fn aggregate_only_input_cannot_show_waste() {
    let w = items(
        vec![row(0, json!({"aggregate": true, "request_count": 50}))],
        Config::default(),
    );
    assert!(w.values().all(|i| i["label"] == "NOT_AVAILABLE"));
}
