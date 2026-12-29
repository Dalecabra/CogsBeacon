// SPDX-License-Identifier: Apache-2.0
//! FinOps FOCUS v1.2 CSV export (`cogsbeacon focus`, docs/SPEC.md §15.3).
//!
//! Every exported column name is grounded in `docs/sources/Y3.md` (S-Y3-01..S-Y3-16).
//! Deterministic row ordering, exact `rust_decimal` costs, zero prompt/response text.

use crate::analyze::priced_usage;
use crate::error::{Error, Result};
use crate::inputs::LoadedInput;
use crate::jsonutil::dval;
use crate::pricing::{PriceBook, million};
use crate::timeutil::format_iso_secs;
use rust_decimal::Decimal;
use serde_json::{Map, Value, json};

pub const FOCUS_HEADERS: [&str; 16] = [
    "BillingCurrency",
    "BilledCost",
    "EffectiveCost",
    "ChargeCategory",
    "ChargePeriodStart",
    "ChargePeriodEnd",
    "ConsumedQuantity",
    "ConsumedUnit",
    "PricingQuantity",
    "PricingUnit",
    "ProviderName",
    "ServiceCategory",
    "ServiceName",
    "SkuId",
    "RegionId",
    "Tags",
];

#[derive(Debug, Clone)]
pub struct FocusExport {
    pub csv: String,
    pub rows: usize,
    pub unpriced_records: u64,
}

fn decimal_str(d: Decimal) -> String {
    dval(d)
        .as_str()
        .map(ToString::to_string)
        .unwrap_or_else(|| d.to_string())
}

fn spreadsheet_text(s: &str) -> String {
    if s.starts_with(['=', '+', '-', '@', '\t', '\r', '\n']) {
        format!("'{}", crate::render::clean_text(s))
    } else {
        crate::render::clean_text(s)
    }
}

/// Export priced usage records as a deterministic FinOps FOCUS v1.2 CSV.
pub fn export_focus_csv(usage: &[LoadedInput], book: &PriceBook) -> Result<FocusExport> {
    let (priced, unpriced) = priced_usage(usage, book)?;
    let unpriced_records: u64 = unpriced.values().map(|(_, n)| *n).sum();

    let mut wtr = csv::WriterBuilder::new().from_writer(Vec::new());
    wtr.write_record(FOCUS_HEADERS)
        .map_err(|e| Error::input(format!("focus csv header error: {e}")))?;

    let mut rows = 0usize;
    for p in priced {
        let Some(cost) = p.cost else { continue };
        let r = p.record;
        let cost_str = decimal_str(cost);
        let start = format_iso_secs(r.ts);
        let end_ts = match r.latency_ms {
            Some(ms) if ms > 0 => {
                r.ts.saturating_add(i64::try_from(ms.saturating_mul(1_000)).unwrap_or(i64::MAX))
            }
            _ => r.ts,
        };
        let end = format_iso_secs(end_ts);
        let total_tokens = r.input_tokens_total().saturating_add(r.output_tokens);
        let pricing_qty = Decimal::from(total_tokens) / million();
        let sku_id = format!("{}/{}:{}", r.provider, r.model, r.service_tier);
        let region = r.region.as_deref().unwrap_or("");

        let mut tags = Map::new();
        if let Some(ft) = &r.feature_tag {
            tags.insert("feature_tag".to_string(), json!(crate::render::clean_text(ft)));
        }
        tags.insert("status".to_string(), json!(r.status.as_str()));
        let tags_json = serde_json::to_string(&Value::Object(tags))
            .map_err(|e| Error::input(format!("focus tags json error: {e}")))?;

        wtr.write_record([
            "USD",
            cost_str.as_str(),
            cost_str.as_str(),
            "Usage",
            start.as_str(),
            end.as_str(),
            &total_tokens.to_string(),
            "Tokens",
            &pricing_qty.normalize().to_string(),
            "1M Tokens",
            &spreadsheet_text(&r.provider),
            "AI and Machine Learning",
            "LLM Inference",
            &spreadsheet_text(&sku_id),
            &spreadsheet_text(region),
            tags_json.as_str(),
        ])
        .map_err(|e| Error::input(format!("focus csv write error: {e}")))?;
        rows += 1;
    }

    let bytes = wtr
        .into_inner()
        .map_err(|e| Error::input(format!("focus csv flush error: {e}")))?;
    let csv = String::from_utf8(bytes).map_err(|e| Error::input(format!("focus csv utf8 error: {e}")))?;
    Ok(FocusExport {
        csv,
        rows,
        unpriced_records,
    })
}
