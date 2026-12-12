//! Character classes, escapes, and the set notation of the `v` flag

use super::codeset::{
    CodeSet, complement, empty_set, from_points, intersect, is_empty_set, point_set, range_set, subtract, union,
};
use super::cursor::{ParseCursor, is_ascii_letter};
use super::tree::{MatchMode, Node, NodeRef, alternation_of, char_node, empty_node};
use super::unicode::{
    case_closure, case_representative, digits, emoji_components, property_set, space_set, string_property_singles,
    universe_limit, word_set,
};
use indexmap::IndexMap;
use std::rc::Rc;

const MAX_EMOJI_LENGTH: f64 = 16.0;

#[derive(Clone)]
pub struct ClassValue {
    pub chars: CodeSet,
    pub strings: Vec<Rc<[u32]>>,
    pub approximate: bool,
}

pub struct ParsedAtom {
    pub value: ClassValue,
    pub point: Option<u32>,
}

pub fn close_over(set: &CodeSet, mode: MatchMode, unicode: bool) -> CodeSet {
    if mode.ignore_case {
        case_closure(set, unicode)
    } else {
        Rc::clone(set)
    }
}

fn close_over_in_sets(set: &CodeSet, mode: MatchMode, cursor: &ParseCursor) -> CodeSet {
    if cursor.sets {
        close_over(set, mode, true)
    } else {
        Rc::clone(set)
    }
}

fn escape_base(lower: u16, mode: MatchMode, cursor: &ParseCursor) -> CodeSet {
    match lower {
        0x64 => digits(),
        0x73 => space_set(),
        _ => word_set(mode.ignore_case, cursor.unicode),
    }
}

fn escape_class_set(letter: u16, mode: MatchMode, cursor: &ParseCursor) -> CodeSet {
    let lower = letter | 0x20;
    let folded = close_over_in_sets(&escape_base(lower, mode, cursor), mode, cursor);

    if letter == lower {
        folded
    } else {
        complement(&folded, universe_limit(cursor.unicode))
    }
}

fn read_property_expression(cursor: &mut ParseCursor) -> String {
    let close = cursor.index_of('}', cursor.position).unwrap_or(cursor.source.len());
    let expression = String::from_utf16_lossy(&cursor.source[(cursor.position + 1).min(close)..close]);

    cursor.position = close + 1;
    expression
}

fn property_value(negated: bool, expression: &str, mode: MatchMode, cursor: &ParseCursor) -> ClassValue {
    if let Some(singles) = string_property_singles(expression) {
        return ClassValue {
            chars: singles,
            strings: Vec::new(),
            approximate: true,
        };
    }

    let folded = close_over_in_sets(&property_set(expression), mode, cursor);

    ClassValue {
        chars: if negated {
            complement(&folded, universe_limit(true))
        } else {
            folded
        },
        strings: Vec::new(),
        approximate: false,
    }
}

fn char_value(chars: CodeSet) -> ClassValue {
    ClassValue {
        chars,
        strings: Vec::new(),
        approximate: false,
    }
}

fn single(point: u32) -> ParsedAtom {
    ParsedAtom {
        value: char_value(point_set(point)),
        point: Some(point),
    }
}

pub fn read_atom_escape(cursor: &mut ParseCursor, mode: MatchMode, in_class: bool) -> ParsedAtom {
    let unit = cursor.peek(1);

    if unit == Some(b'c' as u16) && !is_ascii_letter(cursor.peek(2)) {
        let controlled = in_class
            && !cursor.unicode
            && matches!(cursor.peek(2), Some(0x30..=0x39 | 0x5f));
        let point = if controlled {
            cursor.source[cursor.position + 2] as u32 % 32
        } else {
            0x5c
        };

        cursor.position += if controlled { 3 } else { 1 };
        return single(point);
    }

    if let Some(letter @ (0x64 | 0x44 | 0x73 | 0x53 | 0x77 | 0x57)) = unit {
        cursor.position += 2;
        return ParsedAtom {
            value: char_value(escape_class_set(letter, mode, cursor)),
            point: None,
        };
    }

    if matches!(unit, Some(0x70 | 0x50)) && cursor.unicode {
        cursor.position += 2;

        let expression = read_property_expression(cursor);

        return ParsedAtom {
            value: property_value(unit == Some(0x50), &expression, mode, cursor),
            point: None,
        };
    }

    if in_class && unit == Some(b'b' as u16) {
        cursor.position += 2;
        return single(0x08);
    }

    if in_class && unit == Some(b'-' as u16) {
        cursor.position += 2;
        return single(0x2d);
    }

    cursor.position += 1;

    let point = cursor.read_character_escape();

    single(point)
}

