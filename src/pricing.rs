// SPDX-License-Identifier: Apache-2.0
//! Price book: per-model rates, lookup rules and the cost formula (docs/SPEC.md section 5).
//!
//! * Rates are USD per 1M tokens as Decimal. An explicit 0 is a real price, never a gap.
//! * A record is UNPRICED (cost None, with a reason) when any token class it uses has no rate.
//!   Nothing is ever guessed or defaulted.

use crate::error::{Error, Result};
use crate::jsonutil::{parse_decimal, sha256_bytes};
use crate::model::Record;
use rust_decimal::Decimal;
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;

pub(crate) static BUNDLED_PRICING: &[u8] = include_bytes!("../data/pricing.json");
pub const PRICING_SCHEMA: &str = "cogsbeacon/pricing@1";
pub const DEFAULT_TIER: &str = "default";

pub fn million() -> Decimal {
    Decimal::from(1_000_000u64)
}

pub fn normalize_tier(tier: Option<&str>) -> String {
    let t = tier.unwrap_or("").trim().to_lowercase();
    match t.as_str() {
        "" | "auto" | "standard" | "on_demand" | "on-demand" | "default" => DEFAULT_TIER.to_string(),
        _ => t,
    }
}

#[derive(Clone, Debug, Default)]
pub struct Rates {
    pub input: Option<Decimal>,
    pub output: Option<Decimal>,
    pub cache_read: Option<Decimal>,
    /// Sorted (ttl, rate).
    pub cache_write: Vec<(String, Decimal)>,
}

impl Rates {
    pub fn write_rate(&self, ttl: &str) -> Option<Decimal> {
        let find = |k: &str| self.cache_write.iter().find(|(t, _)| t == k).map(|(_, r)| *r);
        find(ttl).or_else(|| find("default"))
    }

