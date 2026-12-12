//! The character data the engine matches with: line terminators, `\s`, `\w`, case folding, and Unicode properties

use super::unicode_data::{CASE_CLASSES, PROPERTY_NAMES, PROPERTY_SETS};
use super::codeset::{
    CodeSet, LEGACY_LIMIT, UNICODE_LIMIT, empty_set, expand_points, from_points, from_ranges, points_within,
    subtract, union,
};
use regex_syntax::hir::{Class, ClassUnicode, ClassUnicodeRange, HirKind};

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

const SURROGATES: (u32, u32) = (0xd800, 0xe000);

const SPACE_RANGES: &[(u32, u32)] = &[
    (0x09, 0x0e),
    (0x20, 0x21),
    (0xa0, 0xa1),
    (0x1680, 0x1681),
    (0x2000, 0x200b),
    (0x2028, 0x202a),
    (0x202f, 0x2030),
    (0x205f, 0x2060),
    (0x3000, 0x3001),
    (0xfeff, 0xff00),
];

const BASIC_WORD_RANGES: &[(u32, u32)] = &[(0x30, 0x3a), (0x41, 0x5b), (0x5f, 0x60), (0x61, 0x7b)];

const STRING_PROPERTIES_WITH_SINGLES: &[&str] = &["Basic_Emoji", "RGI_Emoji"];

const STRING_PROPERTIES_WITHOUT_SINGLES: &[&str] = &[
    "Emoji_Keycap_Sequence",
    "RGI_Emoji_Modifier_Sequence",
    "RGI_Emoji_Flag_Sequence",
    "RGI_Emoji_Tag_Sequence",
    "RGI_Emoji_ZWJ_Sequence",
];

/// Groups of characters the engine treats as the same letter when matching without case
struct CaseTable {
    points: Vec<u32>,
    class_of: HashMap<u32, usize>,
    classes: Vec<Vec<u32>>,
}

thread_local! {
    static LINE_TERMINATORS: CodeSet = from_ranges(&[(0x0a, 0x0b), (0x0d, 0x0e), (0x2028, 0x202a)]);
    static DIGITS: CodeSet = from_ranges(&[(0x30, 0x3a)]);
    static BASIC_WORD: CodeSet = from_ranges(BASIC_WORD_RANGES);
    static SPACE: CodeSet = from_ranges(SPACE_RANGES);
    static NATIVE: RefCell<HashMap<String, CodeSet>> = RefCell::new(HashMap::new());
}

pub fn line_terminators() -> CodeSet {
    LINE_TERMINATORS.with(Rc::clone)
}

pub fn digits() -> CodeSet {
    DIGITS.with(Rc::clone)
}

pub fn basic_word() -> CodeSet {
    BASIC_WORD.with(Rc::clone)
}

pub fn space_set() -> CodeSet {
    SPACE.with(Rc::clone)
}

fn table_from_groups(groups: Vec<Vec<u32>>) -> CaseTable {
    let mut class_of = HashMap::new();
    let mut classes = Vec::new();

    for mut members in groups {
        if members.len() < 2 {
            continue;
        }

        members.sort_unstable();

        for &member in &members {
            class_of.insert(member, classes.len());
        }

        classes.push(members);
    }

    let mut points: Vec<u32> = class_of.keys().copied().collect();

    points.sort_unstable();

    CaseTable {
        points,
        class_of,
        classes,
    }
}

fn legacy_canonical(unit: u32) -> u32 {
    let Some(char) = char::from_u32(unit) else {
        return unit;
    };
    let mut upper = char.to_uppercase();
    let (Some(first), None) = (upper.next(), upper.next()) else {
        return unit;
    };
    let canonical = first as u32;

    if canonical > 0xffff || (unit >= 128 && canonical < 128) {
        return unit;
    }

    canonical
}

fn legacy_table() -> CaseTable {
    let mut groups: HashMap<u32, Vec<u32>> = HashMap::new();

    for unit in 0..LEGACY_LIMIT {
        groups.entry(legacy_canonical(unit)).or_default().push(unit);
    }

    table_from_groups(groups.into_values().collect())
}

fn unicode_table() -> CaseTable {
    table_from_groups(CASE_CLASSES.iter().map(|members| members.to_vec()).collect())
}

fn case_table(unicode: bool) -> &'static CaseTable {
    static LEGACY: OnceLock<CaseTable> = OnceLock::new();
    static UNICODE: OnceLock<CaseTable> = OnceLock::new();

    if unicode {
        UNICODE.get_or_init(unicode_table)
    } else {
        LEGACY.get_or_init(legacy_table)
    }
}

