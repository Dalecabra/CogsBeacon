// SPDX-License-Identifier: Apache-2.0
//! Load usage, billing and eval files through the registries. Paths become basenames plus SHA-256.

use crate::adapters::base::Source;
use crate::error::{Error, Result};
use crate::model::{EvalCase, Record};
use crate::{adapters, evals};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct LoadedInput {
    pub name: String,
    pub sha256: String,
    pub adapter: String,
    pub request_level: bool,
    pub records: Vec<Record>,
    pub skipped_lines: usize,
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
    let mut source = Source::open(&path)?;
    let adapter = match name {
        Some(n) => adapters::get(&n)?,
        None => {
            let head = source.head()?;
            if head.trim().is_empty() {
                return Err(Error::input(format!(
                    "{}: empty input or no data in header",
                    source.name
                )));
            }
            adapters::built()
                .into_iter()
                .find(|a| a.sniff(&path, &head))
                .ok_or_else(|| {
                    Error::lookup(format!(
                        "{}: format not recognized; pass NAME=FILE (known: {})",
                        source.name,
                        adapters::names().join(", ")
                    ))
                })?
        }
    };
    let mut records = adapter.parse_stream(&mut source)?;
    for r in &records {
        let writes = adapters::base::write_total(&r.cache_write_tokens, &r.source, r.line)?;
        r.uncached_input_tokens
            .checked_add(r.cache_read_tokens)
            .and_then(|n| n.checked_add(writes))
            .and_then(|n| n.checked_add(r.output_tokens))
            .ok_or_else(|| Error::adapter(&r.source, r.line, "record token overflow"))?;
    }
    intern_record_strings(&mut records);
    records.shrink_to_fit();
    Ok(LoadedInput {
        skipped_lines: source.skipped_lines,
        name: base_name(&path),
        sha256: source.digest(),
        adapter: adapter.name().to_string(),
        request_level: adapter.request_level(),
        records,
    })
}

pub fn load_evals(spec: &str) -> Result<LoadedEvals> {
    let (name, path) = parse_spec(spec, &evals::names());
    check(&path)?;
    let mut source = Source::open(&path)?;
    let reader = match name {
        Some(n) => evals::get(&n)?,
        None => {
            let head = source.head()?;
            if head.trim().is_empty() {
                return Err(Error::input(format!(
                    "{}: empty input or no data in header",
                    source.name
                )));
            }
            evals::built()
                .into_iter()
                .find(|a| a.sniff(&path, &head))
                .ok_or_else(|| {
                    Error::lookup(format!(
                        "{}: format not recognized; pass NAME=FILE (known: {})",
                        source.name,
                        evals::names().join(", ")
                    ))
                })?
        }
    };
    let cases = reader.parse_stream(&mut source)?;
    Ok(LoadedEvals {
        name: base_name(&path),
        sha256: source.digest(),
        reader: reader.name().to_string(),
        cases,
    })
}

fn intern_record_strings(records: &mut [Record]) {
    let mut pool: HashSet<Arc<str>> = HashSet::new();
    fn intern(pool: &mut HashSet<Arc<str>>, s: &mut Arc<str>) {
        if let Some(existing) = pool.get(s.as_ref()) {
            *s = existing.clone();
        } else {
            pool.insert(s.clone());
        }
    }
    fn intern_opt(pool: &mut HashSet<Arc<str>>, s: &mut Option<Arc<str>>) {
        if let Some(v) = s.as_mut() {
            intern(pool, v);
        }
    }
    for r in records {
        intern(&mut pool, &mut r.provider);
        intern(&mut pool, &mut r.model);
        intern(&mut pool, &mut r.service_tier);
        intern(&mut pool, &mut r.source);
        intern_opt(&mut pool, &mut r.trace_id);
        intern_opt(&mut pool, &mut r.idempotency_key);
        intern_opt(&mut pool, &mut r.input_hash);
        intern_opt(&mut pool, &mut r.prefix_hash);
        intern_opt(&mut pool, &mut r.error_type);
        intern_opt(&mut pool, &mut r.feature_tag);
        intern_opt(&mut pool, &mut r.region);
    }
}
