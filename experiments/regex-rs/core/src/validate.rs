//! The engine's own verdict on whether a pattern compiles, as Node.js 22 (V8 12.4) gives it

use crate::syntax::cursor::starts_with_at;
use std::collections::HashSet;

const KNOWN_FLAGS: &str = "dgimsuvy";

/// regress refuses nesting past a fixed depth that V8 accepts, and the parser caps nesting on its own
const NESTING_REFUSAL: &str = "Regular expression is too deeply nested";

fn valid_flags(flags: &str) -> bool {
    let mut seen = HashSet::new();

    flags.chars().all(|flag| KNOWN_FLAGS.contains(flag) && seen.insert(flag))
        && !(flags.contains('u') && flags.contains('v'))
}

fn class_end(source: &[u16], open: usize, sets: bool) -> usize {
    let mut depth = 0;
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
            continue;
        }

        if unit == b']' as u16 {
            depth -= 1;

            if depth == 0 {
                return index;
            }
        }
    }

    index
}

/// Rejects what V8 12.4 does not accept yet and a newer ECMAScript does: pattern modifiers such as `(?i:...)`, and a group name used twice
fn uses_later_syntax(source: &str, sets: bool) -> bool {
    let units: Vec<u16> = source.encode_utf16().collect();
    let mut names = HashSet::new();
    let mut index = 0;

    while index < units.len() {
        let unit = units[index];

        if unit == b'\\' as u16 {
            index += 2;
            continue;
        }

        if unit == b'[' as u16 {
            index = class_end(&units, index, sets);
            continue;
        }

        if starts_with_at(&units, index, "(?") {
            let next = units.get(index + 2).copied().unwrap_or(0);

            if matches!(next, 0x69 | 0x6d | 0x73 | 0x2d) {
                return true;
            }

            if next == b'<' as u16 && !matches!(units.get(index + 3), Some(0x3d | 0x21)) {
                let close = units[index + 3..]
                    .iter()
                    .position(|&candidate| candidate == b'>' as u16)
                    .map_or(units.len(), |offset| index + 3 + offset);

                if !names.insert(units[index + 3..close].to_vec()) {
                    return true;
                }
            }
        }

        index += 1;
    }

    false
}

/// Whether the engine compiles the pattern with the flags
pub fn is_valid(source: &str, flags: &str) -> bool {
    if !valid_flags(flags) || uses_later_syntax(source, flags.contains('v')) {
        return false;
    }

    let engine_flags: String = flags.chars().filter(|flag| "imsuv".contains(*flag)).collect();

    match regress::Regex::with_flags(source, engine_flags.as_str()) {
        Ok(_) => true,
        Err(error) => error.text == NESTING_REFUSAL,
    }
}
