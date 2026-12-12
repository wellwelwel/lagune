//! `core/scan/filters.ts`: the `SOURCE_FILTER` the regex scan walks with.

use crate::wide::{units, utf16_len};

const IGNORED_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "bower_components",
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".angular",
    ".astro",
    ".parcel-cache",
    ".turbo",
    ".output",
    ".cache",
    "__pycache__",
    ".venv",
    ".tox",
    ".mypy_cache",
    ".pytest_cache",
    ".ruff_cache",
    ".gradle",
    ".bundle",
    ".dart_tool",
    ".build",
    "Pods",
    "Carthage",
    "DerivedData",
    ".terraform",
    ".idea",
    "__test__",
    "__tests__",
    "__fixture__",
    "__fixtures__",
];

const IGNORED_EXTENSIONS: &[&str] = &[
    ".gif", ".gz", ".ico", ".jpeg", ".jpg", ".lock", ".pdf", ".png", ".svg", ".tar", ".webp",
    ".woff", ".woff2", ".zip", ".md", ".mdx", ".yml", ".yaml", ".txt", ".json", ".jsonc", ".toml",
    ".csv", ".xml", ".css", ".scss",
];

/// `leavesOutFolder(SOURCE_FILTER, name)`: the base ignored folders, `/^lagune-/`, and `/\.egg-info$/`.
pub fn leaves_out_folder(name: &str) -> bool {
    IGNORED_DIRS.contains(&name) || name.starts_with("lagune-") || name.ends_with(".egg-info")
}

fn has_ignored_extension(path: &str) -> bool {
    path.rfind('.')
        .is_some_and(|dot| IGNORED_EXTENSIONS.contains(&path[dot..].to_lowercase().as_str()))
}

/// Whether the part before the last dot ends with a dotted word, compared the way a JavaScript `i` flag without `u` does, and the part after it is `min..=max` units long and free of the given characters.
fn dotted_tail(path: &str, word: &[&str], min: usize, max: usize, forbidden: &[char]) -> bool {
    let Some(dot) = path.rfind('.') else {
        return false;
    };
    let tail = &path[dot + 1..];
    let length = utf16_len(tail);

    if length < min || length > max || tail.contains(forbidden) {
        return false;
    }

    let head = units(&path[..dot]);

    word.iter()
        .any(|candidate| crate::wide::ends_with_ascii_ci(&head, candidate))
}

/// `/(^|[/\\])\.env(\.[^/\\]*)?$/i`
fn is_env_file(path: &str) -> bool {
    let component = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let wide = units(component);

    crate::wide::ends_with_ascii_ci(&wide[..wide.len().min(4)], ".env")
        && wide.len() >= 4
        && (wide.len() == 4 || wide[4] == u16::from(b'.'))
}

/// `SOURCE_FILTER.accept`
pub fn accept(relative_path: &str) -> bool {
    !has_ignored_extension(relative_path)
        && !dotted_tail(relative_path, &[".test", ".spec"], 1, 200, &[])
        && !is_env_file(relative_path)
        && !dotted_tail(relative_path, &[".min"], 1, 10, &['/', '\\'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_like_the_typescript() {
        assert!(accept("src/a.ts"));
        assert!(!accept("src/a.test.ts"));
        assert!(!accept("src/a.SPEC.js"));
        assert!(!accept("x.test.dir/file"));
        assert!(!accept("a/.env"));
        assert!(!accept(".ENV.local"));
        assert!(accept("a/.envrc"));
        assert!(!accept("lib/a.min.js"));
        assert!(accept("lib/a.min.d/x"));
        assert!(!accept("README.md"));
        assert!(accept("x.json/y"));
        assert!(leaves_out_folder("lagune-x"));
        assert!(leaves_out_folder("a.egg-info"));
    }
}
