//! Parses a pattern the engine already accepted into a tree whose atoms carry their exact character sets

use super::classes::{close_over, parse_legacy_class, parse_set_class, read_atom_escape, value_node};
use super::codeset::{CodeSet, point_set, range_set, subtract};
use super::cursor::{ParseCursor, is_digit, starts_with_at};
use super::tree::{
    Assertion, AssertionTest, Captures, MatchMode, Node, NodeRef, PatternFlags, alternation_of, char_node, empty_node,
};
use super::unicode::{line_terminators, universe_limit};
use crate::budget::{CapReached, Work};
use std::collections::HashMap;
use std::rc::Rc;

const NESTING_LIMIT: i64 = 512;

pub struct ParsedPattern {
    pub root: NodeRef,
    pub captures: Captures,
    pub flags: PatternFlags,
    pub quantifiers: u64,
}

struct ParsedAtomNode {
    node: NodeRef,
    quantifiable: bool,
}

fn hex_digits(units: &[u16]) -> Option<u32> {
    if units.is_empty() {
        return None;
    }

    units.iter().try_fold(0u32, |value, &unit| {
        Some(value.checked_mul(16)? + char::from_u32(unit as u32)?.to_digit(16)?)
    })
}

/// Decodes the `\u{...}` and `\uXXXX` escapes a group name may spell its characters with
fn decode_name(raw: &[u16]) -> Vec<u16> {
    let mut name = Vec::with_capacity(raw.len());
    let mut index = 0;

    while index < raw.len() {
        if starts_with_at(raw, index, "\\u{")
            && let Some(close) = raw[index + 3..].iter().position(|&unit| unit == b'}' as u16)
            && let Some(point) = hex_digits(&raw[index + 3..index + 3 + close])
            && let Some(char) = char::from_u32(point)
        {
            let mut buffer = [0u16; 2];

            name.extend_from_slice(char.encode_utf16(&mut buffer));
            index += 4 + close;
            continue;
        }

        if starts_with_at(raw, index, "\\u")
            && let Some(digits) = raw.get(index + 2..index + 6)
            && let Some(unit) = hex_digits(digits)
        {
            name.push(unit as u16);
            index += 6;
            continue;
        }

        name.push(raw[index]);
        index += 1;
    }

    name
}

fn skip_class(source: &[u16], open: usize, sets: bool) -> Work<usize> {
    let mut depth: i64 = 0;
    let mut index = open;

    while index < source.len() {
        let unit = source[index];

        if unit == b'\\' as u16 {
            index += 2;
            continue;
        }

        index += 1;

        if unit == b'[' as u16 && (sets || depth == 0) {
            depth += 1;

            if depth > NESTING_LIMIT {
                return Err(CapReached);
            }

            continue;
        }

        if unit == b']' as u16 {
            depth -= 1;

            if depth == 0 {
                return Ok(index);
            }
        }
    }

    Ok(index)
}

fn index_of_from(source: &[u16], unit: char, from: usize) -> usize {
    source
        .get(from..)
        .and_then(|rest| rest.iter().position(|&candidate| candidate == unit as u16))
        .map(|offset| from + offset)
        .unwrap_or(source.len())
}

fn prescan(source: &[u16], sets: bool) -> Work<(u32, HashMap<Vec<u16>, Vec<u32>>)> {
    let mut names: HashMap<Vec<u16>, Vec<u32>> = HashMap::new();
    let mut total = 0;
    let mut depth: i64 = 0;
    let mut index = 0;

    while index < source.len() {
        let unit = source[index];

        if unit == b'\\' as u16 {
            index += 2;
            continue;
        }

        if unit == b'[' as u16 {
            index = skip_class(source, index, sets)?;
            continue;
        }

        if unit == b'(' as u16 {
            depth += 1;
        }

        if unit == b')' as u16 {
            depth -= 1;
        }

        if depth > NESTING_LIMIT {
            return Err(CapReached);
        }

        if unit == b'(' as u16 && source.get(index + 1) != Some(&(b'?' as u16)) {
            total += 1;
        }

        if unit == b'(' as u16
            && starts_with_at(source, index, "(?<")
            && source.get(index + 3) != Some(&(b'=' as u16))
            && source.get(index + 3) != Some(&(b'!' as u16))
        {
            let close = index_of_from(source, '>', index + 3);
            let name = decode_name(&source[(index + 3).min(close)..close]);

            total += 1;
            names.entry(name).or_default().push(total);
        }

        index += 1;
    }

    Ok((total, names))
}

