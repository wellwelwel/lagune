//! `hooks/regex/extract.ts`: the regexes a file holds, as the program holds them.

use std::collections::HashSet;
use std::sync::{Arc, LazyLock};

use regex::Regex;

use crate::core::language::Lang;
use crate::hook::bindings::{BoundString, bound_strings, callee_before};
use crate::hook::calls::{CallMatch, CallSite, call_matches, calls_of, calls_re2, methods_of};
use crate::hook::lexer::{decode_literal, is_identifier_char, static_literal_at};
use crate::hook::source::{Kind, Reading, Token, slash_at, slash_literal_end};
use crate::wide::{
    ascii, at, ends_with_ascii, ends_with_ascii_ci, index_of, is_digit, is_js_space, is_letter,
    is_word, mapped, run_length, slice, slice_from, u, units,
};

const MIN_LENGTH: usize = 3;
const MARK_REACH: usize = 24;
const ARGUMENTS_REACH: usize = 400;
const NAME_REACH: usize = 96;
const RE2_REACH: usize = 24;

/// `RegexCandidate`
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Candidate {
    pub source: Vec<u16>,
    pub flags: String,
}

/// `BoundCandidate`
#[derive(Clone, Debug)]
pub struct BoundCandidate {
    pub source: Vec<u16>,
    pub flags: String,
    pub names: Arc<Vec<String>>,
    pub label: String,
    pub callee: String,
}

/// `ExtractedPatterns`, less the `matching` map nothing in the scan reads.
#[derive(Clone, Debug, Default)]
pub struct ExtractedPatterns {
    pub proven: Vec<Candidate>,
    pub bound: Vec<BoundCandidate>,
    pub names: Vec<String>,
}

/// `readingKey`: `${flags}/${source}`.
pub fn reading_key(source: &[u16], flags: &str) -> Vec<u16> {
    let mut key = units(flags);

    key.push(u('/'));
    key.extend_from_slice(source);
    key
}

/// `/[.*+?^${}()|[\]\\]/`
fn has_metacharacter(source: &[u16]) -> bool {
    source.iter().any(|&unit| {
        b".*+?^${}()|[]\\"
            .iter()
            .any(|&meta| unit == u16::from(meta))
    })
}

/// `/\\[dwsbDWSB]|\[[^[\]]{1,200}\]|[*+?]|\{\d{1,9}(,\d{0,9})?\}|\|/`
fn has_regex_token(source: &[u16]) -> bool {
    source.iter().enumerate().any(|(index, &unit)| match unit {
        0x2A | 0x2B | 0x3F | 0x7C => true,
        0x5C => at(source, index + 1)
            .is_some_and(|next| b"dwsbDWSB".iter().any(|&class| next == u16::from(class))),
        0x5B => source[index + 1..]
            .iter()
            .position(|&inner| inner == u('[') || inner == u(']'))
            .is_some_and(|inside| {
                (1..=200).contains(&inside) && source[index + 1 + inside] == u(']')
            }),
        0x7B => {
            let digits = run_length(source, index + 1, is_digit);
            let after = index + 1 + digits;

            (1..=9).contains(&digits)
                && (at(source, after) == Some(u('}'))
                    || (at(source, after) == Some(u(',')) && {
                        let more = run_length(source, after + 1, is_digit);

                        more <= 9 && at(source, after + 1 + more) == Some(u('}'))
                    }))
        }
        _ => false,
    })
}

/// `looksLikeRegex`, the gate both the proven and the quoted strings pass.
pub fn looks_like_regex(source: &[u16]) -> bool {
    source.len() >= MIN_LENGTH && has_metacharacter(source) && has_regex_token(source)
}

/// `/\b(?:re|Pattern|RegexOption|RegexOptions)\.(I|IGNORECASE|...)\b/g`
static FLAG_CONSTANT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?-u:\b)(?:re|Pattern|RegexOption|RegexOptions)\.(I|IGNORECASE|M|MULTILINE|S|DOTALL|CASE_INSENSITIVE|IGNORE_CASE|DOT_MATCHES_ALL|IgnoreCase|Multiline|Singleline)(?-u:\b)",
    )
    .unwrap_or_else(|error| panic!("the flag constant pattern compiles: {error}"))
});

