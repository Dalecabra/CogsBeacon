// SPDX-License-Identifier: Apache-2.0
//! Build the report (docs/SPEC.md sections 6-9). A pure function of its inputs: no clock, no I/O.
//!
//! The report is a `serde_json::Value`; money is a 6-dp decimal string. Divisions always come last
//! (multiply first, divide once) so results are exact whenever the quotient is representable.

use crate::VERSION;
use crate::compare::compare;
use crate::config::Config;
use crate::error::{Error, Result};
use crate::gates::evaluate;
use crate::inputs::{LoadedEvals, LoadedInput};
use crate::jsonutil::{canonical, dval, oval, sha256_text};
use crate::model::{Evidence, Record};
use crate::pricing::{PriceBook, million};
use crate::timeutil::{MICROS_PER_DAY, MICROS_PER_SEC, format_day, format_iso_secs, parse_iso};
use crate::waste::{Attribution, Item, Priced, attributed_ledger};
use rust_decimal::Decimal;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const REPORT_SCHEMA: &str = "cogsbeacon/report@1";

fn hundred() -> Decimal {
    Decimal::from(100)
}

fn thirty() -> Decimal {
    Decimal::from(30)
}

/// `{label, value, note?}` plus any extra keys the caller adds.
pub fn cell(label: Evidence, value: Value, note: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("label".to_string(), json!(label.as_str()));
    m.insert("value".to_string(), value);
    if !note.is_empty() {
        m.insert("note".to_string(), json!(note));
    }
    m
}

fn pct(part: Decimal, whole: Decimal) -> Option<Decimal> {
    part.checked_mul(hundred())?.checked_div(whole)
}

fn overflow() -> Error {
    Error::input("decimal overflow in cost calculation")
}

fn checked_sum(mut values: impl Iterator<Item = Decimal>) -> Result<Decimal> {
    values
        .try_fold(Decimal::ZERO, Decimal::checked_add)
        .ok_or_else(overflow)
}

pub type UnpricedMap = BTreeMap<(String, String, String), (String, u64)>;

/// Price all usage records in deterministic `(ts, file_sha256, line)` order.
pub fn price_records<'a>(usage: &[&'a LoadedInput], book: &PriceBook) -> (Vec<Priced<'a>>, UnpricedMap) {
    let Ok(result) = price_all(usage, |r| Ok::<_, std::convert::Infallible>(book.cost(r)));
    result
}

/// Deduplicate, sort inputs by SHA-256, and price all usage records deterministically.
pub fn priced_usage<'a>(usage: &'a [LoadedInput], book: &PriceBook) -> Result<(Vec<Priced<'a>>, UnpricedMap)> {
    let shas: Vec<&str> = usage.iter().map(|i| i.sha256.as_str()).collect();
    if shas.iter().collect::<HashSet<_>>().len() != shas.len() {
        return Err(Error::input("the same file was passed more than once"));
    }
    let mut sorted: Vec<&LoadedInput> = usage.iter().collect();
    sorted.sort_by(|a, b| a.sha256.cmp(&b.sha256));
    price_all(&sorted, |r| book.checked_cost(r))
}

