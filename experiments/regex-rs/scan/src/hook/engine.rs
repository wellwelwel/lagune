//! `hooks/regex/engine.ts`: the engine a file's imports run its patterns on, and Ruby's memoization.

use std::sync::LazyLock;

use regex::Regex;

use crate::core::language::Lang;
use crate::wide::{at, index_of, is_digit, is_word, js_trim, mapped, run_length, u, units};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Linear,
    Backtracking,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RubyVersion {
    pub major: u32,
    pub minor: u32,
}

/// `isLinearByDefault`
pub fn is_linear_by_default(language: Lang) -> bool {
    matches!(language, Lang::Go | Lang::Rust)
}

/// `\b(?:a|b|...)\b` for alternatives made only of word characters: a maximal run of them equal to one.
fn has_word(code: &[u16], words: &[&str]) -> bool {
    let mut index = 0;

    while index < code.len() {
        if !is_word(code[index]) {
            index += 1;
            continue;
        }

        let length = run_length(code, index, is_word);
        let run = &code[index..index + length];

        if words.iter().any(|word| units(word) == run) {
            return true;
        }

        index += length;
    }

    false
}

/// `\bprefix` where the prefix starts with a word character.
fn has_bounded_prefix(code: &[u16], prefix: &str) -> bool {
    let wide = units(prefix);
    let mut from = 0;

    while let Some(start) = index_of(code, &wide, from) {
        if start == 0 || !is_word(code[start - 1]) {
            return true;
        }

        from = start + 1;
    }

    false
}

/// JavaScript's multiline `^`, at the start or after any LineTerminator, followed by the rest of the pattern; equal to `test` for a match anywhere.
fn multiline(rest: &str) -> Regex {
    let pattern = format!(
        r"(?:\A|[\n\r\u{{2028}}\u{{2029}}]){}",
        rest.replace(r"\w", "[0-9A-Za-z_]")
            .replace(r"\b", r"(?-u:\b)")
    );

    Regex::new(&pattern).unwrap_or_else(|error| panic!("an import pattern compiles: {error}"))
}

static PYTHON_RE2: LazyLock<Regex> = LazyLock::new(|| {
    multiline(r"[ \t]{0,16}(?:import[ \t]{1,16}re2\b|from[ \t]{1,16}re2[ \t]{1,16}import\b)")
});

static PYTHON_STANDARD: LazyLock<Regex> = LazyLock::new(|| {
    multiline(
        r"[ \t]{0,16}(?:import[ \t]{1,16}(?:[\w.]{1,64}[ \t]{0,16},[ \t]{0,16}){0,16}(?:re|regex)\b|from[ \t]{1,16}(?:re|regex)[ \t]{1,16}import\b)",
    )
});

fn backtracking_library(language: Lang, code: &[u16]) -> bool {
    match language {
        Lang::Go => has_word(code, &["regexp2", "pcre", "rubex"]),
        Lang::Rust => has_word(code, &["fancy_regex", "pcre", "pcre2", "onig", "regress"]),
        _ => false,
    }
}

fn re2_binding(language: Lang, code: &[u16]) -> bool {
    match language {
        Lang::Java => has_bounded_prefix(code, "com.google.re2j."),
        Lang::Python => PYTHON_RE2.is_match(&mapped(code)),
        _ => false,
    }
}

fn standard_library(language: Lang, code: &[u16]) -> bool {
    match language {
        Lang::Java => has_bounded_prefix(code, "java.util.regex."),
        Lang::Python => PYTHON_STANDARD.is_match(&mapped(code)),
        _ => false,
    }
}

/// `engineOf`: linear for Go's `regexp`, Rust's `regex`, and an RE2 binding imported alone.
pub fn engine_of(language: Lang, code: &[u16]) -> Engine {
    if is_linear_by_default(language) {
        return if backtracking_library(language, code) {
            Engine::Backtracking
        } else {
            Engine::Linear
        };
    }

    if re2_binding(language, code) && !standard_library(language, code) {
        Engine::Linear
    } else {
        Engine::Backtracking
    }
}

fn number(digits: &[u16]) -> u32 {
    digits
        .iter()
        .fold(0, |value, &digit| value * 10 + u32::from(digit - u('0')))
}

