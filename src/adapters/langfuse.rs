//! Planned adapter. Task H2b replaces this whole file; keep `pub static ADAPTER` and the trait impl shape.

use super::base::Adapter;
use crate::error::{Error, Result};
use crate::model::Record;
use std::path::Path;

pub struct LangfuseAdapter;
pub static ADAPTER: LangfuseAdapter = LangfuseAdapter;

impl Adapter for LangfuseAdapter {
    fn name(&self) -> &'static str {
        "langfuse"
    }
    fn request_level(&self) -> bool {
        true
    }
    fn description(&self) -> &'static str {
        "Langfuse observations export (generations)"
    }
    fn built(&self) -> bool {
        false
    }
    fn sniff(&self, _path: &Path, _head: &str) -> bool {
        false
    }
    fn parse(&self, _path: &Path) -> Result<Vec<Record>> {
        Err(Error::lookup(
            "adapter 'langfuse' is planned but not built in this version",
        ))
    }
}
