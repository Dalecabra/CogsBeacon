// SPDX-License-Identifier: Apache-2.0
//! report.json -> report.md, the PR comment (docs/SPEC.md section 11). Deterministic, and every
//! input-derived string is escaped so a hostile model name cannot inject links, HTML or mentions.

use crate::jsonutil::dec;
use rust_decimal::{Decimal, RoundingStrategy};
use serde_json::Value;

pub const MARKER: &str = "<!-- cogsbeacon:v1 -->";
pub const LIMIT: usize = 60_000;
const DASH: &str = "\u{2014}";
static NULL: Value = Value::Null;

fn get<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.get(k).unwrap_or(&NULL)
}

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".to_string(),
        other => other.to_string(),
    }
}

pub fn esc(text: &str, limit: usize) -> String {
    let collapsed = clean_text(text).split_whitespace().collect::<Vec<_>>().join(" ");
    let s = if collapsed.chars().count() > limit {
        let mut t: String = collapsed.chars().take(limit.saturating_sub(1)).collect();
        t.push('\u{2026}');
        t
    } else {
        collapsed
    };
    let mut out = String::with_capacity(s.len());
    for ch in break_links(&s).chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '|' => out.push_str("\\|"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '`' => out.push_str("\\`"),
            '*' => out.push_str("\\*"),
            '_' => out.push_str("\\_"),
            '[' => out.push_str("\\["),
            ']' => out.push_str("\\]"),
            '#' => out.push_str("\\#"),
            '@' => out.push_str("@\u{200b}"),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out
}

pub(crate) fn display_char(c: char) -> char {
    if c.is_control() || matches!(c,'\u{61c}'|'\u{200e}'|'\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}') {
        char::REPLACEMENT_CHARACTER
    } else {
        c
    }
}

pub(crate) fn clean_text(s: &str) -> String {
    s.chars().map(display_char).collect()
}

pub(crate) fn break_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, c) in text.char_indices() {
        if c == '.'
            && text
                .get(i.saturating_sub(3)..i)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("www"))
        {
            out.push('\u{200b}');
        }
        out.push(c);
        if c == ':' && text.get(i..).is_some_and(|rest| rest.starts_with("://")) {
            out.push('\u{200b}');
        }
    }
    out
}

fn group_commas(int_part: &str) -> String {
    let bytes: Vec<char> = int_part.chars().collect();
    let mut out = String::new();
    for (i, c) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(*c);
    }
    out
}

fn fixed(d: Decimal, places: u32) -> String {
    let mut a = d.abs();
    a.rescale(places);
    a.to_string()
}

pub fn commas(n: u64) -> String {
    group_commas(&n.to_string())
}

pub fn money(v: &Value, signed: bool) -> String {
    let Some(d) = dec(v) else { return DASH.to_string() };
    let places = if d.abs().round_dp_with_strategy(4, RoundingStrategy::MidpointNearestEven) < Decimal::ONE {
        4
    } else {
        2
    };
    let q = d.round_dp_with_strategy(places, RoundingStrategy::MidpointNearestEven);
    let sign = if q < Decimal::ZERO {
        "-"
    } else if signed && q > Decimal::ZERO {
        "+"
    } else {
        ""
    };
    let body = fixed(q, places);
    let (int_part, frac) = body.split_once('.').unwrap_or((body.as_str(), ""));
    format!("{sign}${}.{frac}", group_commas(int_part))
}

pub fn pct(v: &Value, signed: bool) -> String {
    let Some(d) = dec(v) else { return DASH.to_string() };
    let q = d.round_dp_with_strategy(1, RoundingStrategy::MidpointNearestEven);
    let sign = if q < Decimal::ZERO {
        "-"
    } else if signed && q > Decimal::ZERO {
        "+"
    } else {
        ""
    };
    format!("{sign}{}%", fixed(q, 1))
}

pub fn pts(v: &Value) -> String {
    let Some(d) = dec(v) else { return DASH.to_string() };
    let q = d.round_dp_with_strategy(2, RoundingStrategy::MidpointNearestEven);
    let sign = match q.cmp(&Decimal::ZERO) {
        std::cmp::Ordering::Less => "-",
        std::cmp::Ordering::Greater => "+",
        std::cmp::Ordering::Equal => "",
    };
    format!("{sign}{} pts", fixed(q, 2))
}

