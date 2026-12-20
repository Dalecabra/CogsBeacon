// SPDX-License-Identifier: Apache-2.0
//! Import the pydantic/genai-prices v3 feed into `cogsbeacon/pricing@1`.
//!
//! Usage: cargo run --example import_genai_prices -- --commit <sha|HEAD> [--date YYYY-MM-DD]
//!
//! Network access is allowed here: this is a build-data example, not `src/`.
//! The conversion is deterministic for a given commit: the snapshot's `fetched`
//! date is the upstream commit date, not the clock.

use rust_decimal::Decimal;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::str::FromStr;

const REPO_URL: &str = "https://github.com/pydantic/genai-prices";
const DATA_PATH: &str = "prices/new_data/v3/data.json";
const OUT_PATH: &str = "data/pricing.json";
const LOCK_PATH: &str = "pricing.lock";
const SKIPPED_PATH: &str = "docs/dev/PRICING_SKIPPED.md";

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(2);
    }
}

fn usage() {
    println!("usage: import_genai_prices --commit <sha|HEAD> [--date YYYY-MM-DD]");
    println!("  --commit   upstream pydantic/genai-prices commit (HEAD resolves main)");
    println!("  --date     override the snapshot fetched date (default: commit date)");
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut commit_arg: Option<String> = None;
    let mut date_override: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--commit" => {
                i += 1;
                commit_arg = Some(args.get(i).ok_or("--commit needs a value")?.clone());
            }
            "--date" => {
                i += 1;
                date_override = Some(args.get(i).ok_or("--date needs a value")?.clone());
            }
            "-h" | "--help" => {
                usage();
                return Ok(());
            }
            other => return Err(format!("unknown argument '{other}' (try --help)")),
        }
        i += 1;
    }
    let commit_arg = commit_arg.ok_or("missing --commit <sha|HEAD>")?;
    if let Some(d) = &date_override {
        validate_date(d)?;
    }

    let full_sha = commit_arg.len() == 40 && commit_arg.chars().all(|c| c.is_ascii_hexdigit());
    // A full sha plus an explicit date needs no GitHub API call (works when the
    // unauthenticated API is rate limited). HEAD still resolves through the API.
    let (sha, commit_date) = match (&date_override, full_sha) {
        (Some(d), true) => (commit_arg.to_ascii_lowercase(), d.clone()),
        _ => resolve_commit(&commit_arg)?,
    };
    let fetched = date_override.unwrap_or(commit_date);
    let raw_url = format!("https://raw.githubusercontent.com/pydantic/genai-prices/{sha}/{DATA_PATH}");
    let raw = http_get(&raw_url, false)?;
    let upstream_sha256 = sha256_hex(&raw);
    let data: Value = serde_json::from_slice(&raw).map_err(|e| format!("{raw_url}: invalid JSON: {e}"))?;

    let imported = convert(&data, &sha, &fetched)?;
    let mut pricing_bytes =
        serde_json::to_vec_pretty(&imported.pricing).map_err(|e| format!("serialize pricing: {e}"))?;
    pricing_bytes.push(b'\n');
    let output_sha256 = sha256_hex(&pricing_bytes);

    let lock = json!({
        "repo": REPO_URL,
        "commit": sha,
        "path": DATA_PATH,
        "upstream_sha256": upstream_sha256,
        "output_sha256": output_sha256,
        "fetched": fetched,
        "importer_version": env!("CARGO_PKG_VERSION"),
    });
    let mut lock_bytes = serde_json::to_vec_pretty(&lock).map_err(|e| format!("serialize lock: {e}"))?;
    lock_bytes.push(b'\n');

    let skipped_md = render_skipped(&imported, &sha, &fetched);
    fs_write(OUT_PATH, &pricing_bytes)?;
    fs_write(LOCK_PATH, &lock_bytes)?;
    fs_write(SKIPPED_PATH, skipped_md.as_bytes())?;

    println!("upstream commit {sha}");
    println!("upstream sha256 {upstream_sha256}");
    println!("output sha256   {output_sha256}");
    println!(
        "models {} imported of {} ({} skipped); {} match clause(s) skipped",
        imported.model_count,
        imported.total_models,
        imported.skipped.skipped_models.len(),
        imported.skipped.match_clauses.len()
    );
    println!(
        "models changed by conditional resolution: {}; ambiguous models omitted: {}",
        imported.changed_models,
        imported.skipped.ambiguous_models.len()
    );
    println!("wrote {OUT_PATH}, {LOCK_PATH}, {SKIPPED_PATH}");
    Ok(())
}

