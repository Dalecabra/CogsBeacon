//! Planned adapter. Task H2c replaces this whole file; keep `pub static ADAPTER` and the trait impl shape.

use super::base::Adapter;
use crate::error::{Error, Result};
use crate::model::Record;
use std::path::Path;

pub struct OpenaiUsageAdapter;
pub static ADAPTER: OpenaiUsageAdapter = OpenaiUsageAdapter;

impl Adapter for OpenaiUsageAdapter {
    fn name(&self) -> &'static str {
        "openai_usage"
    }
    fn request_level(&self) -> bool {
        false
    }
    fn description(&self) -> &'static str {
        "OpenAI organization Usage and Costs API pages (aggregate)"
    }
    fn built(&self) -> bool {
        false
    }
    fn sniff(&self, _path: &Path, _head: &str) -> bool {
        false
    }
    fn parse(&self, _path: &Path) -> Result<Vec<Record>> {
        Err(Error::lookup(
            "adapter 'openai_usage' is planned but not built in this version",
        ))
    }
}