fn flag_of_constant(name: &str) -> Option<char> {
    match name {
        "I" | "IGNORECASE" | "CASE_INSENSITIVE" | "IGNORE_CASE" | "IgnoreCase" => Some('i'),
        "M" | "MULTILINE" | "Multiline" => Some('m'),
        "S" | "DOTALL" | "DOT_MATCHES_ALL" | "Singleline" => Some('s'),
        _ => None,
    }
}

/// `flagsOf`: distinct flags in code unit order.
fn flags_of(letters: impl IntoIterator<Item = char>) -> String {
    let mut distinct: Vec<char> = Vec::new();

    for letter in letters {
        if !distinct.contains(&letter) {
            distinct.push(letter);
        }
    }

    distinct.sort_unstable();
    distinct.into_iter().collect()
}

/// `LITERAL_MODIFIERS`: PCRE's `i`, `m`, `s`, and Ruby's `m`, which JavaScript spells `s`.
fn literal_modifier(language: Lang, letter: u16) -> Option<Option<char>> {
    let letter = char::from_u32(u32::from(letter))?;

    match language {
        Lang::Php | Lang::Perl | Lang::Elixir => {
            Some(matches!(letter, 'i' | 'm' | 's').then_some(letter))
        }
        Lang::Ruby | Lang::Crystal => Some(match letter {
            'i' => Some('i'),
            'm' => Some('s'),
            _ => None,
        }),
        _ => None,
    }
}

fn has_modifiers(language: Lang) -> bool {
    matches!(
        language,
        Lang::Php | Lang::Perl | Lang::Elixir | Lang::Ruby | Lang::Crystal
    )
}

/// `modifiersAfter`
fn modifiers_after(text: &[u16], from: usize, language: Lang) -> String {
    let rest = slice_from(text, from);
    let letters = &rest[..run_length(rest, 0, is_letter).min(8)];

    if !has_modifiers(language) {
        return String::new();
    }

    flags_of(
        letters
            .iter()
            .filter_map(|&letter| literal_modifier(language, letter).flatten()),
    )
}

fn is_opener(unit: u16) -> bool {
    matches!(unit, 0x28 | 0x5B | 0x7B)
}

fn is_closer(unit: u16) -> bool {
    matches!(unit, 0x29 | 0x5D | 0x7D)
}

/// `restOfCall`: the rest of a call's arguments after the pattern, up to the parenthesis that closes the call.
fn rest_of_call(code: &[u16], from: usize) -> &[u16] {
    let limit = code.len().min(from + ARGUMENTS_REACH);
    let mut depth = 0usize;
    let mut index = from;

    while index < limit {
        let unit = code[index];

        if is_opener(unit) {
            depth += 1;
        }

        if is_closer(unit) {
            if depth == 0 {
                return slice(code, from, index);
            }

            depth -= 1;
        }

        index += 1;
    }

    slice(code, from, limit)
}

/// `/\bRegexOptions\.NonBacktracking\b/` or `/\bRE2::/` on units.
fn has_bounded(text: &[u16], needle: &str, bounded_end: bool) -> bool {
    let wide = units(needle);
    let mut from = 0;

    while let Some(start) = index_of(text, &wide, from) {
        let after = at(text, start + wide.len());

        if !is_word_unit_before(text, start) && (!bounded_end || !after.is_some_and(is_word)) {
            return true;
        }

        from = start + 1;
    }

    false
}

fn is_word_unit_before(text: &[u16], index: usize) -> bool {
    index > 0 && is_word(text[index - 1])
}

/// `NEXT_ARGUMENT`: `/^\s{0,16},/`
fn next_argument(rest: &[u16]) -> bool {
    let spaces = run_length(rest, 0, is_js_space);

    spaces <= 16 && at(rest, spaces) == Some(u(','))
}

