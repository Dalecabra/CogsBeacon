// SPDX-License-Identifier: Apache-2.0
//! Privacy, markdown escaping and cross-process determinism checks.

mod common;

use cogsbeacon::{adapters, render};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SECRET: &str = "CB-SECRET-MARKER";
const MODEL_INJECTION: &str = "MODEL|lt<gt>bt`*_[#]@\\end";
const FEATURE_INJECTION: &str = "FEATURE|lt<gt>bt`*_[#]@\\end";
const ERROR_INJECTION: &str = "ERROR|lt<gt>bt`*_[#]@\\end";

fn input_path(name: &str) -> PathBuf {
    let dir = common::fixtures().join("adapters").join(name);
    let mut found: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("fixture dir")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .is_some_and(|file| file.to_string_lossy().starts_with("input."))
        })
        .collect();
    assert_eq!(found.len(), 1, "one input.* fixture for {name}");
    found.remove(0)
}

fn args_for_report(out: &Path, usage: &[PathBuf], evals: &[PathBuf], billing: &[PathBuf]) -> Vec<String> {
    let mut args = vec!["report".to_string()];
    for path in usage {
        args.push("--usage".to_string());
        args.push(path.to_string_lossy().into_owned());
    }
    for path in evals {
        args.push("--evals".to_string());
        args.push(path.to_string_lossy().into_owned());
    }
    for path in billing {
        args.push("--billing".to_string());
        args.push(path.to_string_lossy().into_owned());
    }
    args.push("--pricing".to_string());
    args.push(common::pricing_path().to_string_lossy().into_owned());
    args.push("--out".to_string());
    args.push(out.to_string_lossy().into_owned());
    args
}

fn run_inproc(args: &[String]) -> (i32, String, String) {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    common::run_cli(&refs)
}

fn run_process(args: &[String]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_cogsbeacon"))
        .args(args)
        .output()
        .expect("run cogsbeacon")
}

fn sha256_hex(path: &Path) -> String {
    let bytes = fs::read(path).expect("report bytes");
    let digest = Sha256::digest(&bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        write!(&mut hex, "{byte:02x}").expect("write hex");
    }
    hex
}

#[test]
fn every_adapter_fixture_keeps_the_secret_out_of_reports() {
    for name in adapters::names() {
        let out = common::tmpdir();
        let args = args_for_report(&out, &[input_path(name)], &[], &[]);
        let (code, stdout, stderr) = run_inproc(&args);
        assert_eq!(code, 0, "{name}: report failed: {stdout}{stderr}");
        let json = fs::read_to_string(out.join("report.json")).expect("report.json");
        let markdown = fs::read_to_string(out.join("report.md")).expect("report.md");
        assert!(!json.contains(SECRET), "{name}: secret leaked into report.json");
        assert!(!markdown.contains(SECRET), "{name}: secret leaked into report.md");
    }
}

#[test]
fn promptfoo_fixture_text_is_not_kept() {
    let out = common::tmpdir();
    let usage = common::fixtures().join("usage_basic.jsonl");
    let evals = common::fixtures().join("evals/promptfoo/results.json");
    let args = args_for_report(&out, &[usage], &[evals], &[]);
    let (code, stdout, stderr) = run_inproc(&args);
    assert_eq!(code, 0, "promptfoo report failed: {stdout}{stderr}");
    for file in ["report.json", "report.md"] {
        let text = fs::read_to_string(out.join(file)).expect("report file");
        assert!(!text.contains(SECRET), "promptfoo secret leaked into {file}");
    }
}

