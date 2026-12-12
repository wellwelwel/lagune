//! `JSON.parse` for the project's configs: the same grammar, strings as UTF-16 (a `\ud800`
//! escape stays an unpaired surrogate), objects keeping JavaScript's own-property order, and no
//! nesting limit, since V8 parses iteratively.

use std::collections::HashMap;

use crate::wide::u;

#[derive(Debug, Clone)]
pub enum Json {
    Null,
    Bool(bool),
    Number,
    Str(Vec<u16>),
    Array(Vec<Json>),
    Object(JsObject),
}

/// Drops nested values from a stack, so a deeply nested document never overflows the call stack.
impl Drop for Json {
    fn drop(&mut self) {
        let mut stack: Vec<Json> = Vec::new();

        loop {
            match self {
                Json::Array(items) => stack.append(items),
                Json::Object(object) => {
                    stack.extend(object.entries.drain(..).map(|(_, value)| value));
                    object.slots.clear();
                }
                _ => {}
            }

            match stack.pop() {
                Some(mut next) => std::mem::swap(self, &mut next),
                None => return,
            }
        }
    }
}

/// An object's own properties in insertion order, a repeated key keeping its first place.
#[derive(Debug, Clone, Default)]
pub struct JsObject {
    entries: Vec<(Vec<u16>, Json)>,
    slots: HashMap<Vec<u16>, usize>,
}

impl JsObject {
    fn insert(&mut self, key: Vec<u16>, value: Json) {
        match self.slots.get(&key) {
            Some(&slot) => self.entries[slot].1 = value,
            None => {
                self.slots.insert(key.clone(), self.entries.len());
                self.entries.push((key, value));
            }
        }
    }

    /// `ownValue(record, key)`
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.slots
            .get(&crate::wide::units(key))
            .map(|&slot| &self.entries[slot].1)
    }

    /// `Object.keys`: array indexes first in ascending order, then the other keys as inserted.
    pub fn keys(&self) -> Vec<&[u16]> {
        let mut indexes: Vec<(u32, &[u16])> = self
            .entries
            .iter()
            .filter_map(|(key, _)| array_index(key).map(|index| (index, key.as_slice())))
            .collect();

        indexes.sort_by_key(|(index, _)| *index);

        indexes
            .into_iter()
            .map(|(_, key)| key)
            .chain(
                self.entries
                    .iter()
                    .filter(|(key, _)| array_index(key).is_none())
                    .map(|(key, _)| key.as_slice()),
            )
            .collect()
    }
}

/// A canonical numeric string from 0 to 2^32 - 2, which JavaScript orders as an array index.
fn array_index(key: &[u16]) -> Option<u32> {
    if key.is_empty()
        || key.len() > 10
        || !key.iter().all(|&unit| (u('0')..=u('9')).contains(&unit))
    {
        return None;
    }

    if key.len() > 1 && key[0] == u('0') {
        return None;
    }

    let value = key
        .iter()
        .fold(0u64, |value, &unit| value * 10 + u64::from(unit - u('0')));

    u32::try_from(value).ok().filter(|&index| index != u32::MAX)
}

enum Frame {
    Array(Vec<Json>),
    Object(JsObject, Vec<u16>),
}

