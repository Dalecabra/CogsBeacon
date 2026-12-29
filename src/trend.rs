// SPDX-License-Identifier: Apache-2.0
//! A previous report is identified by its complete digest. A run is identified before history.
use crate::error::{Error, Result};
use crate::jsonutil::{dec, oval};
use crate::timeutil::parse_iso;
use crate::verify::check_report;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn digest(rep: &Value) -> Result<&str> {
    rep["integrity"]["report_sha256"]
        .as_str()
        .ok_or_else(|| Error::input("missing history digest"))
}

fn run_digest(rep: &Value) -> Result<&str> {
    match rep.get("trend") {
        None => digest(rep),
        Some(t) => t["points"]
            .as_array()
            .and_then(|v| v.last())
            .and_then(|p| p["report_sha256"].as_str())
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
            .ok_or_else(|| Error::input("invalid history run digest")),
    }
}

fn point(rep: &Value) -> Result<Value> {
    Ok(json!({
        "report_sha256":digest(rep)?,
        "window_end":rep["window"]["end"],
        "cost_per_success":oval(dec(&rep["outcomes"]["value"])),
        "monthly_run_rate":oval(dec(&rep["summary"]["monthly_run_rate"]["value"])),
    }))
}

pub(crate) fn unique_files(history: &[Value]) -> Result<()> {
    let mut files = BTreeSet::new();
    for report in history {
        if !files.insert(digest(report)?) {
            return Err(Error::input("the same history file was passed more than once"));
        }
    }
    Ok(())
}

pub(crate) fn attach(current: &mut Value, history: &[Value]) -> Result<()> {
    if history.is_empty() {
        return Ok(());
    }
    let mut reports = Vec::new();
    for r in history {
        check_report(r)?;
        let file = digest(r)?;
        let end = r["window"]["end"]
            .as_str()
            .and_then(parse_iso)
            .ok_or_else(|| Error::input("history report lacks a valid window end"))?;
        reports.push((end, file, r));
    }
    reports.sort_by_key(|&(end, file, _)| (end, file));
    let mut seen = BTreeSet::from([digest(current)?]);
    let mut kept = Vec::new();
    for (end, _, r) in reports {
        if seen.insert(run_digest(r)?) {
            kept.push((end, r));
        }
    }
    let duplicates = history.len() - kept.len();
    let mut notes = Vec::new();
    if duplicates > 0 {
        notes.push(format!("Omitted {duplicates} duplicate run(s)."));
    }
    let start = kept.len().saturating_sub(29);
    let series = kept.into_iter().skip(start).collect::<Vec<_>>();
    let end = current["window"]["end"].as_str().and_then(parse_iso);
    let later = series.iter().any(|(e, _)| end.is_some_and(|now| *e > now));
    if later {
        notes.push("A history window ends after the current run.".into());
    }
    let different = series.iter().any(|(_, r)| {
        r["provenance"]["pricing"]["sha256"] != current["provenance"]["pricing"]["sha256"]
            || r["provenance"]["config_sha256"] != current["provenance"]["config_sha256"]
            || r["tool"]["version"] != current["tool"]["version"]
    });
    if different {
        notes.push("Pricing, configuration or tool version differs between runs.".into());
    }
    let mut points = series.iter().map(|(_, r)| point(r)).collect::<Result<Vec<_>>>()?;
    let provenance = points
        .iter()
        .map(|p| json!({"report_sha256":p["report_sha256"]}))
        .collect::<Vec<_>>();
    let previous = points.iter().rev().find_map(|p| dec(&p["cost_per_success"]));
    let now = dec(&current["outcomes"]["value"]);
    let change = now
        .zip(previous)
        .and_then(|(n, p)| n.checked_sub(p)?.checked_mul(Decimal::from(100))?.checked_div(p));
    let mut estimated = false;
    let mut missing = false;
    for r in series.iter().map(|(_, r)| *r).chain(std::iter::once(&*current)) {
        match r["outcomes"]["label"].as_str() {
            Some("MEASURED") => {}
            Some("ESTIMATED") => estimated = true,
            _ => missing = true,
        }
    }
    if estimated {
        notes.push("At least one cost per success is estimated.".into());
    }
    if missing {
        notes.push("A cost per success is unavailable.".into());
    }
    let label = if now.is_none() || previous.is_none() {
        notes.push("Need the current and a previous cost per success.".into());
        "NOT_AVAILABLE"
    } else if missing {
        "NOT_AVAILABLE"
    } else if change.is_none() {
        notes.push("The previous cost is zero or the percentage is out of range.".into());
        "NOT_AVAILABLE"
    } else if estimated || different || later {
        "ESTIMATED"
    } else {
        "MEASURED"
    };
    points.push(point(current)?);
    let mut trend = json!({"label":label,"points":points,"cost_per_success_change_pct":oval(change)});
    if !notes.is_empty() {
        trend["note"] = json!(notes.join(" "));
    }
    current["provenance"]["history"] = Value::Array(provenance);
    current["trend"] = trend;
    current["integrity"]["report_sha256"] = json!(crate::analyze::report_hash(current));
    Ok(())
}
