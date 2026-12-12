//! UTF-16 helpers that reproduce how JavaScript indexes, slices, and searches strings.
//!
//! Every source text is held as UTF-16 code units, so an offset here is the same number
//! the TypeScript scanner computes, including inside astral characters.

/// Encodes a Rust string as the UTF-16 code units JavaScript holds for it.
pub fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Decodes code units the way Node writes a string out: each unpaired surrogate becomes U+FFFD.
pub fn lossy(text: &[u16]) -> String {
    String::from_utf16_lossy(text)
}

/// `text[index]`: the unit at an index, or none past the end.
#[inline]
pub fn at(text: &[u16], index: usize) -> Option<u16> {
    text.get(index).copied()
}

/// `text[index - 1]`: the unit before an index, or none at the start.
#[inline]
pub fn before(text: &[u16], index: usize) -> Option<u16> {
    index.checked_sub(1).and_then(|previous| at(text, previous))
}

/// The code unit of an ASCII character.
#[inline]
pub const fn u(character: char) -> u16 {
    character as u16
}

/// `text.slice(from, to)` with JavaScript's clamping of both ends.
pub fn slice(text: &[u16], from: usize, to: usize) -> &[u16] {
    let to = to.min(text.len());
    let from = from.min(to);
    &text[from..to]
}

/// `text.slice(from)`.
pub fn slice_from(text: &[u16], from: usize) -> &[u16] {
    &text[from.min(text.len())..]
}

/// `hay.indexOf(needle, from)`.
pub fn index_of(hay: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    let from = from.min(hay.len());

    if needle.is_empty() {
        return Some(from);
    }

    if needle.len() > hay.len() {
        return None;
    }

    let first = needle[0];
    let last_start = hay.len() - needle.len();
    let mut index = from;

    while index <= last_start {
        let found = hay[index..=last_start]
            .iter()
            .position(|&unit| unit == first)?;

        index += found;

        if hay[index..index + needle.len()] == *needle {
            return Some(index);
        }

        index += 1;
    }

    None
}

/// `hay.indexOf(needle, from)` for an ASCII needle.
pub fn index_of_ascii(hay: &[u16], needle: &[u8], from: usize) -> Option<usize> {
    let wide: Vec<u16> = needle.iter().map(|&byte| u16::from(byte)).collect();

    index_of(hay, &wide, from)
}

/// `hay.lastIndexOf(needle, position)`, with JavaScript's clamping of the position.
pub fn last_index_of(hay: &[u16], needle: &[u16], position: isize) -> Option<usize> {
    let position = position.clamp(0, hay.len() as isize) as usize;

    if needle.len() > hay.len() {
        return None;
    }

    let mut start = position.min(hay.len() - needle.len());

    loop {
        if hay[start..start + needle.len()] == *needle {
            return Some(start);
        }

        if start == 0 {
            return None;
        }

        start -= 1;
    }
}

/// `hay.startsWith(needle, position)`, with JavaScript's clamping of the position.
pub fn starts_with_at(hay: &[u16], needle: &[u16], position: isize) -> bool {
    let position = position.clamp(0, hay.len() as isize) as usize;

    hay.len() - position >= needle.len() && hay[position..position + needle.len()] == *needle
}

/// Whether the units at an index spell an ASCII string.
pub fn ascii_at(hay: &[u16], index: usize, needle: &str) -> bool {
    let bytes = needle.as_bytes();

    index <= hay.len()
        && hay.len() - index >= bytes.len()
        && hay[index..index + bytes.len()]
            .iter()
            .zip(bytes)
            .all(|(&unit, &byte)| unit == u16::from(byte))
}

/// Whether the units end with an ASCII string.
pub fn ends_with_ascii(hay: &[u16], needle: &str) -> bool {
    hay.len() >= needle.len() && ascii_at(hay, hay.len() - needle.len(), needle)
}

/// Whether the units end with an ASCII string, ignoring ASCII case as a JavaScript `i` flag does without `u`.
pub fn ends_with_ascii_ci(hay: &[u16], needle: &str) -> bool {
    let bytes = needle.as_bytes();

    hay.len() >= bytes.len()
        && hay[hay.len() - bytes.len()..]
            .iter()
            .zip(bytes)
            .all(|(&unit, &byte)| {
                u8::try_from(unit).is_ok_and(|unit| unit.eq_ignore_ascii_case(&byte))
            })
}

/// `/[A-Za-z0-9_]/`, JavaScript's `\w` without the `u` flag.
#[inline]
pub fn is_word(unit: u16) -> bool {
    matches!(unit, 0x30..=0x39 | 0x41..=0x5A | 0x61..=0x7A | 0x5F)
}

