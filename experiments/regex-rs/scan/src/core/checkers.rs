//! `core/checkers.ts`, `core/checker-rules.ts`, `core/configs.ts`, and `core/state-file.ts`, as far
//! as the regex checker's settings need them, with every refusal worded as the TypeScript words it.

use crate::core::fs_actions::file_within;
use crate::core::git::pattern::{IgnoreRule, root_pattern_of};
use crate::core::json::{JsObject, Json, parse};
use crate::core::pathx::join2;
use crate::core::report::{CONFIGS_FILE, all_of};
use crate::wide::{js_trim, json_quote, u, units};

const CHECKERS: &[&str] = &[
    "agent",
    "cors",
    "crypto",
    "dependency",
    "infra",
    "interpreter",
    "jwt",
    "regex",
    "secrets",
];
const SETTING_KEYS: &[&str] = &["gitignore", "ignore"];
const MAX_IGNORE_ENTRIES: usize = 1000;
const MAX_PATTERN_LENGTH: usize = 1024;
const MAX_STATE_FILE_BYTES: u64 = 1024 * 1024;
const EXCERPT_LENGTH: usize = 80;

/// `CheckerSettings`
#[derive(Clone, Debug)]
pub struct CheckerSettings {
    pub gitignore: bool,
    pub ignore: Vec<Vec<u16>>,
}

#[derive(Clone, Debug, Default)]
struct CheckerOverride {
    gitignore: Option<bool>,
    ignore: Option<Vec<Vec<u16>>>,
}

/// `stateFileRefusal`
fn refusal(file: &str, problem: &str) -> String {
    format!("{file} {problem}: fix it, then run this again.")
}

fn refuse(problem: &str) -> String {
    refusal(CONFIGS_FILE, problem)
}

/// `costlyPatterns`
pub fn costly_patterns() -> String {
    format!(
        "{CONFIGS_FILE} ignores paths through patterns too costly to match: simplify them, then run this again."
    )
}

/// `quotedExcerpt`
fn quoted_excerpt(value: &[u16]) -> String {
    json_quote(&value[..value.len().min(EXCERPT_LENGTH)])
}

fn is_rooted(entry: &[u16]) -> bool {
    let has_drive = entry.len() >= 2
        && entry[1] == u(':')
        && u8::try_from(entry[0]).is_ok_and(|byte| byte.is_ascii_alphabetic());

    entry.first() == Some(&u('/')) || entry.first() == Some(&u('\\')) || has_drive
}

fn shape_problem(entry: &[u16]) -> Option<String> {
    if entry.len() > MAX_PATTERN_LENGTH {
        return Some(format!("is longer than {MAX_PATTERN_LENGTH} characters"));
    }

    if entry.iter().any(|&unit| unit <= 0x1F || unit == 0x7F) {
        return Some("holds a control character".to_string());
    }

    if js_trim(entry).len() != entry.len() {
        return Some("starts or ends with a space".to_string());
    }

    if entry.first() == Some(&u('!')) {
        return Some(
            "starts with !, but a checker's own list, not a pattern, is what takes paths back"
                .to_string(),
        );
    }

    if is_rooted(entry) {
        return Some("is absolute instead of starting at the project root".to_string());
    }

    None
}

fn pattern_segments(entry: &[u16]) -> Vec<Vec<u16>> {
    entry
        .iter()
        .map(|&unit| if unit == u('\\') { u('/') } else { unit })
        .collect::<Vec<u16>>()
        .split(|&unit| unit == u('/'))
        .filter(|segment| !segment.is_empty() && *segment != [u('.')])
        .map(<[u16]>::to_vec)
        .collect()
}

/// `readIgnorePattern`: an ignore entry read as a pattern from the project root, or the problem that keeps it from being one.
pub fn read_ignore_pattern(entry: &[u16]) -> Result<(Vec<u16>, IgnoreRule), String> {
    if let Some(problem) = shape_problem(entry) {
        return Err(problem);
    }

    let segments = pattern_segments(entry);

    if segments.is_empty() {
        return Err("names no path inside the project".to_string());
    }

    if segments.iter().any(|segment| *segment == units("..")) {
        return Err("climbs out of the project".to_string());
    }

    let rule = root_pattern_of(&segments)
        .ok_or_else(|| "opens a bracket the checkers cannot read".to_string())?;

    Ok((segments.join(&u('/')), rule))
}

/// `ruleOf` in `core/scan/walk.ts`
pub fn rule_of(pattern: &[u16]) -> Result<IgnoreRule, String> {
    read_ignore_pattern(pattern)
        .map(|(_, rule)| rule)
        .map_err(|problem| format!("The ignore pattern {} {problem}.", json_quote(pattern)))
}

