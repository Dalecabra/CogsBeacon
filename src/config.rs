// SPDX-License-Identifier: Apache-2.0
//! `.cogsbeacon.toml` loader. Unknown sections and keys are errors so a typo never silently disables a gate.

use crate::error::{Error, Result};
use crate::jsonutil::{canonical, dec_str, parse_decimal, sha256_text};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct Gates {
    pub max_delta_monthly_usd: Option<Decimal>,
    pub max_cost_per_success_increase_pct: Option<Decimal>,
    pub max_waste_pct: Option<Decimal>,
    pub fail_on_unpriced: bool,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub retry_window_seconds: u64,
    pub cache_min_input_tokens: u64,
    pub cache_min_repeats: u64,
    pub cache_savings_low: Decimal,
    pub cache_savings_high: Decimal,
    pub bloat_min_group: u64,
    pub max_spans_per_trace: u64,
    pub window_days: Option<u64>,
    pub monthly_revenue_usd: Option<Decimal>,
    pub monthly_successes: Option<u64>,
    pub monthly_requests: Option<u64>,
    pub gates: Gates,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            retry_window_seconds: 120,
            cache_min_input_tokens: 1024,
            cache_min_repeats: 3,
            cache_savings_low: Decimal::new(41, 2),
            cache_savings_high: Decimal::new(80, 2),
            bloat_min_group: 20,
            max_spans_per_trace: 25,
            window_days: None,
            monthly_revenue_usd: None,
            monthly_successes: None,
            monthly_requests: None,
            gates: Gates::default(),
        }
    }
}

fn od(d: Option<Decimal>) -> Value {
    d.map_or(Value::Null, |x| Value::String(dec_str(x)))
}

impl Config {
    /// Hash of the effective settings, recorded in every report and checked by `verify`.
    pub fn sha256(&self) -> String {
        let v = json!({
            "retry_window_seconds": self.retry_window_seconds,
            "cache_min_input_tokens": self.cache_min_input_tokens,
            "cache_min_repeats": self.cache_min_repeats,
            "cache_savings_low": dec_str(self.cache_savings_low),
            "cache_savings_high": dec_str(self.cache_savings_high),
            "bloat_min_group": self.bloat_min_group,
            "max_spans_per_trace": self.max_spans_per_trace,
            "window_days": self.window_days,
            "monthly_revenue_usd": od(self.monthly_revenue_usd),
            "monthly_successes": self.monthly_successes,
            "monthly_requests": self.monthly_requests,
            "gates": {
                "max_delta_monthly_usd": od(self.gates.max_delta_monthly_usd),
                "max_cost_per_success_increase_pct": od(self.gates.max_cost_per_success_increase_pct),
                "max_waste_pct": od(self.gates.max_waste_pct),
                "fail_on_unpriced": self.gates.fail_on_unpriced,
            },
        });
        sha256_text(&canonical(&v))
    }
}

#[derive(Clone, Copy)]
enum Ty {
    Int,
    Dec,
    Bool,
}

enum Val {
    Int(u64),
    Dec(Decimal),
    Bool(bool),
}

fn schema(section: &str) -> Option<&'static [(&'static str, Ty)]> {
    match section {
        "analysis" => Some(&[
            ("retry_window_seconds", Ty::Int),
            ("cache_min_input_tokens", Ty::Int),
            ("cache_min_repeats", Ty::Int),
            ("cache_savings_low", Ty::Dec),
            ("cache_savings_high", Ty::Dec),
            ("bloat_min_group", Ty::Int),
            ("max_spans_per_trace", Ty::Int),
            ("window_days", Ty::Int),
        ]),
        "finance" => Some(&[
            ("monthly_revenue_usd", Ty::Dec),
            ("monthly_successes", Ty::Int),
            ("monthly_requests", Ty::Int),
        ]),
        "gates" => Some(&[
            ("max_delta_monthly_usd", Ty::Dec),
            ("max_cost_per_success_increase_pct", Ty::Dec),
            ("max_waste_pct", Ty::Dec),
            ("fail_on_unpriced", Ty::Bool),
        ]),
        _ => None,
    }
}

