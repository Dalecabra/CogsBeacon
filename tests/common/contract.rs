// SPDX-License-Identifier: Apache-2.0
//! Contract every usage adapter must pass. Do not edit to make an adapter pass (AGENTS.md rule 4).
//!
//! Per adapter, add `tests/adapter_<name>.rs`:
//!
//! ```ignore
//! mod common;
//! #[test] fn contract() { common::contract::run("litellm", true); }
//! ```
//!
//! Fixtures live in `tests/fixtures/adapters/<name>/`:
//! * `input.<ext>`: real-shaped sample built from the official schema in docs/sources/. It MUST contain
//!   the string CB-SECRET-MARKER inside a prompt or response text field.
//! * `expected.jsonl`: one `record_to_value` object per record, checked by hand against the input.

use super::{SECRET, fixtures, tmpdir};
use cogsbeacon::adapters::{self, base::record_to_value};
use serde_json::Value;
use std::path::PathBuf;

fn input_of(name: &str) -> PathBuf {
    let dir = fixtures().join("adapters").join(name);
    let mut found: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|_| panic!("missing fixture dir {}", dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("input.")))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "tests/fixtures/adapters/{name}/ must contain exactly one input.* file"
    );
    found.remove(0)
}

fn records(name: &str) -> Vec<Value> {
    let adapter = adapters::get(name).expect("adapter is built");
    adapter
        .parse(&input_of(name))
        .expect("fixture parses")
        .iter()
        .map(record_to_value)
        .collect()
}

pub fn run(name: &str, request_level: bool) {
    let adapter = adapters::get(name).expect("adapter is registered and built");
    assert_eq!(adapter.name(), name);
    assert_eq!(adapter.request_level(), request_level);
    assert!(
        adapter.description().len() > 10,
        "description is shown by `cogsbeacon adapters`"
    );

    let input = input_of(name);
    assert_eq!(adapters::detect(&input).expect("own fixture detected").name(), name);
    let fixtures_dir = fixtures().join("adapters");
    for entry in std::fs::read_dir(&fixtures_dir).expect("fixtures/adapters").flatten() {
        let other = entry.file_name().to_string_lossy().into_owned();
        if other != name && adapters::names().contains(&other.as_str()) {
            let detected = adapters::detect(&input_of(&other)).expect("other fixture detected");
            assert_ne!(detected.name(), name, "{name} claims the {other} fixture");
        }
    }

    let expected_text =
        std::fs::read_to_string(fixtures_dir.join(name).join("expected.jsonl")).expect("expected.jsonl");
    let expected: Vec<Value> = expected_text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("expected line"))
        .collect();
    let got = records(name);
    assert_eq!(got.len(), expected.len(), "record count differs from expected.jsonl");
    for (i, (g, e)) in got.iter().zip(expected.iter()).enumerate() {
        assert_eq!(g, e, "record {} differs from expected.jsonl", i + 1);
    }

    assert_eq!(records(name), got, "parsing must be deterministic");
    let raw = std::fs::read_to_string(&input).expect("input text");
    assert!(
        raw.contains(SECRET),
        "fixture must contain {SECRET} in a prompt/response field"
    );
    assert!(
        !serde_json::to_string(&got).unwrap().contains(SECRET),
        "adapter kept request/response text"
    );

    for r in &got {
        assert!(r["ts"].as_str().is_some_and(|t| t.ends_with('Z')));
        assert!(r["model"].as_str().is_some_and(|m| !m.is_empty()), "model must be set");
        assert!(
            r["reasoning_tokens"].as_u64() <= r["output_tokens"].as_u64(),
            "reasoning tokens are inside output tokens"
        );
        assert_eq!(r["aggregate"].as_bool(), Some(!request_level));
        assert_eq!(r["source"].as_str(), Some(name));
    }

    let dir = tmpdir();
    let ext = input
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let bad = dir.join(format!("bad.{ext}"));
    std::fs::write(&bad, "{not valid").unwrap();
    match adapter.parse(&bad) {
        Err(_) => {}
        Ok(v) => assert!(v.is_empty(), "garbage input must be an error or produce no records"),
    }
}
