//! `hooks/regex/scan.ts`: ReDoS-prone, unsettled, unconfirmed, and dynamic regexes across paths.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use crate::core::checkers::{CheckerSettings, checker_settings};
use crate::core::collate::compare_str;
use crate::core::fs_actions::existing_within;
use crate::core::git::repository::{GitIgnores, git_ignores_of};
use crate::core::language::{Lang, language_of};
use crate::core::pathx::{dirname, join2};
use crate::core::report::SkippedCounts;
use crate::core::walk::walk_targets_with;
use crate::hook::engine::{
    Engine, RubyVersion, engine_of, is_linear_by_default, ruby_version_of, runs_memoized,
};
use crate::hook::evidence::{
    Evidence, TieredFile, family_of, reaching_names, tiers_of, unproven_families,
};
use crate::hook::extract::{BoundCandidate, Candidate, extract_patterns, reading_key};
use crate::hook::pool::{Assess, Assessment, Verdict, assess_readings, par_map};
use crate::hook::source::read_source;
use crate::hook::usage::regex_usage;
use crate::wide::units;

const CRATE_MANIFEST: &str = "Cargo.toml";
const RUBY_VERSION_FILE: &str = ".ruby-version";
const GEMFILE: &str = "Gemfile";

/// `RegexFinding`
#[derive(Clone, Debug)]
pub struct Finding {
    pub file: String,
    pub source: Vec<u16>,
    pub flags: String,
    pub reason: Option<String>,
    pub scope: Option<String>,
}

/// `RegexScanResult`
#[derive(Debug, Default)]
pub struct ScanResult {
    pub unsafe_: Vec<Finding>,
    pub undetermined: Vec<Finding>,
    pub unconfirmed: Vec<Finding>,
    pub dynamic: Vec<String>,
    pub static_wrap: Vec<String>,
    pub skipped: SkippedCounts,
}

/// `ExtractedFile`
struct ExtractedFile {
    file: String,
    language: Lang,
    engine: Engine,
    unit: Option<String>,
    proven: Vec<Candidate>,
    bound: Vec<BoundCandidate>,
    names: Vec<String>,
    dynamic: bool,
    static_wrap: bool,
    receivers: Vec<Vec<String>>,
    reaching: Vec<String>,
}

impl ExtractedFile {
    fn evidence(&self) -> Evidence<'_> {
        Evidence {
            file: &self.file,
            language: self.language,
            engine: self.engine,
            proven: &self.proven,
            bound: &self.bound,
            names: &self.names,
            receivers: &self.receivers,
        }
    }
}

/// `readText`: a file's text as `readFile(path, 'utf8')` decodes it, or none.
fn read_text(root: &str, file: &str) -> Option<Vec<u16>> {
    std::fs::read(join2(root, file))
        .ok()
        .map(|bytes| units(&String::from_utf8_lossy(&bytes)))
}

/// `crateFinder`: the crate a directory belongs to, climbing no higher than the project root.
struct CrateFinder<'a> {
    root: &'a str,
    crates: Mutex<HashMap<String, String>>,
}

impl CrateFinder<'_> {
    fn holds_manifest(&self, directory: &str) -> bool {
        std::fs::symlink_metadata(crate::core::pathx::join(&[
            self.root,
            directory,
            CRATE_MANIFEST,
        ]))
        .is_ok()
    }

    fn crate_of(&self, directory: &str) -> String {
        if let Ok(crates) = self.crates.lock()
            && let Some(known) = crates.get(directory)
        {
            return known.clone();
        }

        let found = if self.holds_manifest(directory) || directory == "." {
            directory.to_string()
        } else {
            self.crate_of(&dirname(directory))
        };

        if let Ok(mut crates) = self.crates.lock() {
            crates.insert(directory.to_string(), found.clone());
        }

        found
    }
}

/// `unitOf`: the Go package or Rust crate whose files share their declarations.
fn unit_of(file: &str, language: Lang, crates: &CrateFinder) -> Option<String> {
    match language {
        Lang::Go => Some(dirname(file)),
        Lang::Rust => Some(crates.crate_of(&dirname(file))),
        _ => None,
    }
}

fn unit_key(language: Lang, unit: &str) -> String {
    format!("{}:{unit}", language.id())
}

