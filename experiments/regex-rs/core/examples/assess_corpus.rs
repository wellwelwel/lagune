//! Runs the Rust assess over a JSON lines corpus of [source, flags, repetitionLimit], printing one JSON result per line

use lagune_regex_core::assess;
use serde_json::{Value, json};
use std::io::Write;
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).expect("a corpus path");
    let text = std::fs::read_to_string(path).expect("a readable corpus");
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());

    for (index, line) in text.lines().filter(|line| !line.is_empty()).enumerate() {
        let entry: Value = serde_json::from_str(line).expect("a JSON entry");
        let source = entry[0].as_str().expect("a source");
        let flags = entry[1].as_str();
        let limit = entry[2].as_u64();
        let started = Instant::now();
        let result = assess(source, flags, limit);
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let mut record = json!({ "index": index, "verdict": result.verdict.as_str(), "ms": elapsed });

        if result.verdict.as_str() == "unsafe" || result.verdict.as_str() == "undetermined" {
            record["reason"] = json!(result.reason);
            record["scope"] = json!(result.scope.map(|scope| scope.as_str()));
        }

        writeln!(out, "{record}").expect("stdout");
        out.flush().expect("stdout");
    }
}