fn fs_write(path: &str, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = std::path::Path::new(path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
    }
    std::fs::write(path, bytes).map_err(|e| format!("write {path}: {e}"))
}

fn validate_date(s: &str) -> Result<(), String> {
    let ok = s.len() == 10
        && s.as_bytes()[4] == b'-'
        && s.as_bytes()[7] == b'-'
        && s.bytes()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit());
    if ok {
        Ok(())
    } else {
        Err(format!("date must be YYYY-MM-DD, got {s:?}"))
    }
}

fn http_get(url: &str, github_api: bool) -> Result<Vec<u8>, String> {
    let mut req = ureq::get(url).header("User-Agent", "cogsbeacon-h3-import/0.1");
    if github_api {
        if let Ok(token) = std::env::var("GITHUB_TOKEN") {
            if !token.is_empty() {
                req = req.header("Authorization", format!("Bearer {token}"));
            }
        }
    }
    let mut resp = req.call().map_err(|e| format!("GET {url}: {e}"))?;
    resp.body_mut()
        .read_to_vec()
        .map_err(|e| format!("GET {url}: read body: {e}"))
}

fn resolve_commit(arg: &str) -> Result<(String, String), String> {
    let refname = if arg.eq_ignore_ascii_case("HEAD") || arg.eq_ignore_ascii_case("latest") {
        "main"
    } else {
        arg
    };
    if !refname
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(format!("unsupported commit ref {arg:?}"));
    }
    let url = format!("https://api.github.com/repos/pydantic/genai-prices/commits/{refname}");
    let bytes = http_get(&url, true)?;
    let v: Value = serde_json::from_slice(&bytes).map_err(|e| format!("GitHub commit JSON: {e}"))?;
    let sha = v
        .get("sha")
        .and_then(Value::as_str)
        .filter(|s| s.len() == 40)
        .ok_or("GitHub commit response has no 40-character sha")?
        .to_ascii_lowercase();
    let date = v
        .pointer("/commit/committer/date")
        .and_then(Value::as_str)
        .and_then(|s| s.get(..10))
        .ok_or("GitHub commit response has no committer date")?
        .to_string();
    validate_date(&date)?;
    Ok((sha, date))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        let _ = write!(out, "{b:02x}");
    }
    out
}

#[derive(Default)]
struct SkipReport {
    /// (provider, model, reason)
    skipped_models: Vec<(String, String, String)>,
    /// (provider, model, clause)
    match_clauses: Vec<(String, String, String)>,
    /// (provider, model, comma-separated keys)
    price_keys: Vec<(String, String, String)>,
    /// (provider, model, description)
    conditionals: Vec<(String, String, String)>,
    /// (provider, model, description)
    variants: Vec<(String, String, String)>,
    /// Imported models whose chosen price entry came from an active `start_date` conditional.
    resolved_models: Vec<(String, String, String)>,
    /// Models omitted because the active price entry could not be resolved unambiguously.
    ambiguous_models: Vec<(String, String, String)>,
}

struct Imported {
    pricing: Value,
    skipped: SkipReport,
    total_models: usize,
    model_count: usize,
    /// Models whose chosen price entry was a dated conditional (some are then skipped for
    /// multiple tiers, but they still count as changed from the unconditional entry).
    changed_models: usize,
}

