//! `hooks/regex/lexer.ts`: string literals, their prefixes, and their escapes, over UTF-16 units.

use crate::core::language::Lang;
use crate::wide::{at, ends_with_ascii, index_of, is_letter, is_word, is_word_at, slice, u};

pub const PREFIX_LIMIT: usize = 4;

pub const BACKSLASH: u16 = u('\\');
pub const NEWLINE: u16 = u('\n');

/// `QUOTES.has(char)`
#[inline]
pub fn is_quote(unit: Option<u16>) -> bool {
    matches!(unit, Some(0x22 | 0x27 | 0x60))
}

/// `CLOSER_OF.get(char)`
#[inline]
pub fn closer_of(unit: Option<u16>) -> Option<u16> {
    match unit? {
        0x28 => Some(u(')')),
        0x5B => Some(u(']')),
        0x7B => Some(u('}')),
        _ => None,
    }
}

/// `CLOSERS.has(char)`
#[inline]
pub fn is_closer(unit: Option<u16>) -> bool {
    matches!(unit, Some(0x29 | 0x5D | 0x7D))
}

/// `isIdentifierChar`, always given a unit or `''` by its callers.
#[inline]
pub fn is_identifier_char(unit: Option<u16>) -> bool {
    is_word_at(unit)
}

/// `isPrefixChar`: `/[A-Za-z@#]/`.
#[inline]
pub fn is_prefix_char(unit: Option<u16>) -> bool {
    unit.is_some_and(|unit| is_letter(unit) || unit == u('@') || unit == u('#'))
}

fn is_raw_prefix(prefix: &[u16], language: Lang) -> bool {
    let bounded = |start: usize| start == 0 || !is_word(prefix[start - 1]);
    let length = prefix.len();
    let is = |index: usize, lower: char| {
        prefix[index] == u(lower) || prefix[index] == u(lower.to_ascii_uppercase())
    };

    match language {
        // /(?:^|[^\w])(?:[rR][bB]?|[bB][rR])$/
        Lang::Python => {
            (length >= 1 && is(length - 1, 'r') && bounded(length - 1))
                || (length >= 2
                    && ((is(length - 2, 'r') && is(length - 1, 'b'))
                        || (is(length - 2, 'b') && is(length - 1, 'r')))
                    && bounded(length - 2))
        }
        // /(?:^|[^\w])r#*$/
        Lang::Rust => {
            let hashes = prefix
                .iter()
                .rev()
                .take_while(|&&unit| unit == u('#'))
                .count();

            length > hashes && prefix[length - hashes - 1] == u('r') && bounded(length - hashes - 1)
        }
        // /@\$?$|\$@$/
        Lang::Csharp => {
            ends_with_ascii(prefix, "@")
                || ends_with_ascii(prefix, "@$")
                || ends_with_ascii(prefix, "$@")
        }
        // /(?:^|[^\w])r$/
        Lang::Dart => length >= 1 && prefix[length - 1] == u('r') && bounded(length - 1),
        _ => false,
    }
}

fn is_static_prefix(prefix: &[u16], language: Lang) -> bool {
    let text: String = prefix
        .iter()
        .map(|&unit| char::from_u32(u32::from(unit)).unwrap_or('\u{FFFD}'))
        .collect();

    match language {
        // /^(?:[rRbBuU]|[rR][bB]|[bB][rR])$/
        Lang::Python => {
            matches!(text.as_str(), "r" | "R" | "b" | "B" | "u" | "U")
                || (text.len() == 2 && {
                    let lower = text.to_ascii_lowercase();

                    lower == "rb" || lower == "br"
                })
        }
        // /^(?:b|b?r#*)$/
        Lang::Rust => {
            text == "b" || {
                let rest = text.strip_prefix('b').unwrap_or(&text);

                rest.strip_prefix('r')
                    .is_some_and(|hashes| hashes.chars().all(|character| character == '#'))
            }
        }
        Lang::Csharp | Lang::Objc => text == "@",
        Lang::Dart => text == "r",
        _ => false,
    }
}

fn is_raw_literal(text: &[u16], open: usize, language: Lang) -> bool {
    if at(text, open) == Some(u('`')) {
        return language == Lang::Go;
    }

    is_raw_prefix(
        slice(text, open.saturating_sub(PREFIX_LIMIT), open),
        language,
    )
}

fn hex_at(body: &[u16], from: usize, length: usize) -> Option<u16> {
    let digits = slice(body, from, from + length);

    if digits.len() != length {
        return None;
    }

    digits.iter().try_fold(0u16, |value, &digit| {
        let nibble = char::from_u32(u32::from(digit))?.to_digit(16)?;

        Some(value * 16 + nibble as u16)
    })
}

fn string_escape(next: Option<u16>) -> Option<u16> {
    Some(match next? {
        0x6E => u('\n'),
        0x72 => u('\r'),
        0x74 => u('\t'),
        0x76 => 0x0B,
        0x66 => 0x0C,
        0x62 => 0x08,
        0x30 => 0x00,
        _ => return None,
    })
}