fn dot_set(mode: MatchMode, unicode: bool) -> CodeSet {
    let all = range_set(0, universe_limit(unicode));

    if mode.dot_all {
        all
    } else {
        subtract(&all, &line_terminators())
    }
}

fn read_digits(source: &[u16], from: usize) -> usize {
    source[from.min(source.len())..]
        .iter()
        .take_while(|&&unit| is_digit(Some(unit)))
        .count()
}

fn number_of(units: &[u16]) -> f64 {
    String::from_utf16_lossy(units).parse::<f64>().unwrap_or(f64::NAN)
}

fn read_braced_bounds(cursor: &mut ParseCursor) -> Option<(f64, f64)> {
    let source = &cursor.source;
    let open = cursor.position;
    let min_digits = read_digits(source, open + 1);

    if min_digits == 0 {
        return None;
    }

    let mut index = open + 1 + min_digits;
    let min = number_of(&source[open + 1..index]);
    let mut max = min;

    if source.get(index) == Some(&(b',' as u16)) {
        let max_digits = read_digits(source, index + 1);

        max = if max_digits == 0 {
            f64::INFINITY
        } else {
            number_of(&source[index + 1..index + 1 + max_digits])
        };
        index += 1 + max_digits;
    }

    if source.get(index) != Some(&(b'}' as u16)) {
        return None;
    }

    cursor.position = index + 1;
    Some((min, max))
}

fn read_bounds(cursor: &mut ParseCursor) -> Option<(f64, f64)> {
    let shorthand = match cursor.peek(0) {
        Some(0x2a) => Some((0.0, f64::INFINITY)),
        Some(0x2b) => Some((1.0, f64::INFINITY)),
        Some(0x3f) => Some((0.0, 1.0)),
        _ => None,
    };

    if shorthand.is_some() {
        cursor.position += 1;
        return shorthand;
    }

    if cursor.peek_is(0, '{') {
        return read_braced_bounds(cursor);
    }

    None
}

fn backreference(cursor: &ParseCursor, indices: &[u32]) -> NodeRef {
    let captures: Vec<u32> = indices
        .iter()
        .copied()
        .filter(|index| !cursor.open.contains(index))
        .collect();

    if captures.is_empty() {
        return empty_node();
    }

    Rc::new(Node::Backreference(captures))
}

fn read_decimal_escape(cursor: &mut ParseCursor) -> Option<NodeRef> {
    let start = cursor.position + 1;

    if !matches!(cursor.source.get(start), Some(0x31..=0x39)) {
        return None;
    }

    let length = read_digits(&cursor.source, start);
    let index = number_of(&cursor.source[start..start + length]);

    if !cursor.unicode && index > cursor.capture_total as f64 {
        return None;
    }

    cursor.position = start + length;
    Some(backreference(cursor, &[index as u32]))
}

fn read_named_reference(cursor: &mut ParseCursor) -> NodeRef {
    let close = cursor.index_of('>', cursor.position).unwrap_or(cursor.source.len());
    let name = decode_name(&cursor.source[(cursor.position + 3).min(close)..close]);

    cursor.position = close + 1;

    let indices = cursor.names.get(&name).cloned().unwrap_or_default();

    backreference(cursor, &indices)
}