fn convert(value: &toml::Value, ty: Ty, name: &str) -> Result<Val> {
    match ty {
        Ty::Bool => match value {
            toml::Value::Boolean(b) => Ok(Val::Bool(*b)),
            _ => Err(Error::config(format!("{name} must be true or false"))),
        },
        Ty::Int => match value {
            toml::Value::Integer(i) if *i >= 0 => Ok(Val::Int(*i as u64)),
            _ => Err(Error::config(format!("{name} must be a non-negative integer"))),
        },
        Ty::Dec => {
            let parsed = match value {
                toml::Value::Integer(i) => Some(Decimal::from(*i)),
                toml::Value::Float(f) => parse_decimal(&f.to_string()),
                toml::Value::String(s) => parse_decimal(s),
                _ => return Err(Error::config(format!("{name} must be a number"))),
            };
            let d = parsed.ok_or_else(|| Error::config(format!("{name} must be a number")))?;
            if d < Decimal::ZERO {
                return Err(Error::config(format!("{name} must be a non-negative number")));
            }
            Ok(Val::Dec(d))
        }
    }
}

fn apply(cfg: &mut Config, section: &str, key: &str, v: Val) {
    match (section, key, v) {
        ("analysis", "retry_window_seconds", Val::Int(n)) => cfg.retry_window_seconds = n,
        ("analysis", "cache_min_input_tokens", Val::Int(n)) => cfg.cache_min_input_tokens = n,
        ("analysis", "cache_min_repeats", Val::Int(n)) => cfg.cache_min_repeats = n,
        ("analysis", "cache_savings_low", Val::Dec(d)) => cfg.cache_savings_low = d,
        ("analysis", "cache_savings_high", Val::Dec(d)) => cfg.cache_savings_high = d,
        ("analysis", "bloat_min_group", Val::Int(n)) => cfg.bloat_min_group = n,
        ("analysis", "max_spans_per_trace", Val::Int(n)) => cfg.max_spans_per_trace = n,
        ("analysis", "window_days", Val::Int(n)) => cfg.window_days = Some(n),
        ("finance", "monthly_revenue_usd", Val::Dec(d)) => cfg.monthly_revenue_usd = Some(d),
        ("finance", "monthly_successes", Val::Int(n)) => cfg.monthly_successes = Some(n),
        ("finance", "monthly_requests", Val::Int(n)) => cfg.monthly_requests = Some(n),
        ("gates", "max_delta_monthly_usd", Val::Dec(d)) => cfg.gates.max_delta_monthly_usd = Some(d),
        ("gates", "max_cost_per_success_increase_pct", Val::Dec(d)) => {
            cfg.gates.max_cost_per_success_increase_pct = Some(d)
        }
        ("gates", "max_waste_pct", Val::Dec(d)) => cfg.gates.max_waste_pct = Some(d),
        ("gates", "fail_on_unpriced", Val::Bool(b)) => cfg.gates.fail_on_unpriced = b,
        _ => {}
    }
}

pub fn load_config(path: Option<&Path>) -> Result<Config> {
    let Some(path) = path else {
        return Ok(Config::default());
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let text = std::fs::read_to_string(path).map_err(|e| Error::config(format!("{name}: {e}")))?;
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        let line = e
            .span()
            .and_then(|span| text.get(..span.start))
            .map_or(1, |s| s.matches('\n').count() + 1);
        Error::config(format!("{name}:{line}: invalid TOML"))
    })?;
    let mut cfg = Config::default();
    for (section, values) in &table {
        let Some(keys) = schema(section) else {
            return Err(Error::config(format!("{name}: unknown section [{section}]")));
        };
        let Some(tbl) = values.as_table() else {
            return Err(Error::config(format!("{name}: [{section}] must be a table")));
        };
        for (key, value) in tbl {
            let Some((_, ty)) = keys.iter().find(|(k, _)| *k == key.as_str()) else {
                return Err(Error::config(format!("{name}: unknown key {section}.{key}")));
            };
            let v = convert(value, *ty, &format!("{section}.{key}"))?;
            apply(&mut cfg, section, key, v);
        }
    }
    if !(Decimal::ZERO <= cfg.cache_savings_low
        && cfg.cache_savings_low <= cfg.cache_savings_high
        && cfg.cache_savings_high <= Decimal::ONE)
    {
        return Err(Error::config(
            "analysis.cache_savings_low/high must satisfy 0 <= low <= high <= 1",
        ));
    }
    if cfg.monthly_revenue_usd == Some(Decimal::ZERO) {
        return Err(Error::config("finance.monthly_revenue_usd must be greater than 0"));
    }
    if cfg.window_days == Some(0) || cfg.cache_min_repeats < 2 || cfg.max_spans_per_trace < 1 {
        return Err(Error::config(
            "analysis: window_days >= 1, cache_min_repeats >= 2, max_spans_per_trace >= 1",
        ));
    }
    Ok(cfg)
}
