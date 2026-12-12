//! A reading position over a pattern, which JavaScript spells in UTF-16 code units

use super::tree::Captures;
use std::collections::HashMap;

pub struct ParseCursor {
    pub source: Vec<u16>,
    pub position: usize,
    pub unicode: bool,
    pub sets: bool,
    pub named_groups: bool,
    pub capture_total: u32,
    pub next_capture: u32,
    pub names: HashMap<Vec<u16>, Vec<u32>>,
    pub open: Vec<u32>,
    pub captures: Captures,
    pub quantifiers: u64,
}

pub fn is_digit(unit: Option<u16>) -> bool {
    matches!(unit, Some(0x30..=0x39))
}

fn is_octal(unit: Option<u16>) -> bool {
    matches!(unit, Some(0x30..=0x37))
}

pub fn is_ascii_letter(unit: Option<u16>) -> bool {
    matches!(unit, Some(0x41..=0x5a | 0x61..=0x7a))
}

fn hex_value(unit: u16) -> Option<u32> {
    char::from_u32(unit as u32)?.to_digit(16)
}

impl ParseCursor {
    pub fn peek(&self, offset: usize) -> Option<u16> {
        self.source.get(self.position + offset).copied()
    }

    pub fn peek_is(&self, offset: usize, char: char) -> bool {
        self.peek(offset) == Some(char as u16)
    }

    pub fn at_end(&self) -> bool {
        self.position >= self.source.len()
    }

    pub fn starts_with(&self, text: &str) -> bool {
        starts_with_at(&self.source, self.position, text)
    }

    /// The first position at or after `from` holding the unit, as JavaScript's `indexOf`
    pub fn index_of(&self, unit: char, from: usize) -> Option<usize> {
        self.source
            .get(from..)?
            .iter()
            .position(|&candidate| candidate == unit as u16)
            .map(|offset| from + offset)
    }

    pub fn read_point(&mut self) -> u32 {
        let point = if self.unicode {
            code_point_at(&self.source, self.position).unwrap_or(0)
        } else {
            self.source.get(self.position).copied().unwrap_or(0) as u32
        };

        self.position += if point > 0xffff { 2 } else { 1 };
        point
    }

    fn read_hex(&mut self, length: usize) -> Option<u32> {
        let digits = self.source.get(self.position..self.position + length)?;
        let mut value = 0;

        for &digit in digits {
            value = value * 16 + hex_value(digit)?;
        }

        self.position += length;
        Some(value)
    }

    fn read_unicode_escape(&mut self) -> Option<u32> {
        if self.unicode && self.peek_is(0, '{') {
            let close = self.index_of('}', self.position).unwrap_or(self.source.len());
            let value = self.source[(self.position + 1).min(close)..close]
                .iter()
                .try_fold(0u32, |value, &digit| Some(value.wrapping_mul(16) + hex_value(digit)?))
                .unwrap_or(0);

            self.position = close + 1;
            return Some(value);
        }

        let lead = self.read_hex(4);

        let Some(lead) = lead else {
            return None;
        };

        if !self.unicode || !(0xd800..=0xdbff).contains(&lead) || !self.starts_with("\\u") {
            return Some(lead);
        }

        let save = self.position;

        self.position += 2;

        if let Some(trail) = self.read_hex(4)
            && (0xdc00..=0xdfff).contains(&trail)
        {
            return Some(0x10000 + (lead - 0xd800) * 0x400 + (trail - 0xdc00));
        }

        self.position = save;
        Some(lead)
    }

    fn read_octal(&mut self) -> u32 {
        let first = self.peek(0).unwrap_or(0x30);
        let limit = if first <= 0x33 { 3 } else { 2 };
        let mut value = 0;
        let mut count = 0;

        while count < limit && is_octal(self.peek(0)) {
            value = value * 8 + (self.peek(0).unwrap_or(0x30) - 0x30) as u32;
            self.position += 1;
            count += 1;
        }

        value
    }

    pub fn read_character_escape(&mut self) -> u32 {
        let unit = self.peek(0);
        let control = match unit {
            Some(0x66) => Some(0x0c),
            Some(0x6e) => Some(0x0a),
            Some(0x72) => Some(0x0d),
            Some(0x74) => Some(0x09),
            Some(0x76) => Some(0x0b),
            _ => None,
        };

        if let Some(control) = control {
            self.position += 1;
            return control;
        }

        if unit == Some(b'c' as u16) && is_ascii_letter(self.peek(1)) {
            self.position += 2;
            return self.source[self.position - 1] as u32 % 32;
        }

        if unit == Some(b'0' as u16) && !is_digit(self.peek(1)) {
            self.position += 1;
            return 0;
        }

        if !self.unicode && is_octal(unit) {
            return self.read_octal();
        }

        if unit == Some(b'x' as u16) {
            self.position += 1;
            return self.read_hex(2).unwrap_or(0x78);
        }

        if unit == Some(b'u' as u16) {
            self.position += 1;
            return self.read_unicode_escape().unwrap_or(0x75);
        }

        self.read_point()
    }
}

pub fn starts_with_at(source: &[u16], position: usize, text: &str) -> bool {
    let mut index = position;

    for unit in text.encode_utf16() {
        if source.get(index) != Some(&unit) {
            return false;
        }

        index += 1;
    }

    true
}

/// The code point at a position, joining a surrogate pair as JavaScript's `codePointAt` does
pub fn code_point_at(source: &[u16], position: usize) -> Option<u32> {
    let lead = *source.get(position)? as u32;

    if (0xd800..=0xdbff).contains(&lead)
        && let Some(&trail) = source.get(position + 1)
        && (0xdc00..=0xdfff).contains(&(trail as u32))
    {
        return Some(0x10000 + (lead - 0xd800) * 0x400 + (trail as u32 - 0xdc00));
    }

    Some(lead)
}