fn parse_escape(cursor: &mut ParseCursor, mode: MatchMode) -> NodeRef {
    let unit = cursor.peek(1);

    if matches!(unit, Some(0x62 | 0x42)) {
        cursor.position += 2;
        return Rc::new(Node::Assertion(Assertion {
            test: if unit == Some(0x62) {
                AssertionTest::Word
            } else {
                AssertionTest::NotWord
            },
            multiline: mode.multiline,
            unicode_word: mode.ignore_case && cursor.unicode,
        }));
    }

    if unit == Some(b'k' as u16) && cursor.named_groups {
        return read_named_reference(cursor);
    }

    if let Some(reference) = read_decimal_escape(cursor) {
        return reference;
    }

    if !cursor.unicode && matches!(unit, Some(0x38 | 0x39)) {
        cursor.position += 2;
        return char_node(point_set(unit.unwrap_or(0x38) as u32));
    }

    let value = read_atom_escape(cursor, mode, false).value;
    let closed = super::classes::ClassValue {
        chars: close_over(&value.chars, mode, cursor.unicode),
        ..value
    };

    value_node(&closed, mode)
}

fn read_modifiers(cursor: &mut ParseCursor, mode: MatchMode) -> MatchMode {
    let close = cursor.index_of(':', cursor.position).unwrap_or(cursor.source.len());
    let flags = &cursor.source[(cursor.position + 2).min(close)..close];
    let mut parts = flags.split(|&unit| unit == b'-' as u16);
    let enable = parts.next().unwrap_or(&[]).to_vec();
    let disable = parts.next().unwrap_or(&[]).to_vec();

    let flag = |letter: char, current: bool| -> bool {
        enable.contains(&(letter as u16)) || (current && !disable.contains(&(letter as u16)))
    };

    let inner = MatchMode {
        ignore_case: flag('i', mode.ignore_case),
        multiline: flag('m', mode.multiline),
        dot_all: flag('s', mode.dot_all),
    };

    cursor.position = close + 1;
    inner
}

fn parse_group_body(cursor: &mut ParseCursor, mode: MatchMode, capture: Option<u32>) -> NodeRef {
    if let Some(capture) = capture {
        cursor.open.push(capture);
    }

    let body = parse_disjunction(cursor, mode);

    cursor.position += 1;

    let Some(capture) = capture else {
        return body;
    };

    cursor.open.pop();
    cursor.captures.insert(capture, Rc::clone(&body));
    body
}

fn parse_paren(cursor: &mut ParseCursor, mode: MatchMode) -> ParsedAtomNode {
    if cursor.starts_with("(?") {
        let behind = cursor.peek_is(2, '<');
        let sign = cursor.peek(if behind { 3 } else { 2 });

        if matches!(sign, Some(0x3d | 0x21)) {
            cursor.position += if behind { 4 } else { 3 };

            let body = parse_group_body(cursor, mode, None);

            return ParsedAtomNode {
                node: Rc::new(Node::Look {
                    behind,
                    negative: sign == Some(0x21),
                    body,
                }),
                quantifiable: !behind && !cursor.unicode,
            };
        }
    }

    if cursor.starts_with("(?:") {
        cursor.position += 3;
        return ParsedAtomNode {
            node: parse_group_body(cursor, mode, None),
            quantifiable: true,
        };
    }

    if cursor.starts_with("(?<") {
        cursor.position = cursor.index_of('>', cursor.position).map_or(0, |close| close + 1);
        cursor.next_capture += 1;

        let capture = cursor.next_capture;

        return ParsedAtomNode {
            node: parse_group_body(cursor, mode, Some(capture)),
            quantifiable: true,
        };
    }

    if cursor.starts_with("(?") {
        let inner = read_modifiers(cursor, mode);

        return ParsedAtomNode {
            node: parse_group_body(cursor, inner, None),
            quantifiable: true,
        };
    }

    cursor.position += 1;
    cursor.next_capture += 1;

    let capture = cursor.next_capture;

    ParsedAtomNode {
        node: parse_group_body(cursor, mode, Some(capture)),
        quantifiable: true,
    }
}

