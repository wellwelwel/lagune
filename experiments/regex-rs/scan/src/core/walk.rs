//! `core/scan/walk.ts` with the `SOURCE_FILTER`, and `core/scan/targets.ts`.

use std::cell::Cell;
use std::collections::HashSet;

use crate::core::checkers::{CheckerSettings, costly_patterns, rule_of};
use crate::core::collate::compare_str;
use crate::core::filters::{accept, leaves_out_folder};
use crate::core::fs_actions::real_path_of;
use crate::core::git::pattern::{Budget, IgnoreList, MATCH_STEPS, is_ignored};
use crate::core::git::repository::GitIgnores;
use crate::core::git::scope::{GitScope, Subfolder, skips_file, subfolder_scope, target_scope};
use crate::core::pathx::{basename, dirname, is_absolute, join2, relative, resolve};
use crate::core::report::SkippedCounts;

pub const LAGUNE_FOLDER: &str = ".lagune";

/// `WalkResult`, before the union of targets sorts and dedupes it.
#[derive(Default)]
struct Walked {
    files: Vec<String>,
    git: Vec<String>,
    configs: Vec<String>,
}

/// The listing of several targets: files sorted and distinct, and what each ignore source left out.
pub struct WalkResult {
    pub files: Vec<String>,
    pub skipped: SkippedCounts,
}

/// `ConfigIgnores`
struct ConfigIgnores {
    lists: Vec<IgnoreList>,
    budget: Budget,
}

struct WalkContext<'a> {
    scan_root: &'a str,
    display_root: &'a str,
    config_ignores: Option<&'a ConfigIgnores>,
}

fn segments_of(relative_path: &str) -> Vec<&str> {
    relative_path
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect()
}

/// `matchesConfig`: whether the checker's settings leave out a path, spending their match budget.
fn matches_config(
    ignores: &ConfigIgnores,
    segments: &[&str],
    is_directory: bool,
) -> Result<bool, String> {
    let matched = is_ignored(&ignores.lists, segments, is_directory, &ignores.budget);

    if ignores.budget.get() <= 0 {
        return Err(costly_patterns());
    }

    Ok(matched)
}

fn is_excluded(
    context: &WalkContext,
    relative_path: &str,
    is_directory: bool,
) -> Result<bool, String> {
    match context.config_ignores {
        None => Ok(false),
        Some(ignores) => matches_config(ignores, &segments_of(relative_path), is_directory),
    }
}

/// A folder's entries in the order Node's `readdir` gives them (libuv sorts by bytes), then sorted by `localeCompare`.
fn sorted_entries(current: &str) -> Option<Vec<(String, std::fs::FileType)>> {
    let mut entries: Vec<(Vec<u8>, String, std::fs::FileType)> = Vec::new();

    for entry in std::fs::read_dir(current).ok()? {
        let entry = entry.ok()?;
        let raw = entry.file_name();
        let file_type = entry.file_type().ok()?;

        entries.push((
            raw.as_encoded_bytes().to_vec(),
            raw.to_string_lossy().into_owned(),
            file_type,
        ));
    }

    entries.sort_by(|left, right| left.0.cmp(&right.0));
    entries.sort_by(|left, right| compare_str(&left.1, &right.1));

    Some(
        entries
            .into_iter()
            .map(|(_, name, file_type)| (name, file_type))
            .collect(),
    )
}

fn collect(
    context: &WalkContext,
    current: &str,
    scope: Option<&GitScope>,
) -> Result<Walked, String> {
    let Some(entries) = sorted_entries(current) else {
        return Ok(Walked::default());
    };
    let mut walked = Walked::default();
    let lagune_folder = join2(context.scan_root, LAGUNE_FOLDER);

    for (name, file_type) in entries {
        let path = join2(current, &name);
        let relative_path = relative(context.display_root, &path);

        if file_type.is_dir() {
            if leaves_out_folder(&name) || path == lagune_folder {
                continue;
            }

            if is_excluded(context, &relative_path, true)? {
                walked.configs.push(relative_path);
                continue;
            }

            let inner = match scope {
                None => None,
                Some(scope) => match subfolder_scope(scope, &name, &path) {
                    Subfolder::Skipped => {
                        walked.git.push(relative_path);
                        continue;
                    }
                    Subfolder::Scope(inner) => Some(inner),
                },
            };
            let below = collect(context, &path, inner.as_ref())?;

            walked.files.extend(below.files);
            walked.git.extend(below.git);
            walked.configs.extend(below.configs);
            continue;
        }

        if !file_type.is_file() || !accept(&relative_path) {
            continue;
        }

        if is_excluded(context, &relative_path, false)? {
            walked.configs.push(relative_path);
            continue;
        }

        if scope.is_some_and(|scope| skips_file(scope, &name)) {
            walked.git.push(relative_path);
            continue;
        }

        walked.files.push(relative_path);
    }

    Ok(walked)
}

