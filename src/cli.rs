// SPDX-License-Identifier: Apache-2.0
//! Command line. Exit codes: 0 pass/warn, 1 gate breached (or verify failed), 2 input error, 3 unpriced gate.

use crate::adapters;
use crate::analyze::{build_what_if_routes, build_with_history, parse_model_mapping, parse_route};
use crate::compare::compare;
use crate::config::{Config, load_config};
use crate::doctor::run_doctor;
use crate::error::{Error, Result};
use crate::evals;
use crate::focus::export_focus_csv;
use crate::gates::EXIT_INPUT;
use crate::html::render_html;
use crate::inputs::{load_evals, load_usage};
use crate::jsonutil::pretty;
use crate::pricing::{PriceBook, load_pricebook, load_pricebook_bytes};
use crate::render::{clean_text, money, pct, render};
use crate::share::{ShareFormat, render_share};
use crate::verify::{load_checked_report, load_report, verify_with_history};
use clap::{Args, Parser, Subcommand, ValueEnum};
use serde_json::{Value, json};
use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const DEFAULT_CONFIG: &str = ".cogsbeacon.toml";
static BUNDLED_PRICING: &[u8] = include_bytes!("../data/pricing.json");

#[derive(Parser)]
#[command(
    name = "cogsbeacon",
    version,
    about = "Cost per correct answer, on every pull request.",
    long_about = "Cost per correct answer, on every pull request.\n\n\
Primary workflow:\n  \
cogsbeacon report --usage FILE --evals FILE\n  \
1. Read the three headline numbers (cost per success, monthly AI COGS, gross-margin impact).\n  \
2. Read the top fix in the waste ledger.\n  \
3. Open .cogsbeacon/report.html locally or check .cogsbeacon/report.md.",
    after_help = "Primary workflow: `cogsbeacon report --usage FILE --evals FILE` (verify with `cogsbeacon verify`).\n\
Advanced commands: doctor, what-if, focus, share, compare, pricing, adapters."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Detect inputs and set up a project offline
    Init(crate::init::InitArgs),
    /// Build report.json, report.md, and report.html
    Report(ReportArgs),
    /// Recompute a report from its inputs and check it is identical
    Verify(VerifyArgs),
    /// Compare two report.json files
    Compare(CompareArgs),
    /// Inspect the pricing snapshot
    Pricing(PricingArgs),
    /// List supported input formats
    Adapters,
    /// Run offline preflight diagnostics on config, pricing, and optional inputs
    Doctor(DoctorArgs),
    /// Estimate cost and margin impact of remapping models (what-if repricing)
    WhatIf(WhatIfArgs),
    /// Export priced usage records as a FinOps FOCUS v1.2 CSV
    Focus(FocusArgs),
    /// Render a compact, privacy-safe shareable summary from report.json
    Share(ShareArgs),
}

#[derive(Args)]
struct Common {
    /// Request-level usage log, `[ADAPTER=]FILE` (repeatable)
    #[arg(long)]
    usage: Vec<String>,
    /// Eval results, `[READER=]FILE` (repeatable)
    #[arg(long)]
    evals: Vec<String>,
    /// Aggregate billing or cost export, used only to reconcile totals
    #[arg(long)]
    billing: Vec<String>,
    /// report.json from the base branch
    #[arg(long)]
    baseline: Option<String>,
    /// Settings file (default: ./.cogsbeacon.toml if present)
    #[arg(long)]
    config: Option<String>,
    /// Pricing snapshot (default: bundled)
    #[arg(long)]
    pricing: Option<String>,
}

#[derive(Args)]
struct ReportArgs {
    /// A previous report.json to include in the trend (repeatable)
    #[arg(long)]
    history: Vec<String>,
    #[command(flatten)]
    common: Common,
    /// Output directory
    #[arg(long, default_value = ".cogsbeacon")]
    out: String,
}

#[derive(Args)]
struct VerifyArgs {
    /// A previous report.json to include in the trend (repeatable)
    #[arg(long)]
    history: Vec<String>,
    report: String,
    #[command(flatten)]
    common: Common,
}

#[derive(Args)]
struct CompareArgs {
    base: String,
    head: String,
    #[arg(long)]
    config: Option<String>,
}

#[derive(Clone, Copy, ValueEnum)]
enum PricingAction {
    Show,
    Info,
}

#[derive(Args)]
struct PricingArgs {
    #[arg(value_enum)]
    action: PricingAction,
    model: Option<String>,
    #[arg(long)]
    pricing: Option<String>,
}

