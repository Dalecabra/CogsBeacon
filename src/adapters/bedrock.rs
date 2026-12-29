// SPDX-License-Identifier: Apache-2.0
//! Amazon Bedrock model invocation logs (docs/SPEC.md 3.3).
//!
//! Input bodies are canonical-JSON hashed in memory and dropped; output bodies are ignored.

use super::base::*;
use crate::error::{Error, Result};
use crate::model::{Record, Status};
use serde_json::{Map, Value};
use std::path::Path;

pub struct BedrockAdapter;
pub static ADAPTER: BedrockAdapter = BedrockAdapter;

impl Adapter for BedrockAdapter {
    fn name(&self) -> &'static str {
        "bedrock"
    }
    fn request_level(&self) -> bool {
        true
    }
    fn description(&self) -> &'static str {
        "Amazon Bedrock model invocation logs (JSON lines or CloudWatch export)"
    }
    fn sniff(&self, _path: &Path, head: &str) -> bool {
        head.contains("ModelInvocationLog")
    }
    fn parse_stream(&self, source: &mut Source) -> Result<Vec<Record>> {
        let src = source.name.clone();
        let mut out = Vec::new();
        each_json_stream(&mut source.reader, &src, |line, value| {
            let Some(obj) = value.as_object() else {
                source.skipped_lines += 1;
                return Ok(());
            };
            if is_log(obj) {
                out.push(record_from_log(obj, &src, line)?);
                return Ok(());
            }
            if let Some(message) = obj.get("message").and_then(Value::as_str) {
                if let Ok(inner) = serde_json::from_str::<Value>(message) {
                    if let Some(inner_obj) = inner.as_object() {
                        if is_log(inner_obj) {
                            out.push(record_from_log(inner_obj, &src, line)?);
                            return Ok(());
                        }
                    }
                }
            }
            source.skipped_lines += 1;
            Ok(())
        })?;
        Ok(out)
    }
}

fn is_log(obj: &Map<String, Value>) -> bool {
    obj.get("schemaType").and_then(Value::as_str) == Some("ModelInvocationLog")
}

fn record_from_log(obj: &Map<String, Value>, src: &str, line: usize) -> Result<Record> {
    let ts = parse_ts(obj.get("timestamp"), src, line)?;
    let raw_model = to_opt_str(obj.get("modelId")).ok_or_else(|| Error::adapter(src, line, "missing 'modelId'"))?;
    let model = match raw_model.rsplit_once('/') {
        Some((_, tail)) if !tail.is_empty() => Arc::from(tail),
        _ => raw_model,
    };
    let mut r = Record::new(ts, model);
    r.provider = Arc::from("bedrock");
    r.region = to_opt_str(obj.get("region"));
    r.span_id = to_opt_str(obj.get("requestId"));
    let input = obj.get("input").and_then(Value::as_object);
    let field = |name: &str| input.and_then(|m| m.get(name));
    // Bedrock's inputTokenCount excludes cached tokens (docs/sources/H2a.md, S-H2a-16/17).
    r.uncached_input_tokens = to_int(field("inputTokenCount"), "input.inputTokenCount", src, line, 0)?;
    r.cache_read_tokens = to_int(
        field("cacheReadInputTokenCount"),
        "input.cacheReadInputTokenCount",
        src,
        line,
        0,
    )?;
    let write = to_int(
        field("cacheWriteInputTokenCount"),
        "input.cacheWriteInputTokenCount",
        src,
        line,
        0,
    )?;
    if write > 0 {
        r.cache_write_tokens = vec![("default".to_string(), write)];
    }
    r.output_tokens = to_int(
        obj.get("output").and_then(|o| o.get("outputTokenCount")),
        "output.outputTokenCount",
        src,
        line,
        0,
    )?;
    if let Some(body) = field("inputBodyJson") {
        if !body.is_null() {
            if let Ok(text) = serde_json::to_string(body) {
                let (input_hash, prefix_hash) = text_hashes(&text);
                r.input_hash = Some(input_hash.into());
                r.prefix_hash = Some(prefix_hash.into());
            }
        }
    }
    // No error/status field is documented for invocation logs: never guess a status.
    r.status = Status::Unknown;
    r.source = Arc::from("bedrock");
    r.line = line;
    Ok(r)
}