fn price_all<'a, E>(
    usage: &[&'a LoadedInput],
    price: impl Fn(&Record) -> std::result::Result<crate::pricing::CostResult, E>,
) -> std::result::Result<(Vec<Priced<'a>>, UnpricedMap), E> {
    let total_records = usage.iter().map(|i| i.records.len()).sum();
    let mut ordered: Vec<(i64, &str, usize, &'a Record)> = Vec::with_capacity(total_records);
    for inp in usage {
        for r in &inp.records {
            ordered.push((r.ts, inp.sha256.as_str(), r.line, r));
        }
    }
    ordered.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
    let mut unpriced: UnpricedMap = BTreeMap::new();
    let mut priced = Vec::with_capacity(ordered.len());
    for (i, (_, _, _, r)) in ordered.into_iter().enumerate() {
        let res = price(r)?;
        if res.cost.is_none() {
            let key = (r.provider.to_string(), r.model.to_string(), r.service_tier.to_string());
            let e = unpriced
                .entry(key)
                .or_insert_with(|| (res.reason.clone().unwrap_or_else(|| "unpriced".to_string()), 0));
            e.1 += 1;
        }
        priced.push(Priced {
            record: r,
            cost: res.cost,
            order: i,
        });
    }
    Ok((priced, unpriced))
}

fn window(priced: &[Priced], cfg: &Config) -> (Value, Option<u64>) {
    let cfg_days = cfg.window_days.filter(|d| *d > 0);
    if priced.is_empty() {
        return (
            json!({"start": null, "end": null, "days": cfg_days, "projection_valid": cfg_days.is_some()}),
            cfg_days,
        );
    }
    let start = priced.iter().map(|p| p.record.ts).min().unwrap_or(0);
    let end = priced.iter().map(|p| p.record.ts).max().unwrap_or(0);
    let span = end.saturating_sub(start);
    let days = if cfg_days.is_some() {
        cfg_days
    } else if span >= 23 * 3600 * MICROS_PER_SEC {
        let d = span.unsigned_abs().div_ceil(MICROS_PER_DAY as u64);
        Some(d.max(1))
    } else {
        None
    };
    (
        json!({"start": format_iso_secs(start), "end": format_iso_secs(end), "days": days, "projection_valid": days.is_some()}),
        days,
    )
}

/// UTC date difference (whole days) between newest usage record and snapshot fetched date.
pub fn price_staleness_days(usage: &[&LoadedInput], book: &PriceBook) -> Option<i64> {
    let fetched = parse_iso(book.meta().get("fetched")?)?;
    let newest = usage.iter().flat_map(|i| i.records.iter()).map(|r| r.ts).max()?;
    Some(newest.div_euclid(MICROS_PER_DAY) - fetched.div_euclid(MICROS_PER_DAY))
}

/// Deterministic freshness note (SPEC 5.1): newest usage UTC date minus snapshot fetched date.
fn price_staleness(usage: &[&LoadedInput], book: &PriceBook) -> Option<String> {
    let days = price_staleness_days(usage, book)?;
    if days > 45 {
        Some(format!("prices were fetched {days} days before the newest usage"))
    } else {
        None
    }
}

fn breakdown(priced: &[Priced], key: impl Fn(&Record) -> Vec<String>, total: Decimal) -> Value {
    let mut order: Vec<Vec<String>> = Vec::new();
    let mut acc: HashMap<Vec<String>, (Decimal, u64)> = HashMap::new();
    for p in priced {
        let Some(c) = p.cost else { continue };
        let k = key(p.record);
        if !acc.contains_key(&k) {
            order.push(k.clone());
        }
        let e = acc.entry(k).or_insert((Decimal::ZERO, 0));
        e.0 += c;
        e.1 += p.record.request_count;
    }
    let mut rows: Vec<(Vec<String>, Decimal, u64)> = order
        .into_iter()
        .map(|k| {
            let (c, n) = acc[&k];
            (k, c, n)
        })
        .collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Value::Array(
        rows.into_iter()
            .map(|(k, c, n)| json!({"key": k, "effective_cost": dval(c), "requests": n, "share_pct": oval(pct(c, total))}))
            .collect(),
    )
}

fn annotate_features(summary: &mut Value, priced: &[Priced], items: &[Item], features: &Attribution) {
    let mut costs: BTreeMap<&str, (Decimal, bool)> = BTreeMap::new();
    for p in priced {
        if let Some(c) = p.cost {
            let e = costs
                .entry(p.record.feature_tag.as_deref().unwrap_or("(untagged)"))
                .or_default();
            e.0 += c;
            e.1 |= !p.record.aggregate;
        }
    }
    // Reconcile the visible six-decimal amounts to the rounded ledger. Assign
    // individual microdollars to the largest residuals, breaking ties in tag order.
    let mut rounded = BTreeMap::new();
    let mut residuals = Vec::new();
    let mut difference: Decimal = items.iter().map(|i| i.measured_part).sum::<Decimal>().round_dp(6);
    for (tag, f) in features {
        if f.measured.is_zero() {
            continue;
        }
        let amount = f.measured.round_dp(6);
        rounded.insert(tag.as_str(), amount);
        difference -= amount;
        residuals.push((f.measured - amount, tag.as_str()));
    }
    if !difference.is_zero() {
        let step = if difference.is_sign_negative() {
            Decimal::new(-1, 6)
        } else {
            Decimal::new(1, 6)
        };
        residuals.sort_by_key(|(res, _)| if step.is_sign_negative() { *res } else { -*res });
        for (_, tag) in residuals {
            if difference.is_zero() {
                break;
            }
            if let Some(value) = rounded.get_mut(tag) {
                *value += step;
                difference -= step;
            }
        }
    }
    for row in summary["by_feature"].as_array_mut().into_iter().flatten() {
        let tag = row["key"].get(0).and_then(Value::as_str).unwrap_or_default();
        let (total, requests) = costs.get(tag).copied().unwrap_or_default();
        let feature = features.get(tag);
        let measured = requests.then(|| feature.map(|f| f.measured).unwrap_or_default());
        row["measured_waste"] = oval(measured.map(|v| rounded.get(tag).copied().unwrap_or(v)));
        row["measured_waste_pct"] = oval(measured.and_then(|m| pct(m, total)));
        let largest = feature.and_then(|f| {
            f.estimates
                .iter()
                .filter(|(id, _)| items.iter().any(|i| i.id == **id && i.label != Evidence::NotAvailable))
                .max_by_key(|(_, (cost, _))| *cost)
        });
        row["largest_estimated"] = largest.map_or(Value::Null, |(id, (cost, low))| {
            json!({
                "id":id, "cost":dval(*cost), "low":oval(*low), "high":oval(low.map(|_|*cost))
            })
        });
    }
}

struct Summary {
    value: Value,
    total: Decimal,
    run_rate: Option<Decimal>,
}

fn checked_count(mut counts: impl Iterator<Item = u64>) -> Result<u64> {
    counts
        .try_fold(0u64, u64::checked_add)
        .ok_or_else(|| Error::input("token or request total overflow"))
}

fn summary(
    priced: &[Priced],
    unpriced: &BTreeMap<(String, String, String), (String, u64)>,
    book: &PriceBook,
    days: Option<u64>,
) -> Result<Summary> {
    let recs: Vec<&Record> = priced.iter().map(|p| p.record).collect();
    let total = checked_sum(priced.iter().filter_map(|p| p.cost))?;
    // Snapshot rates are nonnegative. Bound subset sums and every per-million projection.
    total.checked_mul(million()).ok_or_else(overflow)?;
    let requests = checked_count(recs.iter().map(|r| r.request_count))?;
    let paid = || priced.iter().filter(|p| p.cost.is_some()).map(|p| p.record);
    let priced_requests = checked_count(paid().map(|r| r.request_count))?;
    let uncached = checked_count(recs.iter().map(|r| r.uncached_input_tokens))?;
    let cache_read = checked_count(recs.iter().map(|r| r.cache_read_tokens))?;
    let cache_write = checked_count(recs.iter().map(|r| r.cache_write_total()))?;
    let output = checked_count(recs.iter().map(|r| r.output_tokens))?;
    let reasoning = checked_count(recs.iter().map(|r| r.reasoning_tokens))?;
    let priced_tokens = checked_count(paid().flat_map(|r| [r.input_tokens_total(), r.output_tokens]))?;
    let all_input = checked_count([uncached, cache_read, cache_write].into_iter())?;

    let reported: Vec<&Priced> = priced
        .iter()
        .filter(|p| p.record.provider_reported_cost.is_some() && p.cost.is_some())
        .collect();
    let provider_reported = if reported.is_empty() {
        Value::Null
    } else {
        let rep = checked_sum(reported.iter().filter_map(|p| p.record.provider_reported_cost))?;
        let comp: Decimal = reported.iter().filter_map(|p| p.cost).sum();
        json!({"records": reported.len(), "reported_cost": dval(rep), "computed_cost": dval(comp), "gap_pct": oval(pct(comp.checked_sub(rep).ok_or_else(overflow)?, rep))})
    };

    let mut by_day: BTreeMap<String, Decimal> = BTreeMap::new();
    for p in priced {
        if let Some(c) = p.cost {
            *by_day.entry(format_day(p.record.ts)).or_insert(Decimal::ZERO) += c;
        }
    }

    let unpriced_note = if unpriced.is_empty() {
        ""
    } else {
        " Unpriced records excluded."
    };
    let effective = if priced.iter().any(|p| p.cost.is_some()) {
        cell(
            Evidence::Measured,
            dval(total),
            &format!("Usage from your logs priced at the snapshot rates.{unpriced_note}"),
        )
    } else {
        cell(
            Evidence::NotAvailable,
            Value::Null,
            "No priced records. Supply request data and matching rates.",
        )
    };
    let run_rate = days
        .filter(|_| priced.iter().any(|p| p.cost.is_some()))
        .map(|d| total * thirty() / Decimal::from(d));
    let monthly = match (run_rate, days) {
        (None, Some(_)) => cell(
            Evidence::NotAvailable,
            Value::Null,
            "No priced records. Supply request data and matching rates.",
        ),
        (Some(v), Some(d)) => cell(
            Evidence::Estimated,
            dval(v),
            &format!("Window of {d} day(s) scaled to 30 days."),
        ),
        _ => cell(
            Evidence::NotAvailable,
            Value::Null,
            "Window is shorter than 23 hours; set analysis.window_days.",
        ),
    };
    let per_1k = if priced_requests > 0 {
        cell(
            Evidence::Measured,
            dval(total * Decimal::from(1000) / Decimal::from(priced_requests)),
            "",
        )
    } else {
        cell(Evidence::NotAvailable, Value::Null, "No priced requests.")
    };
    let per_1m = if priced_tokens > 0 {
        cell(
            Evidence::Measured,
            dval(total * million() / Decimal::from(priced_tokens)),
            "",
        )
    } else {
        cell(Evidence::NotAvailable, Value::Null, "No priced tokens.")
    };
    let hit = if all_input > 0 {
        cell(
            Evidence::Measured,
            oval(pct(Decimal::from(cache_read), Decimal::from(all_input))),
            "",
        )
    } else {
        cell(Evidence::NotAvailable, Value::Null, "No input tokens.")
    };
    let reasoning_cost_scaled = checked_sum(
        priced
            .iter()
            .filter(|p| p.cost.is_some() && p.record.reasoning_tokens > 0)
            .filter_map(|p| {
                let rt = p.record.reasoning_tokens.min(p.record.output_tokens);
                if rt == 0 {
                    return None;
                }
                let (rates, mult) = book.rates_for(p.record)?;
                let out_rate = rates.output?;
                Some(Decimal::from(rt) * out_rate * mult)
            }),
    )?;
    let reasoning_share = if !priced.iter().any(|p| p.cost.is_some() && p.record.reasoning_tokens > 0) {
        cell(
            Evidence::NotAvailable,
            Value::Null,
            "No priced record reports positive reasoning tokens. Zero and an omitted count cannot be distinguished.",
        )
    } else if !total.is_zero() {
        cell(
            Evidence::Estimated,
            dval(pct(reasoning_cost_scaled, total * million()).ok_or_else(overflow)?),
            "Reasoning tokens are billed as output tokens with no separate rate; attributed at each model's output rate.",
        )
    } else {
        cell(Evidence::NotAvailable, Value::Null, "Total priced cost is zero.")
    };

    let mut unpriced_rows: Vec<(String, String, String, String, u64)> = unpriced
        .iter()
        .map(|((p, m, t), (reason, n))| (p.clone(), m.clone(), t.clone(), reason.clone(), *n))
        .collect();
    unpriced_rows.sort_by(|a, b| b.4.cmp(&a.4).then_with(|| (&a.0, &a.1, &a.2).cmp(&(&b.0, &b.1, &b.2))));
    let unpriced_records: u64 = unpriced_rows.iter().map(|r| r.4).sum();
    let unpriced_json: Vec<Value> = unpriced_rows
        .iter()
        .map(|(p, m, t, reason, n)| json!({"provider": p, "model": m, "service_tier": t, "reason": reason, "records": n}))
        .collect();

    let value = json!({
        "records": recs.len(),
        "requests": requests,
        "effective_cost": Value::Object(effective),
        "monthly_run_rate": Value::Object(monthly),
        "cost_per_1k_requests": Value::Object(per_1k),
        "effective_cost_per_1m_tokens": Value::Object(per_1m),
        "cache_hit_ratio_pct": Value::Object(hit),
        "reasoning_cost_share_pct": Value::Object(reasoning_share),
        "tokens": {"uncached_input": uncached, "cache_read": cache_read, "cache_write": cache_write, "output": output, "reasoning": reasoning},
        "by_model": breakdown(priced, |r| vec![r.provider.to_string(), r.model.to_string(), r.service_tier.to_string()], total),
        "by_feature": breakdown(priced, |r| vec![r.feature_tag.as_deref().unwrap_or("(untagged)").to_string()], total),
        "by_day": by_day.iter().map(|(d, c)| json!({"date": d, "effective_cost": dval(*c)})).collect::<Vec<_>>(),
        "unpriced": unpriced_json,
        "unpriced_records": unpriced_records,
        "provider_reported": provider_reported,
    });
    Ok(Summary { value, total, run_rate })
}

/// Counts are per case, while the cost of any shared trace is counted only once.
pub(crate) struct TraceJoin {
    pub matched: usize,
    pub passed: usize,
    pub unpriced: usize,
    pub cost: Decimal,
}

impl TraceJoin {
    pub fn complete(&self, cases: usize) -> bool {
        cases != 0 && self.matched == cases && self.unpriced == 0
    }

    pub fn coverage(&self, cases: usize) -> String {
        format!(
            "{}/{} cases matched usage by trace_id, {} joined record(s) unpriced.",
            self.matched, cases, self.unpriced
        )
    }
}

pub(crate) fn trace_join(priced: &[Priced], cases: &[&crate::model::EvalCase]) -> Result<TraceJoin> {
    let traced: HashSet<&str> = cases.iter().filter_map(|c| c.trace_id.as_deref()).collect();
    let mut seen = HashSet::new();
    let mut join = TraceJoin {
        matched: 0,
        passed: 0,
        unpriced: 0,
        cost: Decimal::ZERO,
    };
    for p in priced {
        if let Some(t) = p.record.trace_id.as_deref().filter(|t| traced.contains(t)) {
            seen.insert(t);
            if let Some(cost) = p.cost {
                join.cost = join.cost.checked_add(cost).ok_or_else(overflow)?;
            } else {
                join.unpriced += 1;
            }
        }
    }
    for case in cases {
        if case.trace_id.as_deref().is_some_and(|t| seen.contains(t)) {
            join.matched += 1;
            join.passed += usize::from(case.passed);
        }
    }
    Ok(join)
}

fn outcomes(priced: &[Priced], evals: &[&LoadedEvals], total: Decimal) -> Result<Map<String, Value>> {
    let cases: Vec<&crate::model::EvalCase> = evals.iter().flat_map(|e| e.cases.iter()).collect();
    if cases.is_empty() {
        return Ok(cell(
            Evidence::NotAvailable,
            Value::Null,
            "Pass --evals (promptfoo JSON or JSONL {case_id, pass, trace_id}).",
        ));
    }
    let join = cases
        .iter()
        .any(|c| c.trace_id.is_some())
        .then(|| trace_join(priced, &cases))
        .transpose()?;
    let missing_join = join.as_ref().is_some_and(|j| j.matched == 0);
    if !missing_join && !priced.iter().any(|p| p.cost.is_some()) {
        return Ok(cell(
            Evidence::NotAvailable,
            Value::Null,
            "No priced records. Supply request data and matching rates.",
        ));
    }
    let passed = cases.iter().filter(|c| c.passed).count();
    let mut denominator = passed;
    let (mut label, mut notes, method, cost);
    if let Some(join) = join {
        cost = join.cost;
        denominator = join.passed;
        notes = Vec::new();
        label = if join.matched == 0 {
            notes.push("No eval trace matched a usage record. Check trace_id on both inputs.".to_string());
            Evidence::NotAvailable
        } else if join.complete(cases.len()) {
            Evidence::Measured
        } else {
            notes.push(join.coverage(cases.len()));
            Evidence::Estimated
        };
        method = "trace_join";
    } else if cases.iter().all(|c| c.cost.is_some()) {
        cost = checked_sum(cases.iter().filter_map(|c| c.cost))?;
        label = Evidence::Measured;
        notes = vec!["Cost as reported by the eval tool.".to_string()];
        method = "eval_reported";
    } else {
        cost = total;
        label = Evidence::Estimated;
        notes = vec!["Assumes every usage record belongs to this eval run.".to_string()];
        method = "whole_run";
    }
    let value = if denominator > 0 {
        Some(cost / Decimal::from(denominator))
    } else {
        None
    };
    if denominator == 0 && !missing_join {
        notes.push("No passing cases in the cost population. Cost per success is undefined.".to_string());
        label = Evidence::NotAvailable;
    }
    let mut m = cell(label, oval(value), &notes.join(" "));
    m.insert("method".to_string(), json!(method));
    m.insert(
        "eval_cost".to_string(),
        if missing_join { Value::Null } else { dval(cost) },
    );
    m.insert("cases".to_string(), json!(cases.len()));
    m.insert("passed".to_string(), json!(passed));
    m.insert(
        "pass_rate_pct".to_string(),
        oval(pct(Decimal::from(passed), Decimal::from(cases.len()))),
    );
    Ok(m)
}

fn items_json(items: &[Item], days: Option<u64>) -> Value {
    let mut sorted: Vec<&Item> = items.iter().collect();
    sorted.sort_by(|a, b| {
        (a.label == Evidence::NotAvailable)
            .cmp(&(b.label == Evidence::NotAvailable))
            .then_with(|| b.rank_value().cmp(&a.rank_value()))
            .then_with(|| a.id.cmp(b.id))
    });
    Value::Array(
        sorted
            .into_iter()
            .map(|it| {
                let monthly = match days {
                    Some(d) if it.label != Evidence::NotAvailable => {
                        let scale = |x: Decimal| x.checked_mul(thirty())?.checked_div(Decimal::from(d));
                        json!({"value": oval(scale(it.cost)), "low": oval(it.low.and_then(scale)), "high": oval(it.high.and_then(scale))})
                    }
                    _ => Value::Null,
                };
                let mut m = Map::new();
                m.insert("id".into(), json!(it.id));
                m.insert("title".into(), json!(it.title));
                m.insert("label".into(), json!(it.label.as_str()));
                m.insert("cost".into(), dval(it.cost));
                m.insert("low".into(), oval(it.low));
                m.insert("high".into(), oval(it.high));
                m.insert("measured_part".into(), dval(it.measured_part));
                m.insert("calls".into(), json!(it.count));
                m.insert("monthly".into(), monthly);
                m.insert("assumption".into(), json!(it.assumption));
                m.insert("fix".into(), json!(it.fix));
                m.insert("note".into(), json!(it.note));
                for (k, v) in &it.extra {
                    m.insert((*k).to_string(), v.clone());
                }
                Value::Object(m)
            })
            .collect(),
    )
}

fn reconcile(priced: &[Priced], billing: &[&LoadedInput], book: &PriceBook) -> Result<Map<String, Value>> {
    if billing.is_empty() {
        return Ok(cell(
            Evidence::NotAvailable,
            Value::Null,
            "Pass --billing (provider cost export) to reconcile against your bill.",
        ));
    }
    let mut usage_days: BTreeMap<String, Decimal> = BTreeMap::new();
    for p in priced {
        if let (Some(c), false) = (p.cost, p.record.aggregate) {
            *usage_days.entry(format_day(p.record.ts)).or_insert(Decimal::ZERO) += c;
        }
    }
    let mut billed_days: BTreeMap<String, Decimal> = BTreeMap::new();
    for inp in billing {
        for r in &inp.records {
            let amount = match r.provider_reported_cost {
                Some(a) => Some(a),
                None => book.checked_cost(r)?.cost,
            };
            if let Some(a) = amount {
                let day = billed_days.entry(format_day(r.ts)).or_default();
                *day = day.checked_add(a).ok_or_else(overflow)?;
            }
        }
    }
    let overlap: Vec<String> = usage_days
        .keys()
        .filter(|d| billed_days.contains_key(*d))
        .cloned()
        .collect();
    if overlap.is_empty() {
        return Ok(cell(
            Evidence::NotAvailable,
            Value::Null,
            "Billing export and usage logs share no days.",
        ));
    }
    let used: Decimal = overlap.iter().map(|d| usage_days[d]).sum();
    let billed = checked_sum(overlap.iter().filter_map(|d| billed_days.get(d).copied()))?;
    let mut m = match pct(used.checked_sub(billed).ok_or_else(overflow)?, billed) {
        Some(gap) => cell(
            Evidence::Measured,
            dval(gap),
            "Request-level cost minus billed cost, as % of billed.",
        ),
        None if billed.is_zero() => cell(
            Evidence::NotAvailable,
            Value::Null,
            "A nonzero billed cost is required to calculate a percentage gap.",
        ),
        None => cell(
            Evidence::NotAvailable,
            Value::Null,
            "Billing percentage exceeds the supported decimal range.",
        ),
    };
    m.insert("days".into(), json!(overlap));
    m.insert("request_level_cost".into(), dval(used));
    m.insert("billed_cost".into(), dval(billed));
    Ok(m)
}

fn finance(cfg: &Config, run_rate: Option<Decimal>) -> Result<Value> {
    let pct_of_revenue = match (cfg.monthly_revenue_usd, run_rate) {
        (Some(rev), Some(rr)) if !rev.is_zero() => cell(
            Evidence::Estimated,
            dval(pct(rr, rev).ok_or_else(overflow)?),
            "Monthly run rate divided by declared monthly revenue.",
        ),
        _ => cell(
            Evidence::NotAvailable,
            Value::Null,
            "Set finance.monthly_revenue_usd and use a window of at least 23 hours.",
        ),
    };
    Ok(json!({
        "inputs": {
            "monthly_revenue_usd": oval(cfg.monthly_revenue_usd),
            "monthly_successes": cfg.monthly_successes,
            "monthly_requests": cfg.monthly_requests,
        },
        "ai_cogs_pct_of_revenue": Value::Object(pct_of_revenue),
    }))
}

fn headline(report: &Value) -> Value {
    if let Some(comp) = report.get("comparison") {
        return json!({
            "cost_per_success": comp["cost_per_success"],
            "delta_monthly_cogs": comp["delta_monthly_cogs"],
            "gross_margin_pts": comp["gross_margin_pts"],
        });
    }
    let o = &report["outcomes"];
    json!({
        "cost_per_success": {
            "label": o["label"],
            "base": null,
            "head": o["value"],
            "delta_pct": null,
            "note": o.get("note").cloned().unwrap_or_else(|| json!("")),
        },
        "delta_monthly_cogs": Value::Object(cell(
            Evidence::NotAvailable,
            Value::Null,
            "Pass --baseline <base report.json> to compare with the base branch.",
        )),
        "gross_margin_pts": Value::Object(cell(
            Evidence::NotAvailable,
            Value::Null,
            "Needs --baseline and finance.monthly_revenue_usd.",
        )),
    })
}

/// SHA-256 of the canonical JSON of the report without its `integrity` block.
pub fn report_hash(report: &Value) -> String {
    let mut body = report.as_object().cloned().unwrap_or_default();
    body.remove("integrity");
    sha256_text(&canonical(&Value::Object(body)))
}

pub fn build_with_history(
    usage: &[LoadedInput],
    evals: &[LoadedEvals],
    billing: &[LoadedInput],
    book: &PriceBook,
    cfg: &Config,
    baseline: Option<&Value>,
    history: &[Value],
) -> Result<Value> {
    let mut report = build(usage, evals, billing, book, cfg, baseline)?;
    crate::trend::unique_files(history)?;
    crate::trend::attach(&mut report, history)?;
    Ok(report)
}

pub fn build(
    usage: &[LoadedInput],
    evals: &[LoadedEvals],
    billing: &[LoadedInput],
    book: &PriceBook,
    cfg: &Config,
    baseline: Option<&Value>,
) -> Result<Value> {
    let mut shas: Vec<&str> = usage.iter().chain(billing.iter()).map(|i| i.sha256.as_str()).collect();
    shas.extend(evals.iter().map(|e| e.sha256.as_str()));
    if shas.iter().collect::<HashSet<_>>().len() != shas.len() {
        return Err(Error::input("the same file was passed more than once"));
    }
    let mut usage: Vec<&LoadedInput> = usage.iter().collect();
    usage.sort_by(|a, b| a.sha256.cmp(&b.sha256));
    let mut evals: Vec<&LoadedEvals> = evals.iter().collect();
    evals.sort_by(|a, b| a.sha256.cmp(&b.sha256));
    let mut billing: Vec<&LoadedInput> = billing.iter().collect();
    billing.sort_by(|a, b| a.sha256.cmp(&b.sha256));

    let (priced, unpriced) = price_all(&usage, |r| book.checked_cost(r))?;
    let (window_json, days) = window(&priced, cfg);
    let mut s = summary(&priced, &unpriced, book, days)?;
    let mut features = Attribution::new();
    let items = attributed_ledger(&priced, book, cfg, &mut features);
    annotate_features(&mut s.value, &priced, &items, &features);
    let measured: Decimal = items.iter().map(|i| i.measured_part).sum();

    let mut meta = Map::new();
    for (k, v) in book.meta() {
        meta.insert(k.clone(), json!(v));
    }
    let mut report = json!({
        "schema": REPORT_SCHEMA,
        "tool": {"name": "cogsbeacon", "version": VERSION},
        "provenance": {
            "usage": usage.iter().map(|i| json!({"name": i.name, "sha256": i.sha256, "adapter": i.adapter,
                "request_level": i.request_level, "records": i.records.len()})).collect::<Vec<_>>(),
            "evals": evals.iter().map(|e| json!({"name": e.name, "sha256": e.sha256, "reader": e.reader,
                "cases": e.cases.len()})).collect::<Vec<_>>(),
            "billing": billing.iter().map(|i| json!({"name": i.name, "sha256": i.sha256, "adapter": i.adapter,
                "records": i.records.len()})).collect::<Vec<_>>(),
            "pricing": Value::Object(meta),
            "config_sha256": cfg.sha256(),
            "baseline": null,
        },
        "window": window_json,
        "summary": s.value,
        "outcomes": Value::Object(outcomes(&priced, &evals, s.total)?),
        "waste": {
            "measured_total": dval(measured),
            "measured_pct_of_cost": oval(pct(measured, s.total)),
            "items": items_json(&items, days),
        },
        "finance": finance(cfg, s.run_rate)?,
        "reconciliation": Value::Object(reconcile(&priced, &billing, book)?),
    });
    let skipped: usize = usage.iter().chain(billing.iter()).map(|i| i.skipped_lines).sum();
    if skipped > 0 {
        report["summary"]["skipped_lines"] = json!(skipped);
    }
    if let Some(note) = price_staleness(&usage, book) {
        report["summary"]["price_staleness"] = json!(note);
    }
    if let Some(base) = baseline {
        crate::verify::check_report(base)?;
        let hash = base
            .get("integrity")
            .and_then(|i| i.get("report_sha256"))
            .cloned()
            .unwrap_or(Value::Null);
        report["provenance"]["baseline"] = json!({"report_sha256": hash});
        let comp = compare(base, &report, cfg);
        report["comparison"] = comp;
    }
    let head = headline(&report);
    report["headline"] = head;
    let gates = evaluate(&report, cfg);
    report["gates"] = gates;
    let h = report_hash(&report);
    report["integrity"] = json!({"report_sha256": h});
    Ok(report)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelMapping {
    pub from_provider: Option<String>,
    pub from_model: String,
    pub to_provider: Option<String>,
    pub to_model: String,
}

fn split_model_spec(raw: &str) -> Result<(Option<String>, String)> {
    let trimmed = raw.trim().to_lowercase();
    if trimmed.is_empty() {
        return Err(Error::input("empty model name in --map"));
    }
    if let Some((prov, model)) = trimmed.split_once('/') {
        let p = prov.trim();
        let m = model.trim();
        if p.is_empty() || m.is_empty() {
            return Err(Error::input(format!("invalid provider/model in --map: '{raw}'")));
        }
        Ok((Some(p.to_string()), m.to_string()))
    } else {
        Ok((None, trimmed))
    }
}

/// Parse `FROM=TO` where each side is `model` or `provider/model` (SPEC-CHANGE Y2).
pub fn parse_model_mapping(spec: &str) -> Result<ModelMapping> {
    let Some((from, to)) = spec.split_once('=') else {
        return Err(Error::input(format!(
            "invalid --map '{spec}': expected FROM=TO (e.g. gpt-4o=gpt-4o-mini)"
        )));
    };
    let (from_provider, from_model) = split_model_spec(from)?;
    let (to_provider, to_model) = split_model_spec(to)?;
    Ok(ModelMapping {
        from_provider,
        from_model,
        to_provider,
        to_model,
    })
}

#[derive(Clone, Debug)]
enum Condition {
    Feature(String),
    InputAtMost(u64),
}

/// A validated static route. Resolve targets against the same book used for simulation.
#[derive(Clone, Debug)]
pub struct Route {
    condition: Condition,
    provider: String,
    model: String,
}

impl Route {
    fn matches(&self, r: &Record) -> bool {
        match &self.condition {
            Condition::Feature(tag) if tag == "(untagged)" => r.feature_tag.is_none(),
            Condition::Feature(tag) => r.feature_tag.as_deref() == Some(tag.as_str()),
            Condition::InputAtMost(max) => r.input_tokens_total() <= *max,
        }
    }

    fn label(&self) -> String {
        match &self.condition {
            Condition::Feature(tag) => format!("feature:{tag}"),
            Condition::InputAtMost(n) => format!("input_tokens<={n}"),
        }
    }
}

pub fn parse_route(spec: &str, book: &PriceBook) -> Result<Route> {
    let (condition, target) = spec
        .rsplit_once('=')
        .ok_or_else(|| Error::input("--route expects CONDITION=TARGET"))?;
    let condition = if let Some(tag) = condition.strip_prefix("feature:").filter(|s| !s.trim().is_empty()) {
        Condition::Feature(tag.to_owned())
    } else if let Some(size) = condition.strip_prefix("input_tokens<=") {
        Condition::InputAtMost(
            size.parse()
                .map_err(|_| Error::input("--route needs an unsigned input token limit"))?,
        )
    } else {
        return Err(Error::input("--route needs feature:TAG or input_tokens<=N"));
    };
    let (provider, model) =
        split_model_spec(target).map_err(|_| Error::input("--route needs a model or provider/model"))?;
    let entries = book.entries_for(&model);
    let mut providers: std::collections::BTreeSet<_> = entries.iter().map(|e| e.provider.clone()).collect();
    if providers.is_empty() {
        let (hit, _, reason) = book.lookup(provider.as_deref().unwrap_or_default(), &model, "default");
        if let Some(entry) = hit {
            providers.insert(entry.provider.clone());
        } else if reason.is_some_and(|s| s.contains("several providers")) {
            return Err(Error::input("ambiguous --route target, use provider/model"));
        }
    }
    let provider = match provider {
        Some(p) if providers.contains(&p) => p,
        None if providers.len() > 1 => return Err(Error::input("ambiguous --route target, use provider/model")),
        None => providers
            .pop_first()
            .ok_or_else(|| Error::input("unknown --route target"))?,
        _ => return Err(Error::input("unknown --route provider/model")),
    };
    Ok(Route {
        condition,
        provider,
        model,
    })
}

struct RouteResult<'a> {
    rule: &'a Route,
    matched: u64,
    changed: u64,
}

impl RouteResult<'_> {
    fn as_json(&self, requests: u64) -> Value {
        let share = |n: u64| oval(pct(Decimal::from(n), Decimal::from(requests)));
        json!({
            "condition":self.rule.label(),"target":format!("{}/{}",self.rule.provider,self.rule.model),
            "matched_requests":self.matched,"matched_share_pct":share(self.matched),
            "changed_requests":self.changed,"changed_share_pct":share(self.changed)
        })
    }
}

