//! `core/git/pattern.ts`: Git ignore patterns read and matched code unit by code unit, spending
//! a shared match budget exactly as the TypeScript does.

use std::cell::Cell;

use crate::wide::units;

pub const MATCH_STEPS: i64 = 100_000_000;

/// `MatchBudget`: shared by every match a scope or a walk makes.
pub type Budget = Cell<i64>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatternToken {
    Star,
    Any,
    Literal(u16),
    Class {
        negated: bool,
        ranges: Vec<(u16, u16)>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathToken {
    Globstar,
    Segment(Vec<PatternToken>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IgnoreRule {
    pub negated: bool,
    pub directory_only: bool,
    pub anchored: bool,
    pub tokens: Vec<PathToken>,
}

#[derive(Clone, Debug)]
pub struct IgnoreList {
    pub base: Vec<String>,
    pub rules: Vec<IgnoreRule>,
}

const BACKSLASH: u16 = b'\\' as u16;

fn trim_trailing_spaces(line: &[u16]) -> &[u16] {
    let mut end = 0;
    let mut index = 0;

    while index < line.len() {
        if line[index] == BACKSLASH {
            index += 1;
            end = (index + 1).min(line.len());
            index += 1;
            continue;
        }

        if line[index] != u16::from(b' ') {
            end = index + 1;
        }

        index += 1;
    }

    &line[..end]
}

fn read_character(source: &[u16], index: usize) -> Option<(u16, usize)> {
    if source.get(index) != Some(&BACKSLASH) {
        return source.get(index).map(|&code| (code, index + 1));
    }

    source.get(index + 1).map(|&code| (code, index + 2))
}

fn parse_class(source: &[u16], start: usize) -> Option<(PatternToken, usize)> {
    let first = source.get(start).copied();
    let negated = first == Some(u16::from(b'!')) || first == Some(u16::from(b'^'));
    let mut ranges = Vec::new();
    let mut index = if negated { start + 1 } else { start };

    while index < source.len() {
        if source[index] == u16::from(b']') && !ranges.is_empty() {
            return Some((PatternToken::Class { negated, ranges }, index + 1));
        }

        if source[index] == u16::from(b'[') && source.get(index + 1) == Some(&u16::from(b':')) {
            return None;
        }

        let low = read_character(source, index)?;
        let is_range = source.get(low.1) == Some(&u16::from(b'-'))
            && low.1 + 1 < source.len()
            && source[low.1 + 1] != u16::from(b']');
        let high = if is_range {
            read_character(source, low.1 + 1)?
        } else {
            low
        };

        ranges.push((low.0, high.0));
        index = high.1;
    }

    None
}

fn tokenize(segment: &[u16]) -> Option<Vec<PatternToken>> {
    let mut tokens: Vec<PatternToken> = Vec::new();
    let mut index = 0;

    while index < segment.len() {
        if segment[index] == u16::from(b'*') {
            if tokens.last() != Some(&PatternToken::Star) {
                tokens.push(PatternToken::Star);
            }

            index += 1;
            continue;
        }

        if segment[index] == u16::from(b'?') {
            tokens.push(PatternToken::Any);
            index += 1;
            continue;
        }

        let (token, next) = if segment[index] == u16::from(b'[') {
            parse_class(segment, index + 1)?
        } else {
            let (code, next) = read_character(segment, index)?;

            (PatternToken::Literal(code), next)
        };

        tokens.push(token);
        index = next;
    }

    Some(tokens)
}

fn segment_token(segment: &[u16]) -> Option<PathToken> {
    tokenize(segment).map(PathToken::Segment)
}

fn anchored_tokens(segments: &[Vec<u16>]) -> Option<Vec<PathToken>> {
    if segments.iter().any(Vec::is_empty) {
        return None;
    }

    let mut tokens = Vec::new();

    for segment in segments {
        let token = if segment == &units("**") {
            PathToken::Globstar
        } else {
            segment_token(segment)?
        };

        tokens.push(token);
    }

    if tokens.len() > 1 && tokens.last() == Some(&PathToken::Globstar) {
        tokens.pop();
        tokens.push(PathToken::Segment(vec![PatternToken::Star]));
        tokens.push(PathToken::Globstar);
    }

    Some(tokens)
}

/// `rootPatternOf`
pub fn root_pattern_of(segments: &[Vec<u16>]) -> Option<IgnoreRule> {
    anchored_tokens(segments).map(|tokens| IgnoreRule {
        negated: false,
        directory_only: false,
        anchored: true,
        tokens,
    })
}

fn split_units(text: &[u16], separator: u16) -> Vec<Vec<u16>> {
    text.split(|&unit| unit == separator)
        .map(<[u16]>::to_vec)
        .collect()
}

fn parse_ignore_line(line: &[u16]) -> Option<IgnoreRule> {
    if line.first() == Some(&u16::from(b'#')) {
        return None;
    }

    let trimmed = trim_trailing_spaces(line);
    let negated = trimmed.first() == Some(&u16::from(b'!'));
    let body = if negated { &trimmed[1..] } else { trimmed };
    let directory_only = body.last() == Some(&u16::from(b'/'));
    let pattern = if directory_only {
        &body[..body.len() - 1]
    } else {
        body
    };

    if pattern.is_empty() {
        return None;
    }

    let anchored = pattern.contains(&u16::from(b'/'));
    let unrooted = if pattern[0] == u16::from(b'/') {
        &pattern[1..]
    } else {
        pattern
    };
    let tokens = if anchored {
        anchored_tokens(&split_units(unrooted, u16::from(b'/')))
    } else {
        segment_token(pattern).map(|token| vec![token])
    }?;

    Some(IgnoreRule {
        negated,
        directory_only,
        anchored,
        tokens,
    })
}

/// `parseIgnoreText`
pub fn parse_ignore_text(text: &str) -> Vec<IgnoreRule> {
    let wide = units(text);
    let body = if wide.first() == Some(&0xFEFF) {
        &wide[1..]
    } else {
        &wide[..]
    };

    body.split(|&unit| unit == u16::from(b'\n'))
        .filter_map(|line| {
            let line = if line.last() == Some(&u16::from(b'\r')) {
                &line[..line.len() - 1]
            } else {
                line
            };

            parse_ignore_line(line)
        })
        .collect()
}

fn matches_with_stars<Token>(
    tokens: &[Token],
    length: usize,
    is_star: impl Fn(&Token) -> bool,
    matches_at: impl Fn(&Token, usize) -> bool,
    budget: &Budget,
) -> bool {
    let mut token = 0usize;
    let mut unit = 0usize;
    let mut star_token: Option<usize> = None;
    let mut star_unit = 0usize;

    while unit < length {
        budget.set(budget.get() - 1);

        if budget.get() <= 0 {
            return false;
        }

        if token < tokens.len() && is_star(&tokens[token]) {
            star_token = Some(token);
            star_unit = unit;
            token += 1;
            continue;
        }

        if token < tokens.len() && matches_at(&tokens[token], unit) {
            token += 1;
            unit += 1;
            continue;
        }

        let Some(star) = star_token else {
            return false;
        };

        token = star + 1;
        star_unit += 1;
        unit = star_unit;
    }

    while token < tokens.len() && is_star(&tokens[token]) {
        token += 1;
    }

    token == tokens.len()
}

fn matches_character(token: &PatternToken, code: u16) -> bool {
    match token {
        PatternToken::Any => true,
        PatternToken::Literal(literal) => *literal == code,
        PatternToken::Star => false,
        PatternToken::Class { negated, ranges } => {
            ranges
                .iter()
                .any(|&(low, high)| code >= low && code <= high)
                != *negated
        }
    }
}

fn segment_matches(pattern: &[PatternToken], name: &[u16], budget: &Budget) -> bool {
    matches_with_stars(
        pattern,
        name.len(),
        |token| *token == PatternToken::Star,
        |token, index| matches_character(token, name[index]),
        budget,
    )
}

fn path_matches(tokens: &[PathToken], segments: &[Vec<u16>], budget: &Budget) -> bool {
    matches_with_stars(
        tokens,
        segments.len(),
        |token| *token == PathToken::Globstar,
        |token, index| match token {
            PathToken::Segment(pattern) => segment_matches(pattern, &segments[index], budget),
            PathToken::Globstar => false,
        },
        budget,
    )
}

fn rule_matches(
    rule: &IgnoreRule,
    segments: &[Vec<u16>],
    is_directory: bool,
    budget: &Budget,
) -> bool {
    (is_directory || !rule.directory_only)
        && path_matches(
            &rule.tokens,
            if rule.anchored {
                segments
            } else {
                &segments[segments.len().saturating_sub(1)..]
            },
            budget,
        )
}

fn verdict_of<List: AsRef<IgnoreList>>(
    lists: &[List],
    segments: &[Vec<u16>],
    is_directory: bool,
    budget: &Budget,
) -> bool {
    for list in lists.iter().rev() {
        let IgnoreList { base, rules } = list.as_ref();
        let below = &segments[base.len().min(segments.len())..];

        if let Some(rule) = rules
            .iter()
            .rev()
            .find(|rule| rule_matches(rule, below, is_directory, budget))
        {
            return !rule.negated;
        }
    }

    false
}

/// `isIgnored`: whether the lists, weakest first, ignore a path given by its segments, never once the budget runs out.
pub fn is_ignored<List: AsRef<IgnoreList>, Segment: AsRef<str>>(
    lists: &[List],
    segments: &[Segment],
    is_directory: bool,
    budget: &Budget,
) -> bool {
    let wide: Vec<Vec<u16>> = segments
        .iter()
        .map(|segment| units(segment.as_ref()))
        .collect();

    verdict_of(lists, &wide, is_directory, budget) && budget.get() > 0
}

impl AsRef<IgnoreList> for IgnoreList {
    fn as_ref(&self) -> &IgnoreList {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ignored(text: &str, path: &str, is_directory: bool) -> bool {
        let list = IgnoreList {
            base: vec![],
            rules: parse_ignore_text(text),
        };
        let segments: Vec<&str> = path.split('/').collect();

        is_ignored(&[list], &segments, is_directory, &Cell::new(MATCH_STEPS))
    }

    #[test]
    fn matches_like_git() {
        assert!(ignored("node_modules", "a/node_modules", true));
        assert!(ignored("/lib/", "lib", true));
        assert!(!ignored("/lib/", "lib", false));
        assert!(!ignored("/lib/", "a/lib", true));
        assert!(ignored("*.log\n!keep.log", "x.log", false));
        assert!(!ignored("*.log\n!keep.log", "keep.log", false));
        assert!(ignored("a/**", "a/b/c", false));
        assert!(ignored("[a-c]x", "bx", false));
        assert!(!ignored("[!a-c]x", "bx", false));
    }
}