/// `configIgnoresOf`
fn config_ignores_of(patterns: &[Vec<u16>]) -> Result<Option<ConfigIgnores>, String> {
    if patterns.is_empty() {
        return Ok(None);
    }

    let rules = patterns
        .iter()
        .map(|pattern| rule_of(pattern))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Some(ConfigIgnores {
        lists: vec![IgnoreList {
            base: Vec::new(),
            rules,
        }],
        budget: Cell::new(MATCH_STEPS),
    }))
}

fn excludes_target(ignores: &ConfigIgnores, segments: &[&str]) -> Result<bool, String> {
    for count in 1..=segments.len() {
        if matches_config(ignores, &segments[..count], true)? {
            return Ok(true);
        }
    }

    Ok(false)
}

fn walk_target(
    root: &str,
    target: &str,
    ignores: Option<&GitIgnores>,
    patterns: &[Vec<u16>],
) -> Result<Walked, String> {
    let Ok(stats) = std::fs::metadata(target) else {
        return Ok(Walked::default());
    };
    let relative_path = relative(root, target);

    if stats.is_file() {
        let files = if accept(&relative_path) {
            vec![relative_path]
        } else {
            Vec::new()
        };

        return Ok(Walked {
            files,
            ..Walked::default()
        });
    }

    let config_ignores = config_ignores_of(patterns)?;
    let target_excluded = match &config_ignores {
        None => false,
        Some(ignores) => excludes_target(ignores, &segments_of(&relative_path))?,
    };
    let context = WalkContext {
        scan_root: target,
        display_root: root,
        config_ignores: if target_excluded {
            None
        } else {
            config_ignores.as_ref()
        },
    };
    let scope = target_scope(root, target, ignores);

    collect(&context, target, scope.as_ref())
}

/// `sortedUnique`
fn sorted_unique(paths: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut unique: Vec<String> = paths
        .into_iter()
        .filter(|path| seen.insert(path.clone()))
        .collect();

    unique.sort_by(|left, right| compare_str(left, right));
    unique
}

fn distinct_count(paths: &[String]) -> usize {
    paths.iter().collect::<HashSet<_>>().len()
}

/// `walkTargetsWith`: each file the targets hold once, leaving out what Git or the checker's settings ignore below a target they do not ignore themselves.
pub fn walk_targets_with(
    root: &str,
    targets: &[String],
    settings: &CheckerSettings,
    ignores: Option<&GitIgnores>,
) -> Result<WalkResult, String> {
    let followed = if settings.gitignore { ignores } else { None };
    let mut files = Vec::new();
    let mut git = Vec::new();
    let mut configs = Vec::new();

    for target in targets {
        let walked = walk_target(root, target, followed, &settings.ignore)?;

        files.extend(walked.files);
        git.extend(walked.git);
        configs.extend(walked.configs);
    }

    Ok(WalkResult {
        files: sorted_unique(files),
        skipped: SkippedCounts {
            git: distinct_count(&git),
            configs: distinct_count(&configs),
        },
    })
}

/// `realLocationOf`: the real location of a path, the part that does not exist yet resolved from its deepest existing folder.
fn real_location_of(path: &str) -> String {
    if let Some(real) = real_path_of(path) {
        return real;
    }

    let parent = dirname(path);

    if parent == path {
        return path.to_string();
    }

    join2(&real_location_of(&parent), &basename(path))
}

fn is_within(root: &str, path: &str) -> bool {
    let from_root = relative(root, path);

    !is_absolute(&from_root) && from_root != ".." && !from_root.starts_with("../")
}

/// `resolveTargets`: the targets resolved against the project root, refusing any that reaches outside it, links included.
pub fn resolve_targets(root: &str, targets: &[String]) -> Result<Vec<String>, String> {
    let default = [".".to_string()];
    let targets = if targets.is_empty() {
        &default[..]
    } else {
        targets
    };
    let real_root = real_location_of(root);
    let resolved: Vec<(&String, String)> = targets
        .iter()
        .map(|target| (target, resolve(&[root, target])))
        .collect();
    let outside: Vec<String> = resolved
        .iter()
        .filter(|(_, path)| !is_within(&real_root, &real_location_of(path)))
        .map(|(target, _)| format!("\"{target}\""))
        .collect();

    if !outside.is_empty() {
        return Err(format!(
            "the checkers scan only inside the project, and {} is outside it",
            outside.join(", ")
        ));
    }

    Ok(resolved.into_iter().map(|(_, path)| path).collect())
}