/// Clone usage inputs with matching models remapped; preserves all token counts, timestamps, and hashes.
pub fn remap_usage(usage: &[LoadedInput], mappings: &[ModelMapping]) -> (Vec<LoadedInput>, usize) {
    apply_policy(usage, mappings, &mut [])
}

fn apply_policy(
    usage: &[LoadedInput],
    mappings: &[ModelMapping],
    routes: &mut [RouteResult],
) -> (Vec<LoadedInput>, usize) {
    let mut remapped_count = 0usize;
    let mut out = Vec::with_capacity(usage.len());
    for inp in usage {
        let mut records = Vec::with_capacity(inp.records.len());
        for r in &inp.records {
            let mut rec = r.clone();
            if !routes.is_empty() && r.aggregate {
                records.push(rec);
                continue;
            }
            if let Some(hit) = routes.iter_mut().find(|s| s.rule.matches(r)) {
                hit.matched += r.request_count;
                if !r.model.eq_ignore_ascii_case(&hit.rule.model)
                    || (!r.provider.is_empty() && !r.provider.eq_ignore_ascii_case(&hit.rule.provider))
                {
                    hit.changed += r.request_count;
                }
                rec.provider = std::sync::Arc::from(hit.rule.provider.as_str());
                rec.model = std::sync::Arc::from(hit.rule.model.as_str());
                remapped_count += 1;
                records.push(rec);
                continue;
            }
            let rec_prov = rec.provider.trim().to_lowercase();
            let rec_model = rec.model.trim().to_lowercase();
            let rec_tail = rec_model.rsplit('/').next().unwrap_or(rec_model.as_str());
            for m in mappings {
                let prov_ok = m.from_provider.as_deref().is_none_or(|p| p == rec_prov);
                let model_ok = rec_model == m.from_model || rec_tail == m.from_model;
                if prov_ok && model_ok {
                    // An omitted provider must be resolved against the target model, never inherited.
                    rec.provider = std::sync::Arc::from(m.to_provider.as_deref().unwrap_or_default());
                    rec.model = std::sync::Arc::from(m.to_model.as_str());
                    remapped_count += 1;
                    break;
                }
            }
            records.push(rec);
        }
        out.push(LoadedInput {
            name: inp.name.clone(),
            sha256: inp.sha256.clone(),
            adapter: inp.adapter.clone(),
            request_level: inp.request_level,
            skipped_lines: inp.skipped_lines,
            records,
        });
    }
    (out, remapped_count)
}