/// `runsWithoutBacktracking`: a literal passed straight into a call that asks for .NET's non-backtracking engine.
fn runs_without_backtracking(bare: &[u16], after: usize) -> bool {
    let rest = rest_of_call(bare, after);

    next_argument(rest) && has_bounded(rest, "RegexOptions.NonBacktracking", true)
}

fn runs_linear(bare: &[u16], found: &CallMatch, after: usize) -> bool {
    calls_re2(bare, found) || runs_without_backtracking(bare, after)
}

fn is_callee_of(callee: &str, site: &CallSite) -> bool {
    callee.ends_with(site.name)
        && (site.name.starts_with('.')
            || !is_identifier_char(
                (callee.len() - site.name.len())
                    .checked_sub(1)
                    .map(|index| u16::from(callee.as_bytes()[index])),
            ))
}

fn opens_regex_call(rest: &[u16], paren: usize, sites: &[CallSite]) -> bool {
    let callee = callee_before(rest, paren);

    !callee.is_empty() && sites.iter().any(|site| is_callee_of(&callee, site))
}

/// `ownArguments`: a call's arguments without what a nested regex call takes.
fn own_arguments(rest: &[u16], sites: &[CallSite]) -> Vec<u16> {
    let mut kept = Vec::with_capacity(rest.len());
    let mut nested = 0i64;

    for (index, &unit) in rest.iter().enumerate() {
        if nested > 0 {
            if is_opener(unit) {
                nested += 1;
            }

            if is_closer(unit) {
                nested -= 1;
            }

            continue;
        }

        if unit == u('(') && opens_regex_call(rest, index, sites) {
            nested = 1;
            continue;
        }

        kept.push(unit);
    }

    kept
}

fn flags_passed(rest: &[u16]) -> String {
    let text = mapped(rest);

    flags_of(FLAG_CONSTANT.captures_iter(&text).filter_map(|captures| {
        captures
            .get(1)
            .and_then(|name| flag_of_constant(name.as_str()))
    }))
}

/// The ordered map `keep` fills: a reading kept once, in the order first seen.
#[derive(Default)]
struct Kept {
    order: Vec<Candidate>,
    seen: HashSet<Vec<u16>>,
}

impl Kept {
    fn keep(&mut self, source: Vec<u16>, flags: String) {
        if self.seen.insert(reading_key(&source, &flags)) {
            self.order.push(Candidate { source, flags });
        }
    }
}

fn collect_slash_literals(source: &Reading, out: &mut Kept) {
    for found in &source.tokens {
        if found.kind == Kind::Slash {
            let flags = if found.flags.is_empty() {
                modifiers_after(&source.text, found.end + 1, source.language)
            } else {
                found.flags.clone()
            };

            out.keep(
                slice(&source.text, found.open + 1, found.end).to_vec(),
                flags,
            );
        }
    }
}

/// `INTO_RE2`: `/\bRE2\s{0,8}\(\s{0,8}$/`
fn into_re2(before: &[u16]) -> bool {
    let trailing = before
        .iter()
        .rev()
        .take_while(|&&unit| is_js_space(unit))
        .count();

    if trailing > 8 || before.len() == trailing || before[before.len() - trailing - 1] != u('(') {
        return false;
    }

    let head = &before[..before.len() - trailing - 1];
    let spaces = head
        .iter()
        .rev()
        .take_while(|&&unit| is_js_space(unit))
        .count();

    if spaces > 8 {
        return false;
    }

    let name = &head[..head.len() - spaces];

    ends_with_ascii(name, "RE2") && !is_word_unit_before(name, name.len() - 3)
}

fn passed_to_re2(code: &[u16], open: usize) -> bool {
    into_re2(slice(code, open.saturating_sub(RE2_REACH), open))
}

fn collect_javascript_literals(source: &Reading, out: &mut Kept, drops_linear: bool) {
    let code = &source.code;
    let mut index = 0;

    while index < code.len() {
        if code[index] == u('/')
            && let Some(literal) = slash_at(code, index, Lang::Javascript)
        {
            if !drops_linear || !passed_to_re2(code, index) {
                out.keep(
                    slice(code, index + 1, literal.end).to_vec(),
                    literal.flags.clone(),
                );
            }

            index = literal.end + literal.flags.len();
        }

        index += 1;
    }
}

