// SPDX-License-Identifier: Apache-2.0
//! Cross-check the bundled genai-prices snapshot against LiteLLM's pricing file.
//!
//! Usage: cargo run --example crosscheck_litellm -- [--commit <sha>] [--data data/pricing.json]
//!          [--out docs/dev/PRICING_DIFFS.md] [--file local_litellm.json]
//!
//! Defaults to the pinned LiteLLM commit referenced by docs/sources/H3.md.
//! All rates are compared in USD per 1M tokens. An explicit 0 is a real price.

use rust_decimal::Decimal;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::str::FromStr;

const PINNED_LITELLM_COMMIT: &str = "f2e4a55c6a76cbeaa40993bba1306af6976609c1";
const LITELLM_REPO: &str = "https://github.com/BerriAI/litellm";
const LITELLM_PATH: &str = "model_prices_and_context_window.json";
const DATA_PATH: &str = "data/pricing.json";
const OUT_PATH: &str = "docs/dev/PRICING_DIFFS.md";

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(2);
    }
}

fn usage() {
    println!(
        "usage: crosscheck_litellm [--commit <sha>] [--data <snapshot.json>] [--out <report.md>] [--file <litellm.json>]"
    );
    println!("  --commit  LiteLLM commit (default: pinned {PINNED_LITELLM_COMMIT})");
    println!("  --data    cogsbeacon snapshot (default: {DATA_PATH})");
    println!("  --out     markdown report (default: {OUT_PATH})");
    println!("  --file    read a local LiteLLM JSON instead of downloading at --commit");
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut commit = PINNED_LITELLM_COMMIT.to_string();
    let mut data_path = DATA_PATH.to_string();
    let mut out_path = OUT_PATH.to_string();
    let mut local_file: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--commit" => {
                i += 1;
                commit = args.get(i).ok_or("--commit needs a value")?.clone();
            }
            "--data" => {
                i += 1;
                data_path = args.get(i).ok_or("--data needs a value")?.clone();
            }
            "--out" => {
                i += 1;
                out_path = args.get(i).ok_or("--out needs a value")?.clone();
            }
            "--file" => {
                i += 1;
                local_file = Some(args.get(i).ok_or("--file needs a value")?.clone());
            }
            "-h" | "--help" => {
                usage();
                return Ok(());
            }
            other => return Err(format!("unknown argument '{other}' (try --help)")),
        }
        i += 1;
    }
    if commit.len() != 40 || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("--commit must be a 40-char commit sha, got {commit:?}"));
    }

    let snapshot_bytes = std::fs::read(&data_path).map_err(|e| format!("read {data_path}: {e}"))?;
    let snapshot: Value =
        serde_json::from_slice(&snapshot_bytes).map_err(|e| format!("{data_path}: invalid JSON: {e}"))?;
    let snapshot_id = snapshot
        .pointer("/snapshot/id")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();
    let models = snapshot
        .get("models")
        .and_then(Value::as_array)
        .ok_or("snapshot has no 'models' list")?;

    let litellm_bytes = match &local_file {
        Some(path) => std::fs::read(path).map_err(|e| format!("read {path}: {e}"))?,
        None => {
            let url = format!("https://raw.githubusercontent.com/BerriAI/litellm/{commit}/{LITELLM_PATH}");
            http_get(&url)?
        }
    };
    let litellm: Value = serde_json::from_slice(&litellm_bytes).map_err(|e| format!("LiteLLM JSON: {e}"))?;
    let index = index_litellm(&litellm)?;

    let mut stats = BTreeMap::<String, ProviderStat>::new();
    let mut diffs: Vec<DiffRow> = Vec::new();
    let mut matched_models = 0usize;
    let mut compared_fields = 0usize;
    let mut compared_long_fields = 0usize;

    for mv in models {
        let m = mv.as_object().ok_or("snapshot model entry is not an object")?;
        if let Some(tier) = m.get("service_tier").and_then(Value::as_str) {
            if tier != "default" {
                continue;
            }
        }
        let provider = m
            .get("provider")
            .and_then(Value::as_str)
            .ok_or("snapshot model entry has no provider")?;
        let model = m
            .get("model")
            .and_then(Value::as_str)
            .ok_or("snapshot model entry has no model")?;
        let stat = stats.entry(provider.to_string()).or_default();
        stat.snapshot_models += 1;
        let candidates = index.get(&model.to_ascii_lowercase());
        let Some(entry) = candidates.and_then(|v| v.iter().find(|e| provider_matches(provider, &e.provider))) else {
            continue;
        };
        matched_models += 1;
        stat.matched_models += 1;

        let mut compared_here = 0usize;
        for (field, attr, ll_field) in [
            ("input", "input", "input_cost_per_token"),
            ("output", "output", "output_cost_per_token"),
            ("cache_read", "cache_read", "cache_read_input_token_cost"),
        ] {
            if let (Some(a), Some(b)) = (opt_decimal(m.get(attr))?, entry.fields.get(ll_field)) {
                compared_fields += 1;
                compared_here += 1;
                if let Some(row) = diff_row(provider, model, field, a, *b) {
                    diffs.push(row);
                }
            }
        }
        if let Some(writes) = m.get("cache_write").and_then(Value::as_object) {
            if let Some(a) = opt_decimal(writes.get("default"))? {
                if let Some(b) = entry.fields.get("cache_creation_input_token_cost") {
                    compared_fields += 1;
                    compared_here += 1;
                    if let Some(row) = diff_row(provider, model, "cache_write.default", a, *b) {
                        diffs.push(row);
                    }
                }
            }
            if let Some(a) = opt_decimal(writes.get("1h"))? {
                if let Some(b) = entry.fields.get("cache_creation_input_token_cost_above_1hr") {
                    compared_fields += 1;
                    compared_here += 1;
                    if let Some(row) = diff_row(provider, model, "cache_write.1h", a, *b) {
                        diffs.push(row);
                    }
                }
            }
        }

        if let Some(lc) = m.get("long_context").and_then(Value::as_object) {
            if let Some(threshold) = lc.get("threshold").and_then(Value::as_u64) {
                if let Some(suffix) = above_suffix(threshold) {
                    for (label, attr, ll_base) in [
                        ("long_context.input", "input", "input_cost_per_token"),
                        ("long_context.output", "output", "output_cost_per_token"),
                        ("long_context.cache_read", "cache_read", "cache_read_input_token_cost"),
                    ] {
                        if let (Some(a), Some(b)) = (
                            opt_decimal(lc.get(attr))?,
                            entry.fields.get(&format!("{ll_base}_above_{suffix}")),
                        ) {
                            compared_fields += 1;
                            compared_long_fields += 1;
                            compared_here += 1;
                            if let Some(row) = diff_row(provider, model, label, a, *b) {
                                diffs.push(row);
                            }
                        }
                    }
                    if let Some(writes) = lc.get("cache_write").and_then(Value::as_object) {
                        if let Some(a) = opt_decimal(writes.get("default"))? {
                            if let Some(b) = entry
                                .fields
                                .get(&format!("cache_creation_input_token_cost_above_{suffix}"))
                            {
                                compared_fields += 1;
                                compared_long_fields += 1;
                                compared_here += 1;
                                if let Some(row) = diff_row(provider, model, "long_context.cache_write.default", a, *b)
                                {
                                    diffs.push(row);
                                }
                            }
                        }
                        if let Some(a) = opt_decimal(writes.get("1h"))? {
                            if let Some(b) = entry
                                .fields
                                .get(&format!("cache_creation_input_token_cost_above_1hr_above_{suffix}"))
                            {
                                compared_fields += 1;
                                compared_long_fields += 1;
                                compared_here += 1;
                                if let Some(row) = diff_row(provider, model, "long_context.cache_write.1h", a, *b) {
                                    diffs.push(row);
                                }
                            }
                        }
                    }
                }
            }
        }
        stat.compared_fields += compared_here;
    }

    diffs.sort();
    for row in &diffs {
        stats.entry(row.provider.clone()).or_default().diffs += 1;
    }

    let mut report = String::new();
    report.push_str("# Pricing cross-check: genai-prices vs LiteLLM\n\n");
    let _ = writeln!(
        report,
        "- Snapshot: `{snapshot_id}` (`{data_path}`)\n- LiteLLM: [`{LITELLM_PATH}`]({LITELLM_REPO}/blob/{commit}/{LITELLM_PATH}) at commit `{commit}`\n- Matching: exact, case-insensitive snapshot `model` id against the LiteLLM key; aliases and `match_prefixes` are not used; the LiteLLM `litellm_provider` must be in the same provider family as the snapshot provider.\n- Rates: USD per 1,000,000 tokens (LiteLLM per-token numbers are multiplied by 1,000,000).\n- Difference: `|snapshot - litellm| / max(|snapshot|, |litellm|) * 100`. Rows strictly greater than 1% are listed. An explicit `0` is a real price and is compared as such.\n- Field map: `cache_write.default` <- `cache_creation_input_token_cost`; `cache_write.1h` <- `cache_creation_input_token_cost_above_1hr`; long context <- `*_above_<N>k_tokens` (1h write: `*_above_1hr_above_<N>k_tokens`). Missing fields on either side are not scored.\n"
    );
    report.push_str("\n## Summary\n\n");
    let _ = writeln!(
        report,
        "Matched **{matched_models}** of **{}** snapshot model entries; compared **{compared_fields}** fields (of which **{compared_long_fields}** long-context fields); **{}** rows differ by more than 1%.\n",
        models.len(),
        diffs.len()
    );
    report.push_str(
        "| Provider | Snapshot entries | Matched | Fields compared | Rows > 1% |\n|---|---:|---:|---:|---:|\n",
    );
    for (provider, stat) in &stats {
        let _ = writeln!(
            report,
            "| {} | {} | {} | {} | {} |",
            md_cell(provider),
            stat.snapshot_models,
            stat.matched_models,
            stat.compared_fields,
            stat.diffs
        );
    }
    report.push_str("\n## Differences > 1%\n\n");
    if diffs.is_empty() {
        report.push_str("None.\n");
    } else {
        report.push_str("| Provider | Model | Field | Snapshot | LiteLLM | Diff % |\n|---|---|---|---:|---:|---:|\n");
        for row in &diffs {
            let _ = writeln!(
                report,
                "| {} | {} | {} | {} | {} | {} |",
                md_cell(&row.provider),
                md_cell(&row.model),
                md_cell(&row.field),
                row.snapshot.normalize(),
                row.litellm.normalize(),
                row.pct.round_dp(2)
            );
        }
    }
    std::fs::write(&out_path, report.as_bytes()).map_err(|e| format!("write {out_path}: {e}"))?;

    println!(
        "matched {matched_models}/{} models, compared {compared_fields} fields, {} differences > 1%",
        models.len(),
        diffs.len()
    );
    println!("wrote {out_path}");
    Ok(())
}