fn decode_escape(body: &[u16], index: usize, language: Lang, out: &mut Vec<u16>) -> usize {
    let next = at(body, index + 1);

    if language == Lang::Php {
        match next {
            Some(0x5C | 0x27 | 0x22) => out.extend(next),
            _ => {
                out.push(BACKSLASH);
                out.extend(next);
            }
        }

        return 2;
    }

    let byte = if next == Some(u('x')) {
        hex_at(body, index + 2, 2)
    } else {
        None
    };
    let unit = if next == Some(u('u')) {
        hex_at(body, index + 2, 4)
    } else {
        None
    };

    if let Some(byte) = byte {
        out.push(byte);
        return 4;
    }

    if let Some(unit) = unit {
        out.push(unit);
        return 6;
    }

    if let Some(escaped) = string_escape(next) {
        out.push(escaped);
        return 2;
    }

    // `'\\\'"`/'.includes(next)` also holds for the `''` a trailing backslash reads
    if next.is_none_or(|next| matches!(next, 0x5C | 0x27 | 0x22 | 0x60 | 0x2F)) {
        out.extend(next);
        return 2;
    }

    if next == Some(NEWLINE) {
        return 2;
    }

    if language != Lang::Javascript {
        out.push(BACKSLASH);
    }

    out.extend(next);
    2
}

/// `decodeLiteral`: a string literal's body as the program holds it at runtime, raw literals as written.
pub fn decode_literal(text: &[u16], open: usize, end: usize, language: Lang) -> Vec<u16> {
    let body = slice(text, open + 1, end);

    if is_raw_literal(text, open, language) {
        return body.to_vec();
    }

    let mut decoded = Vec::with_capacity(body.len());
    let mut index = 0;

    while index < body.len() {
        if body[index] != BACKSLASH {
            decoded.push(body[index]);
            index += 1;
            continue;
        }

        index += decode_escape(body, index, language, &mut decoded);
    }

    decoded
}

/// `skipSpace`
pub fn skip_space(text: &[u16], from: usize) -> usize {
    let mut index = from;

    while index < text.len() && (text[index] == u(' ') || text[index] == u('\t')) {
        index += 1;
    }

    index
}

/// `readLiteral`: where the literal opened at an index closes on its own line, and whether it interpolates.
pub fn read_literal(text: &[u16], open: usize) -> Option<(bool, usize)> {
    let quote = at(text, open);
    let mut interpolated = false;
    let mut index = open + 1;

    while index < text.len() {
        let unit = text[index];

        if unit == BACKSLASH {
            index += 2;
            continue;
        }

        if (unit == u('$') || unit == u('#')) && at(text, index + 1) == Some(u('{')) {
            interpolated = true;
        }

        if Some(unit) == quote {
            return Some((interpolated, index));
        }

        if unit == NEWLINE {
            return None;
        }

        index += 1;
    }

    None
}

/// `skipLabel`: past a `name:` label written before an argument's value.
pub fn skip_label(text: &[u16], start: usize) -> usize {
    let mut end = start;

    while end < text.len() && is_identifier_char(at(text, end)) {
        end += 1;
    }

    let colon = skip_space(text, end);

    if end == start || at(text, colon) != Some(u(':')) || at(text, colon + 1) == Some(u(':')) {
        return start;
    }

    skip_space(text, colon + 1)
}

fn opening_quote(text: &[u16], start: usize, language: Lang) -> Option<usize> {
    if is_quote(at(text, start)) {
        return Some(start);
    }

    let mut open = start;

    while open - start < PREFIX_LIMIT && is_prefix_char(at(text, open)) {
        open += 1;
    }

    (is_quote(at(text, open)) && is_static_prefix(slice(text, start, open), language))
        .then_some(open)
}

/// `StaticLiteral`
#[derive(Clone, Copy, Debug)]
pub struct StaticLiteral {
    pub open: usize,
    pub end: usize,
    pub next: usize,
}

/// `staticLiteralAt`: the string literal an argument consists of, past its label and any prefix that keeps it free of interpolation.
pub fn static_literal_at(text: &[u16], start: usize, language: Lang) -> Option<StaticLiteral> {
    let label_end = skip_label(text, skip_space(text, start));
    let open = opening_quote(text, label_end, language)?;
    let hashes = slice(text, label_end, open)
        .iter()
        .filter(|&&unit| unit == u('#'))
        .count();

    if hashes > 0 {
        let mut closer = vec![u('"')];

        closer.extend(std::iter::repeat_n(u('#'), hashes));

        let close = index_of(text, &closer, open + 1)?;

        return Some(StaticLiteral {
            open,
            end: close,
            next: close + 1 + hashes,
        });
    }

    let (interpolated, end) = read_literal(text, open)?;

    (!interpolated).then_some(StaticLiteral {
        open,
        end,
        next: end + 1,
    })
}
