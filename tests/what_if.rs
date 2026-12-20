// SPDX-License-Identifier: Apache-2.0
//! Integration tests for `cogsbeacon what-if` (SPEC-CHANGE Y2).

use cogsbeacon::cli::execute;
use serde_json::Value;
use std::path::PathBuf;

fn fixture(rel: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(rel)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn what_if_remaps_model_deterministically_and_estimates_savings() {
    let usage = fixture("examples/demo/usage-head.jsonl");
    let evals = fixture("examples/demo/evals-head.jsonl");
    let cfg = fixture("examples/demo/cogsbeacon.toml");
    let a = execute([
        "cogsbeacon",
        "what-if",
        "--usage",
        &usage,
        "--evals",
        &evals,
        "--config",
        &cfg,
        "--map",
        "anthropic/claude-opus-5-5=openai/gpt-4o-mini",
        "--json",
    ]);
    let b = execute([
        "cogsbeacon",
        "what-if",
        "--usage",
        &usage,
        "--evals",
        &evals,
        "--config",
        &cfg,
        "--map",
        "anthropic/claude-opus-5-5=openai/gpt-4o-mini",
        "--json",
    ]);
    assert_eq!(a.code, 0, "stderr: {}", a.err);
    assert_eq!(a.out, b.out, "what-if output must be deterministic");
    let v: Value = serde_json::from_str(&a.out).expect("valid JSON");
    assert_eq!(v["schema"], "cogsbeacon/what-if@1");
    assert_eq!(v["label"], "ESTIMATED");
    assert!(v["remapped_records"].as_u64().unwrap() > 0);
    let base: f64 = v["base_effective_cost"].as_str().unwrap().parse().unwrap();
    let proj: f64 = v["projected_effective_cost"].as_str().unwrap().parse().unwrap();
    assert!(
        proj < base,
        "expected claude-opus-5-5 -> gpt-4o-mini to reduce cost ({proj} < {base})"
    );
}

#[test]
fn what_if_invalid_map_exits_2() {
    let usage = fixture("examples/demo/usage-head.jsonl");
    let o = execute(["cogsbeacon", "what-if", "--usage", &usage, "--map", "not-a-mapping"]);
    assert_eq!(o.code, 2);
    assert!(o.err.contains("expected FROM=TO"));
}

#[test]
fn what_if_unpriced_target_reports_unpriced_and_preserves_privacy() {
    let usage = fixture("tests/fixtures/adapters/jsonl/input.jsonl");
    let pricing = fixture("tests/fixtures/pricing_test.json");
    let o = execute([
        "cogsbeacon",
        "what-if",
        "--usage",
        &usage,
        "--pricing",
        &pricing,
        "--map",
        "claude-sonnet-4-5=nonexistent-model-xyz",
        "--json",
    ]);
    assert_eq!(o.code, 0, "stderr: {}", o.err);
    assert!(!o.out.contains("CB-SECRET-MARKER"));
    assert!(!o.err.contains("CB-SECRET-MARKER"));
    let v: Value = serde_json::from_str(&o.out).expect("valid JSON");
    assert!(v["unpriced_records"].as_u64().unwrap() > 0);
}
