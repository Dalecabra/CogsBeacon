// SPDX-License-Identifier: Apache-2.0
mod common;
use common::*;
use serde_json::{Value, json};

fn command(args: &[&str]) -> (i32, String, String) {
    let u = fixtures().join("usage_basic.jsonl");
    let p = pricing_path();
    let mut cmd = vec![
        "what-if",
        "--usage",
        u.to_str().unwrap(),
        "--pricing",
        p.to_str().unwrap(),
    ];
    cmd.extend_from_slice(args);
    run_cli(&cmd)
}

fn report(args: &[&str]) -> Value {
    let mut args = args.to_vec();
    args.push("--json");
    let (code, out, err) = command(&args);
    assert_eq!(code, 0, "{err}");
    serde_json::from_str(&out).unwrap()
}

#[test]
fn static_policy_totals_and_exact_shares() {
    for (rule, base, sim, delta, pct, n, changed, share, excluded) in [
        (
            "feature:support=acme-small",
            "0.090750",
            "0.030250",
            "-0.060500",
            "-66.666667",
            5,
            5,
            "41.666667",
            2,
        ),
        (
            "input_tokens<=2000=acme-small",
            "0.104400",
            "0.096188",
            "-0.008212",
            "-7.866379",
            6,
            4,
            "50.000000",
            1,
        ),
    ] {
        let v = report(&["--route", rule]);
        assert_eq!(v["schema"], "cogsbeacon/what-if@2");
        assert_eq!(v["label"], "ESTIMATED");
        for (k, amount) in [
            ("base_effective_cost", base),
            ("projected_effective_cost", sim),
            ("delta_cost", delta),
            ("delta_pct", pct),
        ] {
            assert_eq!(v[k], amount, "{rule} {k}");
        }
        let r = &v["routes"][0];
        assert_eq!(r["matched_requests"], n);
        assert_eq!(r["changed_requests"], changed);
        assert_eq!(r["matched_share_pct"], share);
        assert_eq!(v["excluded_records"], excluded);
        assert!(v["caveats"].to_string().contains("evals"));
    }
}

#[test]
fn first_match_wins_and_maps_are_fallbacks() {
    let v = report(&[
        "--map",
        "acme-large=acme-small",
        "--route",
        "feature:chat=acme-large",
        "--route",
        "input_tokens<=2000=acme-small",
    ]);
    assert_eq!(v["routes"][0]["matched_requests"], 2);
    assert_eq!(v["routes"][0]["changed_requests"], 0);
    assert_eq!(v["routes"][1]["matched_requests"], 4);
    assert_eq!(v["routes"][1]["changed_requests"], 2);
    assert_eq!(v["excluded_records"], 2);
    assert_eq!(
        report(&["--route", "feature:(untagged)=acme-small"])["routes"][0]["matched_requests"],
        2
    );
    let v = report(&["--route", "input_tokens<=9999=acme-small"]);
    assert_eq!(v["routes"][0]["matched_requests"], 11);
    let m = report(&["--map", "acme-large=acme-small"]);
    assert_eq!(m["schema"], "cogsbeacon/what-if@1");
    assert!(m.get("routes").is_none());
}

#[test]
fn invalid_routes_ambiguous_targets_and_missing_policy() {
    assert_eq!(command(&[]).0, 2);
    for rule in [
        "feature:no-such-tag=missing",
        "feature:=acme-large",
        "input_tokens<=-1=acme-large",
        "other:x=acme-large",
        "feature:x=wrong/acme-small",
        "feature:x=",
    ] {
        assert_eq!(command(&["--route", rule]).0, 2, "{rule}");
    }
    let d = tmpdir();
    let mut v: Value = serde_json::from_slice(&std::fs::read(pricing_path()).unwrap()).unwrap();
    v["models"]
        .as_array_mut()
        .unwrap()
        .push(json!({"provider":"second","model":"acme-small","input":"5","output":"1"}));
    let p = d.join("prices.json");
    std::fs::write(&p, v.to_string()).unwrap();
    let args = |rule: &str| {
        run_cli(&[
            "what-if",
            "--usage",
            fixtures().join("usage_basic.jsonl").to_str().unwrap(),
            "--pricing",
            p.to_str().unwrap(),
            "--route",
            rule,
        ])
    };
    let fail = args("feature:x=acme-small");
    assert_eq!(fail.0, 2);
    assert!(fail.2.contains("provider/model"));
    assert_eq!(args("feature:x=acme/acme-small").0, 0);
}

#[test]
fn aggregate_rows_cannot_be_routed() {
    let d = tmpdir();
    let u = write_rows(
        &d,
        "usage.jsonl",
        &[
            json!({"ts":1767225600,"aggregate":true,"request_count":5,"model":"acme-large","input_tokens":5000}),
            json!({"ts":1767225601,"model":"acme-large","input_tokens":1000}),
        ],
    );
    let (code, out, err) = run_cli(&[
        "what-if",
        "--usage",
        u.to_str().unwrap(),
        "--pricing",
        pricing_path().to_str().unwrap(),
        "--route",
        "feature:(untagged)=acme-small",
        "--json",
    ]);
    assert_eq!(code, 0, "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["excluded_aggregate_records"], 1);
    assert_eq!(v["excluded_records"], 1);
    assert_eq!(v["base_effective_cost"], "0.003000");
    assert_eq!(v["routes"][0]["matched_share_pct"], "100.000000");
    assert_eq!(v["routes"][0]["matched_requests"], 1);
}

#[test]
fn formats_preserve_numbers_and_escape_policy_text() {
    let flags = ["--route", "input_tokens<=2000=acme-small"];
    let (code, default, _) = command(&flags);
    assert_eq!(code, 0);
    assert_eq!(default.lines().count(), 1);
    let fmt = |s: &str| command(&["--route", flags[1], "--format", s]);
    assert_eq!(fmt("text").1, default);
    let json = fmt("json").1;
    assert_eq!(json, command(&["--route", flags[1], "--json"]).1);
    assert_eq!(json, command(&["--route", flags[1], "--json", "--format", "json"]).1);
    for other in ["text", "markdown"] {
        assert_eq!(command(&["--route", flags[1], "--json", "--format", other]).0, 2);
    }
    let dir = tmpdir();
    let (code, md, err) = command(&[
        "--route",
        flags[1],
        "--format",
        "markdown",
        "--out",
        dir.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(md, std::fs::read_to_string(dir.join("what-if.md")).unwrap());
    assert_eq!(json, std::fs::read_to_string(dir.join("what-if.json")).unwrap());
    for word in [
        "Estimated",
        "Matched",
        "Changed",
        "evals",
        "tokenizers",
        "pass rate",
        "Excluded",
        "0.096188",
    ] {
        assert!(md.contains(word), "{md}");
    }
    let (_, md, _) = command(&["--format", "markdown", "--route", "feature:@team|<demo>=acme-small"]);
    assert!(!md.contains("@team") && !md.contains("<demo>") && !md.contains("CB-SECRET-MARKER"));
    assert!(md.contains("demo"));
    let (code, md, _) = command(&["--format", "markdown", "--map", "acme-large=acme-small"]);
    assert_eq!(code, 0);
    assert!(md.contains("acme-large"));
}
