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

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const PRODUCER: &str = ".github/workflows/cogsbeacon.yml";
const COMPANION: &str = ".github/workflows/cogsbeacon-comment.yml";
fn workflow_args() -> [&'static str; 4] {
    ["init", "--workflows", "--action-ref", SHA]
}

#[test]
fn refusals_are_checked_before_any_write() {
    let dir = inputs();
    let msg = invoke(&dir, &["init", "--workflows"], 2);
    let tag = format!("refs/tags/v{}", env!("CARGO_PKG_VERSION"));
    assert!(
        msg.contains(&format!(
            "git ls-remote https://github.com/Dalecabra/CogsBeacon '{tag}^{{}}' '{tag}'"
        )),
        "{msg}"
    );
    assert!(msg.contains("line ending in ^{}"));
    for reference in ["main", "123", &"a".repeat(41), &"A".repeat(40), &"g".repeat(40)] {
        invoke(&dir, &["init", "--workflows", "--action-ref", reference], 2);
    }
    for name in [
        "../escape",
        "/abs",
        "logs/evil name",
        "logs/x\ninvalid",
        "logs/${{github.token}}",
        "C:\\top.json",
    ] {
        let mut args = workflow_args().to_vec();
        args.extend(["--usage", name]);
        invoke(&dir, &args, 2);
    }
    assert!(!dir.join(".github").exists());
    fs::create_dir_all(dir.join(".github/workflows")).unwrap();
    fs::write(dir.join(COMPANION), "keep this").unwrap();
    invoke(&dir, &workflow_args(), 2);
    assert!(!dir.join(".cogsbeacon.toml").exists());
    assert!(!dir.join(PRODUCER).exists());
    assert_eq!(fs::read_to_string(dir.join(COMPANION)).unwrap(), "keep this");
    let empty = tmpdir();
    invoke(&empty, &workflow_args(), 2);
    assert_eq!(fs::read_dir(empty).unwrap().count(), 0);
}

fn pinned(text: &str) {
    assert!(!text.contains("pull_request_target"));
    let mut count = 0;
    for line in text.lines().map(|l| l.trim_start().trim_start_matches("- ")) {
        let Some(value) = line.strip_prefix("uses:") else {
            continue;
        };
        count += 1;
        let (name, pin) = value.trim().split_once('@').unwrap();
        assert!(!name.is_empty());
        let mut parts = pin.split_whitespace();
        let sha = parts.next().unwrap();
        assert_eq!(sha.len(), 40);
        assert!(sha.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
        if let Some(hash) = parts.next() {
            assert_eq!(hash, "#");
            let version = parts.next().unwrap().strip_prefix('v').unwrap();
            assert!(version.starts_with(|c: char| c.is_ascii_digit()));
            assert_eq!(parts.next(), None);
        }
    }
    assert!(count > 0);
}

#[test]
fn workflow_templates_only_change_at_the_documented_lines() {
    let dir = inputs();
    fs::copy(fixtures().join("usage_basic.jsonl"), dir.join("a.jsonl")).unwrap();
    invoke(&dir, &workflow_args(), 0);
    let producer = fs::read_to_string(dir.join(PRODUCER)).unwrap();
    let companion = fs::read_to_string(dir.join(COMPANION)).unwrap();
    assert_eq!(companion, include_str!("../examples/workflows/cogsbeacon-comment.yml"));
    for s in [&producer, &companion] {
        pinned(s);
    }
    let name = producer.lines().find_map(|l| l.strip_prefix("name: ")).unwrap();
    assert!(companion.contains(&format!("workflows: [\"{name}\"]")));
    let template = include_str!("../examples/workflows/cogsbeacon.yml");
    let eol = if template.contains("\r\n") { "\r\n" } else { "\n" };
    let mut expected = template.to_owned();
    for line in template.lines().skip(1).take(2) {
        expected = expected.replace(&format!("{line}{eol}"), "");
    }
    let local = template
        .lines()
        .find(|l| l.trim_start().starts_with("uses: ./"))
        .unwrap();
    expected = expected
        .replace(
            local,
            &format!(
                "        uses: Dalecabra/CogsBeacon@{SHA} # v{}",
                env!("CARGO_PKG_VERSION")
            ),
        )
        .replace(
            "examples/demo/usage-head.jsonl",
            &format!("a.jsonl{eol}            logs/usage.jsonl"),
        )
        .replace("examples/demo/evals-head.jsonl", "evals.jsonl");
    assert_eq!(producer, expected);
    let mut args = workflow_args().to_vec();
    args.extend(["--force", "--usage", "a.jsonl"]);
    invoke(&dir, &args, 0);
    let single = fs::read_to_string(dir.join(PRODUCER)).unwrap();
    assert!(!single.contains("evals:") && !single.contains("evals.jsonl") && !single.contains("logs/usage"));
}

#[test]
#[cfg(unix)]
fn never_write_through_workflow_symlinks() {
    let dir = inputs();
    let elsewhere = tmpdir();
    std::os::unix::fs::symlink(&elsewhere, dir.join(".github")).unwrap();
    let mut args = workflow_args().to_vec();
    args.push("--force");
    invoke(&dir, &args, 2);
    assert_eq!(fs::read_dir(elsewhere).unwrap().count(), 0);
    assert!(!dir.join(".cogsbeacon.toml").exists());
}