/// Gate limits and actuals: integers print without decimals, others without trailing zeros.
pub fn num(v: &Value) -> String {
    match dec(v) {
        None if v.is_null() => DASH.to_string(),
        None => esc(&text_of(v), 80),
        Some(d) => d.normalize().to_string(),
    }
}

fn label(node: &Value) -> &'static str {
    match node.get("label").and_then(Value::as_str) {
        Some("MEASURED") => "Measured",
        Some("ESTIMATED") => "Estimated",
        _ => "Not available",
    }
}

fn why(node: &Value) -> String {
    let note = node.get("note").and_then(Value::as_str).unwrap_or("");
    if !note.is_empty() && label(node) == "Not available" {
        format!(" {DASH} {}", esc(note, 140))
    } else {
        String::new()
    }
}

fn headline(rep: &Value) -> Vec<String> {
    let h = get(rep, "headline");
    let (cps, dm, gm) = (
        get(h, "cost_per_success"),
        get(h, "delta_monthly_cogs"),
        get(h, "gross_margin_pts"),
    );
    let monthly = if get(dm, "value").is_null() {
        DASH.to_string()
    } else {
        format!("{}/mo", money(get(dm, "value"), true))
    };
    vec![
        "| Metric | Base | This PR | Change | Evidence |".to_string(),
        "|---|---|---|---|---|".to_string(),
        format!(
            "| Cost per successful outcome | {} | {} | {} | {}{} |",
            money(get(cps, "base"), false),
            money(get(cps, "head"), false),
            pct(get(cps, "delta_pct"), true),
            label(cps),
            why(cps)
        ),
        format!(
            "| Projected monthly AI COGS | | | {monthly} | {}{} |",
            label(dm),
            why(dm)
        ),
        format!(
            "| Gross-margin impact | | | {} | {}{} |",
            pts(get(gm, "value")),
            label(gm),
            why(gm)
        ),
    ]
}

fn items(rep: &Value) -> Vec<Value> {
    get(get(rep, "waste"), "items").as_array().cloned().unwrap_or_default()
}

fn waste_table(rep: &Value) -> Vec<String> {
    let mut lines = vec![
        "| Finding | In window | Per month | Calls | Evidence | Fix |".to_string(),
        "|---|---|---|---|---|---|".to_string(),
    ];
    for it in items(rep).iter().take(5) {
        let title = esc(&text_of(get(it, "title")), 80);
        if get(it, "label").as_str() == Some("NOT_AVAILABLE") {
            lines.push(format!(
                "| {title} | {DASH} | {DASH} | {DASH} | Not available | {} |",
                esc(&text_of(get(it, "note")), 140)
            ));
            continue;
        }
        let m = get(it, "monthly");
        let (window, month) = if !get(it, "low").is_null() {
            let month = if m.is_object() {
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
                month,
            )
        } else {
            let month = if m.is_object() {
                money(get(m, "value"), false)
            } else {
                DASH.to_string()
            };
            (money(get(it, "cost"), false), month)
        };
        let ev = match get(it, "label").as_str() {
            Some("MEASURED") => "Measured",
            Some("ESTIMATED") => "Estimated",
            _ => "Not available",
        };
        let calls = get(it, "calls").as_u64().unwrap_or(0);
        lines.push(format!(
            "| {title} | {window} | {month} | {calls} | {ev} | {} |",
            esc(&text_of(get(it, "fix")), 140)
        ));
    }
    lines
}

