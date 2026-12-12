//! Parity check against the TypeScript scanner.
//!
//! Usage: `parity <jobs.json>`, where each job is `{ "root", "args", "out" }` and `out` is the JSON
//! the TypeScript harness wrote for it: the formatted output, any error, and every reading it
//! assessed with the core's verdict. This replays those verdicts as a lookup table, runs the Rust
//! scan on the same root and arguments, and compares the output byte for byte and the readings
//! requested as sets.

use std::collections::{BTreeSet, HashMap};
use std::process::ExitCode;
use std::sync::Mutex;

use lagune_regex_scan::{Assessment, Request, Verdict, parse_args, scan};
use serde_json::Value;

type Reading = (String, String, Option<u64>);

fn units_text(value: &Value) -> Option<String> {
    let units: Vec<u16> = value
        .as_array()?
        .iter()
        .map(|unit| unit.as_u64().unwrap_or(0) as u16)
        .collect();

    Some(String::from_utf16_lossy(&units))
}

fn verdict(name: &str) -> Verdict {
    match name {
        "safe" => Verdict::Safe,
        "unsafe" => Verdict::Unsafe,
        "undetermined" => Verdict::Undetermined,
        _ => Verdict::Invalid,
    }
}

fn first_difference(left: &str, right: &str) -> String {
    let at = left
        .bytes()
        .zip(right.bytes())
        .position(|(a, b)| a != b)
        .unwrap_or(left.len().min(right.len()));
    let line = left[..at.min(left.len())].matches('\n').count() + 1;
    let context = |text: &str| {
        let start = text[..at.min(text.len())]
            .rfind('\n')
            .map_or(0, |found| found + 1);
        let end = text[start..]
            .find('\n')
            .map_or(text.len(), |found| start + found);

        text[start..end].to_string()
    };

    format!(
        "line {line}:\n    ts:   {:?}\n    rust: {:?}",
        context(left),
        context(right)
    )
}

