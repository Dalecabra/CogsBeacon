// SPDX-License-Identifier: Apache-2.0
//! Shareable executive/chat summaries (`cogsbeacon share`, docs/SPEC.md §15.4).
//!
//! Offline, deterministic, privacy-safe (no prompt/response text, no local paths, full escaping).

use crate::analyze::extract_share_summary;
use crate::error::Result;
use crate::jsonutil::pretty;
use crate::render::{money, pct};
use serde_json::Value;
use std::fmt::Write as _;

const MAX_SHARE_CHARS: usize = 16_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareFormat {
    Markdown,
    Text,
    Json,
}

fn escape_md(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in crate::render::break_links(s).chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '\\' | '|' | '<' | '>' | '`' | '[' | ']' | '*' | '_' | '#' | '@' => {
                out.push('\\');
                out.push(ch);
            }
            '\n' | '\r' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

fn truncate(mut s: String) -> String {
    if s.chars().count() <= MAX_SHARE_CHARS {
        return s;
    }
    s = s.chars().take(MAX_SHARE_CHARS.saturating_sub(24)).collect();
    s.push_str("\n\n[truncated]\n");
    s
}

fn render_markdown(s: &Value) -> String {
    let mut out = String::new();
    let verdict = escape_md(s["verdict"].as_str().unwrap_or("UNKNOWN"));
    let hash = s["report_sha256"].as_str().unwrap_or("");
    let short_hash = hash.get(..12).unwrap_or("unverified");
    let integrity = s["integrity_status"].as_str().unwrap_or("unverified");
    let snap = escape_md(s["snapshot_id"].as_str().unwrap_or("unknown"));

    let _ = writeln!(out, "### CogsBeacon Summary — {verdict}");
    let _ = writeln!(out);
    let _ = writeln!(out, "| Metric | Value | Evidence |");
    let _ = writeln!(out, "|---|---|---|");
    let _ = writeln!(
        out,
        "| Cost / success | {} | {} |",
        money(&s["headline"]["cost_per_success"]["head"], false),
        escape_md(s["headline"]["cost_per_success"]["label"].as_str().unwrap_or(""))
    );
    let _ = writeln!(
        out,
        "| Effective cost | {} | {} |",
        money(&s["effective_cost"]["value"], false),
        escape_md(s["effective_cost"]["label"].as_str().unwrap_or(""))
    );
    let _ = writeln!(
        out,
        "| Monthly run rate | {} | {} |",
        money(&s["monthly_run_rate"]["value"], false),
        escape_md(s["monthly_run_rate"]["label"].as_str().unwrap_or(""))
    );
    let _ = writeln!(
        out,
        "| Monthly COGS delta | {} | {} |",
        money(&s["headline"]["delta_monthly_cogs"]["value"], true),
        escape_md(s["headline"]["delta_monthly_cogs"]["label"].as_str().unwrap_or(""))
    );
    let _ = writeln!(
        out,
        "| Gross margin impact | {} | {} |",
        pct(&s["headline"]["gross_margin_pts"]["value"], true),
        escape_md(s["headline"]["gross_margin_pts"]["label"].as_str().unwrap_or(""))
    );
    let _ = writeln!(
        out,
        "| Measured waste | {} ({}) | MEASURED |",
        money(&s["measured_waste"], false),
        pct(&s["measured_waste_pct"], false)
    );

    if let Some(items) = s["top_waste"].as_array().filter(|items| !items.is_empty()) {
        let _ = writeln!(out);
        let _ = writeln!(out, "**Top waste items:**");
        for it in items {
            let title = escape_md(it["title"].as_str().unwrap_or(""));
            let label = escape_md(it["label"].as_str().unwrap_or(""));
            let amount = if !it["low"].is_null() && !it["high"].is_null() {
                format!("{}–{}", money(&it["low"], false), money(&it["high"], false))
            } else {
                money(&it["cost"], false)
            };
            let _ = writeln!(out, "- {title}: {amount} [{label}]");
        }
    }

    if let Some(models) = s["top_models"].as_array().filter(|models| !models.is_empty()) {
        let _ = writeln!(out);
        let _ = writeln!(out, "**Top models:**");
        for m in models {
            let key = m["key"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(escape_md)
                        .collect::<Vec<_>>()
                        .join("/")
                })
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "- {key}: {} ({}, {} req)",
                money(&m["effective_cost"], false),
                pct(&m["share_pct"], false),
                m["requests"].as_u64().unwrap_or(0)
            );
        }
    }

    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "_Pricing snapshot: {snap} · Report hash: `{short_hash}` · Integrity: {}_",
        integrity
    );
    truncate(out)
}

fn render_text(s: &Value) -> String {
    let mut out = String::new();
    let verdict = s["verdict"].as_str().unwrap_or("UNKNOWN");
    let hash = s["report_sha256"].as_str().unwrap_or("");
    let short_hash = hash.get(..12).unwrap_or("unverified");
    let integrity = s["integrity_status"].as_str().unwrap_or("unverified");
    let snap = s["snapshot_id"].as_str().unwrap_or("unknown");

    let _ = writeln!(out, "CogsBeacon Summary [{verdict}]");
    let _ = writeln!(
        out,
        "  cost/success:    {} [{}]",
        money(&s["headline"]["cost_per_success"]["head"], false),
        s["headline"]["cost_per_success"]["label"].as_str().unwrap_or("")
    );
    let _ = writeln!(
        out,
        "  effective cost:  {} [{}]",
        money(&s["effective_cost"]["value"], false),
        s["effective_cost"]["label"].as_str().unwrap_or("")
    );
    let _ = writeln!(
        out,
        "  monthly delta:   {} [{}]",
        money(&s["headline"]["delta_monthly_cogs"]["value"], true),
        s["headline"]["delta_monthly_cogs"]["label"].as_str().unwrap_or("")
    );
    let _ = writeln!(
        out,
        "  margin impact:   {} [{}]",
        pct(&s["headline"]["gross_margin_pts"]["value"], true),
        s["headline"]["gross_margin_pts"]["label"].as_str().unwrap_or("")
    );
    let _ = writeln!(
        out,
        "  measured waste:  {} ({})",
        money(&s["measured_waste"], false),
        pct(&s["measured_waste_pct"], false)
    );
    let _ = writeln!(
        out,
        "  snapshot: {snap}  report: {short_hash}\n  integrity: {integrity}"
    );
    truncate(out)
}

/// Render a deterministic shareable summary from a `cogsbeacon/report@1` JSON value.
pub fn render_share(report: &Value, format: ShareFormat) -> Result<String> {
    fn clean(value: &mut Value) {
        match value {
            Value::String(s) => *s = crate::render::clean_text(s),
            Value::Array(items) => items.iter_mut().for_each(clean),
            Value::Object(obj) => obj.values_mut().for_each(clean),
            _ => {}
        }
    }
    let mut summary = extract_share_summary(report)?;
    clean(&mut summary);
    match format {
        ShareFormat::Markdown => Ok(render_markdown(&summary)),
        ShareFormat::Text => Ok(render_text(&summary)),
        ShareFormat::Json => Ok(pretty(&summary)),
    }
}