fn details(rep: &Value) -> Vec<String> {
    let s = get(rep, "summary");
    let mut out = vec![
        "<details><summary>Breakdown, assumptions and inputs</summary>".to_string(),
        String::new(),
    ];
    out.push("| Summary | Value | Evidence |".to_string());
    out.push("|---|---|---|".to_string());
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
        out.push(format!("| {title} | {value} | {}{} |", label(node), why(node)));
    }
    out.push(format!(
        "| Requests | {} | Measured |",
        commas(get(s, "requests").as_u64().unwrap_or(0))
    ));
    let o = get(rep, "outcomes");
    if !get(o, "cases").is_null() {
        out.push(format!(
            "| Eval pass rate | {} ({}/{}) | Measured |",
            pct(get(o, "pass_rate_pct"), false),
            get(o, "passed"),
            get(o, "cases")
        ));
    }
    let rec = get(rep, "reconciliation");
    out.push(format!(
        "| Gap vs billed cost | {} | {}{} |",
        pct(get(rec, "value"), true),
        label(rec),
        why(rec)
    ));
    let fin = get(get(rep, "finance"), "ai_cogs_pct_of_revenue");
    out.push(format!(
        "| AI COGS as % of revenue | {} | {}{} |",
        pct(get(fin, "value"), false),
        label(fin),
        why(fin)
    ));
    if let Some(n) = get(s, "skipped_lines").as_u64() {
        out.push(format!("- Skipped {n} unrecognized input row(s)."));
    }
    if let Some(staleness) = get(s, "price_staleness").as_str() {
        out.push(String::new());
        out.push(format!("- {}", esc(staleness, 240)));
    }
    out.push(String::new());
    out.push("| Model | Tier | Cost | Share | Requests |".to_string());
    out.push("|---|---|---|---|---|".to_string());
    for row in get(s, "by_model").as_array().into_iter().flatten().take(10) {
        let key: Vec<String> = get(row, "key").as_array().into_iter().flatten().map(text_of).collect();
        let [prov, model, tier, ..] = key.as_slice() else {
            continue;
        };
        let name = if prov.is_empty() {
            model.clone()
        } else {
            format!("{prov}/{model}")
        };
        out.push(format!(
            "| {} | {} | {} | {} | {} |",
            esc(&name, 80),
            esc(tier, 80),
            money(get(row, "effective_cost"), false),
            pct(get(row, "share_pct"), false),
            commas(get(row, "requests").as_u64().unwrap_or(0))
        ));
    }
    let unpriced = get(s, "unpriced").as_array().cloned().unwrap_or_default();
    if !unpriced.is_empty() {
        out.push(String::new());
        out.push(format!(
            "**Unpriced:** {} record(s) excluded from cost.",
            commas(get(s, "unpriced_records").as_u64().unwrap_or(0))
        ));
        out.push(String::new());
        for u in unpriced.iter().take(10) {
            let name = esc(
                &format!("{}/{}", text_of(get(u, "provider")), text_of(get(u, "model"))),
                80,
            );
            out.push(format!(
                "- {name} ({}): {}, {} record(s)",
                esc(&text_of(get(u, "service_tier")), 80),
                esc(&text_of(get(u, "reason")), 120),
                commas(get(u, "records").as_u64().unwrap_or(0))
            ));
        }
    }
    out.push(String::new());
    out.push("**Assumptions**".to_string());
    out.push(String::new());
    for it in items(rep) {
        let assumption = text_of(get(&it, "assumption"));
        let text = if assumption.is_empty() || assumption == "None" {
            text_of(get(&it, "note"))
        } else {
            assumption
        };
        if !text.is_empty() && text != "None" {
            out.push(format!(
                "- {}: {}",
                esc(&text_of(get(&it, "title")), 80),
                esc(&text, 240)
            ));
        }
    }
    let rcs = get(s, "reasoning_cost_share_pct");
    if let Some(rcs_note) = get(rcs, "note").as_str() {
        if !rcs_note.is_empty() && label(rcs) == "Estimated" {
            out.push(format!("- Reasoning cost share: {}", esc(rcs_note, 240)));
        }
    }
    let note = text_of(get(o, "note"));
    if !get(o, "note").is_null() && !note.is_empty() {
        let method = if get(o, "method").is_null() {
            String::new()
        } else {
            text_of(get(o, "method"))
        };
        out.push(format!(
            "- Cost per successful outcome ({}): {}",
            esc(&method, 80),
            esc(&note, 240)
        ));
    }
    let gates = get(get(rep, "gates"), "results")
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !gates.is_empty() {
        out.push(String::new());
        out.push("| Gate | Limit | Actual | Result |".to_string());
        out.push("|---|---|---|---|".to_string());
        for r in &gates {
            let actual = if get(r, "actual").is_null() {
                DASH.to_string()
            } else {
                num(get(r, "actual"))
            };
            out.push(format!(
                "| {} | {} | {actual} | {} |",
                esc(&text_of(get(r, "gate")), 80),
                num(get(r, "limit")),
                esc(&text_of(get(r, "status")), 80)
            ));
        }
    }
    out.push(String::new());
    out.push("</details>".to_string());
    out
}

