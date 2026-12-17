// SPDX-License-Identifier: Apache-2.0
//! Waste ledger (docs/SPEC.md section 7). Measured waste and estimated opportunity never mix.
//!
//! Measured categories are mutually exclusive per record: retry_duplication takes precedence over
//! failed_calls. Estimated opportunities (cache, output bloat, agent loops) are reported separately and
//! are never added to the measured total.

use crate::config::Config;
use crate::model::{Evidence, Record};
use crate::pricing::{PriceBook, million};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

#[derive(Clone, Debug)]
pub struct Item {
    pub id: &'static str,
    pub title: &'static str,
    pub label: Evidence,
    /// Window cost (point value).
    pub cost: Decimal,
    pub low: Option<Decimal>,
    pub high: Option<Decimal>,
    pub measured_part: Decimal,
    pub count: usize,
    pub assumption: String,
    pub fix: &'static str,
    pub note: String,
    pub extra: Vec<(&'static str, Value)>,
}

impl Item {
    fn new(id: &'static str, title: &'static str, fix: &'static str) -> Self {
        Item {
            id,
            title,
            label: Evidence::NotAvailable,
            cost: Decimal::ZERO,
            low: None,
            high: None,
            measured_part: Decimal::ZERO,
            count: 0,
            assumption: String::new(),
            fix,
            note: String::new(),
            extra: Vec::new(),
        }
    }

    pub fn rank_value(&self) -> Decimal {
        self.high.unwrap_or(self.cost)
    }
}

#[derive(Clone, Copy)]
pub struct Priced<'a> {
    pub record: &'a Record,
    pub cost: Option<Decimal>,
    /// Global stable order.
    pub order: usize,
}

const RETRY_FIX: &str = "Add idempotency keys, cap retries with backoff, and stop retrying non-retryable errors.";
const FAILED_FIX: &str = "Validate inputs before calling, set max_tokens, and fix the top error_type.";
const CACHE_FIX: &str = "Put the stable system prompt and tools first and enable prompt caching for this model.";
const BLOAT_FIX: &str = "Set max_tokens per feature and ask for structured, shorter outputs.";
const LOOP_FIX: &str = "Add a step budget and a stop condition to the agent loop.";
const LOGS_FIX: &str =
    "Export request-level logs (OTel GenAI spans, LiteLLM spend logs, Langfuse, Bedrock invocation logs).";

const T_RETRY: &str = "Retried or duplicated calls";
const T_FAILED: &str = "Failed calls (billed tokens)";
const T_CACHE: &str = "Repeated prompt prefixes with no cache hits";
const T_BLOAT: &str = "Outputs far above the norm for their feature";
const T_LOOP: &str = "Agent runs longer than the step limit";

/// Insertion-ordered grouping, so sums and "first member" choices never depend on hash order.
struct Groups<K, V> {
    idx: HashMap<K, usize>,
    items: Vec<Vec<V>>,
}

impl<K: Hash + Eq, V> Groups<K, V> {
    fn new() -> Self {
        Groups {
            idx: HashMap::new(),
            items: Vec::new(),
        }
    }

    fn push(&mut self, key: K, v: V) {
        let n = self.items.len();
        let i = *self.idx.entry(key).or_insert(n);
        if i == n {
            self.items.push(Vec::new());
        }
        self.items[i].push(v);
    }
}

fn sum_cost(items: &[Priced]) -> Decimal {
    items.iter().filter_map(|p| p.cost).sum()
}

fn retry(req: &[Priced], cfg: &Config) -> (Item, HashSet<usize>) {
    let mut item = Item::new("retry_duplication", T_RETRY, RETRY_FIX);
    let have_key = req.iter().any(|p| p.record.idempotency_key.is_some());
    let have_hash = req.iter().any(|p| p.record.input_hash.is_some());
    if !(have_key || have_hash) {
        item.note = "Records carry no idempotency_key or input_hash, so attempts cannot be linked.".to_string();
        return (item, HashSet::new());
    }
    let mut by_key: Groups<String, Priced> = Groups::new();
    let mut by_hash: Groups<(String, String, String, String), Priced> = Groups::new();
    for p in req {
        let r = p.record;
        if let Some(k) = &r.idempotency_key {
            by_key.push(k.clone(), *p);
        } else if let Some(h) = &r.input_hash {
            by_hash.push(
                (
                    r.trace_id.clone().unwrap_or_default(),
                    h.clone(),
                    r.provider.clone(),
                    r.model.clone(),
                ),
                *p,
            );
        }
    }
    let mut chains: Vec<(Vec<Priced>, bool)> = Vec::new();
    for g in by_key.items {
        if g.len() >= 2 {
            chains.push((g, true));
        }
    }
    let window_us = i64::try_from(cfg.retry_window_seconds).unwrap_or(i64::MAX / 2_000_000) * 1_000_000;
    for g in by_hash.items {
        let mut run: Vec<Priced> = Vec::new();
        for p in g {
            if let Some(last) = run.last() {
                if p.record.ts - last.record.ts > window_us {
                    chains.push((std::mem::take(&mut run), false));
                }
            }
            run.push(p);
        }
        if !run.is_empty() {
            chains.push((run, false));
        }
    }
    let mut wasted: HashSet<usize> = HashSet::new();
    let mut measured = Decimal::ZERO;
    let mut estimated = Decimal::ZERO;
    for (chain, is_key) in &chains {
        if chain.len() < 2 {
            continue;
        }
        let has_attempt = chain.iter().any(|p| p.record.attempt.unwrap_or(0) > 1);
        let prior_failure = chain[..chain.len() - 1].iter().any(|p| p.record.status.is_failure());
        if !is_key && !(prior_failure || has_attempt) {
            continue; // identical inputs with no failure may be deliberate sampling; not counted
        }
        let keep = chain
            .iter()
            .filter(|p| p.record.status == crate::model::Status::Ok)
            .map(|p| p.order)
            .next_back();
        for p in chain {
            if Some(p.order) == keep {
                continue;
            }
            wasted.insert(p.order);
            if let Some(c) = p.cost {
                if *is_key || has_attempt {
                    measured += c;
                } else {
                    estimated += c;
                }
            }
        }
    }
    item.count = wasted.len();
    item.cost = measured + estimated;
    item.measured_part = measured;
    if estimated.is_zero() {
        item.label = Evidence::Measured;
        item.assumption = "Attempts linked by idempotency_key or attempt>1.".to_string();
    } else {
        item.label = Evidence::Estimated;
        item.assumption = format!(
            "Calls with identical input_hash in the same trace within {}s after a failure are treated as retries.",
            cfg.retry_window_seconds
        );
    }
    (item, wasted)
}