#[derive(Clone)]
enum RateKind {
    Input,
    Output,
    CacheRead,
    CacheWrite(String),
}

fn classify_price_key(key: &str) -> Option<RateKind> {
    match key {
        "input_mtok" => Some(RateKind::Input),
        "output_mtok" => Some(RateKind::Output),
        "cache_read_mtok" => Some(RateKind::CacheRead),
        "cache_write_mtok" => Some(RateKind::CacheWrite("default".to_string())),
        _ => {
            let ttl = key.strip_prefix("cache_write_")?.strip_suffix("_mtok")?;
            if ttl.is_empty() {
                None
            } else {
                Some(RateKind::CacheWrite(ttl.to_string()))
            }
        }
    }
}

#[derive(Default)]
struct RateSet {
    input: Option<String>,
    output: Option<String>,
    cache_read: Option<String>,
    cache_write: BTreeMap<String, String>,
}

impl RateSet {
    fn set(&mut self, kind: &RateKind, rate: String) {
        match kind {
            RateKind::Input => self.input = Some(rate),
            RateKind::Output => self.output = Some(rate),
            RateKind::CacheRead => self.cache_read = Some(rate),
            RateKind::CacheWrite(ttl) => {
                self.cache_write.insert(ttl.clone(), rate);
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.input.is_none() && self.output.is_none() && self.cache_read.is_none() && self.cache_write.is_empty()
    }

    fn to_map(&self) -> Map<String, Value> {
        let mut m = Map::new();
        if let Some(v) = &self.input {
            m.insert("input".to_string(), Value::String(v.clone()));
        }
        if let Some(v) = &self.output {
            m.insert("output".to_string(), Value::String(v.clone()));
        }
        if let Some(v) = &self.cache_read {
            m.insert("cache_read".to_string(), Value::String(v.clone()));
        }
        if !self.cache_write.is_empty() {
            let mut w = Map::new();
            for (ttl, rate) in &self.cache_write {
                w.insert(ttl.clone(), Value::String(rate.clone()));
            }
            m.insert("cache_write".to_string(), Value::Object(w));
        }
        m
    }
}

enum TierValue {
    Flat,
    One(u64, String),
    Many,
}

fn decimal_string(v: &Value, ctx: &str) -> Result<String, String> {
    let s = match v {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.trim().to_string(),
        _ => return Err(format!("{ctx}: expected a number")),
    };
    let d = if s.contains('e') || s.contains('E') {
        Decimal::from_scientific(&s)
    } else {
        Decimal::from_str(&s)
    }
    .map_err(|_| format!("{ctx}: invalid number {s:?}"))?;
    if d < Decimal::ZERO {
        return Err(format!("{ctx}: negative price {s:?}"));
    }
    Ok(d.normalize().to_string())
}

fn parse_price_value(v: &Value, ctx: &str) -> Result<(String, TierValue), String> {
    match v {
        Value::Number(_) | Value::String(_) => Ok((decimal_string(v, ctx)?, TierValue::Flat)),
        Value::Object(obj) => {
            let base = obj.get("base").ok_or_else(|| format!("{ctx}: missing 'base'"))?;
            let base_s = decimal_string(base, &format!("{ctx}.base"))?;
            let tiers = obj
                .get("tiers")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("{ctx}: missing 'tiers' list"))?;
            match tiers.len() {
                0 => Ok((base_s, TierValue::Flat)),
                1 => {
                    let t = tiers[0]
                        .as_object()
                        .ok_or_else(|| format!("{ctx}.tiers[0]: expected object"))?;
                    let start = t
                        .get("start")
                        .and_then(Value::as_u64)
                        .ok_or_else(|| format!("{ctx}.tiers[0]: missing integer 'start'"))?;
                    let price = t
                        .get("price")
                        .ok_or_else(|| format!("{ctx}.tiers[0]: missing 'price'"))?;
                    Ok((
                        base_s,
                        TierValue::One(start, decimal_string(price, &format!("{ctx}.tiers[0].price"))?),
                    ))
                }
                _ => Ok((base_s, TierValue::Many)),
            }
        }
        _ => Err(format!("{ctx}: expected a number or tiered-price object")),
    }
}

fn compact(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "<unserializable>".to_string())
}