/// `\w` tested on `text[index]`, which never holds for a missing unit.
#[inline]
pub fn is_word_at(unit: Option<u16>) -> bool {
    unit.is_some_and(is_word)
}

/// `/[A-Za-z]/`.
#[inline]
pub fn is_letter(unit: u16) -> bool {
    matches!(unit, 0x41..=0x5A | 0x61..=0x7A)
}

/// `/\d/`.
#[inline]
pub fn is_digit(unit: u16) -> bool {
    matches!(unit, 0x30..=0x39)
}

/// JavaScript's `\s` and the set `String.prototype.trim` removes: WhiteSpace and LineTerminator.
#[inline]
pub fn is_js_space(unit: u16) -> bool {
    matches!(
        unit,
        0x09..=0x0D
            | 0x20
            | 0xA0
            | 0x1680
            | 0x2000..=0x200A
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x205F
            | 0x3000
            | 0xFEFF
    )
}

/// JavaScript's LineTerminator, after which a multiline `^` matches.
#[inline]
pub fn is_line_terminator(unit: u16) -> bool {
    matches!(unit, 0x0A | 0x0D | 0x2028 | 0x2029)
}

/// `text.trim()`.
pub fn js_trim(text: &[u16]) -> &[u16] {
    let start = text
        .iter()
        .position(|&unit| !is_js_space(unit))
        .unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|&unit| !is_js_space(unit))
        .map_or(start, |last| last + 1);

    &text[start..end.max(start)]
}

/// `text.trim()` on a Rust string.
pub fn js_trim_str(text: &str) -> &str {
    text.trim_matches(|character: char| u16::try_from(u32::from(character)).is_ok_and(is_js_space))
}

/// The number of UTF-16 units a Rust string spans.
pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// Counts the units from an index that hold, stopping at the first that does not.
pub fn run_length(text: &[u16], from: usize, holds: impl Fn(u16) -> bool) -> usize {
    text.get(from..).map_or(0, |rest| {
        rest.iter().take_while(|&&unit| holds(unit)).count()
    })
}

/// Maps each UTF-16 unit to one `char`, surrogates to private-use characters, so a Rust regex
/// counts repetitions in units as JavaScript does and a negated class still matches a lone surrogate.
pub fn mapped(text: &[u16]) -> String {
    text.iter()
        .map(|&unit| {
            let code = if (0xD800..=0xDFFF).contains(&unit) {
                0xF0000 + u32::from(unit - 0xD800)
            } else {
                u32::from(unit)
            };

            char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
        })
        .collect()
}

/// The ASCII text of units known to hold only ASCII, such as an identifier.
pub fn ascii(text: &[u16]) -> String {
    text.iter()
        .map(|&unit| char::from_u32(u32::from(unit)).unwrap_or('\u{FFFD}'))
        .collect()
}

/// JavaScript's `\s` as a Rust regex class over [`mapped`] text.
pub const JS_SPACE: &str = r"[\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}]";

/// `JSON.stringify` of a string, as well-formed JSON with lowercase escapes.
pub fn json_quote(text: &[u16]) -> String {
    let mut out = String::from("\"");

    for character in char::decode_utf16(text.iter().copied()) {
        match character {
            Ok('"') => out.push_str("\\\""),
            Ok('\\') => out.push_str("\\\\"),
            Ok('\u{8}') => out.push_str("\\b"),
            Ok('\u{C}') => out.push_str("\\f"),
            Ok('\n') => out.push_str("\\n"),
            Ok('\r') => out.push_str("\\r"),
            Ok('\t') => out.push_str("\\t"),
            Ok(control) if u32::from(control) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", u32::from(control)));
            }
            Ok(other) => out.push(other),
            Err(error) => {
                out.push_str(&format!("\\u{:04x}", error.unpaired_surrogate()));
            }
        }
    }

    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_like_javascript() {
        let hay = units("abcabc");

        assert_eq!(index_of(&hay, &units("bc"), 0), Some(1));
        assert_eq!(index_of(&hay, &units("bc"), 2), Some(4));
        assert_eq!(index_of(&hay, &units(""), 9), Some(6));
        assert_eq!(last_index_of(&hay, &units("ab"), 2), Some(0));
        assert_eq!(last_index_of(&hay, &units("ab"), -4), Some(0));
        assert_eq!(last_index_of(&hay, &units("ca"), 1), None);
        assert!(starts_with_at(&hay, &units("abc"), -3));
        assert_eq!(
            js_trim(&units("\u{feff} a \u{2028}")),
            units("a").as_slice()
        );
        assert_eq!(
            json_quote(&[0x61, 0xD800, 0x22, 0x1F]),
            "\"a\\ud800\\\"\\u001f\""
        );
    }
}