pub(crate) const FEATURE_HEADERS: [&str; 7] = [
    "Feature",
    "Cost",
    "Share",
    "Requests",
    "Measured waste",
    "Waste %",
    "Largest estimate",
];

fn estimate(v: &Value) -> String {
    let title = match v["id"].as_str() {
        Some("cache_opportunity") => "Cache",
        Some("retry_duplication") => "Retry",
        Some("output_bloat") => "Output bloat",
        Some("agent_loops") => "Agent loops",
        _ => return DASH.into(),
    };
    if v["low"].is_null() {
        format!("{title} {}", money(&v["cost"], false))
    } else {
        format!("{title} {}–{}", money(&v["low"], false), money(&v["high"], false))
    }
}

/// Escape the first cell for the destination when emitting these display rows.
pub(crate) fn feature_rows(rep: &Value) -> Vec<[String; 7]> {
    let Some(rows) = rep["summary"]["by_feature"].as_array() else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for row in rows.iter().take(10) {
        result.push([
            row["key"]
                .get(0)
                .and_then(Value::as_str)
                .unwrap_or("(untagged)")
                .to_string(),
            money(&row["effective_cost"], false),
            pct(&row["share_pct"], false),
            commas(row["requests"].as_u64().unwrap_or_default()),
            money(&row["measured_waste"], false),
            pct(&row["measured_waste_pct"], false),
            estimate(&row["largest_estimated"]),
        ]);
    }
    if let Some(rest) = rows.get(10..).filter(|s| !s.is_empty()) {
        let sum = |key: &str| {
            let mut amounts = rest.iter().filter_map(|r| dec(&r[key]));
            let first = amounts.next()?;
            amounts.try_fold(first, Decimal::checked_add)
        };
        let cost = sum("effective_cost");
        let waste = sum("measured_waste");
        let ratio = waste.and_then(|v| v.checked_mul(Decimal::from(100))?.checked_div(cost?));
        let count = rest
            .iter()
            .filter_map(|r| r["requests"].as_u64())
            .fold(0, u64::saturating_add);
        use crate::jsonutil::oval;
        result.push([
            format!("Other ({})", rest.len()),
            money(&oval(cost), false),
            pct(&oval(sum("share_pct")), false),
            commas(count),
            money(&oval(waste), false),
            pct(&oval(ratio), false),
            DASH.to_string(),
        ]);
    }
    result
}

fn features(rep: &Value) -> Vec<String> {
    let rows = feature_rows(rep);
    if rows.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![
        String::new(),
        "<details><summary>By feature</summary>".to_string(),
        String::new(),
        format!("| {} |", FEATURE_HEADERS.join(" | ")),
        "|---|---:|---:|---:|---:|---:|---|".into(),
    ];
    for [tag, cost, share, n, waste, ratio, opportunity] in rows {
        lines.push(format!(
            "| {} | {cost} | {share} | {n} | {waste} | {ratio} | {opportunity} |",
            esc(&tag, 100)
        ));
    }
    lines.extend([String::new(), "</details>".into()]);
    lines
}

fn footer(rep: &Value) -> Vec<String> {
    let p = get(get(rep, "provenance"), "pricing");
    let digest: String = get(get(rep, "integrity"), "report_sha256")
        .as_str()
        .unwrap_or("")
        .chars()
        .take(12)
        .collect();
    vec![
        String::new(),
        format!(
            "<sub>cogsbeacon {} \u{b7} prices {} ({}) \u{b7} report {digest} \u{b7} recompute with <code>cogsbeacon verify report.json</code> and the same inputs \u{b7} no data left your runner</sub>",
            esc(&text_of(get(get(rep, "tool"), "version")), 80),
            esc(&text_of(get(p, "snapshot_id")), 80),
            esc(&text_of(get(p, "fetched")), 80)
        ),
        "<sub>a styled report.html is also written to this run's output directory / CI artifact</sub>".to_string(),
    ]
}