/// Only paired prices contribute to a simulated saving. The input and its clone have identical order.
#[derive(Default)]
struct ComparisonCosts {
    base: Decimal,
    projected: Decimal,
    excluded: usize,
    different_coverage: bool,
    reasons: BTreeMap<String, (usize, Option<Decimal>)>,
}

impl ComparisonCosts {
    fn record(&mut self, before: &Record, after: &Record, book: &PriceBook) -> Result<()> {
        let left = book.checked_cost(before)?;
        let right = book.checked_cost(after)?;
        let reason = match (left.cost, right.cost) {
            (Some(a), Some(b)) => {
                self.base = self.base.checked_add(a).ok_or_else(overflow)?;
                self.projected = self.projected.checked_add(b).ok_or_else(overflow)?;
                return Ok(());
            }
            (None, None) => "unpriced on both sides".to_string(),
            (None, Some(_)) => format!("baseline unpriced: {}", left.reason.as_deref().unwrap_or("no rate")),
            (Some(_), None) => format!("target unpriced: {}", right.reason.as_deref().unwrap_or("no rate")),
        };
        self.excluded += 1;
        self.different_coverage |= left.cost.is_some() != right.cost.is_some();
        let e = self.reasons.entry(reason).or_default();
        e.0 += 1;
        if let Some(a) = left.cost {
            e.1 = Some(e.1.unwrap_or_default().checked_add(a).ok_or_else(overflow)?);
        }
        Ok(())
    }

