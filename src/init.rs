// SPDX-License-Identifier: Apache-2.0
//! Offline project setup. Discovery is bounded and never prints the contents of an input.
use crate::adapters::base::Source;
use crate::error::{Error, Result};
use crate::{adapters, evals};
use clap::Args;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::Path;

const CONFIG: &str = r#"# CogsBeacon settings. Uncomment a section and the options you want to change.
# [analysis]
# retry_window_seconds = 120   # Group matching retry attempts within this interval.
# cache_min_input_tokens = 1024 # Ignore short cache candidates.
# cache_min_repeats = 3        # Minimum repeated inputs for a cache opportunity.
# cache_savings_low = 0.41     # Lower estimate of the fraction saved.
# cache_savings_high = 0.80    # Upper estimate of the fraction saved.
# bloat_min_group = 20         # Minimum feature sample for output bloat.
# max_spans_per_trace = 25     # Flag longer traces for loop review.
# window_days = 7              # Unset by default. Override the observed duration.

# [finance]
# monthly_revenue_usd = 50000  # Unset. Revenue used for gross margin estimates.
# monthly_successes = 100000   # Unset. Expected successful outcomes per month.
# monthly_requests = 200000    # Unset. Fallback request volume without evals.

# [gates]
# max_delta_monthly_usd = 100  # Unset. Maximum increase in monthly cost.
# max_cost_per_success_increase_pct = 10 # Unset. Limit the per-success increase.
# max_waste_pct = 20           # Unset. Limit measured waste as a percentage.
# fail_on_unpriced = false     # Fail when a usage record cannot be priced.
"#;
const MAX_DEPTH: usize = 6;

#[derive(Args)]
pub(crate) struct InitArgs {
    /// Use the detected inputs without prompting
    #[arg(long)]
    non_interactive: bool,
    /// Usage file relative to the scaffold directory (repeatable)
    #[arg(long)]
    usage: Vec<String>,
    /// Eval file relative to the scaffold directory (repeatable)
    #[arg(long)]
    evals: Vec<String>,
    /// Directory to scan and initialize
    #[arg(long, default_value = ".")]
    out_dir: std::path::PathBuf,
    /// Overwrite existing generated files
    #[arg(long)]
    force: bool,
    /// Also generate the fork-safe GitHub Actions producer and companion
    #[arg(long)]
    workflows: bool,
    /// Full lowercase commit SHA of the upstream Action
    #[arg(long)]
    action_ref: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Usage,
    Evals,
}

impl Kind {
    fn flag(self) -> &'static str {
        match self {
            Self::Usage => "usage",
            Self::Evals => "evals",
        }
    }
}

struct Input {
    path: String,
    kind: Kind,
    format: &'static str,
    count: String,
}

fn relative(name: &str) -> Result<String> {
    let normalized = name.replace('\\', "/");
    let path = normalized.trim_start_matches("./").to_string();
    if !path.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
        || path.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return Err(Error::input(
            "use a relative input path with only letters, digits, dots, underscores, hyphens and slashes",
        ));
    }
    Ok(if path.starts_with('-') {
        format!("./{path}")
    } else {
        path
    })
}

fn detect(root: &Path, name: &str, kind: Option<Kind>) -> Result<Option<Input>> {
    let path = root.join(name);
    let mut src = Source::open(&path)?;
    let head = src.head()?;
    let usage = adapters::built().into_iter().find(|a| a.sniff(&path, &head));
    let eval = evals::built().into_iter().find(|r| r.sniff(&path, &head));
    let (kind, format) = match (kind, usage, eval) {
        (None | Some(Kind::Usage), Some(a), _) => (Kind::Usage, a.name()),
        (None | Some(Kind::Evals), _, Some(e)) => (Kind::Evals, e.name()),
        _ => return Ok(None),
    };
    if cfg!(unix) && name.contains('\\') {
        return Err(Error::input("ambiguous input path"));
    }
    let path = relative(name)?;
    // Only parse a complete document when the initial buffer already contains it.
    let buf = src.reader.fill_buf()?;
    let count = if fs::metadata(root.join(&path))?.len() <= buf.len() as u64 {
        let n = match kind {
            Kind::Usage => adapters::get(format)?.parse_stream(&mut src).map(|v| v.len()),
            Kind::Evals => evals::get(format)?.parse_stream(&mut src).map(|v| v.len()),
        };
        n.map(|n| format!("{n} records"))
            .unwrap_or_else(|_| "record count unavailable, run doctor".to_string())
    } else {
        let n = buf
            .split_inclusive(|b| *b == b'\n')
            .filter(|line| line.ends_with(b"\n") && serde_json::from_slice::<serde_json::Value>(line).is_ok())
            .count();
        format!("{n} complete JSON records in header only")
    };
    Ok(Some(Input {
        path,
        kind,
        format,
        count,
    }))
}

fn scan(root: &Path, dir: &Path, depth: usize, inputs: &mut Vec<Input>) -> Result<()> {
    let mut entries = fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let ty = e.file_type()?;
        let path = e.path();
        if ty.is_dir()
            && depth < MAX_DEPTH
            && !matches!(
                e.file_name().to_str(),
                Some(".git" | "target" | "node_modules" | ".cogsbeacon")
            )
        {
            scan(root, &path, depth + 1, inputs)?;
        }
        if ty.is_file()
            && path
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "json" | "jsonl" | "ndjson" | "log"))
        {
            let name = path
                .strip_prefix(root)
                .ok()
                .and_then(Path::to_str)
                .ok_or_else(|| Error::input("invalid input path"))?;
            if let Some(i) = detect(root, name, None)? {
                inputs.push(i);
            }
        }
    }
    Ok(())
}

