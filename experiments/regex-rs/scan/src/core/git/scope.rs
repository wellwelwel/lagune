//! `core/git/scope.ts`: the Git rules a folder of the walk is judged by.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use super::index_file::TrackedIndex;
use super::pattern::{Budget, IgnoreList, MATCH_STEPS, is_ignored};
use super::repository::{GitIgnores, ignore_list_at};
use crate::core::pathx::{join, join2, relative};

const IGNORE_FILE: &str = ".gitignore";

/// `GitScope`
#[derive(Clone)]
pub struct GitScope {
    pub tracked: Arc<TrackedIndex>,
    pub lists: Vec<Arc<IgnoreList>>,
    pub segments: Vec<String>,
    pub ignored: bool,
    pub budget: Rc<Budget>,
}

pub enum Subfolder {
    Skipped,
    Scope(GitScope),
}

fn with_folder_rules(scope: GitScope, folder: &str) -> GitScope {
    if scope.ignored {
        return scope;
    }

    match ignore_list_at(&join2(folder, IGNORE_FILE), &scope.segments, false) {
        None => scope,
        Some(list) => {
            let mut lists = scope.lists.clone();

            lists.push(Arc::new(list));

            GitScope { lists, ..scope }
        }
    }
}

fn tracks(scope: &GitScope, segments: &[String], is_directory: bool) -> bool {
    let path = segments.join("/");

    if is_directory {
        scope.tracked.directories.contains(&path)
    } else {
        scope.tracked.files.contains(&path)
    }
}

/// `skipsFile`: whether Git ignores a file in the scope's folder, never one it tracks.
pub fn skips_file(scope: &GitScope, name: &str) -> bool {
    let mut segments = scope.segments.clone();

    segments.push(name.to_string());

    !tracks(scope, &segments, false)
        && (scope.ignored || is_ignored(&scope.lists, &segments, false, &scope.budget))
}

/// `subfolderScope`
pub fn subfolder_scope(scope: &GitScope, name: &str, folder: &str) -> Subfolder {
    let mut segments = scope.segments.clone();

    segments.push(name.to_string());

    let ignored = scope.ignored || is_ignored(&scope.lists, &segments, true, &scope.budget);

    if ignored && !tracks(scope, &segments, true) {
        return Subfolder::Skipped;
    }

    Subfolder::Scope(with_folder_rules(
        GitScope {
            segments,
            ignored,
            ..scope.clone()
        },
        folder,
    ))
}

fn folder_scope(root: &str, root_scope: GitScope, names: &[String]) -> Option<GitScope> {
    let mut scope = root_scope;

    for name in names {
        let mut parts: Vec<&str> = vec![root];

        parts.extend(scope.segments.iter().map(String::as_str));
        parts.push(name);

        match subfolder_scope(&scope, name, &join(&parts)) {
            Subfolder::Skipped => return None,
            Subfolder::Scope(inner) if inner.ignored => return None,
            Subfolder::Scope(inner) => scope = inner,
        }
    }

    Some(scope)
}

/// `rootScopeOf`
pub fn root_scope_of(root: &str, ignores: Option<&GitIgnores>) -> Option<GitScope> {
    let ignores = ignores?;

    Some(with_folder_rules(
        GitScope {
            tracked: Arc::clone(&ignores.tracked),
            lists: ignores.lists.clone(),
            segments: Vec::new(),
            ignored: false,
            budget: Rc::new(Cell::new(MATCH_STEPS)),
        },
        root,
    ))
}

/// `targetScope`
pub fn target_scope(root: &str, target: &str, ignores: Option<&GitIgnores>) -> Option<GitScope> {
    let root_scope = root_scope_of(root, ignores)?;
    let names: Vec<String> = relative(root, target)
        .split('/')
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect();

    folder_scope(root, root_scope, &names)
}