    fn exclude_aggregate(&mut self, r: &Record, book: &PriceBook) -> Result<()> {
        let price = book.checked_cost(r)?.cost;
        self.different_coverage |= price.is_some();
        self.excluded += 1;
        let e = self.reasons.entry("aggregate usage".to_string()).or_default();
        e.0 += 1;
        if let Some(v) = price {
            e.1 = Some(e.1.unwrap_or_default().checked_add(v).ok_or_else(overflow)?);
        }
        Ok(())
    }
    fn exclusions(&self) -> Vec<Value> {
        self.reasons
            .iter()
            .map(|(reason, (records, cost))| json!({"reason":reason,"records":records,"baseline_cost":oval(*cost)}))
            .collect()
    }
}

/// Build an offline, deterministic what-if repricing comparison (SPEC-CHANGE Y2).
pub fn build_what_if(
    usage: &[LoadedInput],
    evals: &[LoadedEvals],
    billing: &[LoadedInput],
    book: &PriceBook,
    cfg: &Config,
    mappings: &[ModelMapping],
) -> Result<Value> {
    build_what_if_routes(usage, evals, billing, book, cfg, mappings, &[])
}

/// Evaluate request-level routes in order, with ordinary maps as the fallback.
pub fn build_what_if_routes(
    usage: &[LoadedInput],
    evals: &[LoadedEvals],
    billing: &[LoadedInput],
    book: &PriceBook,
    cfg: &Config,
    mappings: &[ModelMapping],
    routes: &[Route],
) -> Result<Value> {
    if mappings.is_empty() && routes.is_empty() {
        return Err(Error::input("what-if requires at least one --map or --route"));
    }
    let base = build(usage, evals, billing, book, cfg, None)?;
    let mut results = routes
        .iter()
        .map(|rule| RouteResult {
            rule,
            matched: 0,
            changed: 0,
        })
        .collect::<Vec<_>>();
    let (mut remapped, remapped_records) = apply_policy(usage, mappings, &mut results);
    let mut costs = ComparisonCosts::default();
    let mut aggregates = 0;
    let mut requests = 0u64;
    for (input, projected) in usage.iter().zip(&mut remapped) {
        for (before, after) in input.records.iter().zip(&mut projected.records) {
            if !routes.is_empty() && before.aggregate {
                aggregates += 1;
                costs.exclude_aggregate(before, book)?;
                continue;
            }
            requests = requests.checked_add(before.request_count).ok_or_else(overflow)?;
            if after.provider.is_empty() {
                if let Some(target) = book.lookup("", &after.model, &after.service_tier).0 {
                    after.provider = std::sync::Arc::from(target.provider.as_str());
                }
            }
            costs.record(before, after, book)?;
        }
    }
    let head = build(&remapped, evals, billing, book, cfg, Some(&base))?;
    let base_cost = costs.base;
    let proj_cost = costs.projected;
    let delta_cost = proj_cost.checked_sub(base_cost).ok_or_else(overflow)?;
    let delta_pct = pct(delta_cost, base_cost);
    let finance = |key: &str| {
        if costs.different_coverage {
            Value::Object(cell(
                Evidence::NotAvailable,
                Value::Null,
                "Records were excluded. Finance requires identical coverage of the full population.",
            ))
        } else {
            head["headline"][key].clone()
        }
    };

    let map_json: Vec<Value> = mappings
        .iter()
        .map(|m| {
            let from = match &m.from_provider {
                Some(p) => format!("{p}/{}", m.from_model),
                None => m.from_model.clone(),
            };
            let to = match &m.to_provider {
                Some(p) => format!("{p}/{}", m.to_model),
                None => m.to_model.clone(),
            };
            json!({"from": from, "to": to})
        })
        .collect();

    let mut output = json!({
        "schema": "cogsbeacon/what-if@1",
        "tool": {"name": "cogsbeacon", "version": VERSION},
        "label": Evidence::Estimated.as_str(),
        "assumption": "Assumes identical token counts and pass rates under remapped models.",
        "mappings": map_json,
        "remapped_records": remapped_records,
        "base_effective_cost": dval(base_cost),
        "projected_effective_cost": dval(proj_cost),
        "delta_cost": dval(delta_cost),
        "delta_pct": oval(delta_pct),
        "excluded_records": costs.excluded,
        "exclusions": costs.exclusions(),
        "delta_monthly_cogs": finance("delta_monthly_cogs"),
        "gross_margin_pts": finance("gross_margin_pts"),
        "unpriced_records": head["summary"]["unpriced_records"],
        "base_report_sha256": base["integrity"]["report_sha256"],
        "projected_report_sha256": head["integrity"]["report_sha256"],
    });
    if !routes.is_empty() {
        output["schema"] = json!("cogsbeacon/what-if@2");
        output["requests"] = json!(requests);
        output["excluded_aggregate_records"] = json!(aggregates);
        output["routes"] = Value::Array(results.iter().map(|s| s.as_json(requests)).collect());
        output["caveats"] = json!([
            "Validate quality equivalence with evals. The simulation predicts no model quality.",
            "Token counts are held constant even though tokenizers differ.",
            "Cache behavior and pass rate are assumed unchanged."
        ]);
    }
    Ok(output)
}

