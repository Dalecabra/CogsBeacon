// SPDX-License-Identifier: Apache-2.0
//! Reference eval reader: one JSON object per line `{case_id|id, pass|passed|success, trace_id?, cost?}`.

use super::base::{EvalReader, to_bool};
use crate::adapters::base::{each_json, first_json_line, to_decimal, to_opt_str};
use crate::error::{Error, Result};
use crate::model::EvalCase;
use serde_json::Value;
use std::path::Path;

const PASS_KEYS: [&str; 3] = ["pass", "passed", "success"];

pub struct JsonlEvalReader;
pub static READER: JsonlEvalReader = JsonlEvalReader;

impl EvalReader for JsonlEvalReader {
    fn name(&self) -> &'static str {
        "jsonl"
    }
    fn description(&self) -> &'static str {
        "JSONL eval results: {case_id, pass, trace_id?, cost?}"
    }
    fn sniff(&self, _path: &Path, head: &str) -> bool {
        match first_json_line(head) {
            Some(Value::Object(o)) => {
                PASS_KEYS.iter().any(|k| o.contains_key(*k)) && (o.contains_key("case_id") || o.contains_key("id"))
            }
            _ => false,
        }
    }
    fn parse(&self, path: &Path) -> Result<Vec<EvalCase>> {
        let src = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut out = Vec::new();
        each_json(path, &src, |line, v| {
            let Value::Object(obj) = v else {
                return Err(Error::adapter(&src, line, "expected a JSON object"));
            };
            let id_val = if obj.contains_key("case_id") {
                obj.get("case_id")
            } else {
                obj.get("id")
            };
            let case_id = to_opt_str(id_val)
                .map(|s| s.to_string())
                .ok_or_else(|| Error::adapter(&src, line, "missing case_id"))?;
            let key = PASS_KEYS
                .iter()
                .find(|k| obj.contains_key(**k))
                .ok_or_else(|| Error::adapter(&src, line, "missing pass/passed/success"))?;
            out.push(EvalCase {
                case_id,
                passed: to_bool(&obj[*key], key, &src, line)?,
                trace_id: to_opt_str(obj.get("trace_id")).map(|s| s.to_string()),
                cost: to_decimal(obj.get("cost"), "cost", &src, line)?,
                source: "jsonl".to_string(),
            });
            Ok(())
        })?;
        Ok(out)
    }
}
