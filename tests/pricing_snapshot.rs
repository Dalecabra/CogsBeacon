// SPDX-License-Identifier: Apache-2.0
//! Checks for the bundled real pricing snapshot.
//!
//! The spot-check values below were read from the providers' own pricing pages
//! on 2026-12-17; the URLs, quotes and the full comparison are in
//! `docs/sources/H3.md`. A failure here means the snapshot and the provider
//! page disagree: that is a finding for the lead, not something to paper over.

use cogsbeacon::pricing::{PriceBook, load_pricebook_bytes};
use rust_decimal::Decimal;
use serde_json::Value;
use std::str::FromStr;

const BUNDLED: &[u8] = include_bytes!("../data/pricing.json");

fn book() -> PriceBook {
    load_pricebook_bytes(BUNDLED, "data/pricing.json").expect("bundled pricing snapshot must load")
}

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).expect("test decimal literal")
}

fn rate(actual: Option<Decimal>, expected: &str, what: &str) {
    assert_eq!(actual, Some(dec(expected)), "{what} should be {expected} USD/1M");
}

#[test]
fn bundled_snapshot_loads_and_has_at_least_50_models() {
    let root: Value = serde_json::from_slice(BUNDLED).expect("snapshot is valid JSON");
    assert_eq!(root.get("schema").and_then(Value::as_str), Some("cogsbeacon/pricing@1"));
    assert_eq!(root.get("currency").and_then(Value::as_str), Some("USD"));
    let models = root
        .get("models")
        .and_then(Value::as_array)
        .expect("snapshot has a models list");
    assert!(models.len() >= 50, "snapshot has only {} models", models.len());
    let snapshot_id = root
        .pointer("/snapshot/id")
        .and_then(Value::as_str)
        .expect("snapshot.id");
    assert!(snapshot_id.starts_with("genai-prices-"), "snapshot id is {snapshot_id}");

    let pricebook = book();
    assert_eq!(
        pricebook.meta().get("snapshot_id").map(String::as_str),
        Some(snapshot_id)
    );
    let (hit, multiplier, why) = pricebook.lookup("openai", "gpt-5.4", "default");
    assert!(hit.is_some(), "freshly loaded snapshot lookup failed: {why:?}");
    assert_eq!(multiplier, Decimal::ONE);
}