    fn merged(&self, o: &Rates) -> Rates {
        let mut writes: BTreeMap<String, Decimal> = self.cache_write.iter().cloned().collect();
        for (k, v) in &o.cache_write {
            writes.insert(k.clone(), *v);
        }
        Rates {
            input: o.input.or(self.input),
            output: o.output.or(self.output),
            cache_read: o.cache_read.or(self.cache_read),
            cache_write: writes.into_iter().collect(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ModelPrice {
    pub provider: String,
    pub model: String,
    pub service_tier: String,
    pub rates: Rates,
    pub long_context_threshold: Option<u64>,
    pub long_context: Option<Rates>,
    pub source_url: String,
    pub checked: String,
}

impl ModelPrice {
    pub fn rates_for(&self, input_tokens_total: u64) -> Rates {
        match (&self.long_context, self.long_context_threshold) {
            (Some(lc), Some(th)) if input_tokens_total > th => self.rates.merged(lc),
            _ => self.rates.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct CostResult {
    pub cost: Option<Decimal>,
    pub reason: Option<String>,
    pub multiplier: Decimal,
}

type Lookup = (Option<Rc<ModelPrice>>, Decimal, Option<String>);
type PrefixIndex = HashMap<(String, String), Vec<(String, Rc<ModelPrice>)>>;

pub struct PriceBook {
    meta: BTreeMap<String, String>,
    tier_mult: HashMap<String, HashMap<String, Decimal>>,
    by_key: HashMap<(String, String, String), Rc<ModelPrice>>,
    providers_by_model: HashMap<String, BTreeSet<String>>,
    providers: BTreeSet<String>,
    prefixes: PrefixIndex,
    memo: RefCell<HashMap<(String, String, String), Lookup>>,
}

impl PriceBook {
    fn new(meta: BTreeMap<String, String>, tier_mult: HashMap<String, HashMap<String, Decimal>>) -> Self {
        PriceBook {
            meta,
            tier_mult,
            by_key: HashMap::new(),
            providers_by_model: HashMap::new(),
            providers: BTreeSet::new(),
            prefixes: HashMap::new(),
            memo: RefCell::new(HashMap::new()),
        }
    }

    pub fn meta(&self) -> &BTreeMap<String, String> {
        &self.meta
    }

    fn add(&mut self, entry: &Rc<ModelPrice>, names: &[String]) -> Result<()> {
        for name in names {
            let key = (entry.provider.clone(), name.clone(), entry.service_tier.clone());
            if self.by_key.contains_key(&key) {
                return Err(Error::pricing(format!("duplicate price entry for {key:?}")));
            }
            self.by_key.insert(key, Rc::clone(entry));
            self.providers_by_model
                .entry(name.clone())
                .or_default()
                .insert(entry.provider.clone());
        }
        self.providers.insert(entry.provider.clone());
        self.memo.borrow_mut().clear();
        Ok(())
    }

    fn add_prefixes(&mut self, entry: &Rc<ModelPrice>, prefixes: &[String]) -> Result<()> {
        let bucket = self
            .prefixes
            .entry((entry.provider.clone(), entry.service_tier.clone()))
            .or_default();
        for pre in prefixes {
            if bucket.iter().any(|(p, _)| p == pre) {
                return Err(Error::pricing(format!(
                    "duplicate match_prefix '{pre}' for {}/{}",
                    entry.provider, entry.service_tier
                )));
            }
            bucket.push((pre.clone(), Rc::clone(entry)));
        }
        bucket.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
        self.providers.insert(entry.provider.clone());
        self.memo.borrow_mut().clear();
        Ok(())
    }

    fn by_prefix(&self, prov: &str, model: &str, tier: &str) -> Option<Rc<ModelPrice>> {
        let bucket = self.prefixes.get(&(prov.to_string(), tier.to_string()))?;
        bucket
            .iter()
            .find(|(pre, _)| model.starts_with(pre.as_str()))
            .map(|(_, e)| Rc::clone(e))
    }

    fn exact_or_prefix(&self, prov: &str, model: &str, tier: &str) -> Option<Rc<ModelPrice>> {
        self.by_key
            .get(&(prov.to_string(), model.to_string(), tier.to_string()))
            .cloned()
            .or_else(|| self.by_prefix(prov, model, tier))
    }

    pub fn lookup(&self, provider: &str, model: &str, tier: &str) -> (Option<Rc<ModelPrice>>, Decimal, Option<String>) {
        let key = (provider.to_string(), model.to_string(), tier.to_string());
        if let Some(hit) = self.memo.borrow().get(&key) {
            return hit.clone();
        }
        let res = self.lookup_uncached(provider, model, tier);
        self.memo.borrow_mut().insert(key, res.clone());
        res
    }

    fn lookup_uncached(&self, provider: &str, model: &str, tier: &str) -> Lookup {
        let p = provider.trim().to_lowercase();
        let t = normalize_tier(Some(tier));
        let m = model.trim().to_lowercase();
        let mut cands = vec![m.clone()];
        if let Some(i) = m.rfind('/') {
            cands.push(m[i + 1..].to_string());
        }
        for cand in &cands {
            let provs: Vec<String> = if self.providers.contains(&p) {
                vec![p.clone()]
            } else {
                let mut v: Vec<String> = self
                    .providers_by_model
                    .get(cand)
                    .map(|s| s.iter().cloned().collect())
                    .unwrap_or_default();
                if v.is_empty() {
                    let mut set = BTreeSet::new();
                    for bucket in self.prefixes.values() {
                        for (pre, e) in bucket {
                            if cand.starts_with(pre.as_str()) {
                                set.insert(e.provider.clone());
                            }
                        }
                    }
                    v = set.into_iter().collect();
                }
                if v.len() > 1 {
                    return (
                        None,
                        Decimal::ONE,
                        Some(format!(
                            "model '{cand}' is priced under several providers; set provider"
                        )),
                    );
                }
                v
            };
            for prov in &provs {
                if let Some(hit) = self.exact_or_prefix(prov, cand, &t) {
                    return (Some(hit), Decimal::ONE, None);
                }
                if t != DEFAULT_TIER {
                    if let Some(base) = self.exact_or_prefix(prov, cand, DEFAULT_TIER) {
                        return match self.tier_mult.get(prov).and_then(|tm| tm.get(&t)) {
                            None => (None, Decimal::ONE, Some(format!("no price for service tier '{t}'"))),
                            Some(mult) => (Some(base), *mult, None),
                        };
                    }
                }
            }
        }
        // S-S9-03/04: a Bedrock geography prefixes a complete model id. Never apply
        // this fallback to global profiles, partial ids or a different vendor's prices.
        if matches!(p.as_str(), "aws" | "bedrock" | "") {
            let id = m.rsplit('/').next().unwrap_or_default();
            if let Some(("us" | "eu" | "apac", model)) = id.split_once('.') {
                let regional = format!("regional.{model}");
                let exact = |tier: &str| self.by_key.contains_key(&("aws".into(), regional.clone(), tier.into()));
                if model.starts_with("anthropic.") && (exact(&t) || exact(DEFAULT_TIER)) {
                    return self.lookup_uncached("aws", &regional, &t);
                }
            }
        }
        (None, Decimal::ONE, Some("model not in pricing snapshot".to_string()))
    }

    /// Long-context-adjusted rates and the tier multiplier, or None when the model is unpriced.
    pub fn rates_for(&self, r: &Record) -> Option<(Rates, Decimal)> {
        let (price, mult, _) = self.lookup(&r.provider, &r.model, &r.service_tier);
        price.map(|p| (p.rates_for(r.input_tokens_total()), mult))
    }

    pub fn cost(&self, r: &Record) -> CostResult {
        self.checked_cost(r).unwrap_or_else(|e| CostResult {
            cost: None,
            reason: Some(e.to_string()),
            multiplier: self.lookup(&r.provider, &r.model, &r.service_tier).1,
        })
    }

    pub(crate) fn checked_cost(&self, r: &Record) -> Result<CostResult> {
        let (price, mult, reason) = self.lookup(&r.provider, &r.model, &r.service_tier);
        let Some(price) = price else {
            return Ok(CostResult {
                cost: None,
                reason,
                multiplier: mult,
            });
        };
        let rates = price.rates_for(r.input_tokens_total());
        let mut items: Vec<(String, u64, Option<Decimal>)> = vec![
            ("input".to_string(), r.uncached_input_tokens, rates.input),
            ("cache_read".to_string(), r.cache_read_tokens, rates.cache_read),
        ];
        for (ttl, n) in &r.cache_write_tokens {
            items.push((format!("cache_write:{ttl}"), *n, rates.write_rate(ttl)));
        }
        items.push(("output".to_string(), r.output_tokens, rates.output));
        let mut total = Decimal::ZERO;
        let mut missing: Vec<String> = Vec::new();
        for (label, tokens, rate) in items {
            if tokens == 0 {
                continue;
            }
            match rate {
                None => missing.push(label),
                Some(rt) => {
                    let next = Decimal::from(tokens)
                        .checked_mul(rt)
                        .and_then(|v| v.checked_mul(mult))
                        .and_then(|v| total.checked_add(v / million()));
                    total = next.ok_or_else(|| Error::pricing("decimal overflow in token price"))?;
                }
            }
        }
        if !missing.is_empty() {
            return Ok(CostResult {
                cost: None,
                reason: Some(format!("missing rate for {}", missing.join(", "))),
                multiplier: mult,
            });
        }
        Ok(CostResult {
            cost: Some(total),
            reason: None,
            multiplier: mult,
        })
    }

    /// Distinct entries priced under this model name (for `pricing show`).
    pub fn entries_for(&self, model: &str) -> Vec<Rc<ModelPrice>> {
        let m = model.trim().to_lowercase();
        let mut keys: Vec<&(String, String, String)> = self.by_key.keys().filter(|k| k.1 == m).collect();
        keys.sort();
        let mut seen: Vec<Rc<ModelPrice>> = Vec::new();
        for k in keys {
            let e = &self.by_key[k];
            if !seen.iter().any(|s| Rc::ptr_eq(s, e)) {
                seen.push(Rc::clone(e));
            }
        }
        seen
    }
}

fn rate(v: &Value, w: &str) -> Result<Decimal> {
    let s = match v {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => return Err(Error::pricing(format!("{w}: rate must be a number or numeric string"))),
    };
    let d = parse_decimal(&s).ok_or_else(|| Error::pricing(format!("{w}: not a number")))?;
    if d < Decimal::ZERO {
        return Err(Error::pricing(format!("{w}: rate must be finite and >= 0")));
    }
    Ok(d)
}

fn rates_from(obj: &Map<String, Value>, w: &str) -> Result<Rates> {
    let opt = |key: &str| -> Result<Option<Decimal>> {
        match obj.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => Ok(Some(rate(v, &format!("{w}.{key}"))?)),
        }
    };
    let mut writes: Vec<(String, Decimal)> = Vec::new();
    match obj.get("cache_write") {
        None | Some(Value::Null) => {}
        Some(Value::Object(m)) => {
            for (t, v) in m {
                writes.push((t.clone(), rate(v, &format!("{w}.cache_write.{t}"))?));
            }
            writes.sort_by(|a, b| a.0.cmp(&b.0));
        }
        Some(_) => {
            return Err(Error::pricing(format!(
                "{w}.cache_write must be an object of ttl -> rate"
            )));
        }
    }
    Ok(Rates {
        input: opt("input")?,
        output: opt("output")?,
        cache_read: opt("cache_read")?,
        cache_write: writes,
    })
}

fn req_str(obj: &Map<String, Value>, key: &str, w: &str) -> Result<String> {
    match obj.get(key) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s.trim().to_string()),
        _ => Err(Error::pricing(format!("{w}.{key} must be a non-empty string"))),
    }
}

fn text_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

pub fn load_pricebook(path: &Path) -> Result<PriceBook> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let raw = std::fs::read(path).map_err(|e| Error::pricing(format!("{name}: cannot read pricing file ({e})")))?;
    load_pricebook_bytes(&raw, &name)
}

pub fn load_pricebook_bytes(raw: &[u8], name: &str) -> Result<PriceBook> {
    let data: Value =
        serde_json::from_slice(raw).map_err(|e| Error::pricing(format!("{name}: cannot read pricing file ({e})")))?;
    let Some(root) = data.as_object() else {
        return Err(Error::pricing(format!("{name}: 'schema' must be '{PRICING_SCHEMA}'")));
    };
    if root.get("schema").and_then(Value::as_str) != Some(PRICING_SCHEMA) {
        return Err(Error::pricing(format!("{name}: 'schema' must be '{PRICING_SCHEMA}'")));
    }
    let Some(snap) = root.get("snapshot").and_then(Value::as_object) else {
        return Err(Error::pricing(format!("{name}: missing 'snapshot' object")));
    };
    let id = req_str(snap, "id", "snapshot")?;
    let source = req_str(snap, "source", "snapshot")?;
    let fetched = req_str(snap, "fetched", "snapshot")?;
    if let Some(c) = root.get("currency") {
        if c.as_str() != Some("USD") {
            return Err(Error::pricing(format!(
                "{name}: only USD price books are supported in v0.2"
            )));
        }
    }
    let mut meta = BTreeMap::new();
    meta.insert("snapshot_id".to_string(), id);
    meta.insert("source".to_string(), source);
    meta.insert("fetched".to_string(), fetched);
    meta.insert("currency".to_string(), "USD".to_string());
    meta.insert("sha256".to_string(), sha256_bytes(raw));

    let mut tiers: HashMap<String, HashMap<String, Decimal>> = HashMap::new();
    if let Some(Value::Object(tm)) = root.get("tier_multipliers") {
        for (prov, table) in tm {
            let Some(t) = table.as_object() else {
                return Err(Error::pricing(format!("tier_multipliers.{prov} must be an object")));
            };
            let mut inner = HashMap::new();
            for (tier, v) in t {
                inner.insert(
                    normalize_tier(Some(tier)),
                    rate(v, &format!("tier_multipliers.{prov}.{tier}"))?,
                );
            }
            tiers.insert(prov.to_lowercase(), inner);
        }
    }
    let mut book = PriceBook::new(meta, tiers);
    let Some(models) = root.get("models").and_then(Value::as_array) else {
        return Err(Error::pricing(format!("{name}: 'models' must be a list")));
    };
    for (i, item) in models.iter().enumerate() {
        let w = format!("models[{i}]");
        let Some(obj) = item.as_object() else {
            return Err(Error::pricing(format!("{w} must be an object")));
        };
        let (mut threshold, mut long_ctx) = (None, None);
        if let Some(lc) = obj.get("long_context") {
            let th = lc.as_object().and_then(|m| m.get("threshold")).and_then(Value::as_u64);
            let (Some(th), Some(lco)) = (th, lc.as_object()) else {
                return Err(Error::pricing(format!("{w}.long_context needs an integer 'threshold'")));
            };
            threshold = Some(th);
            long_ctx = Some(rates_from(lco, &format!("{w}.long_context"))?);
        }
        let entry = Rc::new(ModelPrice {
            provider: req_str(obj, "provider", &w)?.to_lowercase(),
            model: req_str(obj, "model", &w)?.to_lowercase(),
            service_tier: normalize_tier(obj.get("service_tier").and_then(Value::as_str)),
            rates: rates_from(obj, &w)?,
            long_context_threshold: threshold,
            long_context: long_ctx,
            source_url: text_of(obj.get("source_url")),
            checked: text_of(obj.get("checked")),
        });
        let mut aliases: Vec<String> = Vec::new();
        match obj.get("aliases") {
            None | Some(Value::Null) => {}
            Some(Value::Array(a)) if a.iter().all(Value::is_string) => {
                aliases.extend(a.iter().filter_map(Value::as_str).map(|s| s.trim().to_lowercase()));
            }
            Some(_) => return Err(Error::pricing(format!("{w}.aliases must be a list of strings"))),
        }
        let mut names = vec![entry.model.clone()];
        names.extend(aliases);
        book.add(&entry, &names)?;
        let mut prefixes: Vec<String> = Vec::new();
        match obj.get("match_prefixes") {
            None | Some(Value::Null) => {}
            Some(Value::Array(a))
                if a.iter()
                    .all(|x| x.as_str().is_some_and(|s| s.trim().chars().count() >= 3)) =>
            {
                prefixes.extend(a.iter().filter_map(Value::as_str).map(|s| s.trim().to_lowercase()));
            }
            Some(_) => {
                return Err(Error::pricing(format!(
                    "{w}.match_prefixes must be a list of strings (>= 3 chars)"
                )));
            }
        }
        if !prefixes.is_empty() {
            book.add_prefixes(&entry, &prefixes)?;
        }
    }
    Ok(book)
}