/// Extract a compact, privacy-safe shareable summary from a `cogsbeacon/report@1` value (SPEC-CHANGE Y4).
pub fn extract_share_summary(report: &Value) -> Result<Value> {
    if report.get("schema").and_then(Value::as_str) != Some(REPORT_SCHEMA) {
        return Err(Error::input(format!("report schema must be '{REPORT_SCHEMA}'")));
    }
    let recorded = report
        .get("integrity")
        .and_then(|i| i.get("report_sha256"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let computed = report_hash(report);
    let valid = recorded.len() == 64
        && recorded
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    let integrity_verified = recorded == computed;
    let status = if !valid {
        "unverified"
    } else if integrity_verified {
        "verified"
    } else {
        "mismatch"
    };

    let top_waste: Vec<Value> = report["waste"]["items"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter(|it| it["label"].as_str() != Some("NOT_AVAILABLE"))
                .take(3)
                .map(|it| {
                    json!({
                        "id": it["id"],
                        "title": it["title"],
                        "label": it["label"],
                        "cost": it["cost"],
                        "low": it["low"],
                        "high": it["high"],
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let top_models: Vec<Value> = report["summary"]["by_model"]
        .as_array()
        .map(|models| {
            models
                .iter()
                .take(3)
                .map(|m| {
                    json!({
                        "key": m["key"],
                        "effective_cost": m["effective_cost"],
                        "requests": m["requests"],
                        "share_pct": m["share_pct"],
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(json!({
        "schema": "cogsbeacon/share@1",
        "tool": {"name": "cogsbeacon", "version": VERSION},
        "verdict": report["gates"]["verdict"],
        "snapshot_id": report["provenance"]["pricing"]["snapshot_id"],
        "report_sha256": valid.then_some(recorded),
        "integrity_status": status,
        "integrity_verified": integrity_verified,
        "headline": report["headline"],
        "effective_cost": report["summary"]["effective_cost"],
        "monthly_run_rate": report["summary"]["monthly_run_rate"],
        "measured_waste": report["waste"]["measured_total"],
        "measured_waste_pct": report["waste"]["measured_pct_of_cost"],
        "unpriced_records": report["summary"]["unpriced_records"],
        "top_waste": top_waste,
        "top_models": top_models,
    }))
}
