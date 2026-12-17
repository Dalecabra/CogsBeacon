//! Planned eval reader. Task H2c replaces this whole file; keep `pub static READER`.

use super::base::EvalReader;
use crate::error::{Error, Result};
use crate::model::EvalCase;
use std::path::Path;

pub struct PromptfooReader;
pub static READER: PromptfooReader = PromptfooReader;

impl EvalReader for PromptfooReader {
    fn name(&self) -> &'static str {
        "promptfoo"
    }
    fn description(&self) -> &'static str {
        "promptfoo results JSON (promptfoo eval -o results.json)"
    }
    fn built(&self) -> bool {
        false
    }
    fn sniff(&self, _path: &Path, _head: &str) -> bool {
        false
    }
    fn parse(&self, _path: &Path) -> Result<Vec<EvalCase>> {
        Err(Error::lookup(
            "eval reader 'promptfoo' is planned but not built in this version",
        ))
    }
}
