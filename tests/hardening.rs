// SPDX-License-Identifier: Apache-2.0
//! Regression tests for the v0.2 hardening review.
mod common;
use common::*;
use serde_json::json;
#[test]
fn share_survives_hostile_report_digest() {
    use cogsbeacon::share::{ShareFormat::*, render_share};
    let mut report = basic_report();
    for hash in ["aééééééé", "BAD`", &"B".repeat(64), ""] {
        report["integrity"]["report_sha256"] = json!(hash);
        for fmt in [Markdown, Text, Json] {
            let s = render_share(&report, fmt).unwrap();
            assert!(s.contains("unverified"), "{fmt:?}");
            assert!(!s.contains("aéé"));
        }
    }
    report["integrity"]["report_sha256"] = json!("0".repeat(64));
    for fmt in [Markdown, Text, Json] {
        assert!(render_share(&report, fmt).unwrap().contains("mismatch"));
    }
    assert!(render_share(&basic_report(), Text).unwrap().contains("verified"));
}