struct Parser<'a> {
    text: &'a [u16],
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u16> {
        self.text.get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(0x09 | 0x0A | 0x0D | 0x20)) {
            self.at += 1;
        }
    }

    fn expect(&mut self, unit: u16) -> Option<()> {
        (self.peek() == Some(unit)).then(|| self.at += 1)
    }

    fn literal(&mut self, word: &str) -> Option<()> {
        if crate::wide::ascii_at(self.text, self.at, word) {
            self.at += word.len();
            Some(())
        } else {
            None
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.at;

        while matches!(self.peek(), Some(unit) if (u('0')..=u('9')).contains(&unit)) {
            self.at += 1;
        }

        self.at - start
    }

    fn number(&mut self) -> Option<()> {
        if self.peek() == Some(u('-')) {
            self.at += 1;
        }

        match self.peek() {
            Some(unit) if unit == u('0') => self.at += 1,
            Some(unit) if (u('1')..=u('9')).contains(&unit) => {
                self.digits();
            }
            _ => return None,
        }

        if self.peek() == Some(u('.')) {
            self.at += 1;

            if self.digits() == 0 {
                return None;
            }
        }

        if matches!(self.peek(), Some(unit) if unit == u('e') || unit == u('E')) {
            self.at += 1;

            if matches!(self.peek(), Some(unit) if unit == u('+') || unit == u('-')) {
                self.at += 1;
            }

            if self.digits() == 0 {
                return None;
            }
        }

        Some(())
    }

    fn string(&mut self) -> Option<Vec<u16>> {
        self.expect(u('"'))?;

        let mut out = Vec::new();

        loop {
            let unit = self.peek()?;

            self.at += 1;

            if unit == u('"') {
                return Some(out);
            }

            if unit < 0x20 {
                return None;
            }

            if unit != u('\\') {
                out.push(unit);
                continue;
            }

            let escape = self.peek()?;

            self.at += 1;

            let decoded = match escape {
                0x22 | 0x5C | 0x2F => escape,
                0x62 => 0x08,
                0x66 => 0x0C,
                0x6E => 0x0A,
                0x72 => 0x0D,
                0x74 => 0x09,
                0x75 => {
                    let digits = self.text.get(self.at..self.at + 4)?;
                    let mut value = 0u16;

                    for &digit in digits {
                        let nibble = char::from_u32(u32::from(digit))?.to_digit(16)?;

                        value = value * 16 + nibble as u16;
                    }

                    self.at += 4;
                    value
                }
                _ => return None,
            };

            out.push(decoded);
        }
    }

    fn key(&mut self) -> Option<Vec<u16>> {
        self.skip_space();

        let key = self.string()?;

        self.skip_space();
        self.expect(u(':'))?;

        Some(key)
    }

    fn parse(&mut self) -> Option<Json> {
        let mut stack: Vec<Frame> = Vec::new();

        loop {
            self.skip_space();

            let mut value = match self.peek()? {
                0x7B => {
                    self.at += 1;
                    self.skip_space();

                    if self.peek() == Some(u('}')) {
                        self.at += 1;
                        Json::Object(JsObject::default())
                    } else {
                        let key = self.key()?;

                        stack.push(Frame::Object(JsObject::default(), key));
                        continue;
                    }
                }
                0x5B => {
                    self.at += 1;
                    self.skip_space();

                    if self.peek() == Some(u(']')) {
                        self.at += 1;
                        Json::Array(Vec::new())
                    } else {
                        stack.push(Frame::Array(Vec::new()));
                        continue;
                    }
                }
                0x22 => Json::Str(self.string()?),
                0x74 => {
                    self.literal("true")?;
                    Json::Bool(true)
                }
                0x66 => {
                    self.literal("false")?;
                    Json::Bool(false)
                }
                0x6E => {
                    self.literal("null")?;
                    Json::Null
                }
                _ => {
                    self.number()?;
                    Json::Number
                }
            };

            loop {
                let Some(frame) = stack.last_mut() else {
                    self.skip_space();

                    return (self.at == self.text.len()).then_some(value);
                };

                match frame {
                    Frame::Array(items) => {
                        items.push(value);
                        self.skip_space();

                        if self.peek() == Some(u(',')) {
                            self.at += 1;
                            break;
                        }

                        self.expect(u(']'))?;

                        let Some(Frame::Array(items)) = stack.pop() else {
                            return None;
                        };

                        value = Json::Array(items);
                    }
                    Frame::Object(object, key) => {
                        object.insert(std::mem::take(key), value);
                        self.skip_space();

                        if self.peek() == Some(u(',')) {
                            self.at += 1;
                            *key = self.key()?;
                            break;
                        }

                        self.expect(u('}'))?;

                        let Some(Frame::Object(object, _)) = stack.pop() else {
                            return None;
                        };

                        value = Json::Object(object);
                    }
                }
            }
        }
    }
}

/// `JSON.parse`, or none for text it rejects.
pub fn parse(text: &[u16]) -> Option<Json> {
    Parser { text, at: 0 }.parse()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wide::units;

    #[test]
    fn parses_like_json_parse() {
        assert!(parse(&units("{\"a\": [1, -2.5e+3, true, null, \"x\\ud800\"]}")).is_some());
        assert!(parse(&units("{\"a\": 1,}")).is_none());
        assert!(parse(&units("\u{feff}{}")).is_none());
        assert!(parse(&units("01")).is_none());
        assert!(
            parse(&units(&format!(
                "{}{}",
                "[".repeat(100_000),
                "]".repeat(100_000)
            )))
            .is_some()
        );

        let parsed = parse(&units("{\"b\":1,\"2\":1,\"a\":1,\"1\":1,\"b\":2}"));
        let Some(Json::Object(object)) = &parsed else {
            panic!("an object");
        };
        let keys: Vec<String> = object
            .keys()
            .iter()
            .map(|key| String::from_utf16_lossy(key))
            .collect();

        assert_eq!(keys, ["1", "2", "b", "a"]);
    }
}
