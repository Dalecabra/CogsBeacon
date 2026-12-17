// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
//! Shared test helpers. Tests never touch the network or real prices.

use cogsbeacon::analyze::build;
use cogsbeacon::config::{Config, load_config};
use cogsbeacon::inputs::{load_evals, load_usage};
use cogsbeacon::pricing::{PriceBook, load_pricebook};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub mod contract;

pub const SECRET: &str = "CB-SECRET-MARKER";

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn fixtures() -> PathBuf {
    root().join("tests/fixtures")
}

pub fn golden() -> PathBuf {
    root().join("tests/golden")
}

pub fn pricing_path() -> PathBuf {
    fixtures().join("pricing_test.json")
}

pub fn book() -> PriceBook {
    load_pricebook(&pricing_path()).expect("pricing fixture loads")
}

pub fn cfg(name: Option<&str>) -> Config {
    match name {
        Some(n) => load_config(Some(&fixtures().join(n))).expect("config fixture loads"),
        None => Config::default(),
    }
}

static COUNTER: AtomicUsize = AtomicUsize::new(0);

pub fn tmpdir() -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "cogsbeacon-test-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&d).expect("tmpdir");
    d
}

pub fn write_rows(dir: &Path, name: &str, rows: &[Value]) -> PathBuf {
    let p = dir.join(name);
    let body: String = rows.iter().fold(String::new(), |mut body, r| {
        body.push_str(&format!("{r}\n"));
        body
    });
    std::fs::write(&p, body).expect("write rows");
    p
}

pub fn report_for(
    usage: &[&PathBuf],
    evals: &[&PathBuf],
    config: &Config,
    baseline: Option<&Value>,
    billing: &[&PathBuf],
) -> Value {
    let u: Vec<_> = usage
        .iter()
        .map(|p| load_usage(p.to_str().unwrap()).expect("usage loads"))
        .collect();
    let e: Vec<_> = evals
        .iter()
        .map(|p| load_evals(p.to_str().unwrap()).expect("evals load"))
        .collect();
    let b: Vec<_> = billing
        .iter()
        .map(|p| load_usage(p.to_str().unwrap()).expect("billing loads"))
        .collect();
    build(&u, &e, &b, &book(), config, baseline).expect("report builds")
}

pub fn basic_report() -> Value {
    let usage = fixtures().join("usage_basic.jsonl");
    let evals = fixtures().join("evals_basic.jsonl");
    report_for(&[&usage], &[&evals], &cfg(Some("config_basic.toml")), None, &[])
}

pub fn run_cli(args: &[&str]) -> (i32, String, String) {
    let mut v = vec!["cogsbeacon".to_string()];
    v.extend(args.iter().map(|s| (*s).to_string()));
    let o = cogsbeacon::cli::execute(v);
    (o.code, o.out, o.err)
}