/// Widens a set to every character the engine treats as the same letter when matching without case
pub fn case_closure(set: &CodeSet, unicode: bool) -> CodeSet {
    let table = case_table(unicode);
    let extra: Vec<u32> = points_within(set, &table.points)
        .into_iter()
        .flat_map(|point| table.class_of.get(&point).map(|&class| table.classes[class].as_slice()).unwrap_or(&[]))
        .copied()
        .collect();

    if extra.is_empty() {
        return Rc::clone(set);
    }

    union(set, &from_points(&extra))
}

/// Folds a character to the one member the engine compares when matching without case
pub fn case_representative(point: u32, unicode: bool) -> u32 {
    let table = case_table(unicode);

    table
        .class_of
        .get(&point)
        .map(|&class| table.classes[class][0])
        .unwrap_or(point)
}

pub fn word_set(ignore_case: bool, unicode: bool) -> CodeSet {
    if ignore_case && unicode {
        return cached("\\w/iu", || case_closure(&basic_word(), true));
    }

    basic_word()
}

fn cached(key: &str, build: impl FnOnce() -> CodeSet) -> CodeSet {
    if let Some(set) = NATIVE.with(|cache| cache.borrow().get(key).cloned()) {
        return set;
    }

    let set = build();

    NATIVE.with(|cache| cache.borrow_mut().insert(key.to_string(), Rc::clone(&set)));

    set
}

fn property_class(expression: &str) -> Option<ClassUnicode> {
    let hir = regex_syntax::ParserBuilder::new()
        .build()
        .parse(&format!("\\p{{{expression}}}"))
        .ok()?;

    match hir.kind() {
        HirKind::Class(Class::Unicode(class)) => Some(class.clone()),
        HirKind::Literal(literal) => {
            let char = std::str::from_utf8(&literal.0).ok()?.chars().next()?;

            Some(ClassUnicode::new([ClassUnicodeRange::new(char, char)]))
        }
        _ => None,
    }
}

/// Whether the engine counts the lone surrogates, which no Rust `char` can hold, as members of a property
fn holds_surrogates(expression: &str) -> bool {
    match expression.split_once('=') {
        None => matches!(expression, "Cs" | "Surrogate" | "C" | "Other" | "Any" | "Assigned"),
        Some(("gc" | "General_Category", value)) => matches!(value, "Cs" | "Surrogate" | "C" | "Other"),
        Some(("sc" | "Script" | "scx" | "Script_Extensions", value)) => matches!(value, "Zzzz" | "Unknown"),
        Some(_) => false,
    }
}

fn ranges_of(class: &ClassUnicode) -> Vec<(u32, u32)> {
    class
        .iter()
        .map(|range| (range.start() as u32, range.end() as u32 + 1))
        .collect()
}

/// The pinned table first, and the crate's own Unicode data only for an expression the table does not list
pub fn property_set(expression: &str) -> CodeSet {
    if let Ok(index) = PROPERTY_NAMES.binary_search_by(|(name, _)| (*name).cmp(expression)) {
        return Rc::from(PROPERTY_SETS[PROPERTY_NAMES[index].1 as usize]);
    }

    cached(&format!("\\p{{{expression}}}"), || {
        let mut ranges = property_class(expression).map(|class| ranges_of(&class)).unwrap_or_default();

        if holds_surrogates(expression) {
            ranges.push(SURROGATES);
        }

        from_ranges(&ranges)
    })
}

fn emoji_run() -> CodeSet {
    cached("emoji", || {
        ["Emoji", "Emoji_Component", "Extended_Pictographic"]
            .iter()
            .fold(empty_set(), |set, name| union(&set, &property_set(name)))
    })
}

/// The single characters a property of strings matches, or None for any other property
pub fn string_property_singles(expression: &str) -> Option<CodeSet> {
    if STRING_PROPERTIES_WITHOUT_SINGLES.contains(&expression) {
        return Some(empty_set());
    }

    if !STRING_PROPERTIES_WITH_SINGLES.contains(&expression) {
        return None;
    }

    Some(cached("basic emoji", || {
        let presented = subtract(&property_set("Emoji_Presentation"), &property_set("Regional_Indicator"));

        from_points(&points_within(&presented, &expand_points(&emoji_run())))
    }))
}

pub fn emoji_components() -> CodeSet {
    cached("emoji components", || {
        union(
            &emoji_run(),
            &from_ranges(&[(0x200d, 0x200e), (0xfe0f, 0xfe10), (0x20e3, 0x20e4), (0xe0020, 0xe0080)]),
        )
    })
}

pub fn universe_limit(unicode: bool) -> u32 {
    if unicode { UNICODE_LIMIT } else { LEGACY_LIMIT }
}
