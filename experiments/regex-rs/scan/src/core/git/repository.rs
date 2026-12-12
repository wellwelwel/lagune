//! What `core/git/repository.ts` reads for the walk: the ignore files and the index.

use std::io::ErrorKind;
use std::sync::Arc;

use super::config::config_value;
use super::index_file::{TrackedIndex, tracked_index_of};
use super::pattern::{IgnoreList, parse_ignore_text};
use crate::core::pathx::{is_absolute, join, join2};

const MAX_IGNORE_BYTES: u64 = 256 * 1024;
const MAX_CONFIG_BYTES: u64 = 256 * 1024;
const MAX_INDEX_BYTES: u64 = 64 * 1024 * 1024;
const SHA1_LENGTH: usize = 20;
const SHA256_LENGTH: usize = 32;

/// `GitIgnores`: what Git tracks, and the global and local exclude lists, weakest first.
#[derive(Debug)]
pub struct GitIgnores {
    pub tracked: Arc<TrackedIndex>,
    pub lists: Vec<Arc<IgnoreList>>,
}

pub enum BoundedRead {
    Absent,
    Unusable,
    Read(Vec<u8>),
}

fn is_missing(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// `readBounded`: a regular file's bytes within the bound, reached without following a link unless asked.
pub fn read_bounded(path: &str, max_bytes: u64, follow_links: bool) -> BoundedRead {
    let stats = if follow_links {
        std::fs::metadata(path)
    } else {
        std::fs::symlink_metadata(path)
    };
    let stats = match stats {
        Ok(stats) => stats,
        Err(error) => {
            return if is_missing(&error) {
                BoundedRead::Absent
            } else {
                BoundedRead::Unusable
            };
        }
    };

    if !stats.is_file() || stats.len() > max_bytes {
        return BoundedRead::Unusable;
    }

    match std::fs::read(path) {
        Ok(content) if content.len() as u64 > max_bytes => BoundedRead::Unusable,
        Ok(content) => BoundedRead::Read(content),
        Err(error) => {
            if is_missing(&error) {
                BoundedRead::Absent
            } else {
                BoundedRead::Unusable
            }
        }
    }
}

fn text_of(read: BoundedRead) -> Option<String> {
    match read {
        BoundedRead::Read(content) => Some(String::from_utf8_lossy(&content).into_owned()),
        _ => None,
    }
}

/// `ignoreListAt`
pub fn ignore_list_at(path: &str, base: &[String], follow_links: bool) -> Option<IgnoreList> {
    let text = text_of(read_bounded(path, MAX_IGNORE_BYTES, follow_links))?;

    Some(IgnoreList {
        base: base.to_vec(),
        rules: parse_ignore_text(&text),
    })
}

/// `isRealDirectory`
pub fn is_real_directory(path: &str) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|stats| stats.is_dir())
}

/// `os.homedir()`: `HOME` whenever it is set, even empty, and the user database otherwise.
fn home_folder() -> Option<String> {
    let folder = match std::env::var_os("HOME") {
        Some(home) => home.to_string_lossy().into_owned(),
        None => std::env::home_dir()?.to_string_lossy().into_owned(),
    };

    is_absolute(&folder).then_some(folder)
}

fn user_config_directory(home: &str) -> String {
    match std::env::var_os("XDG_CONFIG_HOME").map(|value| value.to_string_lossy().into_owned()) {
        Some(configured) if is_absolute(&configured) => configured,
        _ => join2(home, ".config"),
    }
}

fn configured_excludes(path: &str) -> Option<String> {
    let text = text_of(read_bounded(path, MAX_CONFIG_BYTES, true))?;

    config_value(&text, "core", "excludesfile")
}

fn expand_home(path: &str, home: &str) -> Option<String> {
    let expanded = match path.strip_prefix("~/") {
        Some(rest) => join2(home, rest),
        None => path.to_string(),
    };

    is_absolute(&expanded).then_some(expanded)
}

fn global_excludes_path(home: &str) -> Option<String> {
    let config_directory = user_config_directory(home);
    let from_home = configured_excludes(&join2(home, ".gitconfig"));
    let from_config_directory = configured_excludes(&join(&[&config_directory, "git", "config"]));

    match from_home.or(from_config_directory) {
        None => Some(join(&[&config_directory, "git", "ignore"])),
        Some(configured) => expand_home(&configured, home),
    }
}

fn global_list() -> Option<IgnoreList> {
    let path = global_excludes_path(&home_folder()?)?;

    ignore_list_at(&path, &[], true)
}

fn local_list(git_directory: &str) -> Option<IgnoreList> {
    let info = join2(git_directory, "info");

    if !is_real_directory(&info) {
        return None;
    }

    ignore_list_at(&join2(&info, "exclude"), &[], false)
}

fn hash_length_of(git_directory: &str) -> usize {
    let text = text_of(read_bounded(
        &join2(git_directory, "config"),
        MAX_CONFIG_BYTES,
        false,
    ))
    .unwrap_or_default();
    let format = config_value(&text, "extensions", "objectformat");

    if format.is_some_and(|format| format.to_lowercase() == "sha256") {
        SHA256_LENGTH
    } else {
        SHA1_LENGTH
    }
}

fn tracked_in(git_directory: &str) -> Option<TrackedIndex> {
    match read_bounded(&join2(git_directory, "index"), MAX_INDEX_BYTES, false) {
        BoundedRead::Absent => Some(TrackedIndex::default()),
        BoundedRead::Unusable => None,
        BoundedRead::Read(content) => tracked_index_of(&content, hash_length_of(git_directory)),
    }
}

/// `gitIgnoresOf`: what Git ignores and tracks under a root that holds a real .git folder with a trusted index.
pub fn git_ignores_of(root: &str) -> Option<GitIgnores> {
    let git_directory = join2(root, ".git");

    if !is_real_directory(&git_directory) {
        return None;
    }

    let tracked = tracked_in(&git_directory)?;
    let lists = [global_list(), local_list(&git_directory)]
        .into_iter()
        .flatten()
        .map(Arc::new)
        .collect();

    Some(GitIgnores {
        tracked: Arc::new(tracked),
        lists,
    })
}