fn http_get(url: &str) -> Result<Vec<u8>, String> {
    let req = ureq::get(url).header("User-Agent", "cogsbeacon-h3-crosscheck/0.1");
    let mut resp = req.call().map_err(|e| format!("GET {url}: {e}"))?;
    resp.body_mut()
        .read_to_vec()
        .map_err(|e| format!("GET {url}: read body: {e}"))
}

struct LlEntry {
    provider: String,
    fields: BTreeMap<String, Decimal>,
    #[allow(dead_code)]
    key: String,
}

fn json_decimal(s: &str) -> Result<Decimal, String> {
    let d = if s.contains('e') || s.contains('E') {
        Decimal::from_scientific(s)
    } else {
        Decimal::from_str(s)
    }
    .map_err(|_| format!("bad number {s:?}"))?;
    Ok(d)
}

fn index_litellm(root: &Value) -> Result<BTreeMap<String, Vec<LlEntry>>, String> {
    let obj = root.as_object().ok_or("LiteLLM file is not an object")?;
    let mut out: BTreeMap<String, Vec<LlEntry>> = BTreeMap::new();
    for (key, value) in obj {
        let Some(m) = value.as_object() else {
            continue;
        };
        let provider = m
            .get("litellm_provider")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let mut fields = BTreeMap::new();
        for (name, val) in m {
            if !name.contains("cost") {
                continue;
            }
            match val {
                Value::Number(n) => {
                    let d = json_decimal(&n.to_string())?;
                    fields.insert(name.clone(), (d * Decimal::from(1_000_000)).normalize());
                }
                Value::String(s) => {
                    if let Ok(d) = json_decimal(s) {
                        fields.insert(name.clone(), (d * Decimal::from(1_000_000)).normalize());
                    }
                }
                _ => {}
            }
        }
        out.entry(key.to_ascii_lowercase()).or_default().push(LlEntry {
            provider,
            fields,
            key: key.clone(),
        });
    }
    for v in out.values_mut() {
        v.sort_by(|a, b| a.key.cmp(&b.key));
    }
    Ok(out)
}

