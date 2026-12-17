//! Planned adapter. Task H2c replaces this whole file; keep `pub static ADAPTER` and the trait impl shape.

use super::base::Adapter;
use crate::error::{Error, Result};
use crate::model::Record;
use std::path::Path;

pub struct AnthropicUsageAdapter;
pub static ADAPTER: AnthropicUsageAdapter = AnthropicUsageAdapter;

impl Adapter for AnthropicUsageAdapter {
    fn name(&self) -> &'static str {
        "anthropic_usage"
    }
    fn request_level(&self) -> bool {
        false
    }
    fn description(&self) -> &'static str {
        "Anthropic usage and cost report pages (aggregate)"
    }
    fn built(&self) -> bool {
        false
    }
    fn sniff(&self, _path: &Path, _head: &str) -> bool {
        false
    }
    fn parse(&self, _path: &Path) -> Result<Vec<Record>> {
        Err(Error::lookup(
            "adapter 'anthropic_usage' is planned but not built in this version",
        ))
    }
}