#[derive(Args)]
struct DoctorArgs {
    #[command(flatten)]
    common: Common,
    /// Emit deterministic JSON output
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct WhatIfArgs {
    #[command(flatten)]
    common: Common,
    /// Model remap `FROM=TO` (model or provider/model; repeatable)
    #[arg(long = "map", value_name = "FROM=TO")]
    map: Vec<String>,
    /// Route on a feature or maximum input token count (repeatable, first match wins)
    #[arg(long, value_name = "CONDITION=TARGET")]
    route: Vec<String>,
    /// Output format (default text)
    #[arg(long, value_enum)]
    format: Option<OutputFormat>,
    /// Optional directory to write what-if.json and, for Markdown, what-if.md
    #[arg(long)]
    out: Option<String>,
    /// Emit deterministic JSON output
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct FocusArgs {
    /// Request-level usage log, `[ADAPTER=]FILE` (repeatable)
    #[arg(long)]
    usage: Vec<String>,
    /// Pricing snapshot (default: bundled)
    #[arg(long)]
    pricing: Option<String>,
    /// Output CSV file path (omit or `-` for stdout)
    #[arg(long)]
    out: Option<String>,
}

#[derive(Clone, Copy, ValueEnum)]
enum OutputFormat {
    Markdown,
    Text,
    Json,
}

#[derive(Args)]
struct ShareArgs {
    /// Path to report.json
    report: String,
    /// Output format (markdown, text, or json)
    #[arg(long, value_enum, default_value_t = OutputFormat::Markdown)]
    format: OutputFormat,
    /// Output file path (omit or `-` for stdout)
    #[arg(long)]
    out: Option<String>,
}

pub struct Outcome {
    pub code: i32,
    pub out: String,
    pub err: String,
}

fn pricebook(arg: Option<&str>) -> Result<PriceBook> {
    match arg {
        Some(p) => load_pricebook(Path::new(p)),
        None => load_pricebook_bytes(BUNDLED_PRICING, "pricing.json"),
    }
}

fn config(arg: Option<&str>) -> Result<Config> {
    match arg {
        Some(p) => load_config(Some(Path::new(p))),
        None => {
            let d = Path::new(DEFAULT_CONFIG);
            load_config(if d.is_file() { Some(d) } else { None })
        }
    }
}

fn do_report(a: &ReportArgs, out: &mut String) -> Result<i32> {
    let c = &a.common;
    if c.usage.is_empty() {
        return Err(Error::input("at least one --usage file is required"));
    }
    let cfg = config(c.config.as_deref())?;
    let book = pricebook(c.pricing.as_deref())?;
    let base = match &c.baseline {
        Some(p) => Some(load_checked_report(Path::new(p))?),
        None => None,
    };
    let usage = c.usage.iter().map(|s| load_usage(s)).collect::<Result<Vec<_>>>()?;
    let ev = c.evals.iter().map(|s| load_evals(s)).collect::<Result<Vec<_>>>()?;
    let billing = c.billing.iter().map(|s| load_usage(s)).collect::<Result<Vec<_>>>()?;
    let history = a
        .history
        .iter()
        .map(|p| load_checked_report(Path::new(p)))
        .collect::<Result<Vec<_>>>()?;
    let rep = build_with_history(&usage, &ev, &billing, &book, &cfg, base.as_ref(), &history)?;
    let dir = PathBuf::from(&a.out);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("report.json"), pretty(&rep))?;
    std::fs::write(dir.join("report.md"), render(&rep))?;
    std::fs::write(dir.join("report.html"), render_html(&rep))?;
    let g = &rep["gates"];
    let _ = writeln!(
        out,
        "{}  cost/success {}  total {}  measured waste {}  -> {}",
        g["verdict"].as_str().unwrap_or(""),
        money(&rep["headline"]["cost_per_success"]["head"], false),
        money(&rep["summary"]["effective_cost"]["value"], false),
        money(&rep["waste"]["measured_total"], false),
        clean_text(&dir.join("report.md").to_string_lossy())
    );
    Ok(g["exit_code"].as_i64().unwrap_or(0) as i32)
}

fn do_verify(a: &VerifyArgs, out: &mut String) -> Result<i32> {
    let c = &a.common;
    let base = c.baseline.as_deref().map(Path::new);
    let (ok, msgs) = verify_with_history(
        (Path::new(&a.report), &a.history),
        &c.usage,
        &c.evals,
        &c.billing,
        base,
        &config(c.config.as_deref())?,
        &pricebook(c.pricing.as_deref())?,
    )?;
    let _ = writeln!(
        out,
        "{}",
        msgs.iter().map(|s| clean_text(s)).collect::<Vec<_>>().join("\n")
    );
    Ok(if ok { 0 } else { 1 })
}

fn do_compare(a: &CompareArgs, out: &mut String) -> Result<i32> {
    let comp = compare(
        &load_checked_report(Path::new(&a.base))?,
        &load_checked_report(Path::new(&a.head))?,
        &config(a.config.as_deref())?,
    );
    let c = &comp["cost_per_success"];
    let _ = writeln!(
        out,
        "cost per success  {} -> {}  ({})",
        money(&c["base"], false),
        money(&c["head"], false),
        pct(&c["delta_pct"], true)
    );
    let d = &comp["delta_monthly_cogs"];
    let _ = writeln!(
        out,
        "monthly COGS change  {}  [{}]",
        money(&d["value"], true),
        d["label"].as_str().unwrap_or("")
    );
    out.push_str(&pretty(&comp));
    Ok(0)
}

fn do_pricing(a: &PricingArgs, out: &mut String) -> Result<i32> {
    let book = pricebook(a.pricing.as_deref())?;
    match a.action {
        PricingAction::Info => {
            let meta: serde_json::Map<String, Value> = book.meta().iter().map(|(k, v)| (k.clone(), json!(v))).collect();
            out.push_str(&pretty(&Value::Object(meta)));
            Ok(0)
        }
        PricingAction::Show => {
            let Some(model) = &a.model else {
                return Err(Error::input("pricing show needs a MODEL"));
            };
            let entries = book.entries_for(model);
            if entries.is_empty() {
                let model = clean_text(model);
                let _ = writeln!(
                    out,
                    "{model}: not in snapshot {}",
                    book.meta()
                        .get("snapshot_id")
                        .map(|s| clean_text(s))
                        .unwrap_or_default()
                );
                return Ok(1);
            }
            for e in entries {
                let r = &e.rates;
                let show = |d: Option<rust_decimal::Decimal>| d.map_or("-".to_string(), |x| x.to_string());
                let writes: Vec<String> = r
                    .cache_write
                    .iter()
                    .map(|(t, v)| format!("{}={v}", clean_text(t)))
                    .collect();
                let _ = writeln!(
                    out,
                    "{}/{} [{}] input={} output={} cache_read={} cache_write={{{}}} per 1M USD  (checked {}; {})",
                    clean_text(&e.provider),
                    clean_text(&e.model),
                    clean_text(&e.service_tier),
                    show(r.input),
                    show(r.output),
                    show(r.cache_read),
                    writes.join(","),
                    clean_text(if e.checked.is_empty() { "?" } else { e.checked.as_str() }),
                    clean_text(if e.source_url.is_empty() {
                        "no source"
                    } else {
                        e.source_url.as_str()
                    })
                );
            }
            Ok(0)
        }
    }
}

fn do_adapters(out: &mut String) -> Result<i32> {
    for a in adapters::built() {
        let kind = if a.request_level() {
            "request-level"
        } else {
            "aggregate    "
        };
        let _ = writeln!(out, "usage   {:<16} {kind}  {}", a.name(), a.description());
    }
    for r in evals::built() {
        let _ = writeln!(out, "evals   {:<16} {:13}  {}", r.name(), "", r.description());
    }
    Ok(0)
}

fn do_doctor(a: &DoctorArgs, out: &mut String) -> Result<i32> {
    let c = &a.common;
    let rep = run_doctor(
        c.config.as_deref(),
        DEFAULT_CONFIG,
        c.pricing.as_deref(),
        BUNDLED_PRICING,
        &c.usage,
        &c.evals,
        &c.billing,
    );
    if a.json {
        out.push_str(&pretty(&rep.to_json()));
    } else {
        out.push_str(&rep.render_text());
    }
    Ok(if rep.has_failures() { EXIT_INPUT } else { 0 })
}

fn do_what_if(a: &WhatIfArgs, out: &mut String) -> Result<i32> {
    let format = match (a.json, a.format) {
        (true, Some(OutputFormat::Text | OutputFormat::Markdown)) => {
            return Err(Error::input("--json conflicts with the requested --format"));
        }
        (true, _) => OutputFormat::Json,
        (_, fmt) => fmt.unwrap_or(OutputFormat::Text),
    };
    let c = &a.common;
    if c.usage.is_empty() {
        return Err(Error::input("at least one --usage file is required"));
    }
    let mappings = a
        .map
        .iter()
        .map(|s| parse_model_mapping(s))
        .collect::<Result<Vec<_>>>()?;
    let cfg = config(c.config.as_deref())?;
    let book = pricebook(c.pricing.as_deref())?;
    let routes = a
        .route
        .iter()
        .map(|s| parse_route(s, &book))
        .collect::<Result<Vec<_>>>()?;
    let usage = c.usage.iter().map(|s| load_usage(s)).collect::<Result<Vec<_>>>()?;
    let ev = c.evals.iter().map(|s| load_evals(s)).collect::<Result<Vec<_>>>()?;
    let billing = c.billing.iter().map(|s| load_usage(s)).collect::<Result<Vec<_>>>()?;
    let rep = build_what_if_routes(&usage, &ev, &billing, &book, &cfg, &mappings, &routes)?;
    match format {
        OutputFormat::Json => out.push_str(&pretty(&rep)),
        OutputFormat::Markdown => out.push_str(&crate::render::what_if_markdown(&rep)),
        OutputFormat::Text => {
            let _ = write!(
                out,
                "what-if [ESTIMATED]  remapped {} record(s)  {} -> {}  ({} / {})",
                rep["remapped_records"],
                money(&rep["base_effective_cost"], false),
                money(&rep["projected_effective_cost"], false),
                money(&rep["delta_cost"], true),
                pct(&rep["delta_pct"], true)
            );
            if rep["excluded_records"].as_u64().unwrap_or_default() > 0 {
                let _ = write!(out, "  excluded {} record(s)", rep["excluded_records"]);
            }
            out.push('\n');
        }
    }
    if let Some(dir_str) = &a.out {
        let dir = PathBuf::from(dir_str);
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("what-if.json"), pretty(&rep))?;
        if matches!(format, OutputFormat::Markdown) {
            std::fs::write(dir.join("what-if.md"), out.as_bytes())?;
        }
    }
    Ok(0)
}