fn provider_matches(snapshot: &str, litellm: &str) -> bool {
    let s = snapshot.to_ascii_lowercase();
    let l = litellm.to_ascii_lowercase();
    match s.as_str() {
        "openai" => l == "openai" || l == "text-completion-openai",
        "anthropic" => l == "anthropic",
        "google" => l == "gemini" || l.starts_with("vertex_ai"),
        "deepseek" => l == "deepseek",
        "aws" => l.starts_with("bedrock"),
        "azure" => l.starts_with("azure"),
        "x-ai" => l == "xai",
        "mistral" => l == "mistral",
        "groq" => l == "groq",
        "cohere" => l.starts_with("cohere"),
        "together" => l == "together_ai",
        "fireworks" => l == "fireworks_ai",
        "novita" => l == "novita",
        "perplexity" => l == "perplexity",
        "openrouter" => l == "openrouter",
        "github-copilot" => l == "github_copilot",
        "databricks" => l == "databricks",
        "cloudflare" => l == "cloudflare",
        "baseten" => l == "baseten",
        "modal" => l == "modal",
        "voyageai" => l == "voyage_ai",
        other => l == other,
    }
}

fn opt_decimal(v: Option<&Value>) -> Result<Option<Decimal>, String> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => {
            let d = json_decimal(s.trim())?;
            Ok(Some(d.normalize()))
        }
        Some(Value::Number(n)) => {
            let d = json_decimal(&n.to_string())?;
            Ok(Some(d.normalize()))
        }
        Some(other) => Err(format!("expected number, got {other}")),
    }
}