fn one_decimal(d: Decimal) -> String {
    let mut q = d.round_dp_with_strategy(1, rust_decimal::RoundingStrategy::MidpointNearestEven);
    q.rescale(1);
    q.to_string()
}

fn failed(req: &[Priced], exclude: &HashSet<usize>) -> Item {
    let mut item = Item::new("failed_calls", T_FAILED, FAILED_FIX);
    let known: Vec<&Priced> = req
        .iter()
        .filter(|p| p.record.status != crate::model::Status::Unknown)
        .collect();
    if known.is_empty() {
        item.note = "Source does not record per-call status.".to_string();
        return item;
    }
    let failed: Vec<Priced> = known
        .iter()
        .filter(|p| p.record.status.is_failure() && !exclude.contains(&p.order))
        .map(|p| **p)
        .collect();
    item.label = Evidence::Measured;
    item.cost = sum_cost(&failed);
    item.measured_part = item.cost;
    item.count = failed.len();
    item.assumption = "Token cost of calls whose status is error, timeout or rate_limited.".to_string();
    if known.len() < req.len() {
        let coverage = Decimal::from(known.len()) * Decimal::from(100) / Decimal::from(req.len());
        item.note = format!(
            "Status known for {}% of calls; the rest are not counted.",
            one_decimal(coverage)
        );
    }
    let mut types: HashMap<String, u64> = HashMap::new();
    for p in &failed {
        let kind = p
            .record
            .error_type
            .clone()
            .unwrap_or_else(|| p.record.status.as_str().to_string());
        *types.entry(kind).or_insert(0) += 1;
    }
    let mut ranked: Vec<(String, u64)> = types.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(5);
    let list: Vec<Value> = ranked
        .into_iter()
        .map(|(k, v)| json!({"error_type": k, "calls": v}))
        .collect();
    item.extra.push(("top_error_types", Value::Array(list)));
    item
}

fn cache(req: &[Priced], book: &PriceBook, cfg: &Config) -> Item {
    let mut item = Item::new("cache_opportunity", T_CACHE, CACHE_FIX);
    if !req.iter().any(|p| p.record.prefix_hash.is_some()) {
        item.note = "Records carry no prefix_hash, so repeated prefixes cannot be detected.".to_string();
        return item;
    }
    let mut groups: Groups<(String, String, String, String), Priced> = Groups::new();
    for p in req {
        let r = p.record;
        if let Some(h) = &r.prefix_hash {
            if r.cache_read_tokens == 0 && r.uncached_input_tokens >= cfg.cache_min_input_tokens {
                groups.push(
                    (r.provider.clone(), r.model.clone(), r.service_tier.clone(), h.clone()),
                    *p,
                );
            }
        }
    }
    let (mut low, mut high) = (Decimal::ZERO, Decimal::ZERO);
    let (mut count, mut groups_hit, mut skipped) = (0usize, 0usize, 0usize);
    for members in &groups.items {
        if (members.len() as u64) < cfg.cache_min_repeats {
            continue;
        }
        let rates = match book.rates_for(members[0].record) {
            Some((r, m)) if r.input.is_some() && r.cache_read.is_some() => (r, m),
            _ => {
                skipped += 1;
                continue;
            }
        };
        let (r, mult) = rates;
        let (rin, rread) = (r.input.unwrap_or_default(), r.cache_read.unwrap_or_default());
        let repeats = &members[1..];
        let tokens = Decimal::from(repeats.iter().map(|p| p.record.uncached_input_tokens).sum::<u64>());
        let input_cost = tokens * rin * mult / million();
        let ceiling = tokens * (rin - rread).max(Decimal::ZERO) * mult / million();
        low += (input_cost * cfg.cache_savings_low).min(ceiling);
        high += (input_cost * cfg.cache_savings_high).min(ceiling);
        count += repeats.len();
        groups_hit += 1;
    }
    item.label = Evidence::Estimated;
    item.low = Some(low);
    item.high = Some(high);
    item.cost = high;
    item.count = count;
    let pct = |d: Decimal| {
        d.checked_mul(Decimal::from(100))
            .unwrap_or_default()
            .round_dp_with_strategy(0, rust_decimal::RoundingStrategy::MidpointNearestEven)
            .to_string()
    };
    item.assumption = format!(
        "Savings of {}-{}% of the input cost of repeat calls (arXiv 2601.06007), capped at the price-book cache-read discount.",
        pct(cfg.cache_savings_low),
        pct(cfg.cache_savings_high)
    );
    item.extra.push(("prefix_groups", json!(groups_hit)));
    if skipped > 0 {
        item.note = format!("{skipped} repeated-prefix group(s) skipped: model has no cache-read price.");
    }
    item
}

