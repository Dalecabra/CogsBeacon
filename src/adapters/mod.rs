// SPDX-License-Identifier: Apache-2.0
//! Usage-adapter registry. Every planned adapter is pre-registered (as a stub until built), so builders
//! never edit this file. Detection tries built adapters in registry order, `jsonl` last.

pub mod anthropic_usage;
pub mod base;
pub mod bedrock;
pub mod jsonl;
pub mod langfuse;
pub mod litellm;
pub mod openai_usage;
pub mod otel;

use crate::error::{Error, Result};
use base::{Adapter, read_head};
use std::path::Path;

fn registry() -> Vec<&'static dyn Adapter> {
    vec![
        &otel::ADAPTER,
        &bedrock::ADAPTER,
        &litellm::ADAPTER,
        &langfuse::ADAPTER,
        &openai_usage::ADAPTER,
        &anthropic_usage::ADAPTER,
        &jsonl::ADAPTER,
    ]
}

pub fn built() -> Vec<&'static dyn Adapter> {
    registry().into_iter().filter(|a| a.built()).collect()
}

pub fn names() -> Vec<&'static str> {
    built().iter().map(|a| a.name()).collect()
}

pub fn get(name: &str) -> Result<&'static dyn Adapter> {
    match registry().into_iter().find(|a| a.name() == name) {
        None => Err(Error::lookup(format!(
            "unknown adapter '{name}' (known: {})",
            names().join(", ")
        ))),
        Some(a) if !a.built() => Err(Error::lookup(format!(
            "adapter '{name}' is planned but not built in this version"
        ))),
        Some(a) => Ok(a),
    }
}

pub fn detect(path: &Path) -> Result<&'static dyn Adapter> {
    let head = read_head(path)?;
    let all = built();
    let ordered = all
        .iter()
        .filter(|a| a.name() != "jsonl")
        .chain(all.iter().filter(|a| a.name() == "jsonl"));
    for a in ordered {
        if a.sniff(path, &head) {
            return Ok(*a);
        }
    }
    let file = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Err(Error::lookup(format!(
        "{file}: format not recognized; pass ADAPTER=FILE (known: {})",
        names().join(", ")
    )))
}
