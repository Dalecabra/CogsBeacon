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

/// Keep the public example tied to the same checked-in inputs as the Action demo.
#[test]
fn readme_numbers_match_demo() {
    use cogsbeacon::render::{commas, money, pct, pts};
    use serde_json::Value;

    let root = common::root();
    let json = |path: &str| -> Value {
        serde_json::from_slice(&fs::read(root.join(path)).expect("read fixture")).expect("valid fixture")
    };
    let base = json("examples/demo/base/report.json");
    let head = json("examples/demo/head/report.json");
    let prices = json("data/pricing.json");
    let headline = &head["headline"];
    let pricing = &head["provenance"]["pricing"];
    assert_eq!(pricing["snapshot_id"], prices["snapshot"]["id"]);
    assert_eq!(pricing["fetched"], prices["snapshot"]["fetched"]);
    let date = pricing["fetched"].as_str().expect("snapshot date");
    assert!(date.bytes().all(|b| b.is_ascii_digit() || b == b'-'));
    let models = commas(prices["models"].as_array().expect("models").len() as u64);
    let volume = commas(head["finance"]["inputs"]["monthly_successes"].as_u64().expect("volume"));
    let limit = head["gates"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["gate"] == "max_delta_monthly_usd")
        .expect("monthly gate");

    let mut rows = vec![
        "| Measured in the demo | Base | Pull request |".to_owned(),
        "|:--|--:|--:|".to_owned(),
    ];
    for (name, path) in [
        ("Total usage cost", "/summary/effective_cost/value"),
        ("Measured waste", "/waste/measured_total"),
        ("Cost of traces linked to evals", "/outcomes/eval_cost"),
        ("**Cost per successful outcome**", "/outcomes/value"),
    ] {
        let amount = |report: &Value| money(report.pointer(path).expect(path), false);
        rows.push(format!("| {name} | {} | {} |", amount(&base), amount(&head)));
    }
    let passed = |r: &Value| {
        let outcomes = &r["outcomes"];
        format!(
            "{} of {}",
            outcomes["passed"].as_u64().unwrap(),
            outcomes["cases"].as_u64().unwrap()
        )
    };
    rows.push(format!("| Evals passed | {} | {} |", passed(&base), passed(&head)));
    let delta = pct(&headline["cost_per_success"]["delta_pct"], true);
    let cost = money(&headline["delta_monthly_cogs"]["value"], true);
    let margin = pts(&headline["gross_margin_pts"]["value"]);
    let budget = money(&limit["limit"], false);
    let verdict = match limit["status"].as_str() {
        Some("PASS") => "PASS",
        Some("FAIL") => "FAIL",
        _ => panic!("expected a monthly gate decision"),
    };
    let snippet = format!(
        "{}\n\nCost per success changed by **{delta}**. At {volume} successful outcomes per month,\n\
         the estimated change is **{cost}/month** in AI costs and **{margin}** in gross margin.\n\
         The {budget} monthly increase limit gives a **{verdict}** verdict.\n\n\
         [Bundled prices](pricing.lock) cover **{models} models** as of **{date}**.",
        rows.join("\n")
    );

    let path = root.join("README.md");
    let readme = fs::read_to_string(&path).unwrap();
    let (before, rest) = readme.split_once("<!-- demo:start -->").expect("demo start marker");
    let (_, after) = rest.split_once("<!-- demo:end -->").expect("demo end marker");
    let updated = format!("{before}<!-- demo:start -->\n{snippet}\n<!-- demo:end -->{after}");
    if readme != updated && std::env::var("COGSBEACON_UPDATE_README").as_deref() == Ok("1") {
        fs::write(path, updated).unwrap();
    } else {
        assert!(readme == updated, "README demo is stale. Run scripts/regen_derived.sh");
    }
}
