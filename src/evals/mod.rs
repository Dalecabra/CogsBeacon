// SPDX-License-Identifier: Apache-2.0
//! Eval-reader registry. Planned readers are pre-registered as stubs.

pub mod base;
pub mod jsonl;
pub mod promptfoo;

use crate::adapters::base::read_head;
use crate::error::{Error, Result};
use base::EvalReader;
use std::path::Path;

fn registry() -> Vec<&'static dyn EvalReader> {
    vec![&promptfoo::READER, &jsonl::READER]
}

pub fn names() -> Vec<&'static str> {
    registry().into_iter().filter(|r| r.built()).map(|r| r.name()).collect()
}

pub fn built() -> Vec<&'static dyn EvalReader> {
    registry().into_iter().filter(|r| r.built()).collect()
}

pub fn get(name: &str) -> Result<&'static dyn EvalReader> {
    match registry().into_iter().find(|r| r.name() == name) {
        None => Err(Error::lookup(format!(
            "unknown eval reader '{name}' (known: {})",
            names().join(", ")
        ))),
        Some(r) if !r.built() => Err(Error::lookup(format!(
            "eval reader '{name}' is planned but not built in this version"
        ))),
        Some(r) => Ok(r),
    }
}

pub fn detect(path: &Path) -> Result<&'static dyn EvalReader> {
    let head = read_head(path)?;
    let all = built();
    let ordered = all
        .iter()
        .filter(|r| r.name() != "jsonl")
        .chain(all.iter().filter(|r| r.name() == "jsonl"));
    for r in ordered {
        if r.sniff(path, &head) {
            return Ok(*r);
        }
    }
    let file = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Err(Error::lookup(format!(
        "{file}: eval format not recognized; pass READER=FILE (known: {})",
        names().join(", ")
    )))
}