/// PHP writes a pattern as a string that holds its own delimiters.
fn collect_delimited_strings(source: &Reading, out: &mut Kept) {
    let text = &source.text;

    for found in &source.tokens {
        if found.kind != Kind::Str {
            continue;
        }

        let mut index = found.open + 1;

        while index < found.end {
            if text[index] != u('/') {
                index += 1;
                continue;
            }

            let close = match slash_literal_end(text, index, false) {
                Some(close) if close < found.end => close,
                _ => break,
            };

            out.keep(
                slice(text, index + 1, close).to_vec(),
                modifiers_after(slice(text, 0, found.end), close + 1, Lang::Php),
            );
            index = close + 1;
        }
    }
}

fn collect_call_arguments(
    source: &Reading,
    sites: &[CallSite],
    out: &mut Kept,
    read: &mut HashSet<usize>,
    drops_linear: bool,
) {
    let Reading {
        code,
        bare,
        language,
        ..
    } = source;

    for site in sites {
        for found in call_matches(code, site) {
            let Some(literal) = static_literal_at(code, found.argument, *language) else {
                continue;
            };

            read.insert(literal.open);

            if drops_linear && runs_linear(bare, &found, literal.next) {
                continue;
            }

            let decoded = decode_literal(code, literal.open, literal.end, *language);

            out.keep(
                decoded,
                flags_passed(&own_arguments(rest_of_call(bare, literal.next), sites)),
            );
        }
    }
}

/// `NAME_ARGUMENT`: `/^\s{0,16}([A-Za-z_]\w{0,63})\s{0,16}(?=[,)])/`, as its whole length and its name.
fn name_argument(argument: &[u16]) -> Option<(usize, String)> {
    let leading = run_length(argument, 0, is_js_space);

    if leading > 16 || !at(argument, leading).is_some_and(|unit| is_letter(unit) || unit == u('_'))
    {
        return None;
    }

    let word = run_length(argument, leading, is_word);

    if word > 64 {
        return None;
    }

    let trailing = run_length(argument, leading + word, is_js_space);
    let end = leading + word + trailing;

    (trailing <= 16 && matches!(at(argument, end), Some(0x2C | 0x29)))
        .then(|| (end, ascii(&argument[leading..leading + word])))
}

fn linear_only_names(source: &Reading, sites: &[CallSite]) -> HashSet<String> {
    let bare = &source.bare;
    let mut linear = HashSet::new();
    let mut backtracking = HashSet::new();

    for site in sites {
        for found in call_matches(bare, site) {
            let Some((length, name)) =
                name_argument(slice(bare, found.argument, found.argument + NAME_REACH))
            else {
                continue;
            };

            if runs_linear(bare, &found, found.argument + length) {
                linear.insert(name);
            } else {
                backtracking.insert(name);
            }
        }
    }

    linear.retain(|name| !backtracking.contains(name));
    linear
}

