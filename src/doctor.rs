// SPDX-License-Identifier: Apache-2.0
//! Offline, deterministic preflight diagnostics (`cogsbeacon doctor`, docs/SPEC.md §15.1).

use crate::adapters;
use crate::analyze::{price_records, price_staleness_days};
use crate::config::{Config, load_config};
use crate::evals;
use crate::inputs::{load_evals, load_usage};
use crate::model::Status;
use crate::pricing::{PriceBook, load_pricebook, load_pricebook_bytes};
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
}

impl CheckStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Warn => "WARN",
            Self::Fail => "FAIL",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CheckItem {
    pub id: &'static str,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct DoctorReport {
    pub checks: Vec<CheckItem>,
}

impl DoctorReport {
    pub fn has_failures(&self) -> bool {
        self.checks.iter().any(|c| c.status == CheckStatus::Fail)
    }

    pub fn overall_status(&self) -> CheckStatus {
        if self.has_failures() {
            CheckStatus::Fail
        } else if self.checks.iter().any(|c| c.status == CheckStatus::Warn) {
            CheckStatus::Warn
        } else {
            CheckStatus::Pass
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "schema": "cogsbeacon/doctor@1",
            "status": self.overall_status().as_str(),
            "ok": !self.has_failures(),
            "checks": self.checks.iter().map(|c| json!({
                "id": c.id,
                "status": c.status.as_str(),
                "detail": c.detail,
            })).collect::<Vec<_>>(),
        })
    }

    pub fn render_text(&self) -> String {
        let mut out = String::new();
        for c in &self.checks {
            let _ = writeln!(
                out,
                "{:<4}  {:<16}  {}",
                c.status.as_str(),
                c.id,
                crate::render::clean_text(&c.detail)
            );
        }
        let _ = writeln!(out, "doctor: {}", self.overall_status().as_str());
        out
    }
}

fn config_summary(cfg: &Config, label: &str) -> String {
    let mut gates = Vec::new();
    if cfg.gates.max_delta_monthly_usd.is_some() {
        gates.push("max_delta_monthly_usd");
    }
    if cfg.gates.max_cost_per_success_increase_pct.is_some() {
        gates.push("max_cost_per_success_increase_pct");
    }
    if cfg.gates.max_waste_pct.is_some() {
        gates.push("max_waste_pct");
    }
    if cfg.gates.fail_on_unpriced {
        gates.push("fail_on_unpriced");
    }
    let gates_str = if gates.is_empty() {
        "none".to_string()
    } else {
        gates.join(",")
    };
    let fin = cfg.monthly_revenue_usd.is_some() || cfg.monthly_successes.is_some() || cfg.monthly_requests.is_some();
    format!(
        "{label} (sha256 {:.12}; gates: {gates_str}; finance: {})",
        cfg.sha256(),
        if fin { "configured" } else { "unset" }
    )
}

