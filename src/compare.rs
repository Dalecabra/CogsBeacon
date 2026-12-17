// SPDX-License-Identifier: Apache-2.0
//! Base vs head comparison of two report values (docs/SPEC.md section 8). Reads quantized report numbers.

use crate::config::Config;
use crate::jsonutil::{dec, dval, oval};
use crate::model::Evidence;
use rust_decimal::Decimal;
use serde_json::{Value, json};

fn walk<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut node = v;
    for p in path {
        node = node.get(*p)?;
    }
    Some(node)
}

fn num(report: &Value, path: &[&str]) -> (Option<Decimal>, Evidence) {
    match walk(report, path) {
        Some(node @ Value::Object(_)) => {
            let label = node
                .get("label")
                .and_then(Value::as_str)
                .map_or(Evidence::NotAvailable, Evidence::from_label);
            (node.get("value").and_then(dec), label)
        }
        _ => (None, Evidence::NotAvailable),
    }
}

fn worse(a: Evidence, b: Evidence) -> Evidence {
    if a.rank() >= b.rank() { a } else { b }
}

fn pair(base: &Value, head: &Value, path: &[&str]) -> Value {
    let (b, bl) = num(base, path);
    let (h, hl) = num(head, path);
    match (b, h) {
        (Some(b), Some(h)) => json!({
            "label": worse(bl, hl).as_str(),
            "base": dval(b),
            "head": dval(h),
            "delta": dval(h - b),
            "delta_pct": if b.is_zero() { Value::Null } else { dval((h - b) * Decimal::from(100) / b) },
        }),
        _ => json!({
            "label": Evidence::NotAvailable.as_str(),
            "base": oval(b),
            "head": oval(h),
            "delta": null,
            "delta_pct": null,
            "note": format!("Missing on {}.", if b.is_none() { "base" } else { "head" }),
        }),
    }
}

fn plain(base: &Value, head: &Value, path: &[&str]) -> Value {
    let b = walk(base, path).and_then(dec);
    let h = walk(head, path).and_then(dec);
    json!({"base": oval(b), "head": oval(h), "delta": oval(match (b, h) { (Some(b), Some(h)) => Some(h - b), _ => None })})
}

fn delta_of(v: &Value) -> Option<Decimal> {
    v.get("delta").and_then(dec)
}

pub fn compare(base: &Value, head: &Value, cfg: &Config) -> Value {
    let cps = pair(base, head, &["outcomes"]);
    let per_k = pair(base, head, &["summary", "cost_per_1k_requests"]);
    let delta_value: Option<Decimal>;
    let delta = match (
        delta_of(&cps),
        cfg.monthly_successes,
        delta_of(&per_k),
        cfg.monthly_requests,
    ) {
        (Some(d), Some(n), _, _) if n > 0 => {
            delta_value = Some(d * Decimal::from(n));
            json!({
                "label": Evidence::Estimated.as_str(),
                "value": oval(delta_value),
                "note": format!("Change in cost per success x {n} successes/month (finance.monthly_successes)."),
            })
        }
        (_, _, Some(d), Some(n)) if n > 0 => {
            delta_value = Some(d * Decimal::from(n) / Decimal::from(1000));
            json!({
                "label": Evidence::Estimated.as_str(),
                "value": oval(delta_value),
                "note": format!("Change in cost per request x {n} requests/month (finance.monthly_requests)."),
            })
        }
        _ => {
            delta_value = None;
            json!({
                "label": Evidence::NotAvailable.as_str(),
                "value": null,
                "note": "Set finance.monthly_successes (with --evals) or finance.monthly_requests.",
            })
        }
    };
    let gm = match (delta_value, cfg.monthly_revenue_usd) {
        (Some(dv), Some(rev)) if !rev.is_zero() => json!({
            "label": Evidence::Estimated.as_str(),
            "value": dval(-dv * Decimal::from(100) / rev),
            "note": "Monthly COGS change as % of finance.monthly_revenue_usd (negative = margin falls).",
        }),
        _ => json!({
            "label": Evidence::NotAvailable.as_str(),
            "value": null,
            "note": "Needs a monthly COGS change and finance.monthly_revenue_usd.",
        }),
    };
    json!({
        "cost_per_success": cps,
        "cost_per_1k_requests": per_k,
        "waste_measured_total": plain(base, head, &["waste", "measured_total"]),
        "delta_monthly_cogs": delta,
        "gross_margin_pts": gm,
    })
}
