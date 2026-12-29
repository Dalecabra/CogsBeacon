// SPDX-License-Identifier: Apache-2.0
//! Recompute a report from its inputs and prove it matches (docs/SPEC.md section 12).

use crate::analyze::{build, report_hash};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::inputs::{load_evals, load_usage};
use crate::pricing::PriceBook;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

pub fn load_report(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path).map_err(|e| Error::input(format!("{}: {e}", path.display())))?;
    serde_json::from_str(&text).map_err(|e| Error::input(format!("{}: not a report ({e})", path.display())))
}

pub(crate) fn check_report(report: &Value) -> Result<()> {
    if report.get("schema").and_then(Value::as_str) != Some(crate::analyze::REPORT_SCHEMA) {
        return Err(Error::input("unsupported report schema"));
    }
    if report["integrity"]["report_sha256"].as_str() != Some(report_hash(report).as_str()) {
        return Err(Error::input("report integrity mismatch"));
    }
    Ok(())
}

pub fn load_checked_report(path: &Path) -> Result<Value> {
    let report = load_report(path)?;
    check_report(&report)?;
    Ok(report)
}

fn counts<'a>(items: impl Iterator<Item = &'a str>) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for s in items {
        *m.entry(s.to_string()).or_insert(0) += 1;
    }
    m
}

fn listed(rep: &Value, key: &str) -> BTreeMap<String, usize> {
    let arr = rep.get("provenance").and_then(|p| p.get(key)).and_then(Value::as_array);
    counts(
        arr.into_iter()
            .flatten()
            .filter_map(|i| i.get("sha256").and_then(Value::as_str)),
    )
}

pub fn verify(
    report_path: &Path,
    usage: &[String],
    evals: &[String],
    billing: &[String],
    baseline: Option<&Path>,
    cfg: &Config,
    book: &PriceBook,
) -> Result<(bool, Vec<String>)> {
    verify_with_history((report_path, &[]), usage, evals, billing, baseline, cfg, book)
}

/// Check the complete report and its optional history against supplied inputs.
pub fn verify_with_history(
    (report_path, paths): (&Path, &[String]),
    usage: &[String],
    evals: &[String],
    billing: &[String],
    baseline: Option<&Path>,
    cfg: &Config,
    book: &PriceBook,
) -> Result<(bool, Vec<String>)> {
    let rep = load_report(report_path)?;
    let claimed = rep
        .get("integrity")
        .and_then(|i| i.get("report_sha256"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let actual = report_hash(&rep);
    if claimed != actual {
        let short = |s: &str| s.chars().take(12).collect::<String>();
        return Ok((
            false,
            vec![format!(
                "FAIL integrity: report body hash {} != recorded {} (report was edited)",
                short(&actual),
                short(&claimed)
            )],
        ));
    }
    let mut msgs = vec![format!("ok   integrity {}", &actual[..12])];
    if rep["tool"]["version"].as_str() != Some(crate::VERSION) {
        msgs.push(format!(
            "FAIL version: use the CogsBeacon version recorded in the report (installed {}).",
            crate::VERSION
        ));
        return Ok((false, msgs));
    }
    let mut ok = true;
    let loaded_u = usage.iter().map(|s| load_usage(s)).collect::<Result<Vec<_>>>()?;
    let loaded_e = evals.iter().map(|s| load_evals(s)).collect::<Result<Vec<_>>>()?;
    let loaded_b = billing.iter().map(|s| load_usage(s)).collect::<Result<Vec<_>>>()?;
    let checks = [
        (
            "usage",
            counts(loaded_u.iter().map(|i| i.sha256.as_str())),
            listed(&rep, "usage"),
        ),
        (
            "evals",
            counts(loaded_e.iter().map(|i| i.sha256.as_str())),
            listed(&rep, "evals"),
        ),
        (
            "billing",
            counts(loaded_b.iter().map(|i| i.sha256.as_str())),
            listed(&rep, "billing"),
        ),
    ];
    for (kind, have, want) in checks {
        let n: usize = want.values().sum();
        if have != want {
            ok = false;
            msgs.push(format!(
                "FAIL {kind}: provided files do not match the {n} file(s) recorded in the report"
            ));
        } else {
            msgs.push(format!("ok   {kind}: {n} file(s) match"));
        }
    }
    let rec_pricing = rep["provenance"]["pricing"]["sha256"].as_str().unwrap_or("");
    if book.meta().get("sha256").map(String::as_str) != Some(rec_pricing) {
        ok = false;
        msgs.push(format!(
            "FAIL pricing: snapshot {} differs from {}",
            book.meta().get("snapshot_id").cloned().unwrap_or_default(),
            rep["provenance"]["pricing"]["snapshot_id"].as_str().unwrap_or("")
        ));
    }
    if rep["provenance"]["config_sha256"].as_str() != Some(cfg.sha256().as_str()) {
        ok = false;
        msgs.push("FAIL config: settings differ from those used for the report".to_string());
    }
    let base = match baseline {
        Some(p) => match load_checked_report(p) {
            Ok(v) => Some(v),
            Err(e) => {
                msgs.push(format!("FAIL baseline: {e}"));
                return Ok((false, msgs));
            }
        },
        None => None,
    };
    let want_base = rep["provenance"]["baseline"]
        .get("report_sha256")
        .and_then(Value::as_str)
        .map(str::to_string);
    let got_base = base
        .as_ref()
        .and_then(|b| b["integrity"]["report_sha256"].as_str())
        .map(str::to_string);
    if want_base != got_base {
        ok = false;
        msgs.push("FAIL baseline: baseline report does not match the one recorded".to_string());
    }
    if !ok {
        return Ok((false, msgs));
    }
    let mut rebuilt = build(&loaded_u, &loaded_e, &loaded_b, book, cfg, base.as_ref())?;
    let result = paths
        .iter()
        .map(|p| load_checked_report(Path::new(p)))
        .collect::<Result<Vec<_>>>();
    if let Ok(history) = &result {
        crate::trend::unique_files(history)?;
    }
    let result = result.and_then(|history| crate::trend::attach(&mut rebuilt, &history));
    if let Err(e) = result {
        msgs.push(format!("FAIL history: {e}"));
        return Ok((false, msgs));
    }
    if rebuilt["provenance"].get("history") != rep["provenance"].get("history")
        || rebuilt.get("trend") != rep.get("trend")
    {
        msgs.push("FAIL history: retained reports or computed trend differ".to_string());
        return Ok((false, msgs));
    }
    if !paths.is_empty() {
        msgs.push("ok   history".to_string());
    }
    let new_hash = rebuilt["integrity"]["report_sha256"].as_str().unwrap_or("").to_string();
    if new_hash != claimed {
        msgs.push(format!(
            "FAIL recompute: got {}, expected {}",
            &new_hash[..12.min(new_hash.len())],
            &claimed[..12.min(claimed.len())]
        ));
        return Ok((false, msgs));
    }
    msgs.push("ok   recomputed report is identical".to_string());
    Ok((true, msgs))
}