fn do_focus(a: &FocusArgs, out: &mut String) -> Result<i32> {
    if a.usage.is_empty() {
        return Err(Error::input("at least one --usage file is required"));
    }
    let book = pricebook(a.pricing.as_deref())?;
    let usage = a.usage.iter().map(|s| load_usage(s)).collect::<Result<Vec<_>>>()?;
    let exp = export_focus_csv(&usage, &book)?;
    match a.out.as_deref() {
        None | Some("-") => out.push_str(&exp.csv),
        Some(path) => {
            let p = PathBuf::from(path);
            if let Some(parent) = p.parent().filter(|parent| !parent.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&p, &exp.csv)?;
            let _ = writeln!(
                out,
                "wrote {} FOCUS row(s) ({} unpriced skipped) -> {}",
                exp.rows,
                exp.unpriced_records,
                clean_text(&p.to_string_lossy())
            );
        }
    }
    Ok(0)
}

fn do_share(a: &ShareArgs, out: &mut String) -> Result<i32> {
    let rep = load_report(Path::new(&a.report))?;
    let fmt = match a.format {
        OutputFormat::Markdown => ShareFormat::Markdown,
        OutputFormat::Text => ShareFormat::Text,
        OutputFormat::Json => ShareFormat::Json,
    };
    let rendered = render_share(&rep, fmt)?;
    match a.out.as_deref() {
        None | Some("-") => out.push_str(&rendered),
        Some(path) => {
            let p = PathBuf::from(path);
            if let Some(parent) = p.parent().filter(|parent| !parent.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&p, &rendered)?;
            let _ = writeln!(out, "wrote shareable summary -> {}", clean_text(&p.to_string_lossy()));
        }
    }
    Ok(0)
}

