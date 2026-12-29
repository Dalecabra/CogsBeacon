// SPDX-License-Identifier: Apache-2.0
//! Eval-reader contract. Readers yield EvalCase; they never read prompts or outputs.

use crate::error::{Error, Result};
use crate::model::EvalCase;
use serde_json::Value;
use std::path::Path;

pub trait EvalReader: Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn built(&self) -> bool {
        true
    }
    fn sniff(&self, path: &Path, head: &str) -> bool;
    fn parse(&self, path: &Path) -> Result<Vec<EvalCase>> {
        self.parse_stream(&mut crate::adapters::base::Source::open(path)?)
    }
    /// Built-in readers implement this method. Existing path-only implementations
    /// can still be called with parse(path).
    fn parse_stream(&self, _source: &mut crate::adapters::base::Source) -> Result<Vec<EvalCase>> {
        Err(Error::input("this reader only supports parsing by path"))
    }
}

pub fn to_bool(value: &Value, field: &str, src: &str, line: usize) -> Result<bool> {
    match value {
        Value::Bool(b) => return Ok(*b),
        Value::Number(n) => match n.as_i64() {
            Some(0) => return Ok(false),
            Some(1) => return Ok(true),
            _ => {}
        },
        Value::String(s) => match s.trim().to_lowercase().as_str() {
            "true" | "1" | "pass" | "passed" | "success" | "ok" | "yes" => return Ok(true),
            "false" | "0" | "fail" | "failed" | "failure" | "error" | "no" => return Ok(false),
            _ => {}
        },
        _ => {}
    }
    Err(Error::adapter(src, line, format!("{field} must be a boolean")))
}
