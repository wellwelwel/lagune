//! The scanner side of Lagune's regex hook, ported from TypeScript: the walk, the source reading,
//! the extraction of every regex a file holds, and the report. Each pattern is judged by the
//! caller's `assess`, the analysis core.
//!
//! Text is held as UTF-16 code units wherever the TypeScript indexes it, so offsets, limits, and
//! extracted sources match it unit for unit.

mod core;
mod hook;
mod wide;

use std::path::Path;

pub use hook::cli::{Request, parse_args};
pub use hook::pool::{Assessment, Verdict};

/// What the scan prints and whether it fails the run, as the CLI's `HookResult` holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanOutput {
    pub output: String,
    pub has_finding: bool,
}

/// `runScan` in `cli.ts`: resolves the targets against the root, scans them, and formats the result.
/// `assess` is called once per distinct reading, from several threads when there are many.
pub fn scan(
    root: &Path,
    targets: &[String],
    repetition_limit: Option<u64>,
    assess: &(dyn Fn(&str, &str, Option<u64>) -> Assessment + Sync),
) -> Result<ScanOutput, String> {
    let root = root.to_string_lossy().into_owned();
    let paths = core::walk::resolve_targets(&root, targets)?;
    let result = hook::scan::scan(&root, &paths, repetition_limit, assess)?;

    Ok(ScanOutput {
        output: hook::format::format(&result),
        has_finding: !result.unsafe_.is_empty(),
    })
}