fn above_suffix(threshold: u64) -> Option<String> {
    if threshold % 1000 == 0 {
        Some(format!("{}k_tokens", threshold / 1000))
    } else {
        None
    }
}

fn diff_row(provider: &str, model: &str, field: &str, snapshot: Decimal, litellm: Decimal) -> Option<DiffRow> {
    let a = snapshot.normalize();
    let b = litellm.normalize();
    if a == b {
        return None;
    }
    let max = a.abs().max(b.abs());
    let pct = if max.is_zero() {
        Decimal::ZERO
    } else {
        ((a - b).abs() / max * Decimal::from(100)).normalize()
    };
    if pct > Decimal::ONE {
        Some(DiffRow {
            provider: provider.to_string(),
            model: model.to_string(),
            field: field.to_string(),
            snapshot: a,
            litellm: b,
            pct,
        })
    } else {
        None
    }
}

#[derive(Default)]
struct ProviderStat {
    snapshot_models: usize,
    matched_models: usize,
    compared_fields: usize,
    diffs: usize,
}

#[derive(Ord, PartialOrd, Eq, PartialEq)]
struct DiffRow {
    provider: String,
    model: String,
    field: String,
    snapshot: Decimal,
    litellm: Decimal,
    pct: Decimal,
}

fn md_cell(s: &str) -> String {
    s.replace('|', "\\|").replace(['\n', '\r'], " ").replace('`', "'")
}