fn collect_match(node: &Value, equals: &mut Vec<String>, prefixes: &mut Vec<String>, skips: &mut Vec<String>) {
    let Some(obj) = node.as_object() else {
        skips.push(format!("unsupported match {}", compact(node)));
        return;
    };
    if let Some(Value::String(v)) = obj.get("equals") {
        equals.push(v.clone());
        return;
    }
    if let Some(Value::String(v)) = obj.get("starts_with") {
        prefixes.push(v.clone());
        return;
    }
    if let Some(Value::Array(items)) = obj.get("or") {
        for item in items {
            collect_match(item, equals, prefixes, skips);
        }
        return;
    }
    for kind in ["contains", "ends_with", "regex"] {
        if let Some(Value::String(v)) = obj.get(kind) {
            skips.push(format!("{kind} {v:?}"));
            return;
        }
    }
    skips.push(format!("unsupported match {}", compact(node)));
}

fn option_description(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "unconditional".to_string(),
        Some(Value::Object(m)) => m
            .iter()
            .map(|(k, val)| {
                let s = val.as_str().map(str::to_string).unwrap_or_else(|| compact(val));
                format!("{k}={s}")
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(other) => compact(other),
    }
}

fn convert(data: &Value, sha: &str, fetched: &str) -> Result<Imported, String> {
    let providers = data
        .get("providers")
        .and_then(Value::as_array)
        .ok_or("upstream data has no 'providers' list")?;
    let root_obj = data.as_object().ok_or("upstream data is not an object")?;
    if !root_obj.contains_key("units") {
        return Err("upstream data has no 'units' object (expected v3 feed)".to_string());
    }

    let mut skipped = SkipReport::default();
    let mut changed_models = 0usize;
    let mut entries: Vec<((String, String), Value)> = Vec::new();
    let mut exact_names: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut prefix_names: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut total_models = 0usize;

    for pv in providers {
        let p = pv.as_object().ok_or("provider entry is not an object")?;
        let provider_raw = p
            .get("id")
            .and_then(Value::as_str)
            .ok_or("provider has no string 'id'")?;
        let provider = provider_raw.trim().to_ascii_lowercase();
        let source_url = p
            .get("pricing_urls")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .unwrap_or("");
        let models = p
            .get("models")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("provider {provider}: no 'models' list"))?;

        for mv in models {
            total_models += 1;
            let m = mv
                .as_object()
                .ok_or_else(|| format!("provider {provider}: model entry is not an object"))?;
            let id = m
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("provider {provider}: model has no string 'id'"))?;
            let id_lower = id.trim().to_ascii_lowercase();
            let mut equals = Vec::new();
            let mut prefixes_raw = Vec::new();
            let mut clause_skips = Vec::new();
            match m.get("match") {
                Some(node) => collect_match(node, &mut equals, &mut prefixes_raw, &mut clause_skips),
                None => clause_skips.push("missing match".to_string()),
            }
            let mut aliases = BTreeSet::new();
            for e in equals {
                let a = e.trim().to_ascii_lowercase();
                if a.is_empty() || a == id_lower {
                    continue;
                }
                aliases.insert(a);
            }
            let mut prefixes = BTreeSet::new();
            for s in prefixes_raw {
                let p = s.trim().to_ascii_lowercase();
                if p.len() < 3 {
                    clause_skips.push(format!("starts_with {p:?} (shorter than 3 chars)"));
                    continue;
                }
                prefixes.insert(p);
            }

            let Some(prices_val) = m.get("prices") else {
                return Err(format!("{provider}/{id}: missing 'prices'"));
            };
            let mut resolved_date: Option<String> = None;
            let mut ignored_conditions: Vec<String> = Vec::new();
            let price_obj: &Map<String, Value> = match prices_val {
                Value::Object(o) => o,
                Value::Array(items) => {
                    let mut unconditional: Vec<usize> = Vec::new();
                    let mut dated: Vec<(String, usize)> = Vec::new();
                    let mut ambiguous: Option<String> = None;
                    for (idx, item) in items.iter().enumerate() {
                        let o = item
                            .as_object()
                            .ok_or_else(|| format!("{provider}/{id}: prices[{idx}] is not an object"))?;
                        if o.get("prices").and_then(Value::as_object).is_none() {
                            return Err(format!("{provider}/{id}: prices[{idx}] has no 'prices' object"));
                        }
                        match o.get("constraint") {
                            None | Some(Value::Null) => unconditional.push(idx),
                            Some(Value::Object(c)) if c.len() == 1 && c.contains_key("start_date") => {
                                let d = c.get("start_date").and_then(Value::as_str).ok_or_else(|| {
                                    format!("{provider}/{id}: prices[{idx}].constraint.start_date is not a string")
                                })?;
                                if d.len() == 10 {
                                    dated.push((d.to_string(), idx));
                                } else {
                                    ambiguous =
                                        Some(format!("prices[{idx}].constraint.start_date {d:?} is not YYYY-MM-DD"));
                                }
                            }
                            Some(Value::Object(c)) if c.keys().all(|k| k == "start_time" || k == "end_time") => {
                                // Time-of-day conditions are not resolved by a snapshot date.
                                ignored_conditions.push(option_description(o.get("constraint")));
                            }
                            Some(_) => {
                                ambiguous = Some(format!(
                                    "prices[{idx}].constraint {} is not a supported date condition",
                                    option_description(o.get("constraint"))
                                ));
                            }
                        }
                    }
                    if let Some(reason) = ambiguous {
                        skipped
                            .ambiguous_models
                            .push((provider.clone(), id.to_string(), reason));
                        continue;
                    }
                    let active: Vec<&(String, usize)> = dated.iter().filter(|(d, _)| d.as_str() <= fetched).collect();
                    let chosen_idx = if let Some(max) = active.iter().map(|(d, _)| d.as_str()).max() {
                        let tied: Vec<&&(String, usize)> = active.iter().filter(|(d, _)| d.as_str() == max).collect();
                        if tied.len() != 1 {
                            skipped.ambiguous_models.push((
                                provider.clone(),
                                id.to_string(),
                                format!("{} prices share the latest active start_date {max}", tied.len()),
                            ));
                            continue;
                        }
                        resolved_date = Some(max.to_string());
                        changed_models += 1;
                        tied[0].1
                    } else if unconditional.len() == 1 {
                        unconditional[0]
                    } else if unconditional.is_empty() {
                        skipped.ambiguous_models.push((
                            provider.clone(),
                            id.to_string(),
                            format!("no price active at fetched date {fetched}"),
                        ));
                        continue;
                    } else {
                        skipped.ambiguous_models.push((
                            provider.clone(),
                            id.to_string(),
                            format!("{} unconditional price entries", unconditional.len()),
                        ));
                        continue;
                    };
                    for (idx, item) in items.iter().enumerate() {
                        if idx == chosen_idx {
                            continue;
                        }
                        if let Some(c) = item.as_object().and_then(|o| o.get("constraint")) {
                            if !c.is_null() {
                                ignored_conditions.push(option_description(Some(c)));
                            }
                        }
                    }
                    items[chosen_idx]
                        .get("prices")
                        .and_then(Value::as_object)
                        .ok_or_else(|| format!("{provider}/{id}: prices[{chosen_idx}] has no 'prices' object"))?
                }
                _ => return Err(format!("{provider}/{id}: 'prices' must be an object or list")),
            };

            let mut base = RateSet::default();
            let mut long = RateSet::default();
            let mut threshold: Option<u64> = None;
            let mut threshold_conflict = false;
            let mut multiple_tiers = false;
            let mut unsupported_keys = BTreeSet::new();

            for (key, val) in price_obj {
                let Some(kind) = classify_price_key(key) else {
                    unsupported_keys.insert(key.clone());
                    continue;
                };
                let ctx = format!("{provider}/{id}.prices.{key}");
                let (base_s, tier) = parse_price_value(val, &ctx)?;
                base.set(&kind, base_s);
                match tier {
                    TierValue::Flat => {}
                    TierValue::One(start, price) => {
                        match threshold {
                            None => threshold = Some(start),
                            Some(t) if t != start => threshold_conflict = true,
                            Some(_) => {}
                        }
                        long.set(&kind, price);
                    }
                    TierValue::Many => multiple_tiers = true,
                }
            }

            if multiple_tiers {
                skipped.skipped_models.push((
                    provider.clone(),
                    id.to_string(),
                    "multiple price tiers (long_context supports one threshold)".to_string(),
                ));
                continue;
            }
            if threshold_conflict {
                skipped.skipped_models.push((
                    provider.clone(),
                    id.to_string(),
                    "price tiers use more than one threshold".to_string(),
                ));
                continue;
            }
            if base.is_empty() {
                let detail = if unsupported_keys.is_empty() {
                    "no token-rate fields (empty prices)".to_string()
                } else {
                    format!(
                        "no token-rate fields (unsupported keys: {})",
                        unsupported_keys.iter().cloned().collect::<Vec<_>>().join(", ")
                    )
                };
                skipped.skipped_models.push((provider.clone(), id.to_string(), detail));
                continue;
            }

            for clause in clause_skips {
                skipped.match_clauses.push((provider.clone(), id.to_string(), clause));
            }
            if !unsupported_keys.is_empty() {
                skipped.price_keys.push((
                    provider.clone(),
                    id.to_string(),
                    unsupported_keys.iter().cloned().collect::<Vec<_>>().join(", "),
                ));
            }
            if !ignored_conditions.is_empty() {
                let n = ignored_conditions.len();
                skipped.conditionals.push((
                    provider.clone(),
                    id.to_string(),
                    format!("{n} ignored: {}", ignored_conditions.join("; ")),
                ));
            }
            if let Some(date) = &resolved_date {
                skipped
                    .resolved_models
                    .push((provider.clone(), id.to_string(), date.clone()));
            }
            if let Some(Value::Array(variants)) = m.get("price_variants") {
                let mut descriptions = Vec::new();
                for variant in variants {
                    let when = variant.get("when").and_then(Value::as_object);
                    let desc = match when {
                        Some(w) => w
                            .iter()
                            .map(|(k, val)| {
                                let s = val.as_str().map(str::to_string).unwrap_or_else(|| compact(val));
                                format!("{k}={s}")
                            })
                            .collect::<Vec<_>>()
                            .join(","),
                        None => "<no when>".to_string(),
                    };
                    descriptions.push(desc);
                }
                skipped.variants.push((
                    provider.clone(),
                    id.to_string(),
                    format!("{} ignored: {}", descriptions.len(), descriptions.join("; ")),
                ));
            }

            for name in std::iter::once(id_lower.clone()).chain(aliases.iter().cloned()) {
                let prev = exact_names.insert((provider.clone(), name.clone()), id.to_string());
                if let Some(prev) = prev {
                    if prev != id {
                        return Err(format!("duplicate exact model name {provider}/{name}: {prev} vs {id}"));
                    }
                }
            }
            for pre in &prefixes {
                let prev = prefix_names.insert((provider.clone(), pre.clone()), id.to_string());
                if let Some(prev) = prev {
                    if prev != id {
                        return Err(format!("duplicate match prefix {provider}/{pre}: {prev} vs {id}"));
                    }
                }
            }

            let mut obj = Map::new();
            obj.insert("provider".to_string(), Value::String(provider.clone()));
            obj.insert("model".to_string(), Value::String(id.to_string()));
            if !aliases.is_empty() {
                obj.insert(
                    "aliases".to_string(),
                    Value::Array(aliases.iter().cloned().map(Value::String).collect()),
                );
            }
            if !prefixes.is_empty() {
                obj.insert(
                    "match_prefixes".to_string(),
                    Value::Array(prefixes.iter().cloned().map(Value::String).collect()),
                );
            }
            for (k, v) in base.to_map() {
                obj.insert(k, v);
            }
            if let Some(th) = threshold {
                let mut lc = long.to_map();
                lc.insert("threshold".to_string(), json!(th));
                obj.insert("long_context".to_string(), Value::Object(lc));
            }
            if !source_url.is_empty() {
                obj.insert("source_url".to_string(), Value::String(source_url.to_string()));
            }
            obj.insert("checked".to_string(), Value::String(fetched.to_string()));
            entries.push(((provider.clone(), id_lower), Value::Object(obj)));
        }
    }

    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let model_count = entries.len();
    let models: Vec<Value> = entries.into_iter().map(|(_, v)| v).collect();

    let short = sha.get(..12).ok_or("commit sha is shorter than 12 chars")?;
    let snapshot_id = format!("genai-prices-{short}");
    let source = format!("{REPO_URL}/blob/{sha}/{DATA_PATH}");

    let mut snapshot = Map::new();
    snapshot.insert("id".to_string(), Value::String(snapshot_id));
    snapshot.insert("source".to_string(), Value::String(source));
    snapshot.insert("fetched".to_string(), Value::String(fetched.to_string()));

    let mut anthropic_tiers = Map::new();
    anthropic_tiers.insert("batch".to_string(), Value::String("0.5".to_string()));
    let mut tier_multipliers = Map::new();
    tier_multipliers.insert("anthropic".to_string(), Value::Object(anthropic_tiers));

    let mut root = Map::new();
    root.insert("schema".to_string(), Value::String("cogsbeacon/pricing@1".to_string()));
    root.insert("snapshot".to_string(), Value::Object(snapshot));
    root.insert("currency".to_string(), Value::String("USD".to_string()));
    root.insert("tier_multipliers".to_string(), Value::Object(tier_multipliers));
    root.insert("models".to_string(), Value::Array(models));

    Ok(Imported {
        pricing: Value::Object(root),
        skipped,
        total_models,
        model_count,
        changed_models,
    })
}