/// `(\d{1,2})\.(\d{1,3})` at an index.
fn version_at(text: &[u16], start: usize) -> Option<RubyVersion> {
    let major = run_length(text, start, is_digit);

    if !(1..=2).contains(&major) || at(text, start + major) != Some(u('.')) {
        return None;
    }

    let minor_start = start + major + 1;
    let minor = run_length(text, minor_start, is_digit).min(3);

    (minor >= 1).then(|| RubyVersion {
        major: number(&text[start..start + major]),
        minor: number(&text[minor_start..minor_start + minor]),
    })
}

/// `VERSION_FILE`: `/^(?:ruby-)?(\d{1,2})\.(\d{1,3})/`
fn version_file(text: &[u16]) -> Option<RubyVersion> {
    let start = if crate::wide::ascii_at(text, 0, "ruby-") {
        5
    } else {
        0
    };

    version_at(text, start)
}

/// `GEMFILE_RUBY`: `/^[ \t]{0,16}ruby[ \t]{1,16}["'](\d{1,2})\.(\d{1,3})/m`, the first line that matches.
fn gemfile_ruby(text: &[u16]) -> Option<RubyVersion> {
    let blank = |unit: u16| unit == u(' ') || unit == u('\t');
    let starts = std::iter::once(0).chain(
        text.iter()
            .enumerate()
            .filter(|(_, unit)| crate::wide::is_line_terminator(**unit))
            .map(|(index, _)| index + 1),
    );

    starts.into_iter().find_map(|start| {
        let indent = run_length(text, start, blank);

        if indent > 16 || !crate::wide::ascii_at(text, start + indent, "ruby") {
            return None;
        }

        let gap_start = start + indent + 4;
        let gap = run_length(text, gap_start, blank);

        if !(1..=16).contains(&gap) || !matches!(at(text, gap_start + gap), Some(0x22 | 0x27)) {
            return None;
        }

        version_at(text, gap_start + gap + 1)
    })
}

/// `rubyVersionOf`: the Ruby a project pins, from its `.ruby-version` or its Gemfile's `ruby` line.
pub fn ruby_version_of(version_text: &str, gemfile: &str) -> Option<RubyVersion> {
    version_file(js_trim(&units(version_text))).or_else(|| gemfile_ruby(&units(gemfile)))
}

/// `NEVER_MEMOIZED`: `/\\[1-9]|\\[gk][<']|\(\?[~(]/`
fn never_memoized(source: &[u16]) -> bool {
    source.iter().enumerate().any(|(index, &unit)| match unit {
        0x5C => match at(source, index + 1) {
            Some(next) if (u('1')..=u('9')).contains(&next) => true,
            Some(0x67 | 0x6B) => matches!(at(source, index + 2), Some(0x3C | 0x27)),
            _ => false,
        },
        0x28 => {
            at(source, index + 1) == Some(u('?'))
                && matches!(at(source, index + 2), Some(0x7E | 0x28))
        }
        _ => false,
    })
}

/// `LOOKAROUND_OR_ATOMIC`: `/\(\?(?:[=!>]|<[=!])/`
fn lookaround_or_atomic(source: &[u16]) -> bool {
    source.iter().enumerate().any(|(index, &unit)| {
        unit == u('(')
            && at(source, index + 1) == Some(u('?'))
            && match at(source, index + 2) {
                Some(0x3D | 0x21 | 0x3E) => true,
                Some(0x3C) => matches!(at(source, index + 3), Some(0x3D | 0x21)),
                _ => false,
            }
    })
}

fn is_at_least(version: RubyVersion, major: u32, minor: u32) -> bool {
    version.major > major || (version.major == major && version.minor >= minor)
}

/// `runsMemoized`: Ruby 3.2 and later match in linear time by memoization, with the exceptions the TypeScript lists.
pub fn runs_memoized(version: Option<RubyVersion>, source: &[u16]) -> bool {
    let Some(version) = version else {
        return false;
    };

    if !is_at_least(version, 3, 2) || never_memoized(source) {
        return false;
    }

    is_at_least(version, 3, 3) || !lookaround_or_atomic(source)
}