pub fn run_doctor(
    config_arg: Option<&str>,
    default_config: &str,
    pricing_arg: Option<&str>,
    bundled_pricing: &[u8],
    usage_args: &[String],
    evals_args: &[String],
    billing_args: &[String],
) -> DoctorReport {
    let mut checks = Vec::new();

    // 1. Config check
    let (cfg_res, cfg_label) = match config_arg {
        Some(p) => {
            let base = Path::new(p).file_name().and_then(|s| s.to_str()).unwrap_or("config");
            (load_config(Some(Path::new(p))), format!("file {base}"))
        }
        None => {
            let d = Path::new(default_config);
            if d.is_file() {
                (load_config(Some(d)), format!("file {default_config}"))
            } else {
                (load_config(None), "built-in defaults".to_string())
            }
        }
    };
    match cfg_res {
        Ok(cfg) => checks.push(CheckItem {
            id: "config",
            status: CheckStatus::Pass,
            detail: config_summary(&cfg, &cfg_label),
        }),
        Err(e) => checks.push(CheckItem {
            id: "config",
            status: CheckStatus::Fail,
            detail: format!("failed to load {cfg_label}: {e}"),
        }),
    }

    // 2. Pricing snapshot check
    let book_res: crate::error::Result<PriceBook> = match pricing_arg {
        Some(p) => load_pricebook(Path::new(p)),
        None => load_pricebook_bytes(bundled_pricing, "pricing.json"),
    };
    let loaded_book = match book_res {
        Ok(book) => {
            let meta = book.meta();
            let id = meta.get("snapshot_id").map(String::as_str).unwrap_or("");
            let fetched = meta.get("fetched").map(String::as_str).unwrap_or("?");
            let sha = meta.get("sha256").map(String::as_str).unwrap_or("");
            if id.contains("placeholder-empty") {
                checks.push(CheckItem {
                    id: "pricing",
                    status: CheckStatus::Fail,
                    detail: format!("snapshot '{id}' is the placeholder snapshot"),
                });
            } else {
                checks.push(CheckItem {
                    id: "pricing",
                    status: CheckStatus::Pass,
                    detail: format!("snapshot {id} (fetched {fetched}, sha256 {sha:.12})"),
                });
            }
            Some(book)
        }
        Err(e) => {
            checks.push(CheckItem {
                id: "pricing",
                status: CheckStatus::Fail,
                detail: format!("failed to load pricing snapshot: {e}"),
            });
            None
        }
    };

    // 3. Adapters & eval readers
    let usage_adapters = adapters::built().len();
    let eval_readers = evals::built().len();
    checks.push(CheckItem {
        id: "adapters",
        status: CheckStatus::Pass,
        detail: format!("{usage_adapters} usage adapters, {eval_readers} eval readers available"),
    });

    // 4. Optional usage inputs
    let mut loaded = Vec::new();
    let mut join_inputs = None;
    if !usage_args.is_empty() {
        let mut err_msg = None;
        for u in usage_args {
            match load_usage(u) {
                Ok(inp) => loaded.push(inp),
                Err(e) => {
                    err_msg = Some(e.to_string());
                    break;
                }
            }
        }
        if let Some(msg) = err_msg {
            checks.push(CheckItem {
                id: "usage",
                status: CheckStatus::Fail,
                detail: msg,
            });
        } else {
            let total_records: usize = loaded.iter().map(|i| i.records.len()).sum();
            let req_level: usize = loaded
                .iter()
                .flat_map(|i| i.records.iter())
                .filter(|r| !r.aggregate)
                .count();
            let known_status: usize = loaded
                .iter()
                .flat_map(|i| i.records.iter())
                .filter(|r| !r.aggregate && r.status != Status::Unknown)
                .count();
            checks.push(CheckItem {
                id: "usage",
                status: if total_records == 0 {
                    CheckStatus::Warn
                } else {
                    CheckStatus::Pass
                },
                detail: format!(
                    "{} file(s), {total_records} records ({req_level} request-level, {known_status} with known status)",
                    loaded.len()
                ),
            });

            if let Some(book) = &loaded_book {
                let refs: Vec<&crate::inputs::LoadedInput> = loaded.iter().collect();
                let (priced, unpriced) = price_records(&refs, book);
                if !evals_args.is_empty() {
                    join_inputs = Some(priced);
                }
                let unpriced_count: u64 = unpriced.values().map(|(_, n)| *n).sum();
                if unpriced_count > 0 {
                    checks.push(CheckItem {
                        id: "usage_pricing",
                        status: CheckStatus::Warn,
                        detail: format!(
                            "{unpriced_count} unpriced record(s) across {} model/tier key(s)",
                            unpriced.len()
                        ),
                    });
                } else {
                    checks.push(CheckItem {
                        id: "usage_pricing",
                        status: CheckStatus::Pass,
                        detail: "all usage records priced by snapshot".to_string(),
                    });
                }
                if let Some(days) = price_staleness_days(&refs, book).filter(|days| *days > 45) {
                    checks.push(CheckItem {
                        id: "pricing_fresh",
                        status: CheckStatus::Warn,
                        detail: format!("prices were fetched {days} days before the newest usage"),
                    });
                }
            }
        }
    }

    // 5. Optional eval inputs
    if !evals_args.is_empty() {
        let mut cases = Vec::new();
        let mut passed = 0usize;
        let mut err_msg = None;
        for e in evals_args {
            match load_evals(e) {
                Ok(ev) => {
                    passed += ev.cases.iter().filter(|c| c.passed).count();
                    cases.extend(ev.cases);
                }
                Err(err) => {
                    err_msg = Some(err.to_string());
                    break;
                }
            }
        }
        let total_cases = cases.len();
        let evals_valid = err_msg.is_none();
        match err_msg {
            Some(msg) => checks.push(CheckItem {
                id: "evals",
                status: CheckStatus::Fail,
                detail: msg,
            }),
            None => checks.push(CheckItem {
                id: "evals",
                status: if total_cases == 0 {
                    CheckStatus::Warn
                } else {
                    CheckStatus::Pass
                },
                detail: format!("{} file(s), {total_cases} cases ({passed} passed)", evals_args.len()),
            }),
        }
        if !usage_args.is_empty() {
            let refs = cases.iter().collect::<Vec<_>>();
            let join = join_inputs
                .filter(|_| evals_valid)
                .and_then(|priced| crate::analyze::trace_join(&priced, &refs).ok());
            checks.push(CheckItem {
                id: "trace_join",
                status: if join.as_ref().is_some_and(|j| j.complete(total_cases)) {
                    CheckStatus::Pass
                } else {
                    CheckStatus::Warn
                },
                detail: join
                    .map(|j| j.coverage(total_cases))
                    .unwrap_or_else(|| "Cannot assess trace coverage. Check usage, evals and pricing.".to_string()),
            });
        }
    }

    // 6. Optional billing inputs
    if !billing_args.is_empty() {
        let mut total_records = 0usize;
        let mut err_msg = None;
        for b in billing_args {
            match load_usage(b) {
                Ok(inp) => total_records += inp.records.len(),
                Err(err) => {
                    err_msg = Some(err.to_string());
                    break;
                }
            }
        }
        match err_msg {
            Some(msg) => checks.push(CheckItem {
                id: "billing",
                status: CheckStatus::Fail,
                detail: msg,
            }),
            None => checks.push(CheckItem {
                id: "billing",
                status: CheckStatus::Pass,
                detail: format!("{} file(s), {total_records} billing records", billing_args.len()),
            }),
        }
    }

    DoctorReport { checks }
}
