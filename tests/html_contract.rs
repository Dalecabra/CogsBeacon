// SPDX-License-Identifier: Apache-2.0
//! Offline HTML contract. Walk the tokenizer's input rather than searching for a few bad strings.
mod common;
use cogsbeacon::html::render_html;
use common::*;
use serde_json::{Value, json};
use std::fs;

fn validate(html: &str) {
    assert!(html.starts_with("<!DOCTYPE html>"));
    let tags = "html head body title meta style main header h1 h2 h3 section article p span div strong small ul ol li svg rect circle polyline figure figcaption table thead tbody th tr td details summary footer code pre input label fieldset legend dl dt dd";
    let attrs = "class id lang charset name content http-equiv aria-label role width height viewBox x y rx cx cy r points type checked value for open";
    let mut rest = html.strip_prefix("<!DOCTYPE html>").unwrap();
    while let Some((_, start)) = rest.split_once('<') {
        let (raw, after) = start.split_once('>').expect("terminated tag");
        let closing = raw.starts_with('/');
        let raw = raw.trim_start_matches('/').trim_end_matches('/');
        let tag = raw.split_whitespace().next().unwrap();
        assert!(tags.split_whitespace().any(|v| v == tag), "tag {tag}");
        let mut tail = raw[tag.len()..].trim();
        while !tail.is_empty() {
            let idx = tail.find(['=', ' ']).unwrap_or(tail.len());
            let attr = &tail[..idx];
            assert!(
                !attr.to_lowercase().starts_with("on") && attrs.split_whitespace().any(|a| a == attr),
                "attr {attr}"
            );
            tail = tail[idx..].trim_start();
            if let Some(value) = tail.strip_prefix("=\"") {
                let (v, end) = value.split_once('"').unwrap();
                let lower = v.to_ascii_lowercase();
                assert!(
                    !lower.contains(':') && !lower.contains("//") && !lower.contains('<'),
                    "{v}"
                );
                tail = end.trim_start();
            } else {
                assert!(matches!(attr, "open" | "checked"), "unquoted {attr}");
            }
        }
        rest = after;
        if tag == "style" && !closing {
            let css = after.split_once("</style>").unwrap().0.to_ascii_lowercase();
            for pattern in ["url(", "@import", "http:", "https:", "data:", "javascript:", "//"] {
                assert!(!css.contains(pattern), "{pattern}");
            }
        }
    }
}

fn demo() -> Value {
    serde_json::from_slice(&fs::read(root().join("examples/demo/head/report.json")).unwrap()).unwrap()
}

#[test]
fn offline_contract_on_basic_demo_and_hostile_metadata() {
    let base = basic_report();
    let mut bad = base.clone();
    let raw = "</style><script>alert(1)</script><img src=x onerror=bad>";
    bad["summary"]["by_feature"][0]["key"][0] = json!(raw);
    bad["provenance"]["usage"][0]["name"] = json!("file; touch danger");
    bad["provenance"]["billing"] = json!([{"name":"a b.json","adapter":"jsonl","sha256":"b".repeat(64)}]);
    bad["provenance"]["pricing"]["source"] = json!("https://external.invalid");
    bad["provenance"]["history"] = json!([{"report_sha256":"a".repeat(64)}]);
    bad["provenance"]["evals"][0]["reader"] = json!("x; echo danger");
    for report in [&base, &demo(), &bad] {
        let html = render_html(report);
        assert_eq!(html, render_html(report));
        assert!(
            !html.contains("https://")
                && !html.contains("http://")
                && !html.contains("xmlns")
                && !html.contains(" fill=")
        );
        assert!(html.contains("default-src 'none'; style-src 'unsafe-inline'"));
        assert_eq!(html.matches("type=\"radio\"").count(), 4);
        for fragment in [
            "Overview &amp; waste",
            "Models &amp; features",
            "Gates &amp; assumptions",
            "Verify",
            ":checked",
            ":focus-visible",
            "prefers-color-scheme: dark",
            "@media print",
            "user-select:all",
            "color-scheme:light dark",
        ] {
            assert!(html.contains(fragment), "{fragment}");
        }
        assert!(html.contains(report["integrity"]["report_sha256"].as_str().unwrap()));
        validate(&html);
    }
    let html = render_html(&bad);
    assert!(!html.contains("danger") && !html.contains(raw));
    assert!(html.contains("&lt;script&gt;"));
    assert!(html.contains("--usage jsonl=USAGE_FILE_1") && html.contains("--billing jsonl=BILLING_FILE_1"));
    assert!(html.contains("--history HISTORY_REPORT_1") && html.contains(&"a".repeat(64)));
}

#[test]
fn verify_command_matches_the_actual_inputs() {
    for (r, cmd) in [
        (
            basic_report(),
            "cogsbeacon verify report.json --usage jsonl=usage_basic.jsonl --evals jsonl=evals_basic.jsonl --config CONFIG_FILE --pricing PRICING_FILE",
        ),
        (
            demo(),
            "cogsbeacon verify report.json --usage jsonl=usage-head.jsonl --evals jsonl=evals-head.jsonl --baseline BASELINE_REPORT --config CONFIG_FILE",
        ),
    ] {
        let html = render_html(&r);
        assert!(html.contains(&format!("<pre>{cmd}</pre>")), "{cmd}");
        for input in ["usage", "evals"] {
            assert!(html.contains(r["provenance"][input][0]["sha256"].as_str().unwrap()));
        }
        for digest in [
            &r["provenance"]["baseline"]["report_sha256"],
            &r["provenance"]["config_sha256"],
            &r["provenance"]["pricing"]["sha256"],
        ] {
            if let Some(s) = digest.as_str() {
                assert!(html.contains(s));
            }
        }
    }
}
