//! Planned adapter. Task H2a replaces this whole file; keep `pub static ADAPTER` and the trait impl shape.

use super::base::Adapter;
use crate::error::{Error, Result};
use crate::model::Record;
use std::path::Path;

pub struct OtelAdapter;
pub static ADAPTER: OtelAdapter = OtelAdapter;

impl Adapter for OtelAdapter {
    fn name(&self) -> &'static str {
        "otel"
    }
    fn request_level(&self) -> bool {
        true
    }
    fn description(&self) -> &'static str {
        "OTLP/JSON traces with OpenTelemetry GenAI spans"
    }
    fn built(&self) -> bool {
        false
    }
    fn sniff(&self, _path: &Path, _head: &str) -> bool {
        false
    }
    fn parse(&self, _path: &Path) -> Result<Vec<Record>> {
        Err(Error::lookup("adapter 'otel' is planned but not built in this version"))
    }
}
