// SPDX-License-Identifier: Apache-2.0
//! Deterministic price-snapshot freshness note (docs/SPEC.md 5.1, F1).

mod common;

use cogsbeacon::render;
use serde_json::json;

fn usage_at(dir: &std::path::Path, name: &str, ts: &str) -> std::path::PathBuf {
    common::write_rows(
        dir,
        name,
        &[json!({
            "ts": ts, "provider": "acme", "model": "acme-large",
            "input_tokens": 1000, "output_tokens": 100, "status": "ok"
        })],
    )
}

#[test]
fn staleness_note_starts_after_45_days_and_uses_data_dates_only() {
    let dir = common::tmpdir();
    let cfg = cogsbeacon::config::Config::default();

    // pricing_test.json fetched 2026-01-01. 2026-02-15 is exactly 45 days later: no note.
    let at_45 = usage_at(&dir, "at45.jsonl", "2026-02-15T23:59:59Z");
    let rep = common::report_for(&[&at_45], &[], &cfg, None, &[]);
    assert!(rep["summary"].get("price_staleness").is_none());
    assert!(!render::render(&rep).contains("prices were fetched"));

    // 2026-02-16 is 46 days after the fetched date: the deterministic note appears in the
    // report JSON and in the rendered details block. It is not a gate.
    let at_46 = usage_at(&dir, "at46.jsonl", "2026-02-16T00:00:01Z");
    let rep = common::report_for(&[&at_46], &[], &cfg, None, &[]);
    let want = "prices were fetched 46 days before the newest usage";
    assert_eq!(rep["summary"]["price_staleness"], json!(want));
    assert!(render::render(&rep).contains(want));
    assert!(rep["gates"]["results"].as_array().is_some_and(|g| g.is_empty()));

    // The newest record across all usage files decides the note, not the first or last file.
    let old = usage_at(&dir, "old.jsonl", "2026-01-05T00:00:00Z");
    let rep = common::report_for(&[&old, &at_46], &[], &cfg, None, &[]);
    assert_eq!(rep["summary"]["price_staleness"], json!(want));
}
