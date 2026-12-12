//! Judges a regex in both matching scopes and names the strongest reason it is ReDoS-prone, if any

use crate::amplification::amplifies;
use crate::automaton::job::{AutomatonJob, Direction, JobScope};
use crate::budget::{CapReached, Work, WorkMeter};
use crate::growth::{GrowthReport, analyze_job, forget_looks, grows, outgrows};
use crate::syntax::backreferences::backreference_cases;
use crate::syntax::narrowing::fold_lookaheads;
use crate::syntax::parser::{ParsedPattern, parse_pattern};
use crate::syntax::tree::{Captures, NodeRef, forget_reversed, repeats_unbounded};
use crate::validate::is_valid;
use std::rc::Rc;

const DEFAULT_REPETITION_LIMIT: u64 = 25;

const AMPLIFICATION_LIMIT: f64 = 200.0;

const WORK_CAP: f64 = 18_000_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Safe,
    Unsafe,
    Undetermined,
    Invalid,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Safe => "safe",
            Verdict::Unsafe => "unsafe",
            Verdict::Undetermined => "undetermined",
            Verdict::Invalid => "invalid regex",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchScope {
    Search,
    WholeMatch,
}

impl MatchScope {
    pub fn as_str(self) -> &'static str {
        match self {
            MatchScope::Search => "search",
            MatchScope::WholeMatch => "whole match",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assessment {
    pub verdict: Verdict,
    pub reason: Option<String>,
    pub scope: Option<MatchScope>,
}

struct RankedReason {
    reason: String,
    rank: f64,
    scope: Option<MatchScope>,
}

/// Python and PCRE spell a named group `(?P<name>…)` and set flags inline at the start (`(?i)`), which JavaScript rejects. The same pattern in JavaScript's spelling, or None when nothing changes
fn ecma_script_spelling(source: &str, flags: &str) -> Option<(String, String)> {
    let named = replace_pcre_names(source);
    let (spelled, inline) = match leading_inline_flags(&named) {
        Some((length, letters)) => (named[length..].to_string(), letters),
        None => (named, String::new()),
    };

    if spelled == source {
        return None;
    }

    let mut merged = String::new();

    for flag in flags.chars().chain(inline.chars().filter(|flag| "ims".contains(*flag))) {
        if !merged.contains(flag) {
            merged.push(flag);
        }
    }

    Some((spelled, merged))
}

fn preceded_by_backslash(source: &str, index: usize) -> bool {
    index > 0 && source.as_bytes()[index - 1] == b'\\'
}

fn replace_pcre_names(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out = String::with_capacity(source.len());
    let mut index = 0;
    let mut copied = 0;

    while index < bytes.len() {
        if source[index..].starts_with("(?P") && !preceded_by_backslash(source, index) {
            if bytes.get(index + 3) == Some(&b'<') {
                out.push_str(&source[copied..index]);
                out.push_str("(?<");
                index += 4;
                copied = index;
                continue;
            }

            if bytes.get(index + 3) == Some(&b'=') {
                let start = index + 4;
                let length = bytes[start..]
                    .iter()
                    .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_')
                    .count();

                if (1..=64).contains(&length) && bytes.get(start + length) == Some(&b')') {
                    out.push_str(&source[copied..index]);
                    out.push_str("\\k<");
                    out.push_str(&source[start..start + length]);
                    out.push('>');
                    index = start + length + 1;
                    copied = index;
                    continue;
                }
            }
        }

        index += 1;
    }

    out.push_str(&source[copied..]);
    out
}

fn leading_inline_flags(source: &str) -> Option<(usize, String)> {
    let rest = source.strip_prefix("(?")?;
    let letters: String = rest.chars().take_while(|char| "aimsuL".contains(*char)).collect();

    if letters.is_empty() || letters.len() > 6 || rest.as_bytes().get(letters.len()) != Some(&b')') {
        return None;
    }

    Some((letters.len() + 3, letters))
}

/// Every engine but JavaScript's anchors the whole string with `\A` and `\z` or `\Z`, which JavaScript reads as the letters A and z
fn string_anchored(source: &str, flags: &str) -> String {
    if flags.contains('m') {
        return source.to_string();
    }

    let mut anchored = match source.strip_prefix("\\A") {
        Some(rest) => format!("^{rest}"),
        None => source.to_string(),
    };

    if (anchored.ends_with("\\z") || anchored.ends_with("\\Z")) && !anchored[..anchored.len() - 2].ends_with('\\') {
        anchored.truncate(anchored.len() - 2);
        anchored.push('$');
    }

    anchored
}

fn growth_reason(growth: GrowthReport, scope: MatchScope) -> RankedReason {
    if growth.exponential {
        return RankedReason {
            reason: "exponential".to_string(),
            rank: f64::INFINITY,
            scope: Some(scope),
        };
    }

    RankedReason {
        reason: format!("polynomial of degree {}", growth.degree),
        rank: growth.degree as f64,
        scope: Some(scope),
    }
}

fn stronger(current: Option<RankedReason>, candidate: Option<RankedReason>) -> Option<RankedReason> {
    match (current, candidate) {
        (current, None) => current,
        (None, candidate) => candidate,
        (Some(current), Some(candidate)) => Some(if candidate.rank > current.rank { candidate } else { current }),
    }
}

/// Names the worst growth of a tree, the search winning a tie, or its amplification when neither scope grows
fn tree_reason(root: &NodeRef, parsed: &ParsedPattern, captures: &Rc<Captures>, meter: &WorkMeter) -> Work<Option<RankedReason>> {
    let job = |scope: JobScope| AutomatonJob {
        root: Rc::clone(root),
        captures: Rc::clone(captures),
        direction: Direction::Forward,
        flags: parsed.flags,
        scope,
        meter,
    };

    if repeats_unbounded(root, captures) {
        let search = analyze_job(&job(JobScope::Search))?.growth();

        if search.exponential {
            return Ok(Some(growth_reason(search, MatchScope::Search)));
        }

        let whole = analyze_job(&job(JobScope::WholeMatch))?.growth();
        let (growth, scope) = if outgrows(whole, search) {
            (whole, MatchScope::WholeMatch)
        } else {
            (search, MatchScope::Search)
        };

        if grows(growth) {
            return Ok(Some(growth_reason(growth, scope)));
        }
    }

    if amplifies(&job(JobScope::Search), AMPLIFICATION_LIMIT)? {
        return Ok(Some(RankedReason {
            reason: format!("amplification score above {AMPLIFICATION_LIMIT}"),
            rank: 1.0,
            scope: Some(MatchScope::Search),
        }));
    }

    Ok(None)
}

fn capped() -> Assessment {
    Assessment {
        verdict: Verdict::Undetermined,
        reason: Some("work cap reached".to_string()),
        scope: None,
    }
}

fn assess_parsed(parsed: ParsedPattern, repetition_limit: u64) -> Assessment {
    let captures: Rc<Captures> = Rc::new(
        parsed
            .captures
            .iter()
            .map(|(&index, body)| (index, fold_lookaheads(body)))
            .collect(),
    );
    let meter = WorkMeter::new(WORK_CAP);
    let mut reason = (parsed.quantifiers > repetition_limit).then(|| RankedReason {
        reason: format!("more than {repetition_limit} quantifiers"),
        rank: 0.0,
        scope: None,
    });
    let mut was_capped = false;

    for root in backreference_cases(&parsed).iter().map(fold_lookaheads) {
        match tree_reason(&root, &parsed, &captures, &meter) {
            Ok(candidate) => reason = stronger(reason, candidate),
            Err(CapReached) => was_capped = true,
        }

        if matches!(&reason, Some(found) if found.rank == f64::INFINITY && found.scope == Some(MatchScope::Search)) {
            break;
        }
    }

    if let Some(found) = reason {
        return Assessment {
            verdict: Verdict::Unsafe,
            reason: Some(found.reason),
            scope: found.scope,
        };
    }

    if was_capped {
        capped()
    } else {
        Assessment {
            verdict: Verdict::Safe,
            reason: None,
            scope: None,
        }
    }
}

/// Judges a regex in both matching scopes and names the strongest reason it is ReDoS-prone, if any
pub fn assess(written: &str, flags: Option<&str>, repetition_limit: Option<u64>) -> Assessment {
    let written_flags = flags.unwrap_or("");
    let anchored = string_anchored(written, written_flags);
    let spelling = if is_valid(&anchored, written_flags) {
        None
    } else {
        ecma_script_spelling(&anchored, written_flags)
    };
    let (source, flags) = match &spelling {
        Some((source, flags)) => (source.as_str(), flags.as_str()),
        None => (anchored.as_str(), written_flags),
    };

    if !is_valid(source, flags) {
        return Assessment {
            verdict: Verdict::Invalid,
            reason: None,
            scope: None,
        };
    }

    let assessment = match parse_pattern(source, flags) {
        Ok(parsed) => assess_parsed(parsed, repetition_limit.unwrap_or(DEFAULT_REPETITION_LIMIT)),
        Err(CapReached) => capped(),
    };

    forget_reversed();
    forget_looks();
    assessment
}

/// Classifies a regex as `safe`, ReDoS-prone `unsafe`, `undetermined`, or `invalid regex`
pub fn check(source: &str, flags: Option<&str>, repetition_limit: Option<u64>) -> Verdict {
    assess(source, flags, repetition_limit).verdict
}
