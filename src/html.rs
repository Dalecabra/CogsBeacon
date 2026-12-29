// SPDX-License-Identifier: Apache-2.0
//! report.json -> report.html, an offline, zero-JavaScript, zero-network static HTML report
//! (docs/SPEC.md section 11.1, SPEC-CHANGE S7). Deterministic; every input-derived string passes
//! through `esc_html()` before entering the template.

use crate::jsonutil::dec;
use crate::render::{commas, money, pct, pts};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde_json::Value;
use std::fmt::Write as _;

const DASH: &str = "\u{2014}";
const BAR_WIDTH: u32 = 200;
static NULL: Value = Value::Null;

fn get<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.get(k).unwrap_or(&NULL)
}

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// HTML entity escaping for text nodes and quoted attribute values (`& < > " '`).
/// Never reuses Markdown escaping from `render.rs`.
pub fn esc_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars().map(crate::render::display_char) {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn label(node: &Value) -> &'static str {
    match node.get("label").and_then(Value::as_str) {
        Some("MEASURED") => "Measured",
        Some("ESTIMATED") => "Estimated",
        _ => "Not available",
    }
}

fn num_plain(v: &Value) -> String {
    match dec(v) {
        None if v.is_null() => DASH.to_string(),
        None => text_of(v),
        Some(d) => d.normalize().to_string(),
    }
}

fn verdict_class(verdict: &str) -> &'static str {
    match verdict {
        "PASS" => "badge-pass",
        "FAIL" => "badge-fail",
        _ => "badge-warn",
    }
}

fn evidence_class(ev: &str) -> &'static str {
    match ev {
        "Measured" => "ev-measured",
        "Estimated" => "ev-estimated",
        _ => "ev-na",
    }
}

fn waste_items(rep: &Value) -> Vec<&Value> {
    get(get(rep, "waste"), "items")
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default()
}

fn item_rank_decimal(it: &Value) -> Decimal {
    if get(it, "label").as_str() == Some("NOT_AVAILABLE") {
        return Decimal::ZERO;
    }
    dec(get(it, "high"))
        .or_else(|| dec(get(it, "cost")))
        .unwrap_or(Decimal::ZERO)
        .max(Decimal::ZERO)
}

fn bar_px(val: Decimal, max_val: Decimal) -> u32 {
    if max_val.is_zero() || val <= Decimal::ZERO {
        return 0;
    }
    let scaled = val
        .checked_mul(Decimal::from(BAR_WIDTH))
        .and_then(|v| v.checked_div(max_val))
        .unwrap_or_else(|| (val.min(max_val) / max_val) * Decimal::from(BAR_WIDTH))
        .round_dp_with_strategy(0, RoundingStrategy::MidpointNearestEven);
    scaled.to_u32().unwrap_or(0).min(BAR_WIDTH)
}

fn render_svg_bar(width_px: u32, fill: &str) -> String {
    format!(
        "<svg width=\"{BAR_WIDTH}\" height=\"12\" viewBox=\"0 0 {BAR_WIDTH} 12\" role=\"img\" aria-label=\"Relative cost bar\">\
         <rect x=\"0\" y=\"0\" width=\"{BAR_WIDTH}\" height=\"12\" rx=\"3\" fill=\"#e2e8f0\"/>\
         <rect x=\"0\" y=\"0\" width=\"{width_px}\" height=\"12\" rx=\"3\" fill=\"{fill}\"/>\
         </svg>"
    )
}

fn render_stat_card(out: &mut String, title: &str, primary: &str, sub: &str, ev: &str, note: &str) {
    let ev_cls = evidence_class(ev);
    let _ = write!(
        out,
        "<div class=\"stat-card\">\
         <div class=\"stat-title\">{}</div>\
         <div class=\"stat-value\">{}</div>\
         <div class=\"stat-meta\"><span class=\"ev-pill {ev_cls}\">{}</span>",
        esc_html(title),
        esc_html(primary),
        esc_html(ev),
    );
    if !sub.is_empty() {
        let _ = write!(out, " <span class=\"stat-sub\">{}</span>", esc_html(sub));
    }
    out.push_str("</div>");
    if !note.is_empty() && ev == "Not available" {
        let _ = write!(out, "<div class=\"stat-note\">{}</div>", esc_html(note));
    }
    out.push_str("</div>\n");
}