#[test]
fn spot_checks_match_provider_pricing_pages_2026_12_17() {
    let pricebook = book();

    // OpenAI, https://developers.openai.com/api/docs/pricing (accessed 2026-12-17):
    // gpt-5.4 Standard $2.50 input / $15.00 output / $0.25 cached input;
    // above 272,000 input tokens: $5.00 / $22.50 / $0.50.
    let p = pricebook.lookup("openai", "gpt-5.4", "default").0.expect("gpt-5.4");
    rate(p.rates.input, "2.5", "openai/gpt-5.4 input");
    rate(p.rates.output, "15", "openai/gpt-5.4 output");
    rate(p.rates.cache_read, "0.25", "openai/gpt-5.4 cache_read");
    assert_eq!(p.long_context_threshold, Some(272_000));
    let long = p.rates_for(272_001);
    rate(long.input, "5", "openai/gpt-5.4 long input");
    rate(long.output, "22.5", "openai/gpt-5.4 long output");
    rate(long.cache_read, "0.5", "openai/gpt-5.4 long cache_read");
    assert_eq!(p.rates_for(272_000).input, Some(dec("2.5")));

    // OpenAI, same page: gpt-5.4-mini Standard $0.75 input / $4.50 output / $0.075 cached.
    let p = pricebook
        .lookup("openai", "gpt-5.4-mini", "default")
        .0
        .expect("gpt-5.4-mini");
    rate(p.rates.input, "0.75", "openai/gpt-5.4-mini input");
    rate(p.rates.output, "4.5", "openai/gpt-5.4-mini output");
    rate(p.rates.cache_read, "0.075", "openai/gpt-5.4-mini cache_read");
    assert_eq!(p.long_context_threshold, None);

    // Anthropic, https://platform.claude.com/docs/en/about-claude/pricing
    // (accessed 2026-12-17): Claude Opus 5.5 $4 input / $20 output, 5m writes $5,
    // 1h writes $8, hits $0.20 per MTok.
    let p = pricebook
        .lookup("anthropic", "claude-opus-5-5", "default")
        .0
        .expect("claude-opus-5-5");
    rate(p.rates.input, "4", "anthropic/claude-opus-5-5 input");
    rate(p.rates.output, "20", "anthropic/claude-opus-5-5 output");
    rate(p.rates.cache_read, "0.2", "anthropic/claude-opus-5-5 cache_read");
    assert_eq!(p.rates.write_rate("5m"), Some(dec("5")));
    assert_eq!(p.rates.write_rate("1h"), Some(dec("8")));
    assert_eq!(p.long_context_threshold, None);

    // Anthropic, same page: Claude Haiku 5.5 $0.10 input / $0.50 output /
    // $0.125 5m writes / $0.20 1h writes / $0.01 hits up to 100,000 tokens;
    // over 100,000 tokens $0.50 / $2.50 / $0.625 / $1 / $0.05.
    let p = pricebook
        .lookup("anthropic", "claude-haiku-5-5", "default")
        .0
        .expect("claude-haiku-5-5");
    rate(p.rates.input, "0.1", "anthropic/claude-haiku-5-5 input");
    rate(p.rates.output, "0.5", "anthropic/claude-haiku-5-5 output");
    rate(p.rates.cache_read, "0.01", "anthropic/claude-haiku-5-5 cache_read");
    assert_eq!(p.rates.write_rate("5m"), Some(dec("0.125")));
    assert_eq!(p.rates.write_rate("1h"), Some(dec("0.2")));
    assert_eq!(p.long_context_threshold, Some(100_000));
    let long = p.rates_for(100_001);
    rate(long.input, "0.5", "anthropic/claude-haiku-5-5 long input");
    rate(long.output, "2.5", "anthropic/claude-haiku-5-5 long output");
    rate(long.cache_read, "0.05", "anthropic/claude-haiku-5-5 long cache_read");
    assert_eq!(long.write_rate("5m"), Some(dec("0.625")));
    assert_eq!(long.write_rate("1h"), Some(dec("1")));
    assert_eq!(p.rates_for(100_000).input, Some(dec("0.1")));

    // Google, https://aistudio.google.com/docs/pricing (accessed 2026-12-17):
    // Gemini 3.1 Pro Preview $2.00 input / $12.00 output / $0.20 cache up to
    // 200k tokens; over 200k tokens $4.00 / $18.00 / $0.40.
    let p = pricebook
        .lookup("google", "gemini-3.1-pro-preview", "default")
        .0
        .expect("gemini-3.1-pro-preview");
    rate(p.rates.input, "2", "google/gemini-3.1-pro-preview input");
    rate(p.rates.output, "12", "google/gemini-3.1-pro-preview output");
    rate(p.rates.cache_read, "0.2", "google/gemini-3.1-pro-preview cache_read");
    assert_eq!(p.long_context_threshold, Some(200_000));
    let long = p.rates_for(200_001);
    rate(long.input, "4", "google/gemini-3.1-pro-preview long input");
    rate(long.output, "18", "google/gemini-3.1-pro-preview long output");
    rate(long.cache_read, "0.4", "google/gemini-3.1-pro-preview long cache_read");

    // Google, same page: Gemini 3.8 Flash $0.75 input / $3.75 output /
    // $0.075 context caching through 2026-12-31.
    let p = pricebook
        .lookup("google", "gemini-3.8-flash", "default")
        .0
        .expect("gemini-3.8-flash");
    rate(p.rates.input, "0.75", "google/gemini-3.8-flash input");
    rate(p.rates.output, "3.75", "google/gemini-3.8-flash output");
    rate(p.rates.cache_read, "0.075", "google/gemini-3.8-flash cache_read");
    assert_eq!(p.long_context_threshold, None);

    // DeepSeek, https://api-docs.deepseek.com/quick_start/pricing (accessed
    // 2026-12-17): deepseek-flash OFF-PEAK cache hit $0.003, cache miss
    // $0.15, output $0.6 per 1M. The snapshot's unconditional entry carries
    // the off-peak column; peak/off-peak time conditions are not imported.
    let p = pricebook
        .lookup("deepseek", "deepseek-flash", "default")
        .0
        .expect("deepseek-flash");
    rate(p.rates.input, "0.15", "deepseek/deepseek-flash input");
    rate(p.rates.output, "0.6", "deepseek/deepseek-flash output");
    rate(p.rates.cache_read, "0.003", "deepseek/deepseek-flash cache_read");
    assert_eq!(p.long_context_threshold, None);

    // AWS Bedrock, https://aws.amazon.com/bedrock/pricing/ and its price list
    // (accessed 2026-12-17): Amazon Nova Pro, us-east-1 on-demand: input
    // $0.0008/1K = $0.80/1M, output $0.0032/1K = $3.20/1M, cache read
    // $0.0002/1K = $0.20/1M.
    let p = pricebook
        .lookup("aws", "amazon.nova-pro-v1:0", "default")
        .0
        .expect("amazon.nova-pro-v1:0");
    rate(p.rates.input, "0.8", "aws/amazon.nova-pro-v1:0 input");
    rate(p.rates.output, "3.2", "aws/amazon.nova-pro-v1:0 output");
    rate(p.rates.cache_read, "0.2", "aws/amazon.nova-pro-v1:0 cache_read");
    assert_eq!(p.long_context_threshold, None);
}

#[test]
fn only_anthropic_batch_multiplier_is_known() {
    let pricebook = book();
    let (hit, multiplier, why) = pricebook.lookup("anthropic", "claude-opus-5-5", "batch");
    assert!(hit.is_some(), "batch lookup failed: {why:?}");
    assert_eq!(multiplier, dec("0.5"));

    // Unknown tiers stay unpriced on purpose; no multiplier is invented.
    let (hit, _, why) = pricebook.lookup("anthropic", "claude-opus-5-5", "priority");
    assert!(hit.is_none());
    assert!(why.is_some());
    let (hit, _, _) = pricebook.lookup("openai", "gpt-5.4", "batch");
    assert!(hit.is_none());
}