fn read_class_atom(cursor: &mut ParseCursor, mode: MatchMode) -> ParsedAtom {
    if cursor.peek_is(0, '\\') {
        return read_atom_escape(cursor, mode, true);
    }

    let point = cursor.read_point();

    single(point)
}

pub fn parse_legacy_class(cursor: &mut ParseCursor, mode: MatchMode) -> CodeSet {
    cursor.position += 1;

    let negated = cursor.peek_is(0, '^');
    let mut set = empty_set();

    if negated {
        cursor.position += 1;
    }

    while !cursor.at_end() && !cursor.peek_is(0, ']') {
        let left = read_class_atom(cursor, mode);
        let ranged = cursor.peek_is(0, '-') && !cursor.peek_is(1, ']') && cursor.peek(1).is_some();

        if !ranged {
            set = union(&set, &left.value.chars);
            continue;
        }

        cursor.position += 1;

        let right = read_class_atom(cursor, mode);

        set = match (left.point, right.point) {
            (Some(start), Some(end)) => union(&set, &range_set(start, end + 1)),
            _ => union(
                &union(&set, &left.value.chars),
                &union(&point_set(0x2d), &right.value.chars),
            ),
        };
    }

    cursor.position += 1;

    let closed = close_over(&set, mode, cursor.unicode);

    if negated {
        complement(&closed, universe_limit(cursor.unicode))
    } else {
        closed
    }
}

fn fold_string(points: &[u32], mode: MatchMode) -> Rc<[u32]> {
    if mode.ignore_case {
        points.iter().map(|&point| case_representative(point, true)).collect()
    } else {
        Rc::from(points)
    }
}

fn unique_strings(strings: impl IntoIterator<Item = Rc<[u32]>>) -> Vec<Rc<[u32]>> {
    let mut seen: IndexMap<Rc<[u32]>, Rc<[u32]>> = IndexMap::new();

    for string in strings {
        seen.insert(Rc::clone(&string), string);
    }

    seen.into_values().collect()
}

fn union_values(left: &ClassValue, right: &ClassValue) -> ClassValue {
    ClassValue {
        chars: union(&left.chars, &right.chars),
        strings: unique_strings(left.strings.iter().chain(&right.strings).cloned()),
        approximate: left.approximate || right.approximate,
    }
}

fn intersect_values(left: &ClassValue, right: &ClassValue) -> ClassValue {
    let kept = left
        .strings
        .iter()
        .filter(|string| right.approximate || right.strings.contains(string))
        .cloned();
    let added = if left.approximate { right.strings.clone() } else { Vec::new() };

    ClassValue {
        chars: intersect(&left.chars, &right.chars),
        strings: unique_strings(kept.chain(added)),
        approximate: left.approximate && right.approximate,
    }
}

fn subtract_values(left: &ClassValue, right: &ClassValue) -> ClassValue {
    ClassValue {
        chars: subtract(&left.chars, &right.chars),
        strings: left
            .strings
            .iter()
            .filter(|string| !right.strings.contains(string))
            .cloned()
            .collect(),
        approximate: left.approximate,
    }
}

fn read_set_character(cursor: &mut ParseCursor) -> u32 {
    if !cursor.peek_is(0, '\\') {
        return cursor.read_point();
    }

    if cursor.peek_is(1, 'b') {
        cursor.position += 2;
        return 0x08;
    }

    cursor.position += 1;
    cursor.read_character_escape()
}

fn read_string_disjunction(cursor: &mut ParseCursor, mode: MatchMode) -> ClassValue {
    let mut strings: Vec<Vec<u32>> = Vec::new();
    let mut current = Vec::new();

    cursor.position += 3;

    while !cursor.at_end() && !cursor.peek_is(0, '}') {
        if cursor.peek_is(0, '|') {
            strings.push(std::mem::take(&mut current));
            cursor.position += 1;
            continue;
        }

        current.push(read_set_character(cursor));
    }

    strings.push(current);
    cursor.position += 1;

    let singles: Vec<u32> = strings
        .iter()
        .filter(|string| string.len() == 1)
        .map(|string| string[0])
        .collect();
    let chars = close_over(&from_points(&singles), mode, true);

    ClassValue {
        chars,
        strings: unique_strings(
            strings
                .iter()
                .filter(|string| string.len() != 1)
                .map(|string| fold_string(string, mode)),
        ),
        approximate: false,
    }
}