/// Nearest-rank 95th percentile.
fn p95(values: &[u64]) -> u64 {
    let mut v = values.to_vec();
    v.sort_unstable();
    let rank = (0.95f64 * v.len() as f64).ceil() as usize;
    v[rank.saturating_sub(1).min(v.len() - 1)]
}

fn bloat(req: &[Priced], book: &PriceBook, cfg: &Config) -> Item {
    let mut item = Item::new("output_bloat", T_BLOAT, BLOAT_FIX);
    let mut groups: Groups<(String, String, String), Priced> = Groups::new();
    for p in req {
        if let Some(tag) = &p.record.feature_tag {
            groups.push((tag.clone(), p.record.provider.clone(), p.record.model.clone()), *p);
        }
    }
    let eligible: Vec<&Vec<Priced>> = groups
        .items
        .iter()
        .filter(|g| g.len() as u64 >= cfg.bloat_min_group)
        .collect();
    if eligible.is_empty() {
        item.note = format!(
            "Needs feature_tag on at least {} calls per feature and model.",
            cfg.bloat_min_group
        );
        return item;
    }
    let mut total = Decimal::ZERO;
    let mut count = 0usize;
    for members in eligible {
        let outs: Vec<u64> = members.iter().map(|p| p.record.output_tokens).collect();
        let cut = p95(&outs);
        for p in members {
            if p.record.output_tokens <= cut {
                continue;
            }
            let excess = p.record.output_tokens - cut;
            if let Some((r, mult)) = book.rates_for(p.record) {
                if let Some(out_rate) = r.output {
                    total += Decimal::from(excess) * out_rate * mult / million();
                    count += 1;
                }
            }
        }
    }
    item.label = Evidence::Estimated;
    item.cost = total;
    item.count = count;
    item.assumption = "Output tokens above the 95th percentile for the same feature and model.".to_string();
    item
}

fn loops(req: &[Priced], cfg: &Config) -> Item {
    let mut item = Item::new("agent_loops", T_LOOP, LOOP_FIX);
    let mut traces: Groups<String, Priced> = Groups::new();
    for p in req {
        if let Some(t) = &p.record.trace_id {
            traces.push(t.clone(), *p);
        }
    }
    if traces.items.is_empty() {
        item.note = "Records carry no trace_id.".to_string();
        return item;
    }
    let limit = usize::try_from(cfg.max_spans_per_trace).unwrap_or(usize::MAX);
    let mut over: Vec<Priced> = Vec::new();
    let mut runs = 0usize;
    for members in &traces.items {
        if members.len() > limit {
            runs += 1;
            over.extend_from_slice(&members[limit..]);
        }
    }
    item.label = Evidence::Estimated;
    item.cost = sum_cost(&over);
    item.count = over.len();
    item.assumption = format!(
        "Calls after step {} in a trace (analysis.max_spans_per_trace).",
        cfg.max_spans_per_trace
    );
    item.extra.push(("traces_over_limit", json!(runs)));
    item
}

/// `priced` holds every usage record in global order. Aggregate rows never enter the ledger.
pub fn ledger(priced: &[Priced], book: &PriceBook, cfg: &Config) -> Vec<Item> {
    let req: Vec<Priced> = priced.iter().filter(|p| !p.record.aggregate).copied().collect();
    if req.is_empty() {
        let note = "Inputs contain only aggregate billing data, which cannot show individual calls.";
        return [
            ("retry_duplication", T_RETRY),
            ("failed_calls", T_FAILED),
            ("cache_opportunity", T_CACHE),
            ("output_bloat", T_BLOAT),
            ("agent_loops", T_LOOP),
        ]
        .into_iter()
        .map(|(id, title)| {
            let mut it = Item::new(id, title, LOGS_FIX);
            it.note = note.to_string();
            it
        })
        .collect();
    }
    let (r, wasted) = retry(&req, cfg);
    vec![
        r,
        failed(&req, &wasted),
        cache(&req, book, cfg),
        bloat(&req, book, cfg),
        loops(&req, cfg),
    ]
}