fn ignored_paths_of(value: &Json, field: &str) -> Result<Vec<Vec<u16>>, String> {
    let Json::Array(items) = value else {
        return Err(refuse(&format!(
            "sets {field} to something other than a list of paths or patterns"
        )));
    };
    let mut entries = Vec::with_capacity(items.len());

    for item in items {
        let Json::Str(entry) = item else {
            return Err(refuse(&format!(
                "sets {field} to something other than a list of paths or patterns"
            )));
        };

        entries.push(entry);
    }

    if entries.len() > MAX_IGNORE_ENTRIES {
        return Err(refuse(&format!(
            "lists more than {MAX_IGNORE_ENTRIES} paths or patterns in {field}"
        )));
    }

    let mut patterns: Vec<Vec<u16>> = Vec::new();

    for entry in entries {
        match read_ignore_pattern(entry) {
            Err(problem) => {
                return Err(refuse(&format!(
                    "lists {} in {field}, which {problem}",
                    quoted_excerpt(entry)
                )));
            }
            Ok((pattern, _)) => {
                if !patterns.contains(&pattern) {
                    patterns.push(pattern);
                }
            }
        }
    }

    Ok(patterns)
}

fn override_of(value: &Json, field: &str, keys: &[&str]) -> Result<CheckerOverride, String> {
    let Json::Object(record) = value else {
        return Err(refuse(&format!(
            "sets {field} to something other than an object"
        )));
    };

    if let Some(unknown) = record
        .keys()
        .into_iter()
        .find(|key| !keys.iter().any(|allowed| units(allowed) == *key))
    {
        let allowed: Vec<String> = keys.iter().map(|key| key.to_string()).collect();

        return Err(refuse(&format!(
            "sets {} under {field}, which takes only {}",
            quoted_excerpt(unknown),
            all_of(&allowed)
        )));
    }

    let gitignore = match record.get("gitignore") {
        None => None,
        Some(Json::Bool(value)) => Some(*value),
        Some(_) => {
            return Err(refuse(&format!(
                "sets {field}.gitignore to something other than true or false"
            )));
        }
    };
    let ignore = match record.get("ignore") {
        None => None,
        Some(value) => Some(ignored_paths_of(value, &format!("{field}.ignore"))?),
    };

    Ok(CheckerOverride { gitignore, ignore })
}

fn checkers_config_of(
    configs: &JsObject,
) -> Result<(CheckerOverride, Option<CheckerOverride>), String> {
    let Some(value) = configs.get("checkers") else {
        return Ok((CheckerOverride::default(), None));
    };

    if !matches!(value, Json::Object(_)) {
        return Err(refuse("sets checkers to something other than an object"));
    }

    let mut keys: Vec<&str> = SETTING_KEYS.to_vec();

    keys.extend_from_slice(CHECKERS);

    let shared = override_of(value, "checkers", &keys)?;
    let Json::Object(record) = value else {
        return Err(refuse("sets checkers to something other than an object"));
    };
    let mut regex = None;

    for checker in CHECKERS {
        if let Some(setting) = record.get(checker) {
            let read = override_of(setting, &format!("checkers.{checker}"), SETTING_KEYS)?;

            if *checker == "regex" {
                regex = Some(read);
            }
        }
    }

    Ok((shared, regex))
}

/// `readStateFile(cwd, CONFIGS_FILE)`
fn read_configs_text(cwd: &str) -> Result<Option<String>, String> {
    let Ok(stats) = std::fs::symlink_metadata(join2(cwd, CONFIGS_FILE)) else {
        return Ok(None);
    };
    let path = file_within(cwd, &join2(cwd, CONFIGS_FILE)).ok_or_else(|| {
        refusal(
            CONFIGS_FILE,
            "must be a file inside this project, not a link or a path outside it",
        )
    })?;

    if !stats.is_file() {
        return Err(refusal(CONFIGS_FILE, "is not a regular file"));
    }

    if stats.len() > MAX_STATE_FILE_BYTES {
        return Err(refusal(CONFIGS_FILE, "is larger than 1 MiB"));
    }

    std::fs::read(&path)
        .map(|bytes| Some(String::from_utf8_lossy(&bytes).into_owned()))
        .map_err(|_| refusal(CONFIGS_FILE, "could not be read"))
}

/// `checkerSettings(cwd, 'regex')`
pub fn checker_settings(cwd: &str) -> Result<CheckerSettings, String> {
    let (shared, own) = match read_configs_text(cwd)? {
        None => (CheckerOverride::default(), None),
        Some(raw) => match &parse(&units(&raw)) {
            None => return Err(refusal(CONFIGS_FILE, "is not valid JSON")),
            Some(Json::Object(configs)) => checkers_config_of(configs)?,
            Some(_) => return Err(refusal(CONFIGS_FILE, "is not a JSON object")),
        },
    };
    let own = own.unwrap_or_default();

    Ok(CheckerSettings {
        gitignore: own.gitignore.or(shared.gitignore).unwrap_or(true),
        ignore: own.ignore.or(shared.ignore).unwrap_or_default(),
    })
}