fn discover(a: &InitArgs) -> Result<Vec<Input>> {
    let mut inputs = Vec::new();
    let root = &a.out_dir;
    if a.usage.is_empty() && a.evals.is_empty() {
        if root.try_exists()? {
            scan(root, root, 0, &mut inputs)?;
        }
    } else {
        for (kind, files) in [(Kind::Usage, &a.usage), (Kind::Evals, &a.evals)] {
            for name in files {
                let name = relative(name)?;
                let mut path = root.to_path_buf();
                for c in Path::new(&name).components() {
                    path.push(c);
                    if path.symlink_metadata()?.is_symlink() {
                        return Err(Error::input("input path contains a symbolic link"));
                    }
                }
                if !path.is_file() {
                    return Err(Error::input("expected an input file"));
                }
                inputs.push(
                    detect(root, name.trim_start_matches("./"), Some(kind))?
                        .ok_or_else(|| Error::input(format!("unrecognized {} file", kind.flag())))?,
                );
            }
        }
    }
    inputs.sort_by(|a, b| a.path.cmp(&b.path));
    if inputs
        .windows(2)
        .any(|w| w.first().map(|i| &i.path) == w.last().map(|i| &i.path))
    {
        return Err(Error::input("duplicate input path"));
    }
    Ok(inputs)
}

fn producer(inputs: &[Input], pin: &str) -> String {
    let mut result = String::new();
    let template = include_str!("../examples/workflows/cogsbeacon.yml");
    for line in template.split_inclusive('\n') {
        let end = if line.ends_with("\r\n") { "\r\n" } else { "\n" };
        match line.trim() {
            s if s.starts_with("# Copy with cogsbeacon-comment.yml") || s.starts_with("# with `uses:") => {}
            s if s.starts_with("uses: ./") => {
                let _ = write!(
                    result,
                    "        uses: Dalecabra/CogsBeacon@{pin} # v{}{end}",
                    crate::VERSION
                );
            }
            "evals: |" if !inputs.iter().any(|i| i.kind == Kind::Evals) => {}
            s @ ("examples/demo/usage-head.jsonl" | "examples/demo/evals-head.jsonl") => {
                let kind = if s.contains("/usage-") {
                    Kind::Usage
                } else {
                    Kind::Evals
                };
                for i in inputs.iter().filter(|i| i.kind == kind) {
                    let _ = write!(result, "            {}{end}", i.path);
                }
            }
            _ => result.push_str(line),
        }
    }
    result
}

fn prepare(root: &Path, files: &[(&str, String)], force: bool) -> Result<()> {
    for (name, _) in files {
        let mut target = root.to_path_buf();
        for c in Path::new(name).components() {
            target.push(c);
            match target.symlink_metadata() {
                Ok(m) if m.is_symlink() => return Err(Error::input("refusing a symbolic link in the scaffold")),
                Ok(m) if target == root.join(name) => {
                    if !m.is_file() || !force {
                        return Err(Error::input(format!(
                            "{name} exists. Use --force to overwrite a regular file"
                        )));
                    }
                }
                Ok(m) if !m.is_dir() => return Err(Error::input("scaffold parent is not a directory")),
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
    }
    Ok(())
}

pub(crate) fn run(a: &InitArgs, out: &mut String) -> Result<i32> {
    let inputs = discover(a)?;
    let mut files = vec![(".cogsbeacon.toml", CONFIG.to_string())];
    if a.workflows {
        let pin = a
            .action_ref
            .as_deref()
            .filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
        let Some(pin) = pin else {
            let tag = format!("refs/tags/v{}", crate::VERSION);
            let _ = writeln!(
                out,
                "Once the upstream tag exists, find its commit with\ngit ls-remote https://github.com/Dalecabra/CogsBeacon '{tag}^{{}}' '{tag}'\nUse the line ending in ^{{}} when present. The plain line for an annotated tag identifies the tag object."
            );
            return Err(Error::input(
                "--workflows needs --action-ref with 40 lowercase hexadecimal characters",
            ));
        };
        if !inputs.iter().any(|i| i.kind == Kind::Usage) {
            return Err(Error::input("--workflows needs at least one detected usage file"));
        }
        files.push((".github/workflows/cogsbeacon.yml", producer(&inputs, pin)));
        files.push((
            ".github/workflows/cogsbeacon-comment.yml",
            include_str!("../examples/workflows/cogsbeacon-comment.yml").to_string(),
        ));
    }
    prepare(&a.out_dir, &files, a.force)?;
    for i in &inputs {
        let _ = writeln!(out, "{}  {}  {}  {}", i.path, i.kind.flag(), i.format, i.count);
    }
    if !a.non_interactive && io::stdin().is_terminal() {
        eprint!("{out}Write CogsBeacon setup files? [y/N] ");
        io::stderr().flush()?;
        let mut answer = String::new();
        io::stdin().read_line(&mut answer)?;
        if !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            out.clear();
            out.push_str("No files written.\n");
            return Ok(0);
        }
        out.clear();
    }
    for (name, contents) in files {
        let path = a.out_dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::OpenOptions::new()
            .write(true)
            .create(a.force)
            .truncate(a.force)
            .create_new(!a.force)
            .open(path)?
            .write_all(contents.as_bytes())?;
        let _ = writeln!(out, "Created {name}");
    }
    out.push_str("Run from the scaffold directory\n  cogsbeacon report");
    if !inputs.iter().any(|i| i.kind == Kind::Usage) {
        out.push_str(" --usage USAGE.jsonl");
    }
    for kind in [Kind::Usage, Kind::Evals] {
        for i in inputs.iter().filter(|i| i.kind == kind) {
            let _ = write!(out, " --{} {}", kind.flag(), i.path);
        }
    }
    out.push('\n');
    Ok(0)
}