fn parse_atom(cursor: &mut ParseCursor, mode: MatchMode) -> ParsedAtomNode {
    let unit = cursor.peek(0);

    if matches!(unit, Some(0x5e | 0x24)) {
        cursor.position += 1;
        return ParsedAtomNode {
            node: Rc::new(Node::Assertion(Assertion {
                test: if unit == Some(0x5e) {
                    AssertionTest::Begin
                } else {
                    AssertionTest::End
                },
                multiline: mode.multiline,
                unicode_word: false,
            })),
            quantifiable: false,
        };
    }

    if unit == Some(b'(' as u16) {
        return parse_paren(cursor, mode);
    }

    if unit == Some(b'.' as u16) {
        cursor.position += 1;
        return ParsedAtomNode {
            node: char_node(dot_set(mode, cursor.unicode)),
            quantifiable: true,
        };
    }

    if unit == Some(b'[' as u16) {
        let node = if cursor.sets {
            let value = parse_set_class(cursor, mode);

            value_node(&value, mode)
        } else {
            char_node(parse_legacy_class(cursor, mode))
        };

        return ParsedAtomNode {
            node,
            quantifiable: true,
        };
    }

    if unit == Some(b'\\' as u16) {
        let node = parse_escape(cursor, mode);
        let quantifiable = !matches!(*node, Node::Assertion(_));

        return ParsedAtomNode { node, quantifiable };
    }

    let point = cursor.read_point();

    ParsedAtomNode {
        node: char_node(close_over(&point_set(point), mode, cursor.unicode)),
        quantifiable: true,
    }
}

fn parse_term(cursor: &mut ParseCursor, mode: MatchMode) -> NodeRef {
    let ParsedAtomNode { node, quantifiable } = parse_atom(cursor, mode);

    if !quantifiable {
        return node;
    }

    let Some((min, max)) = read_bounds(cursor) else {
        return node;
    };
    let lazy = cursor.peek_is(0, '?');

    if lazy {
        cursor.position += 1;
    }

    cursor.quantifiers += 1;
    Rc::new(Node::Repeat {
        body: node,
        min,
        max,
        lazy,
    })
}

fn parse_alternative(cursor: &mut ParseCursor, mode: MatchMode) -> NodeRef {
    let mut items = Vec::new();

    while !cursor.at_end() && !cursor.peek_is(0, '|') && !cursor.peek_is(0, ')') {
        items.push(parse_term(cursor, mode));
    }

    match items.len() {
        0 => empty_node(),
        1 => items.pop().expect("one item"),
        _ => Rc::new(Node::Sequence(items)),
    }
}

fn parse_disjunction(cursor: &mut ParseCursor, mode: MatchMode) -> NodeRef {
    let mut branches = vec![parse_alternative(cursor, mode)];

    while cursor.peek_is(0, '|') {
        cursor.position += 1;
        branches.push(parse_alternative(cursor, mode));
    }

    alternation_of(branches)
}

pub fn read_flags(flags: &str) -> PatternFlags {
    PatternFlags {
        ignore_case: flags.contains('i'),
        multiline: flags.contains('m'),
        dot_all: flags.contains('s'),
        unicode: flags.contains('u') || flags.contains('v'),
        sets: flags.contains('v'),
        sticky: flags.contains('y'),
    }
}

/// Parses a pattern the engine already accepted into a tree whose atoms carry their exact character sets
pub fn parse_pattern(source: &str, flags: &str) -> Work<ParsedPattern> {
    let pattern_flags = read_flags(flags);
    let units: Vec<u16> = source.encode_utf16().collect();
    let (total, names) = prescan(&units, pattern_flags.sets)?;
    let mut cursor = ParseCursor {
        source: units,
        position: 0,
        unicode: pattern_flags.unicode,
        sets: pattern_flags.sets,
        named_groups: pattern_flags.unicode || !names.is_empty(),
        capture_total: total,
        next_capture: 0,
        names,
        open: Vec::new(),
        captures: Captures::new(),
        quantifiers: 0,
    };
    let root = parse_disjunction(
        &mut cursor,
        MatchMode {
            ignore_case: pattern_flags.ignore_case,
            multiline: pattern_flags.multiline,
            dot_all: pattern_flags.dot_all,
        },
    );

    Ok(ParsedPattern {
        root,
        captures: cursor.captures,
        flags: pattern_flags,
        quantifiers: cursor.quantifiers,
    })
}
