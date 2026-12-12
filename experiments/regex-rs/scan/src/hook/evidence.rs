//! `hooks/regex/evidence.ts`: the tier each string earns from what its code proves.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::core::collate::{compare_str, compare_units};
use crate::core::language::Lang;
use crate::hook::engine::Engine;
use crate::hook::extract::{BoundCandidate, Candidate, reading_key};

/// The fields of `ExtractedFile` the tiers read.
pub struct Evidence<'a> {
    pub file: &'a str,
    pub language: Lang,
    pub engine: Engine,
    pub proven: &'a [Candidate],
    pub bound: &'a [BoundCandidate],
    pub names: &'a [String],
    pub receivers: &'a [Vec<String>],
}

/// `TieredFile`
#[derive(Debug)]
pub struct TieredFile {
    pub file: String,
    pub proven: Vec<Candidate>,
    pub plausible: Vec<Candidate>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tier {
    Proven,
    Plausible,
    None,
}

/// `familyOf`: the language a language shares its declarations with.
pub fn family_of(language: Lang) -> Lang {
    match language {
        Lang::Cpp | Lang::Objc => Lang::C,
        Lang::Kotlin | Lang::Scala => Lang::Java,
        other => other,
    }
}

/// `reachingNames`: the names the regex calls of every file compile, by language family.
pub fn reaching_names<'a>(
    files: impl IntoIterator<Item = (Lang, &'a [String])>,
) -> HashMap<Lang, HashSet<String>> {
    let mut families: HashMap<Lang, HashSet<String>> = HashMap::new();

    for (language, reaching) in files {
        families
            .entry(family_of(language))
            .or_default()
            .extend(reaching.iter().cloned());
    }

    families
}

/// `/reg(?:ular)?_?ex/i` on an identifier, which is always ASCII.
fn declares(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();

    lower.match_indices("reg").any(|(index, _)| {
        let rest = &lower[index + 3..];
        let after_ular = [Some(rest), rest.strip_prefix("ular")];

        after_ular.into_iter().flatten().any(|rest| {
            [Some(rest), rest.strip_prefix('_')]
                .into_iter()
                .flatten()
                .any(|rest| rest.starts_with("ex"))
        })
    })
}

/// `/pattern/i`
fn suggests(name: &str) -> bool {
    name.to_ascii_lowercase().contains("pattern")
}

/// `/escape|quote|literal/i`
fn takes_text(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();

    lower.contains("escape") || lower.contains("quote") || lower.contains("literal")
}

fn is_named(candidate: &BoundCandidate, holds: impl Fn(&str) -> bool) -> bool {
    candidate.names.iter().any(|name| holds(name))
        || (!candidate.label.is_empty() && holds(&candidate.label))
}

fn callee_says(candidate: &BoundCandidate, cue: fn(&str) -> bool) -> bool {
    !candidate.callee.is_empty() && cue(&candidate.callee) && !takes_text(&candidate.callee)
}

fn evidence_of(
    candidate: &BoundCandidate,
    reaching: Option<&HashSet<String>>,
    untraced: bool,
) -> Tier {
    let reaches = |name: &str| reaching.is_some_and(|names| names.contains(name));

    if is_named(candidate, |name| reaches(name) || declares(name))
        || callee_says(candidate, declares)
    {
        return Tier::Proven;
    }

    if untraced || is_named(candidate, suggests) || callee_says(candidate, suggests) {
        Tier::Plausible
    } else {
        Tier::None
    }
}

/// `byReading`
fn by_reading(left: &Candidate, right: &Candidate) -> Ordering {
    compare_units(&left.source, &right.source).then_with(|| compare_str(&left.flags, &right.flags))
}

/// `distinct`: each reading once, in first-seen order, less the excepted ones, sorted by reading.
fn distinct<'a>(
    candidates: impl IntoIterator<Item = (&'a [u16], &'a str)>,
    except: &HashSet<Vec<u16>>,
) -> Vec<Candidate> {
    let mut seen = HashSet::new();
    let mut kept: Vec<Candidate> = candidates
        .into_iter()
        .filter(|(source, flags)| seen.insert(reading_key(source, flags)))
        .filter(|(source, flags)| !except.contains(&reading_key(source, flags)))
        .map(|(source, flags)| Candidate {
            source: source.to_vec(),
            flags: flags.to_string(),
        })
        .collect();

    kept.sort_by(by_reading);
    kept
}

/// `unprovenFamilies`: the families that hold a string none of these files proves a regex.
pub fn unproven_families(
    files: &[Evidence],
    reaching: &HashMap<Lang, HashSet<String>>,
) -> HashSet<Lang> {
    files
        .iter()
        .filter(|entry| {
            let reached = reaching.get(&family_of(entry.language));

            entry
                .bound
                .iter()
                .any(|candidate| evidence_of(candidate, reached, false) != Tier::Proven)
        })
        .map(|entry| family_of(entry.language))
        .collect()
}

/// `tiersOf`
pub fn tiers_of(entry: &Evidence, reaching: &HashMap<Lang, HashSet<String>>) -> TieredFile {
    let reached = reaching.get(&family_of(entry.language));
    let held: HashSet<&str> = entry.names.iter().map(String::as_str).collect();
    let untraced = entry
        .receivers
        .iter()
        .any(|names| !names.iter().any(|name| held.contains(name.as_str())));
    let judged: Vec<(&BoundCandidate, Tier)> = entry
        .bound
        .iter()
        .map(|candidate| (candidate, evidence_of(candidate, reached, untraced)))
        .collect();
    let earning = |tier: Tier| {
        judged
            .iter()
            .filter(move |(_, evidence)| *evidence == tier)
            .map(|(candidate, _)| (candidate.source.as_slice(), candidate.flags.as_str()))
    };
    let none = HashSet::new();
    let proven = distinct(
        entry
            .proven
            .iter()
            .map(|candidate| (candidate.source.as_slice(), candidate.flags.as_str()))
            .chain(earning(Tier::Proven)),
        &none,
    );
    let proven_keys: HashSet<Vec<u16>> = proven
        .iter()
        .map(|candidate| reading_key(&candidate.source, &candidate.flags))
        .collect();
    let plausible = distinct(earning(Tier::Plausible), &proven_keys);

    if entry.engine == Engine::Unknown {
        let all: Vec<(&[u16], &str)> = proven
            .iter()
            .chain(plausible.iter())
            .map(|candidate| (candidate.source.as_slice(), candidate.flags.as_str()))
            .collect();

        return TieredFile {
            file: entry.file.to_string(),
            proven: Vec::new(),
            plausible: distinct(all, &none),
        };
    }

    TieredFile {
        file: entry.file.to_string(),
        proven,
        plausible,
    }
}