fn read_pinned(root: &str, name: &str) -> String {
    existing_within(root, &join2(root, name))
        .and_then(|real| std::fs::read(real).ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

fn ruby_version(root: &str) -> Option<RubyVersion> {
    ruby_version_of(
        &read_pinned(root, RUBY_VERSION_FILE),
        &read_pinned(root, GEMFILE),
    )
}

fn extract_file(
    root: &str,
    file: &str,
    crates: &CrateFinder,
    ruby: Option<RubyVersion>,
) -> Option<ExtractedFile> {
    let language = language_of(file)?;
    let text = read_text(root, file)?;
    let source = read_source(text, language);
    let engine = engine_of(language, &source.code);
    let unit = unit_of(file, language, crates);
    let mut patterns = extract_patterns(&source);
    let usage = regex_usage(&source);

    // `backtrackingPatterns`
    if language == Lang::Go {
        patterns.proven.clear();
    } else if language == Lang::Ruby && ruby.is_some() {
        patterns
            .proven
            .retain(|candidate| !runs_memoized(ruby, &candidate.source));
        patterns
            .bound
            .retain(|candidate| !runs_memoized(ruby, &candidate.source));
    }

    Some(ExtractedFile {
        file: file.to_string(),
        language,
        engine,
        unit,
        proven: patterns.proven,
        bound: patterns.bound,
        names: patterns.names,
        dynamic: usage.dynamic,
        static_wrap: usage.static_wrap,
        receivers: usage.receivers,
        reaching: usage.reaching,
    })
}

fn backtracking_unit_of(
    root: &str,
    file: &str,
    pending: &HashMap<String, String>,
    crates: &CrateFinder,
) -> Option<String> {
    let language = language_of(file)?;

    if !is_linear_by_default(language) {
        return None;
    }

    let key =
        unit_of(file, language, crates).map_or_else(String::new, |unit| unit_key(language, &unit));

    if !pending.contains_key(&key) {
        return None;
    }

    let text = read_text(root, file)?;

    (engine_of(language, &read_source(text, language).code) == Engine::Backtracking).then_some(key)
}

/// `unitsOutside`: the units of a partial scan's linear files that another file of theirs brings a backtracking engine into.
fn units_outside(
    root: &str,
    extracted: &[ExtractedFile],
    pending: &[(String, String)],
    settings: &CheckerSettings,
    ignores: Option<&GitIgnores>,
    crates: &CrateFinder,
) -> Result<Vec<String>, String> {
    let scanned: HashSet<&str> = extracted.iter().map(|entry| entry.file.as_str()).collect();
    let targets: Vec<String> = pending.iter().map(|(_, unit)| join2(root, unit)).collect();
    let walked = walk_targets_with(root, &targets, settings, ignores)?;
    let pending_map: HashMap<String, String> = pending.iter().cloned().collect();
    let outside: Vec<&String> = walked
        .files
        .iter()
        .filter(|file| !scanned.contains(file.as_str()))
        .collect();

    Ok(par_map(&outside, |file| {
        backtracking_unit_of(root, file, &pending_map, crates)
    })
    .into_iter()
    .flatten()
    .collect())
}

/// `backtrackingUnits`: the Go packages and Rust crates whose files bring a backtracking engine.
fn backtracking_units(
    root: &str,
    extracted: &[ExtractedFile],
    whole: bool,
    settings: &CheckerSettings,
    ignores: Option<&GitIgnores>,
    crates: &CrateFinder,
) -> Result<HashSet<String>, String> {
    let keyed: Vec<(Engine, &str, String)> = extracted
        .iter()
        .filter_map(|entry| {
            entry
                .unit
                .as_deref()
                .map(|unit| (entry.engine, unit, unit_key(entry.language, unit)))
        })
        .collect();
    let mut units: HashSet<String> = keyed
        .iter()
        .filter(|(engine, _, _)| *engine == Engine::Backtracking)
        .map(|(_, _, key)| key.clone())
        .collect();

    if whole {
        return Ok(units);
    }

    let mut pending: Vec<(String, String)> = Vec::new();

    for (engine, unit, key) in &keyed {
        if *engine == Engine::Linear && !units.contains(key) {
            match pending.iter_mut().find(|(known, _)| known == key) {
                Some(entry) => entry.1 = unit.to_string(),
                None => pending.push((key.clone(), unit.to_string())),
            }
        }
    }

    if pending.is_empty() {
        return Ok(units);
    }

    units.extend(units_outside(
        root, extracted, &pending, settings, ignores, crates,
    )?);

    Ok(units)
}

/// `settled`: a file whose own imports run a linear engine is unknown when its unit brings a backtracking one, and otherwise holds nothing that can hang.
fn settled(mut entry: ExtractedFile, units: &HashSet<String>) -> ExtractedFile {
    if entry.engine != Engine::Linear {
        return entry;
    }

    if entry
        .unit
        .as_deref()
        .is_some_and(|unit| units.contains(&unit_key(entry.language, unit)))
    {
        entry.engine = Engine::Unknown;
        return entry;
    }

    entry.proven.clear();
    entry.bound.clear();
    entry
}

fn reaching_of(root: &str, file: &str, families: &HashSet<Lang>) -> Option<(Lang, Vec<String>)> {
    let language = language_of(file)?;

    if !families.contains(&family_of(language)) {
        return None;
    }

    let text = read_text(root, file)?;

    Some((language, regex_usage(&read_source(text, language)).reaching))
}

fn reaching_outside(
    root: &str,
    files: &[String],
    families: &HashSet<Lang>,
    settings: &CheckerSettings,
    ignores: Option<&GitIgnores>,
) -> Result<Vec<(Lang, Vec<String>)>, String> {
    let scanned: HashSet<&str> = files.iter().map(String::as_str).collect();
    let project = walk_targets_with(root, &[root.to_string()], settings, ignores)?;
    let outside: Vec<&String> = project
        .files
        .iter()
        .filter(|file| !scanned.contains(file.as_str()))
        .collect();

    Ok(par_map(&outside, |file| reaching_of(root, file, families))
        .into_iter()
        .flatten()
        .collect())
}

/// `distinctReadings`: each reading once, in the order first seen.
fn distinct_readings(tiered: &[TieredFile]) -> Vec<(Vec<u16>, Candidate)> {
    let mut seen = HashSet::new();

    tiered
        .iter()
        .flat_map(|entry| entry.proven.iter().chain(entry.plausible.iter()))
        .filter(|candidate| seen.insert(reading_key(&candidate.source, &candidate.flags)))
        .map(|candidate| {
            (
                reading_key(&candidate.source, &candidate.flags),
                candidate.clone(),
            )
        })
        .collect()
}

fn findings_of(
    tiered: &[TieredFile],
    proven: bool,
    assessments: &HashMap<Vec<u16>, Assessment>,
    verdict: Verdict,
) -> Vec<Finding> {
    tiered
        .iter()
        .flat_map(|entry| {
            let tier = if proven {
                &entry.proven
            } else {
                &entry.plausible
            };

            tier.iter().filter_map(|candidate| {
                let assessment =
                    assessments.get(&reading_key(&candidate.source, &candidate.flags))?;

                (assessment.verdict == verdict).then(|| Finding {
                    file: entry.file.clone(),
                    source: candidate.source.clone(),
                    flags: candidate.flags.clone(),
                    reason: assessment.reason.clone(),
                    scope: assessment.scope.clone(),
                })
            })
        })
        .collect()
}

fn files_where(extracted: &[ExtractedFile], holds: impl Fn(&ExtractedFile) -> bool) -> Vec<String> {
    let mut files: Vec<String> = extracted
        .iter()
        .filter(|entry| holds(entry))
        .map(|entry| entry.file.clone())
        .collect();

    files.sort_by(|left, right| compare_str(left, right));
    files
}

/// `scan`: maps ReDoS-prone, unsettled, unconfirmed, and dynamic regexes across the resolved targets, judging each distinct reading once.
pub fn scan(
    root: &str,
    targets: &[String],
    repetition_limit: Option<u64>,
    assess: Assess,
) -> Result<ScanResult, String> {
    let settings = checker_settings(root)?;
    let ignores = if settings.gitignore {
        git_ignores_of(root)
    } else {
        None
    };
    let walked = walk_targets_with(root, targets, &settings, ignores.as_ref())?;
    let crates = CrateFinder {
        root,
        crates: Mutex::new(HashMap::new()),
    };
    let ruby = ruby_version(root);
    let engines: Vec<ExtractedFile> = par_map(&walked.files, |file| {
        extract_file(root, file, &crates, ruby)
    })
    .into_iter()
    .flatten()
    .collect();
    let whole = targets.iter().any(|target| target == root);
    let units = backtracking_units(root, &engines, whole, &settings, ignores.as_ref(), &crates)?;
    let extracted: Vec<ExtractedFile> = engines
        .into_iter()
        .map(|entry| settled(entry, &units))
        .collect();
    let evidence: Vec<Evidence> = extracted.iter().map(ExtractedFile::evidence).collect();
    let own_reaching = || {
        extracted
            .iter()
            .map(|entry| (entry.language, entry.reaching.as_slice()))
    };
    let families = if whole {
        HashSet::new()
    } else {
        unproven_families(&evidence, &reaching_names(own_reaching()))
    };
    let outside = if families.is_empty() {
        Vec::new()
    } else {
        reaching_outside(root, &walked.files, &families, &settings, ignores.as_ref())?
    };
    let reaching = reaching_names(
        own_reaching().chain(
            outside
                .iter()
                .map(|(language, names)| (*language, names.as_slice())),
        ),
    );
    let tiered: Vec<TieredFile> = evidence
        .iter()
        .map(|entry| tiers_of(entry, &reaching))
        .collect();
    let assessments = assess_readings(distinct_readings(&tiered), repetition_limit, assess);

    Ok(ScanResult {
        unsafe_: findings_of(&tiered, true, &assessments, Verdict::Unsafe),
        undetermined: findings_of(&tiered, true, &assessments, Verdict::Undetermined),
        unconfirmed: findings_of(&tiered, false, &assessments, Verdict::Unsafe),
        dynamic: files_where(&extracted, |entry| entry.dynamic),
        static_wrap: files_where(&extracted, |entry| entry.static_wrap),
        skipped: walked.skipped,
    })
}
