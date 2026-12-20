// SPDX-License-Identifier: Apache-2.0
//! Integration tests for `cogsbeacon share` (SPEC-CHANGE Y4).

use cogsbeacon::cli::execute;
use serde_json::Value;
use std::path::PathBuf;

fn fixture(rel: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(rel)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn share_markdown_text_and_json_are_deterministic() {
    let rep = fixture("examples/demo/head/report.json");
    for fmt in ["markdown", "text", "json"] {
        let a = execute(["cogsbeacon", "share", &rep, "--format", fmt]);
        let b = execute(["cogsbeacon", "share", &rep, "--format", fmt]);
        assert_eq!(a.code, 0, "fmt={fmt} stderr: {}", a.err);
        assert_eq!(a.out, b.out, "fmt={fmt} must be deterministic");
        assert!(!a.out.is_empty());
    }

    let j = execute(["cogsbeacon", "share", &rep, "--format", "json"]);
    let v: Value = serde_json::from_str(&j.out).expect("valid JSON");
    assert_eq!(v["schema"], "cogsbeacon/share@1");
    assert_eq!(v["integrity_verified"], true);
}

#[test]
fn share_escapes_markdown_and_preserves_privacy() {
    let mut rep: Value =
        serde_json::from_str(&std::fs::read_to_string(fixture("examples/demo/head/report.json")).unwrap()).unwrap();
    rep["summary"]["by_model"][0]["key"][1] = serde_json::json!("[evil](https://x)<script>@all");
    let tmp = std::env::temp_dir().join("cb_share_escape.json");
    std::fs::write(&tmp, serde_json::to_string_pretty(&rep).unwrap()).unwrap();
    let o = execute(["cogsbeacon", "share", tmp.to_str().unwrap(), "--format", "markdown"]);
    let _ = std::fs::remove_file(&tmp);
    assert_eq!(o.code, 0, "stderr: {}", o.err);
    assert!(o.out.contains(r"\[evil\]"));
    assert!(o.out.contains(r"\<script\>"));
    assert!(o.out.contains(r"\@all"));
    assert!(o.out.contains("mismatch"));
}

#[test]
fn share_invalid_report_exits_2() {
    let tmp = std::env::temp_dir().join("cb_share_bad.json");
    std::fs::write(&tmp, r#"{"schema":"wrong/1"}"#).unwrap();
    let o = execute(["cogsbeacon", "share", tmp.to_str().unwrap()]);
    let _ = std::fs::remove_file(&tmp);
    assert_eq!(o.code, 2);
}

#[test]
fn share_writes_output_file() {
    let rep = fixture("examples/demo/head/report.json");
    let out_file = std::env::temp_dir().join("cb_share_out.md");
    let _ = std::fs::remove_file(&out_file);
    let o = execute([
        "cogsbeacon",
        "share",
        &rep,
        "--format",
        "markdown",
        "--out",
        out_file.to_str().unwrap(),
    ]);
    assert_eq!(o.code, 0, "stderr: {}", o.err);
    let body = std::fs::read_to_string(&out_file).unwrap();
    let _ = std::fs::remove_file(&out_file);
    assert!(body.contains("CogsBeacon Summary"));
    assert!(!body.contains("CB-SECRET-MARKER"));
}