#[test]
fn markdown_injection_is_escaped_in_every_free_text_field() {
    let usage = common::tmpdir().join("injected.jsonl");
    let priced = json!({
        "ts": "2026-01-05T10:00:00Z", "provider": "acme", "model": "acme-large",
        "input_tokens": 100, "output_tokens": 20, "status": "error",
        "feature_tag": FEATURE_INJECTION, "error_type": ERROR_INJECTION
    });
    let unpriced = json!({
        "ts": "2026-01-05T10:00:01Z", "provider": "evil", "model": MODEL_INJECTION,
        "input_tokens": 10, "output_tokens": 5, "status": "error",
        "feature_tag": FEATURE_INJECTION, "error_type": ERROR_INJECTION
    });
    fs::write(&usage, format!("{priced}\n{unpriced}\n")).expect("write injection usage");

    let out = common::tmpdir();
    let args = args_for_report(&out, &[usage], &[], &[]);
    let (code, stdout, stderr) = run_inproc(&args);
    assert_eq!(code, 0, "injection report failed: {stdout}{stderr}");

    let json_text = fs::read_to_string(out.join("report.json")).expect("report.json");
    let markdown = fs::read_to_string(out.join("report.md")).expect("report.md");
    let report: Value = serde_json::from_str(&json_text).expect("report.json is JSON");

    let unpriced_models = report["summary"]["unpriced"].as_array().expect("unpriced array");
    assert!(
        unpriced_models.iter().any(|row| row["model"] == MODEL_INJECTION),
        "injected model reached the report"
    );
    let features = report["summary"]["by_feature"].as_array().expect("by_feature array");
    assert!(
        features.iter().any(|row| row["key"]
            .as_array()
            .is_some_and(|key| key.first() == Some(&json!(FEATURE_INJECTION)))),
        "injected feature_tag reached the report"
    );
    let error_types = report["waste"]["items"]
        .as_array()
        .expect("waste items")
        .iter()
        .filter_map(|item| item["top_error_types"].as_array())
        .flatten();
    assert!(
        error_types.clone().any(|row| row["error_type"] == ERROR_INJECTION),
        "injected error_type reached the report"
    );

    let suffix = "\\|lt&lt;gt&gt;bt\\`\\*\\_\\[\\#\\]@\u{200b}\\\\end";
    for (prefix, value) in [
        ("MODEL", MODEL_INJECTION),
        ("FEATURE", FEATURE_INJECTION),
        ("ERROR", ERROR_INJECTION),
    ] {
        assert_eq!(render::esc(value, 200), format!("{prefix}{suffix}"));
    }
    let escaped_model = render::esc(&format!("evil/{MODEL_INJECTION}"), 80);
    assert!(markdown.contains(&escaped_model), "model is rendered escaped");
    for raw in [
        MODEL_INJECTION,
        FEATURE_INJECTION,
        ERROR_INJECTION,
        "MODEL|",
        "<gt>",
        "`*",
        "_[#]",
        "@\\",
    ] {
        assert!(!markdown.contains(raw), "unescaped markdown injection {raw:?}");
    }
    assert!(!markdown.contains(SECRET));
}

#[test]
fn two_processes_produce_identical_reports_for_all_fixtures() {
    let mut usage: Vec<PathBuf> = adapters::names().into_iter().map(input_path).collect();
    usage.push(common::fixtures().join("usage_basic.jsonl"));
    let evals = vec![
        common::fixtures().join("evals_basic.jsonl"),
        common::fixtures().join("evals/promptfoo/results.json"),
    ];
    let billing = vec![common::fixtures().join("adapters/openai_usage/billing.jsonl")];

    let out_a = common::tmpdir();
    let out_b = common::tmpdir();
    let run_a = run_process(&args_for_report(&out_a, &usage, &evals, &billing));
    let run_b = run_process(&args_for_report(&out_b, &usage, &evals, &billing));
    assert!(
        run_a.status.success(),
        "first report failed: {}",
        String::from_utf8_lossy(&run_a.stderr)
    );
    assert!(
        run_b.status.success(),
        "second report failed: {}",
        String::from_utf8_lossy(&run_b.stderr)
    );

    let hash_a = sha256_hex(&out_a.join("report.json"));
    let hash_b = sha256_hex(&out_b.join("report.json"));
    assert_eq!(hash_a, hash_b, "report.json sha256 differs across processes");
    assert_eq!(
        fs::read(out_a.join("report.md")).expect("report.md"),
        fs::read(out_b.join("report.md")).expect("report.md"),
        "report.md differs across processes"
    );
}
