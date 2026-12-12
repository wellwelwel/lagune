//! `lagune-regex`: the regex hook as one native binary, answering what `lagune read regex` answers

use lagune_regex_core::{MatchScope, Verdict as CoreVerdict, assess};
use lagune_regex_scan::{Assessment, Request, Verdict, parse_args, scan};
use std::io::Write;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;

const HOOK: &str = "regex";

const DEADLINE_SECONDS: u64 = 45;

const NOT_DONE: &str = "Report it as not done and never do its work by hand.";

enum Outcome {
    Answered { output: String, has_finding: bool },
    Failed(String),
}

fn scan_assessment(source: &str, flags: &str, repetition_limit: Option<u64>) -> Assessment {
    let assessment = assess(source, Some(flags), repetition_limit);

    Assessment {
        verdict: match assessment.verdict {
            CoreVerdict::Safe => Verdict::Safe,
            CoreVerdict::Unsafe => Verdict::Unsafe,
            CoreVerdict::Undetermined => Verdict::Undetermined,
            CoreVerdict::Invalid => Verdict::Invalid,
        },
        reason: assessment.reason,
        scope: assessment.scope.map(|scope: MatchScope| scope.as_str().to_string()),
    }
}

fn run_check(patterns: &[String], flags: &str, repetition_limit: Option<u64>) -> Outcome {
    let verdicts: Vec<&str> = patterns
        .iter()
        .map(|pattern| assess(pattern, Some(flags), repetition_limit).verdict.as_str())
        .collect();

    Outcome::Answered {
        output: format!("{}\n", verdicts.join("\n")),
        has_finding: verdicts.contains(&"unsafe"),
    }
}

fn answer(args: Vec<String>) -> Outcome {
    let request = match parse_args(&args) {
        Ok(request) => request,
        Err(message) => return Outcome::Failed(message),
    };

    match request {
        Request::Check {
            patterns,
            flags,
            repetition_limit,
        } => run_check(&patterns, &flags, repetition_limit),
        Request::Scan {
            targets,
            repetition_limit,
        } => {
            let root = match std::env::current_dir() {
                Ok(root) => root,
                Err(error) => return Outcome::Failed(error.to_string()),
            };

            match scan(&root, &targets, repetition_limit, &scan_assessment) {
                Ok(result) => Outcome::Answered {
                    output: result.output,
                    has_finding: result.has_finding,
                },
                Err(message) => Outcome::Failed(message),
            }
        }
    }
}

fn fail(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::FAILURE
}

/// Runs the hook on its own thread, answered or not before a fixed deadline, as the engine runs every hook
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (sender, receiver) = mpsc::channel();
    let worker = std::thread::Builder::new()
        .name(HOOK.to_string())
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let _ = sender.send(answer(args));
        });

    if worker.is_err() {
        return fail(&format!("{HOOK} stopped without an answer. {NOT_DONE}"));
    }

    match receiver.recv_timeout(Duration::from_secs(DEADLINE_SECONDS)) {
        Ok(Outcome::Answered { output, has_finding }) => {
            let mut stdout = std::io::stdout().lock();

            let _ = stdout.write_all(output.as_bytes());
            let _ = stdout.flush();

            if has_finding { ExitCode::FAILURE } else { ExitCode::SUCCESS }
        }
        Ok(Outcome::Failed(message)) => fail(&message),
        Err(mpsc::RecvTimeoutError::Timeout) => fail(&format!(
            "{HOOK} gave no answer within {DEADLINE_SECONDS} seconds. A very large or crafted input can stall it. {NOT_DONE}"
        )),
        Err(mpsc::RecvTimeoutError::Disconnected) => fail(&format!("{HOOK} stopped without an answer. {NOT_DONE}")),
    }
}