/// Render only the simulation summary, never request content.
pub(crate) fn what_if_markdown(rep: &Value) -> String {
    use std::fmt::Write as _;
    let amount = |v: &Value| {
        v.as_str()
            .and_then(crate::jsonutil::parse_decimal)
            .map(crate::jsonutil::dec_str)
            .unwrap_or_else(|| DASH.to_owned())
    };
    let field = |v: &Value| esc(v.as_str().unwrap_or_default(), 160);
    let mut out = String::from(
        "### Model cost simulation · Estimated\n\n| Baseline USD | Projected USD | Change USD | Change % |\n|---:|---:|---:|---:|\n",
    );
    let _ = writeln!(
        out,
        "| {} | {} | {} | {} |",
        amount(&rep["base_effective_cost"]),
        amount(&rep["projected_effective_cost"]),
        amount(&rep["delta_cost"]),
        amount(&rep["delta_pct"])
    );
    if let Some(routes) = rep["routes"].as_array() {
        out.push_str(
            "\n| Rule | Target | Matched | Matched % | Changed | Changed % |\n|---|---|---:|---:|---:|---:|\n",
        );
        for r in routes {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} |",
                field(&r["condition"]),
                field(&r["target"]),
                r["matched_requests"],
                amount(&r["matched_share_pct"]),
                r["changed_requests"],
                amount(&r["changed_share_pct"])
            );
        }
    }
    for m in rep["mappings"].as_array().into_iter().flatten() {
        let _ = writeln!(out, "\nModel map · {} → {}", field(&m["from"]), field(&m["to"]));
    }
    let _ = writeln!(out, "\n**Excluded records** · {}\n", rep["excluded_records"]);
    for row in rep["exclusions"].as_array().into_iter().flatten() {
        let _ = writeln!(
            out,
            "- {} × {} (baseline USD {})",
            row["records"],
            field(&row["reason"]),
            amount(&row["baseline_cost"])
        );
    }
    if let Some(caveats) = rep["caveats"].as_array() {
        out.push_str("\n**Assumptions**\n\n");
        for note in caveats {
            let _ = writeln!(out, "- {}", field(note));
        }
    } else {
        let _ = writeln!(out, "\n{}", field(&rep["assumption"]));
    }
    out
}

pub fn render(rep: &Value) -> String {
    let verdict = text_of(get(get(rep, "gates"), "verdict"));
    let mut head = vec![
        MARKER.to_string(),
        format!("### cogsbeacon \u{b7} {verdict}"),
        String::new(),
    ];
    head.extend(headline(rep));
    if let Some(t) = rep.get("trend") {
        head.push(String::new());
        let change = pct(&t["cost_per_success_change_pct"], true);
        let note = esc(t["note"].as_str().unwrap_or_default(), 180);
        head.push(
            format!("**Trend** · Cost per success {change} ({}). {note}", label(t))
                .trim_end()
                .to_string(),
        );
    }
    head.push(String::new());
    head.push("**Waste ledger** (measured waste and estimated opportunities are never added together)".to_string());
    head.push(String::new());
    head.extend(waste_table(rep));
    let w = get(rep, "waste");
    head.push(String::new());
    head.push(format!(
        "Measured waste: {} ({} of cost).",
        money(get(w, "measured_total"), false),
        pct(get(w, "measured_pct_of_cost"), false)
    ));
    head.push(String::new());
    let mut full = head.clone();
    full.extend(details(rep));
    full.extend(features(rep));
    full.extend(footer(rep));
    let full = full.join("\n") + "\n";
    if full.chars().count() <= LIMIT {
        return full;
    }
    let mut short = head;
    short.push("_Details truncated; see the job summary or the report artifact._".to_string());
    short.extend(footer(rep));
    let short = short.join("\n") + "\n";
    if short.chars().count() <= LIMIT {
        return short;
    }
    let mut cut: String = short.chars().take(LIMIT - 80).collect();
    cut.push_str("\n\n_Truncated._\n");
    cut
}
