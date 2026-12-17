// SPDX-License-Identifier: Apache-2.0
//! Load usage, billing and eval files through the registries. Paths become basenames plus SHA-256.

use crate::error::{Error, Result};
use crate::jsonutil::sha256_file;
use crate::model::{EvalCase, Record};
use crate::{adapters, evals};
use std::path::{Path, PathBuf};

pub struct LoadedInput {
    pub name: String,
    pub sha256: String,
    pub adapter: String,
    pub request_level: bool,
    pub records: Vec<Record>,
}

pub struct LoadedEvals {
    pub name: String,
    pub sha256: String,
    pub reader: String,
    pub cases: Vec<EvalCase>,
}

/// `NAME=FILE` selects a named adapter or reader; otherwise the whole string is a path.
pub fn parse_spec(spec: &str, known: &[&str]) -> (Option<String>, PathBuf) {
    if let Some((name, rest)) = spec.split_once('=') {
        if known.contains(&name) {
            return (Some(name.to_string()), PathBuf::from(rest));
        }
    }
    (None, PathBuf::from(spec))
}

fn check(path: &Path) -> Result<()> {
    if path.is_file() {
        Ok(())
    } else {
        Err(Error::input(format!("input file not found: {}", path.display())))
    }
}

fn base_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn load_usage(spec: &str) -> Result<LoadedInput> {
    let (name, path) = parse_spec(spec, &adapters::names());
    check(&path)?;
    let adapter = match name {
        Some(n) => adapters::get(&n)?,
        None => adapters::detect(&path)?,
    };
    let records = adapter.parse(&path)?;
    Ok(LoadedInput {
        name: base_name(&path),
        sha256: sha256_file(&path)?,
        adapter: adapter.name().to_string(),
        request_level: adapter.request_level(),
        records,
    })
}

pub fn load_evals(spec: &str) -> Result<LoadedEvals> {
    let (name, path) = parse_spec(spec, &evals::names());
    check(&path)?;
    let reader = match name {
        Some(n) => evals::get(&n)?,
        None => evals::detect(&path)?,
    };
    let cases = reader.parse(&path)?;
    Ok(LoadedEvals {
        name: base_name(&path),
        sha256: sha256_file(&path)?,
        reader: reader.name().to_string(),
        cases,
    })
}
