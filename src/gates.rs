// SPDX-License-Identifier: Apache-2.0
//! Gate evaluation and exit codes (docs/SPEC.md section 10).

use crate::config::Config;
use crate::jsonutil::{dec, dval};
use rust_decimal::Decimal;
use serde_json::{Value, json};

pub const EXIT_PASS: i32 = 0;
pub const EXIT_GATE: i32 = 1;
pub const EXIT_INPUT: i32 = 2;
pub const EXIT_UNPRICED: i32 = 3;

fn field(v: Option<&Value>, key: &str) -> Option<Decimal> {
    v.and_then(|n| n.get(key)).and_then(dec)
}

pub fn evaluate(report: &Value, cfg: &Config) -> Value {
    let g = &cfg.gates;
    let comp = report.get("comparison");
    let mut results: Vec<Value> = Vec::new();
    let mut check = |name: &str, limit: Option<Decimal>, actual: Option<Decimal>, why: &str| {
        let Some(limit) = limit else { return };
        match actual {
            None => results
                .push(json!({"gate": name, "status": "SKIPPED", "limit": dval(limit), "actual": null, "note": why})),
            Some(a) => results.push(json!({
                "gate": name,
                "status": if a > limit { "FAIL" } else { "PASS" },
                "limit": dval(limit),
                "actual": dval(a),
            })),
        }
    };
    check(
        "max_delta_monthly_usd",
        g.max_delta_monthly_usd,
        field(comp.and_then(|c| c.get("delta_monthly_cogs")), "value"),
        "Needs --baseline and finance volume settings.",
    );
    check(
        "max_cost_per_success_increase_pct",
        g.max_cost_per_success_increase_pct,
        field(comp.and_then(|c| c.get("cost_per_success")), "delta_pct"),
        "Needs --baseline and --evals on both runs.",
    );
    check(
        "max_waste_pct",
        g.max_waste_pct,
        report
            .get("waste")
            .and_then(|w| w.get("measured_pct_of_cost"))
            .and_then(dec),
        "No priced cost.",
    );
    let unpriced = report
        .get("summary")
        .and_then(|s| s.get("unpriced_records"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if g.fail_on_unpriced {
        results.push(json!({
            "gate": "fail_on_unpriced",
            "status": if unpriced > 0 { "FAIL" } else { "PASS" },
            "limit": 0,
            "actual": unpriced,
        }));
    }
    let has = |s: &str| {
        results
            .iter()
            .any(|r| r.get("status").and_then(Value::as_str) == Some(s))
    };
    let (verdict, code) = if g.fail_on_unpriced && unpriced > 0 {
        ("FAIL", EXIT_UNPRICED)
    } else if has("FAIL") {
        ("FAIL", EXIT_GATE)
    } else if has("SKIPPED") || unpriced > 0 || report["summary"]["records"] == 0 {
        ("WARN", EXIT_PASS)
    } else {
        ("PASS", EXIT_PASS)
    };
    json!({"verdict": verdict, "exit_code": code, "results": results})
}
