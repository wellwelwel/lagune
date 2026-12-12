//! Prints 1 or 0 per JSON line [source, flags]: whether the Rust validator accepts the pattern

use std::io::Write;

fn main() {
    let path = std::env::args().nth(1).expect("a corpus path");
    let text = std::fs::read_to_string(path).expect("a readable corpus");
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());

    for line in text.lines().filter(|line| !line.is_empty()) {
        let entry: serde_json::Value = serde_json::from_str(line).expect("a JSON entry");
        let valid = lagune_regex_core::validate::is_valid(entry[0].as_str().unwrap(), entry[1].as_str().unwrap_or(""));

        writeln!(out, "{}", u8::from(valid)).unwrap();
    }
}
