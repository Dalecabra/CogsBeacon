//! Planned adapter. Task H2b replaces this whole file; keep `pub static ADAPTER` and the trait impl shape.

use super::base::Adapter;
use crate::error::{Error, Result};
use crate::model::Record;
use std::path::Path;

pub struct LitellmAdapter;
pub static ADAPTER: LitellmAdapter = LitellmAdapter;

impl Adapter for LitellmAdapter {
    fn name(&self) -> &'static str {
        "litellm"
    }
    fn request_level(&self) -> bool {
        true
    }
    fn description(&self) -> &'static str {
        "LiteLLM proxy SpendLogs export (CSV or JSON)"
    }
    fn built(&self) -> bool {
        false
    }
    fn sniff(&self, _path: &Path, _head: &str) -> bool {
        false
    }
    fn parse(&self, _path: &Path) -> Result<Vec<Record>> {
        Err(Error::lookup(
            "adapter 'litellm' is planned but not built in this version",
        ))
    }
}
