// SPDX-License-Identifier: Apache-2.0
//! Print an adapter's records as expected.jsonl lines. Bootstrap only: check every value by hand.

use cogsbeacon::adapters::{self, base::record_to_value};
use cogsbeacon::jsonutil::canonical;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: dump_records ADAPTER FILE");
        std::process::exit(2);
    }
    let result = adapters::get(&args[1]).and_then(|a| a.parse(Path::new(&args[2])));
    match result {
        Ok(records) => {
            for r in records {
                println!("{}", canonical(&record_to_value(&r)));
            }
            eprintln!("# CHECK EVERY VALUE AGAINST THE INPUT BEFORE SAVING AS expected.jsonl");
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
    }
}