/// Compares `parse_args` with the TypeScript `parseArgs` results recorded for each argument list.
fn check_arguments(path: &str) -> ExitCode {
    let cases: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("cases file"))
        .expect("cases json");
    let (mut same, mut different) = (0usize, 0usize);

    for case in cases.as_array().expect("case list") {
        let args: Vec<String> = case["args"]
            .as_array()
            .expect("args")
            .iter()
            .map(|arg| arg.as_str().unwrap_or("").to_string())
            .collect();
        let expected = match (&case["ok"], units_text(&case["error"])) {
            (Value::Object(request), _) => {
                let limit = request["repetitionLimit"].as_u64();
                let strings = |field: &str| -> Vec<String> {
                    request[field].as_array().map_or_else(Vec::new, |items| {
                        items
                            .iter()
                            .map(|item| item.as_str().unwrap_or("").to_string())
                            .collect()
                    })
                };

                Ok(if request["mode"] == "check" {
                    Request::Check {
                        patterns: strings("patterns"),
                        flags: request["flags"].as_str().unwrap_or("").to_string(),
                        repetition_limit: limit,
                    }
                } else {
                    Request::Scan {
                        targets: strings("targets"),
                        repetition_limit: limit,
                    }
                })
            }
            (_, Some(message)) => Err(message),
            _ => panic!("a case records a request or an error"),
        };
        let actual = parse_args(&args);

        if actual == expected {
            same += 1;
        } else {
            different += 1;
            println!("DIFF  {args:?}\n  ts:   {expected:?}\n  rust: {actual:?}");
        }
    }

    println!("{same} same, {different} different");

    if different == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn main() -> ExitCode {
    let Some(jobs_path) = std::env::args().nth(1) else {
        eprintln!("usage: parity <jobs.json> | parity --args <cases.json>");
        return ExitCode::from(2);
    };

    if jobs_path == "--args" {
        return check_arguments(&std::env::args().nth(2).unwrap_or_default());
    }

    let jobs: Value =
        serde_json::from_str(&std::fs::read_to_string(&jobs_path).expect("jobs file"))
            .expect("jobs json");
    let home = std::env::current_dir().expect("cwd");
    let (mut same, mut different) = (0usize, 0usize);

    for job in jobs.as_array().expect("job list") {
        let root = job["root"].as_str().expect("root");
        let args: Vec<String> = job["args"]
            .as_array()
            .expect("args")
            .iter()
            .map(|arg| arg.as_str().unwrap_or("").to_string())
            .collect();
        let recorded: Value = serde_json::from_str(
            &std::fs::read_to_string(job["out"].as_str().expect("out")).expect("ts result"),
        )
        .expect("ts json");
        let mut table: HashMap<Reading, Assessment> = HashMap::new();
        let mut expected: BTreeSet<Reading> = BTreeSet::new();

        for reading in recorded["readings"].as_array().expect("readings") {
            let key = (
                units_text(&reading["source"]).expect("source"),
                reading["flags"].as_str().unwrap_or("").to_string(),
                reading["limit"].as_u64(),
            );

            expected.insert(key.clone());
            table.insert(
                key,
                Assessment {
                    verdict: verdict(reading["verdict"].as_str().unwrap_or("")),
                    reason: reading["reason"].as_str().map(str::to_string),
                    scope: reading["scope"].as_str().map(str::to_string),
                },
            );
        }

        let requested: Mutex<Vec<Reading>> = Mutex::new(Vec::new());
        let assess = |source: &str, flags: &str, limit: Option<u64>| {
            let key = (source.to_string(), flags.to_string(), limit);
            let found = table.get(&key).cloned();

            requested.lock().expect("lock").push(key);

            found.unwrap_or(Assessment {
                verdict: Verdict::Safe,
                reason: None,
                scope: None,
            })
        };
        let started = std::time::Instant::now();

        std::env::set_current_dir(root).expect("chdir");

        let cwd = std::env::current_dir().expect("cwd");
        let outcome = match parse_args(&args) {
            Ok(Request::Scan {
                targets,
                repetition_limit,
            }) => scan(&cwd, &targets, repetition_limit, &assess),
            Ok(Request::Check { .. }) => Err("check request".to_string()),
            Err(message) => Err(message),
        };

        std::env::set_current_dir(&home).expect("chdir back");

        let elapsed = started.elapsed();
        let ts_output = units_text(&recorded["output"]);
        let ts_error = units_text(&recorded["error"]);
        let ts_finding = recorded["hasFinding"].as_bool();
        let mut problems: Vec<String> = Vec::new();

        match (&outcome, &ts_output, &ts_error) {
            (Ok(rust), Some(ts), _) => {
                if rust.output != *ts {
                    problems.push(format!(
                        "output differs at {}",
                        first_difference(ts, &rust.output)
                    ));
                    std::fs::write(
                        format!("{}.rust.txt", job["out"].as_str().unwrap_or("out")),
                        &rust.output,
                    )
                    .ok();
                }

                if Some(rust.has_finding) != ts_finding {
                    problems.push(format!(
                        "hasFinding: ts {ts_finding:?}, rust {}",
                        rust.has_finding
                    ));
                }
            }
            (Err(rust), _, Some(ts)) if rust == ts => {}
            (Err(rust), _, ts) => problems.push(format!("error: ts {ts:?}, rust {rust:?}")),
            (Ok(_), None, ts) => problems.push(format!("ts failed with {ts:?}, rust succeeded")),
        }

        let requested = requested.into_inner().expect("lock");
        let asked: BTreeSet<Reading> = requested.iter().cloned().collect();

        if asked.len() != requested.len() {
            problems.push(format!(
                "{} readings requested more than once",
                requested.len() - asked.len()
            ));
        }

        if asked != expected {
            let missing: Vec<_> = expected.difference(&asked).take(5).collect();
            let extra: Vec<_> = asked.difference(&expected).take(5).collect();

            problems.push(format!(
                "readings differ: ts {} rust {}; only ts {missing:?}; only rust {extra:?}",
                expected.len(),
                asked.len()
            ));
        }

        let ts_ms = recorded["ms"].as_f64().unwrap_or(0.0);

        if problems.is_empty() {
            same += 1;
            println!(
                "same  {root} {args:?} ({} readings, ts {ts_ms:.0} ms, rust {} ms)",
                expected.len(),
                elapsed.as_millis()
            );
        } else {
            different += 1;
            println!("DIFF  {root} {args:?}");

            for problem in problems {
                println!("  {problem}");
            }
        }
    }

    println!("\n{same} same, {different} different");

    if different == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
