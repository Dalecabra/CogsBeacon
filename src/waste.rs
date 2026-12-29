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
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;

/// Assign amounts while the contributing records are still available. Do not
/// regroup the records first: retries and shared prefixes can span features.
#[derive(Default)]
pub(crate) struct FeatureCosts {
    pub measured: Decimal,
    pub estimates: BTreeMap<&'static str, (Decimal, Option<Decimal>)>,
}
pub(crate) type Attribution = BTreeMap<String, FeatureCosts>;

fn feature<'a>(costs: &'a mut Attribution, p: &Priced) -> &'a mut FeatureCosts {
    let name = p.record.feature_tag.as_deref().unwrap_or("(untagged)");
    costs.entry(name.to_string()).or_default()
}

fn add_estimate(costs: &mut Attribution, p: &Priced, id: &'static str, value: Decimal, low: Option<Decimal>) {
    if value.is_zero() {
        return;
    }
    let entry = feature(costs, p).estimates.entry(id).or_default();
    entry.0 += value;
    if let Some(v) = low {
        entry.1 = Some(entry.1.unwrap_or_default() + v);
    }
}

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

type HashKey = (Option<Arc<str>>, Arc<str>, Arc<str>, Arc<str>);
type CacheKey = (Arc<str>, Arc<str>, Arc<str>, Arc<str>);
type BloatKey = (Arc<str>, Arc<str>, Arc<str>);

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
            self.items.push(Vec::with_capacity(1));
        }
        self.items[i].push(v);
    }
}

fn sum_cost(items: &[Priced]) -> Decimal {
    items.iter().filter_map(|p| p.cost).sum()
}