fn render_headline(out: &mut String, rep: &Value) {
    let h = get(rep, "headline");
    let cps = get(h, "cost_per_success");
    let dm = get(h, "delta_monthly_cogs");
    let gm = get(h, "gross_margin_pts");

    let cps_val = money(get(cps, "head"), false);
    let cps_sub = if get(cps, "base").is_null() {
        String::new()
    } else {
        format!(
            "base {} ({})",
            money(get(cps, "base"), false),
            pct(get(cps, "delta_pct"), true)
        )
    };
    let dm_val = if get(dm, "value").is_null() {
        DASH.to_string()
    } else {
        format!("{}/mo", money(get(dm, "value"), true))
    };
    let gm_val = pts(get(gm, "value"));

    out.push_str("<section class=\"stats-grid\" aria-label=\"Headline metrics\">\n");
    render_stat_card(
        out,
        "Cost per successful outcome",
        &cps_val,
        &cps_sub,
        label(cps),
        get(cps, "note").as_str().unwrap_or(""),
    );
    render_stat_card(
        out,
        "Projected monthly AI COGS",
        &dm_val,
        "",
        label(dm),
        get(dm, "note").as_str().unwrap_or(""),
    );
    render_stat_card(
        out,
        "Gross-margin impact",
        &gm_val,
        "",
        label(gm),
        get(gm, "note").as_str().unwrap_or(""),
    );
    out.push_str("</section>\n");
}

const TREND_CSS: &str = ".trend svg{display:block;max-width:100%;color:var(--accent,#146652)}.trend polyline{fill:none;stroke:currentColor;stroke-width:2}.trend circle{fill:currentColor}.trend figure{margin:12px 0}";

