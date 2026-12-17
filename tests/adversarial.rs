// SPDX-License-Identifier: Apache-2.0
//! Adversarial inputs for every built usage adapter.
//!
//! Each case is fed to the real CLI in a child process: the result must be a valid report (exit 0)
//! or an input error (exit 2), never a panic and never a hang past 10 seconds.

mod common;

use cogsbeacon::adapters;
use serde_json::{Value, json};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(10);
const UNICODE_MODEL: &str = "模型-🚀-unicode";

struct Outcome {
    code: Option<i32>,
    out_dir: PathBuf,
    stderr: String,
    elapsed: Duration,
}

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

fn fixture_ext(name: &str) -> String {
    input_path(name)
        .extension()
        .map(|ext| ext.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn fixture_bytes(name: &str) -> Vec<u8> {
    fs::read(input_path(name)).expect("fixture bytes")
}

fn fixture_value(name: &str) -> Value {
    let text = fs::read_to_string(input_path(name)).expect("fixture text");
    if matches!(name, "bedrock" | "openai_usage" | "anthropic_usage") {
        let first = text.lines().find(|line| !line.trim().is_empty()).expect("first line");
        serde_json::from_str(first).expect("first fixture line is JSON")
    } else {
        serde_json::from_str(&text).expect("fixture is one JSON document")
    }
}

fn mutate_fixture(name: &str, mutate: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut value = fixture_value(name);
    mutate(&mut value);
    serde_json::to_vec(&value).expect("mutated JSON serializes")
}

fn native(rows: &[Value]) -> Vec<u8> {
    let mut body = String::new();
    for row in rows {
        body.push_str(&serde_json::to_string(row).expect("native row serializes"));
        body.push('\n');
    }
    body.into_bytes()
}

fn find_attr_mut<'a>(value: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    match value {
        Value::Object(map) => {
            if map.get("key").and_then(Value::as_str) == Some(key) {
                return map.get_mut("value");
            }
            for child in map.values_mut() {
                if let Some(found) = find_attr_mut(child, key) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => {
            for child in items {
                if let Some(found) = find_attr_mut(child, key) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn set_otel_int(value: &mut Value, key: &str, token: Value) {
    let attr = find_attr_mut(value, key).expect("OTel attribute");
    attr.as_object_mut()
        .expect("attribute value object")
        .insert("intValue".to_string(), token);
}

fn set_models(value: &mut Value, model: &str) {
    match value {
        Value::Object(map) => {
            if map
                .get("key")
                .and_then(Value::as_str)
                .is_some_and(|key| key == "gen_ai.response.model" || key == "gen_ai.request.model")
            {
                if let Some(Value::Object(inner)) = map.get_mut("value") {
                    inner.insert("stringValue".to_string(), Value::String(model.to_string()));
                }
            }
            for key in ["model", "modelId"] {
                if let Some(Value::String(text)) = map.get_mut(key) {
                    *text = model.to_string();
                }
            }
            for child in map.values_mut() {
                set_models(child, model);
            }
        }
        Value::Array(items) => {
            for child in items {
                set_models(child, model);
            }
        }
        _ => {}
    }
}

fn litellm_rows() -> (Vec<String>, Vec<Vec<String>>) {
    let text = fs::read_to_string(input_path("litellm")).expect("litellm fixture text");
    let mut reader = csv::ReaderBuilder::new().from_reader(text.as_bytes());
    let headers: Vec<String> = reader
        .headers()
        .expect("CSV headers")
        .iter()
        .map(str::to_string)
        .collect();
    let mut rows = Vec::new();
    for record in reader.records() {
        rows.push(record.expect("CSV row").iter().map(str::to_string).collect());
    }
    (headers, rows)
}

fn litellm_bytes(headers: &[String], rows: &[Vec<String>]) -> Vec<u8> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(headers).expect("CSV header write");
    for row in rows {
        writer.write_record(row).expect("CSV row write");
    }
    writer.into_inner().expect("CSV bytes")
}

fn litellm_set(column: &str, value: &str) -> Vec<u8> {
    let (headers, mut rows) = litellm_rows();
    let index = headers.iter().position(|name| name == column).expect("CSV column");
    for row in &mut rows {
        row[index] = value.to_string();
    }
    litellm_bytes(&headers, &rows)
}

fn run_report(name: &str, path: &Path) -> Outcome {
    let out_dir = common::tmpdir();
    let log_dir = common::tmpdir();
    let stdout_path = log_dir.join("stdout.txt");
    let stderr_path = log_dir.join("stderr.txt");
    let spec = format!("{name}={}", path.display());
    let pricing = common::pricing_path();
    let args = [
        "report",
        "--usage",
        spec.as_str(),
        "--pricing",
        pricing.to_str().expect("pricing path"),
        "--out",
        out_dir.to_str().expect("out path"),
    ];
    let stdout = File::create(&stdout_path).expect("stdout file");
    let stderr = File::create(&stderr_path).expect("stderr file");
    let start = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_cogsbeacon"))
        .args(args)
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr))
        .spawn()
        .expect("spawn cogsbeacon");
    let code = loop {
        match child.try_wait().expect("wait for cogsbeacon") {
            Some(status) => break status.code(),
            None => {
                if start.elapsed() > LIMIT {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("{name} still running after {LIMIT:?} on {}", path.display());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    };
    Outcome {
        code,
        out_dir,
        stderr: fs::read_to_string(&stderr_path).unwrap_or_default(),
        elapsed: start.elapsed(),
    }
}

fn assert_safe(name: &str, label: &str, bytes: &[u8]) {
    let path = common::tmpdir().join(format!("input-{label}.{}", fixture_ext(name)));
    fs::write(&path, bytes).expect("write adversarial input");
    let outcome = run_report(name, &path);
    assert!(outcome.elapsed < LIMIT, "{name}/{label}: took {:?}", outcome.elapsed);
    match outcome.code {
        Some(2) => {}
        Some(0) => assert!(
            outcome.out_dir.join("report.json").is_file(),
            "{name}/{label}: exit 0 without report.json"
        ),
        other => panic!(
            "{name}/{label}: unexpected exit {other:?}: {}",
            outcome.stderr.lines().next().unwrap_or("")
        ),
    }
}

fn negative_tokens(name: &str) -> Vec<u8> {
    match name {
        "jsonl" => native(&[json!({
            "ts": "2026-01-05T10:00:00Z", "model": "m", "input_tokens": -1, "output_tokens": 10
        })]),
        "otel" => mutate_fixture("otel", |value| {
            set_otel_int(value, "gen_ai.usage.input_tokens", json!("-1"));
        }),
        "bedrock" => mutate_fixture("bedrock", |value| {
            value["input"]["inputTokenCount"] = json!(-1);
        }),
        "litellm" => litellm_set("prompt_tokens", "-1"),
        "langfuse" => mutate_fixture("langfuse", |value| {
            value[0]["usageDetails"]["input"] = json!(-1);
        }),
        "openai_usage" => mutate_fixture("openai_usage", |value| {
            value["data"][0]["results"][0]["input_tokens"] = json!(-1);
        }),
        "anthropic_usage" => mutate_fixture("anthropic_usage", |value| {
            value["data"][0]["results"][0]["uncached_input_tokens"] = json!(-1);
        }),
        other => panic!("no negative-token payload for {other}"),
    }
}

fn wrong_types(name: &str) -> Vec<u8> {
    match name {
        "jsonl" => native(&[json!({
            "ts": "2026-01-05T10:00:00Z", "model": "m", "input_tokens": "many"
        })]),
        "otel" => mutate_fixture("otel", |value| {
            set_otel_int(value, "gen_ai.usage.input_tokens", json!("many"));
        }),
        "bedrock" => mutate_fixture("bedrock", |value| {
            value["input"]["inputTokenCount"] = json!("many");
        }),
        "litellm" => litellm_set("prompt_tokens", "many"),
        "langfuse" => mutate_fixture("langfuse", |value| {
            value[0]["usageDetails"]["input"] = json!("many");
        }),
        "openai_usage" => mutate_fixture("openai_usage", |value| {
            value["data"][0]["results"][0]["input_tokens"] = json!("many");
        }),
        "anthropic_usage" => mutate_fixture("anthropic_usage", |value| {
            value["data"][0]["results"][0]["uncached_input_tokens"] = json!("many");
        }),
        other => panic!("no wrong-type payload for {other}"),
    }
}

fn mixed_timezones(name: &str) -> Option<Vec<u8>> {
    match name {
        "jsonl" => Some(native(&[
            json!({"ts": "2026-01-05T10:00:00+05:30", "model": "m", "input_tokens": 10, "output_tokens": 5}),
            json!({"ts": "2026-01-05T04:00:00-05:00", "model": "m", "input_tokens": 10, "output_tokens": 5}),
        ])),
        "bedrock" => Some(mutate_fixture("bedrock", |value| {
            value["timestamp"] = json!("2026-02-01T17:00:00+05:00");
        })),
        "litellm" => {
            let (headers, mut rows) = litellm_rows();
            let index = headers.iter().position(|name| name == "startTime").expect("CSV column");
            rows[0][index] = "2026-01-15T09:30:00.000+01:00".to_string();
            Some(litellm_bytes(&headers, &rows))
        }
        "langfuse" => Some(mutate_fixture("langfuse", |value| {
            value[0]["startTime"] = json!("2026-02-10T14:45:00.000+05:30");
        })),
        "anthropic_usage" => Some(mutate_fixture("anthropic_usage", |value| {
            value["data"][0]["starting_at"] = json!("2026-01-01T05:30:00+05:30");
        })),
        // otel uses epoch nanoseconds and openai_usage uses epoch-second bucket bounds.
        "otel" | "openai_usage" => None,
        other => panic!("no mixed-timezone payload for {other}"),
    }
}

fn duplicate_span_ids(name: &str) -> Option<Vec<u8>> {
    match name {
        "jsonl" => Some(native(&[
            json!({"ts": "2026-01-05T10:00:00Z", "model": "m", "input_tokens": 10, "output_tokens": 5, "trace_id": "t", "span_id": "s"}),
            json!({"ts": "2026-01-05T10:00:01Z", "model": "m", "input_tokens": 10, "output_tokens": 5, "trace_id": "t", "span_id": "s"}),
        ])),
        "otel" => Some(mutate_fixture("otel", |value| {
            let spans = value
                .pointer_mut("/resourceSpans/0/scopeSpans/0/spans")
                .and_then(Value::as_array_mut)
                .expect("OTel spans");
            let first = spans.first().cloned().expect("first OTel span");
            spans.push(first);
        })),
        "bedrock" => {
            let text = fs::read_to_string(input_path("bedrock")).expect("bedrock fixture text");
            let first = text.lines().next().expect("bedrock first line");
            Some(format!("{first}\n{first}\n").into_bytes())
        }
        "litellm" => {
            let (headers, mut rows) = litellm_rows();
            let first = rows[0].clone();
            rows.push(first);
            Some(litellm_bytes(&headers, &rows))
        }
        "langfuse" => Some(mutate_fixture("langfuse", |value| {
            let first = value[0].clone();
            if let Value::Array(items) = value {
                items.push(first);
            }
        })),
        // The aggregate adapters have no span ids to duplicate.
        "openai_usage" | "anthropic_usage" => None,
        other => panic!("no duplicate-span payload for {other}"),
    }
}

fn unicode_models(name: &str) -> Vec<u8> {
    match name {
        "jsonl" => native(&[json!({
            "ts": "2026-01-05T10:00:00Z", "model": UNICODE_MODEL, "input_tokens": 10, "output_tokens": 5
        })]),
        "litellm" => litellm_set("model", UNICODE_MODEL),
        "otel" | "bedrock" | "langfuse" | "openai_usage" | "anthropic_usage" => {
            mutate_fixture(name, |value| set_models(value, UNICODE_MODEL))
        }
        other => panic!("no unicode-model payload for {other}"),
    }
}

#[test]
fn empty_whitespace_and_truncated_inputs() {
    for name in adapters::names() {
        assert_safe(name, "empty", b"");
        assert_safe(name, "whitespace", b" \n\t\r\n");
        let truncated = if name == "litellm" {
            b"{\"model\":\"gpt-4o\",\"prompt_tokens\":".to_vec()
        } else {
            let mut bytes = fixture_bytes(name);
            let half = bytes.len() / 2;
            bytes.truncate(half);
            bytes
        };
        assert_safe(name, "truncated", &truncated);
    }
}

#[test]
fn wrong_types_and_negative_tokens() {
    for name in adapters::names() {
        assert_safe(name, "wrong-type", &wrong_types(name));
        let outcome_bytes = negative_tokens(name);
        let path = common::tmpdir().join(format!("input-negative.{}", fixture_ext(name)));
        fs::write(&path, &outcome_bytes).expect("write negative-token input");
        let outcome = run_report(name, &path);
        assert!(outcome.elapsed < LIMIT, "{name}/negative took {:?}", outcome.elapsed);
        assert_eq!(
            outcome.code,
            Some(2),
            "{name}: negative token count must be rejected, stderr: {}",
            outcome.stderr.lines().next().unwrap_or("")
        );
    }
}

#[test]
fn ten_megabyte_single_line() {
    let huge = vec![b'x'; 10 * 1024 * 1024];
    for name in adapters::names() {
        assert_safe(name, "huge-line", &huge);
    }
}

#[test]
fn mixed_timezones_unicode_models_bom_and_duplicate_spans() {
    for name in adapters::names() {
        if let Some(payload) = mixed_timezones(name) {
            assert_safe(name, "mixed-timezones", &payload);
        }
        assert_safe(name, "unicode-model", &unicode_models(name));
        if let Some(payload) = duplicate_span_ids(name) {
            assert_safe(name, "duplicate-spans", &payload);
        }
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice(&fixture_bytes(name));
        assert_safe(name, "bom", &bom);
    }
}