fn parse_set_operand(cursor: &mut ParseCursor, mode: MatchMode) -> ClassValue {
    if cursor.peek_is(0, '[') {
        return parse_set_class(cursor, mode);
    }

    if cursor.starts_with("\\q{") {
        return read_string_disjunction(cursor, mode);
    }

    if cursor.peek_is(0, '\\') && matches!(cursor.peek(1), Some(0x64 | 0x44 | 0x73 | 0x53 | 0x77 | 0x57 | 0x70 | 0x50)) {
        return read_atom_escape(cursor, mode, true).value;
    }

    let start = read_set_character(cursor);

    if !cursor.peek_is(0, '-') || cursor.peek_is(1, '-') {
        return char_value(close_over(&point_set(start), mode, true));
    }

    cursor.position += 1;

    let end = read_set_character(cursor);

    char_value(close_over(&range_set(start, end + 1), mode, true))
}

fn combine_operands(
    cursor: &mut ParseCursor,
    mode: MatchMode,
    first: ClassValue,
    operator: &str,
    combine: fn(&ClassValue, &ClassValue) -> ClassValue,
) -> ClassValue {
    let mut value = first;

    while cursor.starts_with(operator) {
        cursor.position += operator.len();

        let operand = parse_set_operand(cursor, mode);

        value = combine(&value, &operand);
    }

    value
}

fn union_operands(cursor: &mut ParseCursor, mode: MatchMode, first: ClassValue) -> ClassValue {
    let mut value = first;

    while !cursor.at_end() && !cursor.peek_is(0, ']') {
        let operand = parse_set_operand(cursor, mode);

        value = union_values(&value, &operand);
    }

    value
}

fn parse_set_body(cursor: &mut ParseCursor, mode: MatchMode) -> ClassValue {
    if cursor.peek_is(0, ']') {
        return char_value(empty_set());
    }

    let first = parse_set_operand(cursor, mode);

    if cursor.starts_with("&&") {
        return combine_operands(cursor, mode, first, "&&", intersect_values);
    }

    if cursor.starts_with("--") {
        return combine_operands(cursor, mode, first, "--", subtract_values);
    }

    union_operands(cursor, mode, first)
}

pub fn parse_set_class(cursor: &mut ParseCursor, mode: MatchMode) -> ClassValue {
    cursor.position += 1;

    let negated = cursor.peek_is(0, '^');

    if negated {
        cursor.position += 1;
    }

    let value = parse_set_body(cursor, mode);

    cursor.position += 1;

    if negated {
        char_value(complement(&value.chars, universe_limit(true)))
    } else {
        value
    }
}

fn string_node(points: &[u32], mode: MatchMode) -> NodeRef {
    Rc::new(Node::Sequence(
        points
            .iter()
            .map(|&point| char_node(close_over(&point_set(point), mode, true)))
            .collect(),
    ))
}

pub fn value_node(value: &ClassValue, mode: MatchMode) -> NodeRef {
    if value.strings.is_empty() && !value.approximate {
        return char_node(Rc::clone(&value.chars));
    }

    let mut longest: Vec<&Rc<[u32]>> = value.strings.iter().filter(|string| string.len() > 1).collect();

    longest.sort_by(|left, right| right.len().cmp(&left.len()));

    let mut branches = Vec::new();

    if value.approximate {
        branches.push(Rc::new(Node::Uncertain(Rc::new(Node::Repeat {
            body: char_node(emoji_components()),
            min: 2.0,
            max: MAX_EMOJI_LENGTH,
            lazy: false,
        }))));
    }

    branches.extend(longest.into_iter().map(|string| string_node(string, mode)));

    if !is_empty_set(&value.chars) {
        branches.push(char_node(Rc::clone(&value.chars)));
    }

    if value.strings.iter().any(|string| string.is_empty()) {
        branches.push(empty_node());
    }

    alternation_of(branches)
}
