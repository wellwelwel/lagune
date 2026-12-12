//! The parts of `core/fs-actions.ts` the scan reaches: real paths kept inside the project.

use crate::core::pathx::{basename, dirname, join2};

/// `realPathOf`: `fs.promises.realpath`, none when it fails.
pub fn real_path_of(path: &str) -> Option<String> {
    std::fs::canonicalize(path)
        .ok()
        .map(|real| real.to_string_lossy().into_owned())
}

fn is_within(root: &str, path: &str) -> bool {
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// `existingWithin`: the real location of a path that exists and resolves inside the root.
pub fn existing_within(root: &str, path: &str) -> Option<String> {
    let real_root = real_path_of(root);
    let real_path = real_path_of(path);

    match (real_root, real_path) {
        (Some(real_root), Some(real_path)) if is_within(&real_root, &real_path) => Some(real_path),
        _ => None,
    }
}

/// `entryWithin`: the entry itself, under a folder that resolves inside the root.
pub fn entry_within(root: &str, path: &str) -> Option<String> {
    let folder = existing_within(root, &dirname(path))?;

    Some(join2(&folder, &basename(path)))
}

/// `fileWithin`: an entry inside the root that is not a link.
pub fn file_within(root: &str, path: &str) -> Option<String> {
    let entry = entry_within(root, path)?;
    let is_link =
        std::fs::symlink_metadata(&entry).is_ok_and(|stats| stats.file_type().is_symlink());

    (!is_link).then_some(entry)
}