/// `LITERAL_MARKS`: what written right before or after a quoted string makes it a regex literal.
fn is_marked_literal(text: &[u16], found: &Token, language: Lang) -> bool {
    let before = slice(text, found.open.saturating_sub(MARK_REACH), found.open);
    let after = slice(text, found.end + 1, found.end + 1 + MARK_REACH);
    let bounded = |end: usize| end == 0 || !is_word(before[end - 1]);

    match language {
        // /#$/
        Lang::Clojure => ends_with_ascii(before, "#"),
        // /(?:^|\W)r$/
        Lang::Julia => ends_with_ascii(before, "r") && bounded(before.len() - 1),
        // /(?:^|\W)rex?$/
        Lang::Nim => {
            (ends_with_ascii(before, "rex") && bounded(before.len() - 3))
                || (ends_with_ascii(before, "re") && bounded(before.len() - 2))
        }
        // /~[rR]$/
        Lang::Elixir => ends_with_ascii(before, "~r") || ends_with_ascii(before, "~R"),
        // /-[ic]?(?:not)?(?:match|replace|split)\s{1,8}$/i
        Lang::Powershell => {
            let spaces = before
                .iter()
                .rev()
                .take_while(|&&unit| is_js_space(unit))
                .count();
            let head = &before[..before.len() - spaces];

            (1..=8).contains(&spaces)
                && ["match", "replace", "split"].iter().any(|operator| {
                    ends_with_ascii_ci(head, operator) && {
                        let rest = &head[..head.len() - operator.len()];

                        ["-", "-i", "-c", "-not", "-inot", "-cnot"]
                            .iter()
                            .any(|lead| ends_with_ascii_ci(rest, lead))
                    }
                })
        }
        // /^\.toRegex\(/
        Lang::Kotlin => crate::wide::ascii_at(after, 0, ".toRegex("),
        // /^\.r\b/
        Lang::Scala => crate::wide::ascii_at(after, 0, ".r") && !at(after, 2).is_some_and(is_word),
        _ => false,
    }
}

struct Quoted {
    marked: bool,
    candidate: BoundCandidate,
}

fn quoted_candidates(
    source: &Reading,
    strings: &[BoundString],
    skipped: impl Fn(&BoundString) -> bool,
) -> Vec<Quoted> {
    strings
        .iter()
        .filter(|bound| !bound.token.interpolated && !skipped(bound))
        .map(|bound| Quoted {
            marked: is_marked_literal(&source.text, &bound.token, source.language),
            candidate: BoundCandidate {
                source: decode_literal(
                    &source.text,
                    bound.token.open,
                    bound.token.end,
                    source.language,
                ),
                flags: String::new(),
                names: Arc::clone(&bound.names),
                label: bound.label.clone(),
                callee: bound.callee.clone(),
            },
        })
        .collect()
}

/// `extractPatterns` with `REGEX_GATES`: the regexes a file's code proves it compiles, and the quoted strings that only look like one.
pub fn extract_patterns(source: &Reading) -> ExtractedPatterns {
    let language = source.language;
    let drops_linear = true;
    let mut sites = calls_of(language);

    sites.extend(methods_of(language));

    let strings = bound_strings(source);
    let mut proven = Kept::default();
    let mut read: HashSet<usize> = HashSet::new();

    match language {
        Lang::Php => collect_delimited_strings(source, &mut proven),
        Lang::Javascript => collect_javascript_literals(source, &mut proven, drops_linear),
        _ => collect_slash_literals(source, &mut proven),
    }

    collect_call_arguments(source, &sites, &mut proven, &mut read, drops_linear);

    let linear_only = if drops_linear
        && (has_bounded(&source.bare, "RegexOptions.NonBacktracking", true)
            || has_bounded(&source.bare, "RE2::", false))
    {
        linear_only_names(source, &sites)
    } else {
        HashSet::new()
    };
    let quoted = quoted_candidates(source, &strings, |bound| {
        read.contains(&bound.token.open)
            || (drops_linear
                && (runs_without_backtracking(&source.bare, bound.token.end + 1)
                    || bound.names.iter().any(|name| linear_only.contains(name))))
    });

    for entry in &quoted {
        if entry.marked {
            proven.keep(
                entry.candidate.source.clone(),
                entry.candidate.flags.clone(),
            );
        }
    }

    let mut names: Vec<String> = strings
        .iter()
        .flat_map(|bound| bound.names.iter().cloned())
        .collect();

    names.extend(strings.iter().map(|bound| bound.label.clone()));

    ExtractedPatterns {
        proven: proven
            .order
            .into_iter()
            .filter(|candidate| looks_like_regex(&candidate.source))
            .collect(),
        bound: quoted
            .into_iter()
            .filter(|entry| !entry.marked && looks_like_regex(&entry.candidate.source))
            .map(|entry| entry.candidate)
            .collect(),
        names,
    }
}
