// SPDX-License-Identifier: Apache-2.0
//! promptfoo results JSON (`promptfoo eval -o results.json`) eval reader.
//!
//! Accepts the full export (`results.results`) and per-result JSONL rows. Only the pass flag,
//! per-result cost, trace id and stable test/prompt indices are kept; prompt and response text
//! are ignored.

use super::base::{EvalReader, to_bool};
use crate::adapters::base::{each_json, first_json_line, to_decimal, to_int, to_opt_str};
use crate::error::{Error, Result};
use crate::model::EvalCase;
use serde_json::{Map, Value};
use std::path::Path;

pub struct PromptfooReader;
pub static READER: PromptfooReader = PromptfooReader;

fn row_case(row: &Map<String, Value>, src: &str, line: usize) -> Result<EvalCase> {
    let test_idx = row
        .get("testIdx")
        .ok_or_else(|| Error::adapter(src, line, "missing 'testIdx'"))?;
    let prompt_idx = row
        .get("promptIdx")
        .ok_or_else(|| Error::adapter(src, line, "missing 'promptIdx'"))?;
    let success = row
        .get("success")
        .ok_or_else(|| Error::adapter(src, line, "missing 'success'"))?;
    let test_idx = to_int(Some(test_idx), "testIdx", src, line, 0)?;
    let prompt_idx = to_int(Some(prompt_idx), "promptIdx", src, line, 0)?;
    Ok(EvalCase {
        case_id: format!("test{test_idx}:prompt{prompt_idx}"),
        passed: to_bool(success, "success", src, line)?,
        trace_id: to_opt_str(row.get("traceId")).map(|s| s.to_string()),
        cost: to_decimal(row.get("cost"), "cost", src, line)?,
        source: "promptfoo".to_string(),
    })
}

fn results_rows(doc: &Map<String, Value>) -> Option<&Vec<Value>> {
    doc.get("results")
        .and_then(Value::as_object)
        .and_then(|r| r.get("results"))
        .and_then(Value::as_array)
}

fn is_row(obj: &Map<String, Value>) -> bool {
    obj.contains_key("testIdx") && obj.contains_key("promptIdx") && obj.contains_key("success")
}

impl EvalReader for PromptfooReader {
    fn name(&self) -> &'static str {
        "promptfoo"
    }
    fn description(&self) -> &'static str {
        "promptfoo results JSON (promptfoo eval -o results.json) or JSONL rows"
    }
    fn sniff(&self, _path: &Path, head: &str) -> bool {
        if let Some(Value::Object(obj)) = first_json_line(head) {
            if results_rows(&obj).is_some() || is_row(&obj) {
                return true;
            }
        }
        (head.contains("\"testIdx\"") && head.contains("\"promptIdx\""))
            || (head.contains("\"evalId\"") && head.contains("\"results\"") && head.contains("\"version\""))
    }
    fn parse(&self, path: &Path) -> Result<Vec<EvalCase>> {
        let src = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut out = Vec::new();
        each_json(path, &src, |line, value| {
            let Value::Object(doc) = value else {
                return Err(Error::adapter(&src, line, "expected a JSON object"));
            };
            if let Some(rows) = results_rows(&doc) {
                for row in rows {
                    let row = row
                        .as_object()
                        .ok_or_else(|| Error::adapter(&src, line, "promptfoo result must be an object"))?;
                    out.push(row_case(row, &src, line)?);
                }
            } else if is_row(&doc) {
                out.push(row_case(&doc, &src, line)?);
            } else {
                return Err(Error::adapter(&src, line, "unrecognized promptfoo results document"));
            }
            Ok(())
        })?;
        Ok(out)
    }
}
