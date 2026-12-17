//! Planned adapter. Task H2a replaces this whole file; keep `pub static ADAPTER` and the trait impl shape.

use super::base::Adapter;
use crate::error::{Error, Result};
use crate::model::Record;
use std::path::Path;

pub struct BedrockAdapter;
pub static ADAPTER: BedrockAdapter = BedrockAdapter;

impl Adapter for BedrockAdapter {
    fn name(&self) -> &'static str {
        "bedrock"
    }
    fn request_level(&self) -> bool {
        true
    }
    fn description(&self) -> &'static str {
        "Amazon Bedrock model invocation logs"
    }
    fn built(&self) -> bool {
        false
    }
    fn sniff(&self, _path: &Path, _head: &str) -> bool {
        false
    }
    fn parse(&self, _path: &Path) -> Result<Vec<Record>> {
        Err(Error::lookup(
            "adapter 'bedrock' is planned but not built in this version",
        ))
    }
}