fn retry(req: &[Priced], cfg: &Config, features: &mut Attribution) -> (Item, HashSet<usize>) {
    let mut item = Item::new("retry_duplication", T_RETRY, RETRY_FIX);
    let have_key = req.iter().any(|p| p.record.idempotency_key.is_some());
    let have_hash = req.iter().any(|p| p.record.input_hash.is_some());
    if !(have_key || have_hash) {
        item.note = "Records carry no idempotency_key or input_hash, so attempts cannot be linked.".to_string();
        return (item, HashSet::new());
    }
    let mut by_key: Groups<Arc<str>, usize> = Groups::new();
    let mut by_hash: Groups<HashKey, usize> = Groups::new();
    for (i, p) in req.iter().enumerate() {
        let r = p.record;
        if let Some(k) = &r.idempotency_key {
            by_key.push(k.clone(), i);
        } else if let Some(h) = &r.input_hash {
            by_hash.push((r.trace_id.clone(), h.clone(), r.provider.clone(), r.model.clone()), i);
        }
    }
    let mut chains: Vec<(Vec<usize>, bool)> = Vec::new();
    for g in by_key.items {
        if g.len() >= 2 {
            chains.push((g, true));
        }
    }
    let window_us = i64::try_from(cfg.retry_window_seconds)
        .unwrap_or(i64::MAX)
        .saturating_mul(1_000_000);
    for g in by_hash.items {
        if g.len() < 2 {
            continue;
        }
        let splits = g
            .windows(2)
            .any(|w| req[w[1]].record.ts.saturating_sub(req[w[0]].record.ts) > window_us);
        if !splits {
            chains.push((g, false));
            continue;
        }
        let mut run: Vec<usize> = Vec::new();
        for i in g {
            if let Some(last) = run.last() {
                if req[i].record.ts.saturating_sub(req[*last].record.ts) > window_us {
                    chains.push((std::mem::take(&mut run), false));
                }
            }
            run.push(i);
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
        let has_attempt = chain.iter().any(|i| req[*i].record.attempt.unwrap_or(0) > 1);
        let prior_failure = chain[..chain.len() - 1]
            .iter()
            .any(|i| req[*i].record.status.is_failure());
        if !(*is_key || prior_failure || has_attempt) {
            continue; // identical inputs with no failure may be deliberate sampling; not counted
        }
        let keep = chain
            .iter()
            .rev()
            .find(|i| req[**i].record.status == crate::model::Status::Ok)
            .map(|i| req[*i].order);
        for i in chain {
            let p = &req[*i];
            if Some(p.order) == keep {
                continue;
            }
            wasted.insert(p.order);
            if let Some(c) = p.cost {
                if *is_key || has_attempt {
                    measured += c;
                    feature(features, p).measured += c;
                } else {
                    estimated += c;
                    add_estimate(features, p, item.id, c, None);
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

fn failed(req: &[Priced], exclude: &HashSet<usize>, features: &mut Attribution) -> Item {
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
    for p in &failed {
        if let Some(cost) = p.cost {
            feature(features, p).measured += cost;
        }
    }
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
            .as_deref()
            .unwrap_or(p.record.status.as_str())
            .to_string();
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

fn cache(req: &[Priced], book: &PriceBook, cfg: &Config, features: &mut Attribution) -> Item {
    let mut item = Item::new("cache_opportunity", T_CACHE, CACHE_FIX);
    if !req.iter().any(|p| p.record.prefix_hash.is_some()) {
        item.note = "Records carry no prefix_hash, so repeated prefixes cannot be detected.".to_string();
        return item;
    }
    let mut groups: Groups<CacheKey, usize> = Groups::new();
    for (i, p) in req.iter().enumerate() {
        let r = p.record;
        if let Some(h) = &r.prefix_hash {
            if r.cache_read_tokens == 0 && r.uncached_input_tokens >= cfg.cache_min_input_tokens {
                groups.push(
                    (r.provider.clone(), r.model.clone(), r.service_tier.clone(), h.clone()),
                    i,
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
        let rates = match book.rates_for(req[members[0]].record) {
            Some((r, m)) if r.input.is_some() && r.cache_read.is_some() => (r, m),
            _ => {
                skipped += 1;
                continue;
            }
        };
        let (r, mult) = rates;
        let (rin, rread) = (r.input.unwrap_or_default(), r.cache_read.unwrap_or_default());
        let repeats = &members[1..];
        for i in repeats {
            let p = &req[*i];
            let tokens = Decimal::from(p.record.uncached_input_tokens);
            let cost = |rate| tokens.checked_mul(rate)?.checked_mul(mult)?.checked_div(million());
            let amount = |fraction| {
                let ceiling = cost((rin - rread).max(Decimal::ZERO))?;
                Some(cost(rin)?.checked_mul(fraction)?.min(ceiling))
            };
            let bounds = amount(cfg.cache_savings_low).zip(amount(cfg.cache_savings_high));
            let Some((lo, hi, next_low, next_high)) =
                bounds.and_then(|(lo, hi)| Some((lo, hi, low.checked_add(lo)?, high.checked_add(hi)?)))
            else {
                item.note = "Decimal overflow in cache opportunity.".into();
                return item;
            };
            low = next_low;
            high = next_high;
            add_estimate(features, p, item.id, hi, Some(lo));
        }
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
    let rank = v.len() - v.len() / 20;
    v[rank.saturating_sub(1).min(v.len() - 1)]
}

fn bloat(req: &[Priced], book: &PriceBook, cfg: &Config, features: &mut Attribution) -> Item {
    let mut item = Item::new("output_bloat", T_BLOAT, BLOAT_FIX);
    let mut groups: Groups<BloatKey, usize> = Groups::new();
    for (i, p) in req.iter().enumerate() {
        if let Some(tag) = &p.record.feature_tag {
            groups.push((tag.clone(), p.record.provider.clone(), p.record.model.clone()), i);
        }
    }
    let eligible: Vec<&Vec<usize>> = groups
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
        let outs: Vec<u64> = members.iter().map(|i| req[*i].record.output_tokens).collect();
        let cut = p95(&outs);
        for i in members {
            let p = &req[*i];
            if p.record.output_tokens <= cut {
                continue;
            }
            let excess = p.record.output_tokens - cut;
            if let Some((r, mult)) = book.rates_for(p.record) {
                if let Some(out_rate) = r.output {
                    let Some(next) = Decimal::from(excess)
                        .checked_mul(out_rate)
                        .and_then(|v| v.checked_mul(mult))
                        .and_then(|v| total.checked_add(v / million()))
                    else {
                        item.note = "Decimal overflow in output estimate.".into();
                        return item;
                    };
                    add_estimate(features, p, item.id, next - total, None);
                    total = next;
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

fn loops(req: &[Priced], cfg: &Config, features: &mut Attribution) -> Item {
    let mut item = Item::new("agent_loops", T_LOOP, LOOP_FIX);
    let mut traces: Groups<Arc<str>, usize> = Groups::new();
    for (i, p) in req.iter().enumerate() {
        if let Some(t) = &p.record.trace_id {
            traces.push(t.clone(), i);
        }
    }
    if traces.items.is_empty() {
        item.note = "Records carry no trace_id.".to_string();
        return item;
    }
    let limit = usize::try_from(cfg.max_spans_per_trace).unwrap_or(usize::MAX);
    let mut over: Vec<usize> = Vec::new();
    let mut runs = 0usize;
    for members in &traces.items {
        if members.len() > limit {
            runs += 1;
            over.extend_from_slice(&members[limit..]);
        }
    }
    item.label = Evidence::Estimated;
    item.cost = over.iter().filter_map(|i| req[*i].cost).sum();
    for i in &over {
        let p = &req[*i];
        if let Some(cost) = p.cost {
            add_estimate(features, p, item.id, cost, None);
        }
    }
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
    attributed_ledger(priced, book, cfg, &mut Attribution::new())
}

pub(crate) fn attributed_ledger(
    priced: &[Priced],
    book: &PriceBook,
    cfg: &Config,
    features: &mut Attribution,
) -> Vec<Item> {
    let req_owned: Vec<Priced>;
    let req: &[Priced] = if priced.iter().any(|p| p.record.aggregate) {
        req_owned = priced.iter().filter(|p| !p.record.aggregate).copied().collect();
        &req_owned
    } else {
        priced
    };
    if req.is_empty() {
        let note = if priced.is_empty() {
            "No usage records. Supply request-level logs."
        } else {
            "Inputs contain only aggregate billing data, which cannot show individual calls."
        };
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
    let (r, wasted) = retry(req, cfg, features);
    let f = failed(req, &wasted, features);
    let c = cache(req, book, cfg, features);
    let b = bloat(req, book, cfg, features);
    let l = loops(req, cfg, features);
    vec![r, f, c, b, l]
}