fn sparkline(out: &mut String, points: &[Value], key: &str, title: &str) {
    let values = points.iter().filter_map(|p| dec(&p[key])).collect::<Vec<_>>();
    let Some((&min, &max)) = values.iter().min().zip(values.iter().max()) else {
        return;
    };
    let _ = write!(
        out,
        r#"<figure><figcaption>{title} · {} to {}</figcaption><svg viewBox="0 0 240 40" width="240" height="40" role="img" aria-label="{title} over time">"#,
        money(&crate::jsonutil::oval(values.first().copied()), false),
        money(&crate::jsonutil::oval(values.last().copied()), false)
    );
    if values.len() == 1 {
        out.push_str(r#"<circle cx="120.0" cy="20.0" r="3"/>"#);
    } else {
        let mut coords = Vec::new();
        for (i, v) in values.iter().enumerate() {
            let x = Decimal::from(4) + Decimal::from(232) * Decimal::from(i) / Decimal::from(values.len() - 1);
            let y = max
                .checked_sub(*v)
                .and_then(|h| h.checked_div(max.checked_sub(min)?))
                .map(|p| Decimal::from(4) + p * Decimal::from(32))
                .unwrap_or(Decimal::from(20));
            coords.push(format!("{x:.1},{y:.1}"));
        }
        let _ = write!(out, r#"<polyline points="{}"/>"#, coords.join(" "));
    }
    out.push_str("</svg></figure>\n");
}

fn render_trend(out: &mut String, rep: &Value) {
    let t = &rep["trend"];
    let Some(points) = t["points"].as_array() else { return };
    let _ = writeln!(
        out,
        r#"<section class="panel trend"><h2>Trend</h2><p>Cost per success {} · {}. {}</p>"#,
        pct(&t["cost_per_success_change_pct"], true),
        label(t),
        esc_html(t["note"].as_str().unwrap_or_default())
    );
    sparkline(out, points, "cost_per_success", "Cost per success");
    sparkline(out, points, "monthly_run_rate", "Monthly run rate (estimated)");
    out.push_str("</section>\n");
}

fn render_waste(out: &mut String, rep: &Value) {
    let items = waste_items(rep);
    let max_val = items
        .iter()
        .take(5)
        .map(|it| item_rank_decimal(it))
        .max()
        .unwrap_or(Decimal::ZERO);

    out.push_str("<section class=\"panel\">\n");
    out.push_str("<h2>Waste ledger</h2>\n");
    out.push_str("<p class=\"muted\">Measured waste and estimated opportunities are never added together.</p>\n");
    out.push_str("<ol class=\"waste-list\">\n");

    for it in items.iter().take(5) {
        let title = text_of(get(it, "title"));
        let ev = label(it);
        let ev_cls = evidence_class(ev);
        let is_na = get(it, "label").as_str() == Some("NOT_AVAILABLE");
        let w_px = bar_px(item_rank_decimal(it), max_val);
        let fill = if ev == "Measured" { "#dc2626" } else { "#2563eb" };

        let (window_str, month_str, calls_str, fix_or_note) = if is_na {
            (
                DASH.to_string(),
                DASH.to_string(),
                DASH.to_string(),
                text_of(get(it, "note")),
            )
        } else {
            let m = get(it, "monthly");
            let (w, mo) = if !get(it, "low").is_null() {
                let mo = if m.is_object() {
                    format!(
                        "{}\u{2013}{}",
                        money(get(m, "low"), false),
                        money(get(m, "high"), false)
                    )
                } else {
                    DASH.to_string()
                };
                (
                    format!(
                        "{}\u{2013}{}",
                        money(get(it, "low"), false),
                        money(get(it, "high"), false)
                    ),
                    mo,
                )
            } else {
                let mo = if m.is_object() {
                    money(get(m, "value"), false)
                } else {
                    DASH.to_string()
                };
                (money(get(it, "cost"), false), mo)
            };
            let calls = commas(get(it, "calls").as_u64().unwrap_or(0));
            (w, mo, calls, text_of(get(it, "fix")))
        };

        let _ = writeln!(
            out,
            "<li class=\"waste-item\">\
             <div class=\"waste-row\">\
               <div class=\"waste-head\">\
                 <strong>{}</strong>\
                 <span class=\"ev-pill {ev_cls}\">{}</span>\
               </div>\
               <div class=\"waste-bar\">{}</div>\
               <div class=\"waste-nums\">\
                 <span><strong>{}</strong> in window</span>\
                 <span>{} / mo</span>\
                 <span>{} call(s)</span>\
               </div>\
             </div>\
             <div class=\"waste-fix\">{}</div>\
             </li>",
            esc_html(&title),
            esc_html(ev),
            render_svg_bar(w_px, fill),
            esc_html(&window_str),
            esc_html(&month_str),
            esc_html(&calls_str),
            esc_html(&fix_or_note),
        );
    }

    out.push_str("</ol>\n");
    let w = get(rep, "waste");
    let _ = writeln!(
        out,
        "<p class=\"measured-summary\">Measured waste: <strong>{}</strong> ({} of cost).</p>",
        esc_html(&money(get(w, "measured_total"), false)),
        esc_html(&pct(get(w, "measured_pct_of_cost"), false)),
    );
    out.push_str("</section>\n");
}

fn render_features(out: &mut String, rep: &Value) {
    let rows = crate::render::feature_rows(rep);
    if rows.is_empty() {
        return;
    }
    out.push_str("<details class=\"panel\"><summary>By feature</summary>\n<table><thead><tr>");
    for title in crate::render::FEATURE_HEADERS {
        let _ = write!(out, "<th>{title}</th>");
    }
    out.push_str("</tr></thead><tbody>\n");
    for row in rows {
        out.push_str("<tr>");
        for field in row {
            let _ = write!(out, "<td>{}</td>", esc_html(&field));
        }
        out.push_str("</tr>\n");
    }
    out.push_str("</tbody></table></details>\n");
}

fn render_details(out: &mut String, rep: &Value) {
    let s = get(rep, "summary");
    let o = get(rep, "outcomes");
    let rec = get(rep, "reconciliation");
    let fin = get(get(rep, "finance"), "ai_cogs_pct_of_revenue");

    out.push_str("<details class=\"panel\">\n");
    out.push_str("<summary>Breakdown, assumptions and inputs</summary>\n");

    out.push_str("<h3>Summary</h3>\n");
    out.push_str("<table><thead><tr><th>Metric</th><th>Value</th><th>Evidence</th></tr></thead><tbody>\n");
    let rows: [(&str, &str, bool); 6] = [
        ("effective_cost", "Total cost (window)", true),
        ("monthly_run_rate", "Monthly run rate", true),
        ("cost_per_1k_requests", "Cost per 1k requests", true),
        ("effective_cost_per_1m_tokens", "Effective cost per 1M tokens", true),
        ("cache_hit_ratio_pct", "Cache hit ratio", false),
        ("reasoning_cost_share_pct", "Reasoning cost share", false),
    ];
    for (key, title, is_money) in rows {
        let node = get(s, key);
        let value = if is_money {
            money(get(node, "value"), false)
        } else {
            pct(get(node, "value"), false)
        };
        let ev = label(node);
        let note = get(node, "note").as_str().unwrap_or("");
        let ev_cell = if !note.is_empty() && ev == "Not available" {
            format!("{ev} {DASH} {note}")
        } else {
            ev.to_string()
        };
        let _ = writeln!(
            out,
            "<tr><td>{}</td><td class=\"num\">{}</td><td>{}</td></tr>",
            esc_html(title),
            esc_html(&value),
            esc_html(&ev_cell),
        );
    }
    let _ = writeln!(
        out,
        "<tr><td>Requests</td><td class=\"num\">{}</td><td>Measured</td></tr>",
        esc_html(&commas(get(s, "requests").as_u64().unwrap_or(0))),
    );
    if !get(o, "cases").is_null() {
        let eval_val = format!(
            "{} ({}/{})",
            pct(get(o, "pass_rate_pct"), false),
            text_of(get(o, "passed")),
            text_of(get(o, "cases")),
        );
        let _ = writeln!(
            out,
            "<tr><td>Eval pass rate</td><td class=\"num\">{}</td><td>Measured</td></tr>",
            esc_html(&eval_val),
        );
    }
    let rec_ev = label(rec);
    let rec_note = get(rec, "note").as_str().unwrap_or("");
    let rec_ev_cell = if !rec_note.is_empty() && rec_ev == "Not available" {
        format!("{rec_ev} {DASH} {rec_note}")
    } else {
        rec_ev.to_string()
    };
    let _ = writeln!(
        out,
        "<tr><td>Gap vs billed cost</td><td class=\"num\">{}</td><td>{}</td></tr>",
        esc_html(&pct(get(rec, "value"), true)),
        esc_html(&rec_ev_cell),
    );
    let fin_ev = label(fin);
    let fin_note = get(fin, "note").as_str().unwrap_or("");
    let fin_ev_cell = if !fin_note.is_empty() && fin_ev == "Not available" {
        format!("{fin_ev} {DASH} {fin_note}")
    } else {
        fin_ev.to_string()
    };
    let _ = writeln!(
        out,
        "<tr><td>AI COGS as % of revenue</td><td class=\"num\">{}</td><td>{}</td></tr>",
        esc_html(&pct(get(fin, "value"), false)),
        esc_html(&fin_ev_cell),
    );
    out.push_str("</tbody></table>\n");

    if let Some(n) = get(s, "skipped_lines").as_u64() {
        let _ = write!(out, "<p>Skipped {n} unrecognized input row(s).</p>");
    }
    if let Some(staleness) = get(s, "price_staleness").as_str() {
        let _ = writeln!(out, "<p class=\"note\">{}</p>", esc_html(staleness));
    }

    out.push_str("<h3>By model</h3>\n");
    out.push_str("<table><thead><tr><th>Model</th><th>Tier</th><th>Cost</th><th>Share</th><th>Requests</th></tr></thead><tbody>\n");
    for row in get(s, "by_model").as_array().into_iter().flatten().take(10) {
        let key: Vec<String> = get(row, "key").as_array().into_iter().flatten().map(text_of).collect();
        let prov = key.first().map(String::as_str).unwrap_or("");
        let model = key.get(1).map(String::as_str).unwrap_or("");
        let tier = key.get(2).map(String::as_str).unwrap_or("");
        let name = if prov.is_empty() {
            model.to_string()
        } else {
            format!("{prov}/{model}")
        };
        let _ = writeln!(
            out,
            "<tr><td>{}</td><td>{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
            esc_html(&name),
            esc_html(tier),
            esc_html(&money(get(row, "effective_cost"), false)),
            esc_html(&pct(get(row, "share_pct"), false)),
            esc_html(&commas(get(row, "requests").as_u64().unwrap_or(0))),
        );
    }
    out.push_str("</tbody></table>\n");

    let unpriced = get(s, "unpriced").as_array().cloned().unwrap_or_default();
    if !unpriced.is_empty() {
        let _ = writeln!(
            out,
            "<h3>Unpriced ({} record(s) excluded from cost)</h3>\n<ul>",
            esc_html(&commas(get(s, "unpriced_records").as_u64().unwrap_or(0))),
        );
        for u in unpriced.iter().take(10) {
            let name = format!("{}/{}", text_of(get(u, "provider")), text_of(get(u, "model")));
            let _ = writeln!(
                out,
                "<li>{} ({}): {}, {} record(s)</li>",
                esc_html(&name),
                esc_html(&text_of(get(u, "service_tier"))),
                esc_html(&text_of(get(u, "reason"))),
                esc_html(&commas(get(u, "records").as_u64().unwrap_or(0))),
            );
        }
        out.push_str("</ul>\n");
    }

    out.push_str("<h3>Assumptions</h3>\n<ul>\n");
    for it in waste_items(rep) {
        let assumption = text_of(get(it, "assumption"));
        let text = if assumption.is_empty() {
            text_of(get(it, "note"))
        } else {
            assumption
        };
        if !text.is_empty() {
            let _ = writeln!(
                out,
                "<li><strong>{}:</strong> {}</li>",
                esc_html(&text_of(get(it, "title"))),
                esc_html(&text),
            );
        }
    }
    let rcs = get(s, "reasoning_cost_share_pct");
    if let Some(rcs_note) = get(rcs, "note").as_str() {
        if !rcs_note.is_empty() && label(rcs) == "Estimated" {
            let _ = writeln!(
                out,
                "<li><strong>Reasoning cost share:</strong> {}</li>",
                esc_html(rcs_note),
            );
        }
    }
    if let Some(note) = get(o, "note").as_str() {
        if !note.is_empty() {
            let method = get(o, "method").as_str().unwrap_or("");
            let _ = writeln!(
                out,
                "<li><strong>Cost per successful outcome ({}):</strong> {}</li>",
                esc_html(method),
                esc_html(note),
            );
        }
    }
    out.push_str("</ul>\n");

    let gates = get(get(rep, "gates"), "results")
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !gates.is_empty() {
        out.push_str("<h3>Gates</h3>\n");
        out.push_str(
            "<table><thead><tr><th>Gate</th><th>Limit</th><th>Actual</th><th>Result</th></tr></thead><tbody>\n",
        );
        for r in &gates {
            let actual = if get(r, "actual").is_null() {
                DASH.to_string()
            } else {
                num_plain(get(r, "actual"))
            };
            let _ = writeln!(
                out,
                "<tr><td>{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td>{}</td></tr>",
                esc_html(&text_of(get(r, "gate"))),
                esc_html(&num_plain(get(r, "limit"))),
                esc_html(&actual),
                esc_html(&text_of(get(r, "status"))),
            );
        }
        out.push_str("</tbody></table>\n");
    }

    out.push_str("</details>\n");
}

const CSS: &str = "\
:root{color-scheme:light;}\
body{margin:0;padding:24px;background:#f8fafc;color:#0f172a;\
font-family:-apple-system,BlinkMacSystemFont,\"Segoe UI\",Roboto,Helvetica,Arial,sans-serif;\
font-size:15px;line-height:1.5;}\
.wrap{max-width:960px;margin:0 auto;}\
header{display:flex;align-items:center;justify-content:space-between;gap:12px;margin-bottom:20px;}\
header h1{margin:0;font-size:22px;font-weight:700;}\
.badge{display:inline-block;padding:4px 12px;border-radius:999px;font-weight:700;font-size:13px;letter-spacing:.04em;border:1px solid;}\
.badge-pass{background:#dcfce7;color:#166534;border-color:#22c55e;}\
.badge-warn{background:#fef3c7;color:#92400e;border-color:#f59e0b;}\
.badge-fail{background:#fee2e2;color:#991b1b;border-color:#ef4444;}\
.stats-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(240px,1fr));gap:16px;margin-bottom:20px;}\
.stat-card,.panel{background:#ffffff;border:1px solid #e2e8f0;border-radius:10px;padding:16px 18px;}\
.panel{margin-bottom:18px;}\
.stat-title{font-size:13px;color:#475569;margin-bottom:6px;}\
.stat-value{font-size:28px;font-weight:700;letter-spacing:-.02em;margin-bottom:6px;}\
.stat-meta{display:flex;flex-wrap:wrap;align-items:center;gap:6px;font-size:13px;}\
.stat-sub,.stat-note,.muted{color:#475569;font-size:13px;}\
.stat-note{margin-top:6px;}\
.ev-pill{display:inline-block;padding:1px 8px;border-radius:999px;font-size:12px;font-weight:600;}\
.ev-measured{background:#dbeafe;color:#1e40af;}\
.ev-estimated{background:#f3e8ff;color:#6b21a8;}\
.ev-na{background:#f1f5f9;color:#475569;}\
h2{margin:0 0 6px;font-size:18px;}\
h3{margin:16px 0 8px;font-size:15px;}\
.waste-list{list-style:none;padding:0;margin:12px 0;display:flex;flex-direction:column;gap:12px;}\
.waste-item{border:1px solid #e2e8f0;border-radius:8px;padding:12px 14px;background:#f8fafc;}\
.waste-row{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:10px;}\
.waste-head{display:flex;align-items:center;gap:8px;min-width:220px;flex:1;}\
.waste-bar{display:flex;align-items:center;}\
.waste-nums{display:flex;gap:12px;font-size:13px;color:#334155;font-variant-numeric:tabular-nums;}\
.waste-fix{margin-top:6px;font-size:13px;color:#334155;}\
.measured-summary{margin:12px 0 0;font-size:14px;}\
details summary{cursor:pointer;font-weight:600;font-size:16px;}\
table{width:100%;border-collapse:collapse;margin:8px 0 14px;font-size:14px;}\
th,td{text-align:left;padding:7px 10px;border-bottom:1px solid #e2e8f0;}\
th{background:#f8fafc;font-weight:600;color:#334155;}\
td.num{font-variant-numeric:tabular-nums;}\
footer{margin-top:16px;font-size:12px;color:#475569;}\
code{font-family:ui-monospace,SFMono-Regular,Menlo,Monaco,Consolas,monospace;font-size:12px;background:#f1f5f9;padding:1px 4px;border-radius:4px;}\
";

/// Render a deterministic, offline, zero-JavaScript HTML report from `report.json`.
pub fn render_html(rep: &Value) -> String {
    let verdict = text_of(get(get(rep, "gates"), "verdict"));
    let v_cls = verdict_class(&verdict);
    let version = text_of(get(get(rep, "tool"), "version"));
    let p = get(get(rep, "provenance"), "pricing");
    let snap = text_of(get(p, "snapshot_id"));
    let fetched = text_of(get(p, "fetched"));
    let digest: String = get(get(rep, "integrity"), "report_sha256")
        .as_str()
        .unwrap_or("")
        .chars()
        .take(12)
        .collect();

    let mut out = String::with_capacity(8192);
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    let _ = writeln!(out, "<title>CogsBeacon Report \u{b7} {}</title>", esc_html(&verdict));
    let trend_css = if rep.get("trend").is_some() { TREND_CSS } else { "" };
    let _ = writeln!(
        out,
        "<style>{CSS}{trend_css}</style>\n</head>\n<body>\n<main class=\"wrap\">"
    );
    let _ = writeln!(
        out,
        "<header><h1>CogsBeacon</h1><span class=\"badge {v_cls}\">{}</span></header>",
        esc_html(&verdict)
    );

    render_headline(&mut out, rep);
    render_trend(&mut out, rep);
    render_waste(&mut out, rep);
    render_details(&mut out, rep);
    render_features(&mut out, rep);

    let _ = writeln!(
        out,
        "<footer>cogsbeacon {} \u{b7} prices {} ({}) \u{b7} report {} \u{b7} recompute with <code>cogsbeacon verify report.json</code> and the same inputs \u{b7} no data left your runner</footer>",
        esc_html(&version),
        esc_html(&snap),
        esc_html(&fetched),
        esc_html(&digest),
    );
    out.push_str("</main>\n</body>\n</html>\n");
    out
}