/// Run the CLI and capture its output (used by tests and by `run`).
pub fn execute<I, T>(args: I) -> Outcome
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let code = e.exit_code();
            let text = e.render().to_string();
            return if code == 0 {
                Outcome {
                    code,
                    out: text,
                    err: String::new(),
                }
            } else {
                Outcome {
                    code: EXIT_INPUT,
                    out: String::new(),
                    err: text,
                }
            };
        }
    };
    let mut out = String::new();
    let res = match &cli.cmd {
        Cmd::Init(a) => crate::init::run(a, &mut out),
        Cmd::Report(a) => do_report(a, &mut out),
        Cmd::Verify(a) => do_verify(a, &mut out),
        Cmd::Compare(a) => do_compare(a, &mut out),
        Cmd::Pricing(a) => do_pricing(a, &mut out),
        Cmd::Adapters => do_adapters(&mut out),
        Cmd::Doctor(a) => do_doctor(a, &mut out),
        Cmd::WhatIf(a) => do_what_if(a, &mut out),
        Cmd::Focus(a) => do_focus(a, &mut out),
        Cmd::Share(a) => do_share(a, &mut out),
    };
    let out = out
        .chars()
        .map(|c| if c == '\n' { c } else { crate::render::display_char(c) })
        .collect();
    match res {
        Ok(code) => Outcome {
            code,
            out,
            err: String::new(),
        },
        Err(e) => Outcome {
            code: EXIT_INPUT,
            out,
            err: format!("error: {}\n", crate::render::clean_text(&e.to_string())),
        },
    }
}

pub fn run<I, T>(args: I) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let o = execute(args);
    print!("{}", o.out);
    eprint!("{}", o.err);
    o.code
}