fn md_cell(s: &str) -> String {
    s.replace('|', "\\|")
        .replace(['\n', '\r'], " ")
        .replace('`', "'")
        .replace(']', "\\]")
        .replace('[', "\\[")
        .replace("](", "]\\(")
}

fn push_section(out: &mut String, title: &str, headers: &[&str], rows: &[(String, String, String)]) {
    let _ = writeln!(out, "## {title}\n");
    if rows.is_empty() {
        out.push_str("None.\n\n");
        return;
    }
    let _ = writeln!(out, "| {} |", headers.join(" | "));
    let _ = writeln!(out, "|{}|", headers.iter().map(|_| "---").collect::<Vec<_>>().join("|"));
    for (provider, model, detail) in rows {
        let _ = writeln!(
            out,
            "| {} | {} | {} |",
            md_cell(provider),
            md_cell(model),
            md_cell(detail)
        );
    }
    out.push('\n');
}

fn sorted_rows(rows: &[(String, String, String)]) -> Vec<(String, String, String)> {
    let mut v = rows.to_vec();
    v.sort();
    v
}

fn render_skipped(imported: &Imported, sha: &str, fetched: &str) -> String {
    let mut out = String::new();
    out.push_str("# Pricing import report (H3/F1)\n\n");
    let _ = writeln!(
        out,
        "Generated by `examples/import_genai_prices.rs` from `pydantic/genai-prices` commit `{sha}`, file `{DATA_PATH}`, fetched `{fetched}`.\n"
    );
    let _ = writeln!(
        out,
        "Imported **{}** of **{}** upstream models.\n",
        imported.model_count, imported.total_models
    );
    let skipped_models = sorted_rows(&imported.skipped.skipped_models);
    let clauses = sorted_rows(&imported.skipped.match_clauses);
    let keys = sorted_rows(&imported.skipped.price_keys);
    let conds = sorted_rows(&imported.skipped.conditionals);
    let variants = sorted_rows(&imported.skipped.variants);
    let resolved = sorted_rows(&imported.skipped.resolved_models);
    let ambiguous = sorted_rows(&imported.skipped.ambiguous_models);

    let no_rate = skipped_models
        .iter()
        .filter(|r| r.2.starts_with("no token-rate fields"))
        .count();
    let multi = skipped_models
        .iter()
        .filter(|r| r.2.starts_with("multiple price tiers"))
        .count();
    let conflict = skipped_models
        .iter()
        .filter(|r| r.2.starts_with("price tiers use more than one threshold"))
        .count();
    let unconditional = skipped_models
        .iter()
        .filter(|r| r.2.starts_with("no unconditional"))
        .count();

    out.push_str("Summary:\n\n");
    let _ = writeln!(
        out,
        "- skipped models: {} (no token rate: {no_rate}; multiple tiers: {multi}; threshold conflict: {conflict}; no unconditional price: {unconditional})",
        skipped_models.len()
    );
    let _ = writeln!(out, "- skipped match clauses: {}", clauses.len());
    let _ = writeln!(out, "- models with unsupported price keys: {}", keys.len());
    let _ = writeln!(out, "- models with ignored conditional price entries: {}", conds.len());
    let _ = writeln!(
        out,
        "- models with ignored request-context price variants: {}",
        variants.len()
    );
    let _ = writeln!(
        out,
        "- models changed by conditional resolution (latest active `start_date`): {}",
        imported.changed_models
    );
    let _ = writeln!(out, "- models omitted as ambiguous: {}\n", ambiguous.len());
    let _ = writeln!(
        out,
        "**Conditional resolution:** a `prices[]` entry with `constraint.start_date <= {fetched}` is active; the active entry with the latest `start_date` replaces the unconditional entry (F1, SPEC 5.1). Ties, unknown constraint forms and missing unique active prices omit the model. Time-of-day constraints (`start_time`/`end_time`) are not date-resolvable and are listed as ignored. The {} imported models whose price was overridden are listed at the end of this file; a model whose dated entry is itself unsupported is listed under Skipped models.\n",
        resolved.len()
    );
    out.push_str(
        "Policy: an upstream model id is always imported as the exact `model` name. A skipped `match`\n\
         clause only removes that matcher; a skipped price key only leaves that rate class unset.\n\
         Models with no cogsbeacon-representable token rate were not imported. Structured\n\
         request-context `price_variants` are not imported; only the provider-wide multipliers in\n\
         `tier_multipliers` are applied.\n\n",
    );
    push_section(
        &mut out,
        "Skipped models",
        &["Provider", "Model", "Reason"],
        &skipped_models,
    );
    push_section(
        &mut out,
        "Skipped match clauses (models were still imported by id and by the kept clauses)",
        &["Provider", "Model", "Clause"],
        &clauses,
    );
    push_section(
        &mut out,
        "Unsupported price keys (models were still imported; these rate classes stay unset)",
        &["Provider", "Model", "Keys"],
        &keys,
    );
    push_section(
        &mut out,
        "Ignored conditional price entries",
        &["Provider", "Model", "Ignored entries"],
        &conds,
    );
    push_section(
        &mut out,
        "Ignored request-context price variants",
        &["Provider", "Model", "Variants"],
        &variants,
    );
    push_section(
        &mut out,
        "Resolved start_date conditional entries (latest active start_date <= fetched)",
        &["Provider", "Model", "Selected start_date"],
        &resolved,
    );
    push_section(
        &mut out,
        "Omitted ambiguous price entries",
        &["Provider", "Model", "Reason"],
        &ambiguous,
    );
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}
