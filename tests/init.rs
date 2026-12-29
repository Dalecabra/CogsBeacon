// SPDX-License-Identifier: Apache-2.0
//! Run each command in an isolated process so the implicit config comes from its own cwd.
mod common;
use cogsbeacon::config::{Config, load_config};
use common::{fixtures, tmpdir};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

fn invoke(dir: &Path, args: &[&str], code: i32) -> String {
    let res = Command::new(env!("CARGO_BIN_EXE_cogsbeacon"))
        .current_dir(dir)
        .stdin(Stdio::null())
        .args(args)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&res.stdout),
        String::from_utf8_lossy(&res.stderr)
    );
    assert_eq!(res.status.code(), Some(code), "{args:?} {text}");
    assert!(!text.contains("CB-SECRET-MARKER"));
    text
}
fn inputs() -> std::path::PathBuf {
    let dir = tmpdir();
    fs::create_dir_all(dir.join("logs")).unwrap();
    fs::copy(fixtures().join("usage_basic.jsonl"), dir.join("logs/usage.jsonl")).unwrap();
    fs::copy(fixtures().join("evals_basic.jsonl"), dir.join("evals.jsonl")).unwrap();
    dir
}

#[test]
fn init_detects_inputs_and_preserves_defaults() {
    let dir = inputs();
    for skip in [".git", "target", "node_modules", ".cogsbeacon", "a/b/c/d/e/f/g/h/i/j"] {
        fs::create_dir_all(dir.join(skip)).unwrap();
        fs::copy(
            fixtures().join("usage_basic.jsonl"),
            dir.join(skip).join("excluded.jsonl"),
        )
        .unwrap();
    }
    fs::write(dir.join("other.json"), r#"{"content":"CB-SECRET-MARKER"}"#).unwrap();
    let out = invoke(&dir, &["init"], 0);
    assert!(
        out.contains("logs/usage.jsonl")
            && out.contains("12 records")
            && out.contains("3 records")
            && out.contains("jsonl"),
        "{out}"
    );
    assert!(!out.contains("excluded"));
    assert!(out.contains("--usage logs/usage.jsonl") && out.contains("--evals evals.jsonl"));
    assert!(!dir.join(".github").exists());
    let file = dir.join(".cogsbeacon.toml");
    let template = fs::read_to_string(&file).unwrap();
    assert!(template.lines().all(|l| l.trim().is_empty() || l.starts_with('#')));
    assert!(!template.contains("[inputs]"));
    assert_eq!(load_config(Some(&file)).unwrap().sha256(), Config::default().sha256());
    for section in ["[analysis]", "[finance]", "[gates]"] {
        assert!(template.contains(section));
    }
    for verb in ["doctor", "report", "verify"] {
        let mut args = vec![verb];
        if verb == "verify" {
            args.push(".cogsbeacon/report.json");
        }
        let price = fixtures().join("pricing_test.json");
        args.extend([
            "--usage",
            "logs/usage.jsonl",
            "--evals",
            "evals.jsonl",
            "--pricing",
            price.to_str().unwrap(),
        ]);
        invoke(&dir, &args, 0);
    }
}

#[test]
fn explicit_files_are_relative_to_output_and_overwrite_is_opt_in() {
    let dir = inputs();
    let parent = dir.parent().unwrap();
    let args = [
        "init",
        "--out-dir",
        dir.file_name().unwrap().to_str().unwrap(),
        "--usage",
        r"logs\usage.jsonl",
        "--non-interactive",
    ];
    let out = invoke(parent, &args, 0);
    assert!(out.contains("--usage logs/usage.jsonl"));
    assert!(!out.contains("--evals"));
    let config = dir.join(".cogsbeacon.toml");
    fs::write(&config, "# my settings").unwrap();
    invoke(parent, &args, 2);
    assert_eq!(fs::read_to_string(&config).unwrap(), "# my settings");
    let mut more = args.to_vec();
    more.push("--force");
    invoke(parent, &more, 0);
    assert_ne!(fs::read_to_string(config).unwrap(), "# my settings");
}

#[test]
fn header_scan_bounds_and_sort_order() {
    let dir = inputs();
    let line = r#"{"ts":1767225600,"model":"acme-large","input_tokens":23,"prompt":"CB-SECRET-MARKER"}"#;
    fs::write(
        dir.join("a.jsonl"),
        format!("{}bad tail", format!("{line}\n").repeat(3000)),
    )
    .unwrap();
    let out = invoke(&dir, &["init", "--non-interactive"], 0);
    assert!(
        out.contains("header") && out.find("a.jsonl").unwrap() < out.find("logs/usage.jsonl").unwrap(),
        "{out}"
    );
}
