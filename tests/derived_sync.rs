// SPDX-License-Identifier: Apache-2.0
//! Guards against forgotten regeneration of the demo and showcase copies.

mod common;

use std::fs;
use std::process::Command;

fn run_demo(args: &[&str]) -> std::process::Output {
    let output = Command::new(env!("CARGO_BIN_EXE_cogsbeacon"))
        .current_dir(common::root())
        .args(args)
        .output()
        .expect("run cogsbeacon");
    let code = output.status.code();
    assert!(
        matches!(code, Some(0) | Some(1)),
        "report exited {code:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
fn showcase_copies_match_demo() {
    let root = common::root();
    let comment = fs::read(root.join("docs/sample-comment.md")).expect("read sample comment");
    let head_md = fs::read(root.join("examples/demo/head/report.md")).expect("read demo head markdown");
    assert_eq!(
        comment, head_md,
        "docs/sample-comment.md is stale; run scripts/regen_derived.sh"
    );

    let site = root.join("site");
    if site.is_dir() {
        let demo_html = fs::read(site.join("demo.html")).expect("read site demo");
        let head_html = fs::read(root.join("examples/demo/head/report.html")).expect("read demo head html");
        assert_eq!(
            demo_html, head_html,
            "site/demo.html is stale; run scripts/regen_derived.sh"
        );
    }
}

#[test]
fn demo_reports_reproduce() {
    let root = common::root();
    let out = common::tmpdir();
    let base_out = out.join("base");
    let head_out = out.join("head");
    let base_out_s = base_out.to_string_lossy().into_owned();
    let head_out_s = head_out.to_string_lossy().into_owned();
    let baseline = base_out.join("report.json");
    let baseline_s = baseline.to_string_lossy().into_owned();

    run_demo(&[
        "report",
        "--usage",
        "examples/demo/usage-base.jsonl",
        "--evals",
        "examples/demo/evals-base.jsonl",
        "--config",
        "examples/demo/cogsbeacon.toml",
        "--out",
        &base_out_s,
    ]);
    run_demo(&[
        "report",
        "--usage",
        "examples/demo/usage-head.jsonl",
        "--evals",
        "examples/demo/evals-head.jsonl",
        "--config",
        "examples/demo/cogsbeacon.toml",
        "--baseline",
        &baseline_s,
        "--out",
        &head_out_s,
    ]);

    for (subdir, fresh) in [("base", &base_out), ("head", &head_out)] {
        for name in ["report.json", "report.md", "report.html"] {
            let committed = fs::read(root.join("examples/demo").join(subdir).join(name)).expect("read committed demo");
            let generated = fs::read(fresh.join(name)).expect("read regenerated demo");
            assert_eq!(
                generated, committed,
                "examples/demo/{subdir}/{name} is stale; run scripts/regen_derived.sh"
            );
        }
    }
}
