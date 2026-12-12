//! `hooks/regex/bindings.ts`: the names each quoted string is bound to.

use std::sync::Arc;

use crate::core::language::Lang;
use crate::hook::lexer::{PREFIX_LIMIT, closer_of, is_closer, is_identifier_char, is_prefix_char};
use crate::hook::source::{Kind, Reading, Token};
use crate::wide::{ascii, at, before, is_letter, is_word, slice, u};

const HEAD_NAMES: usize = 16;
const CALLEE_LENGTH: usize = 96;
const NAME_LENGTH: usize = 64;
const GAP: usize = 8;

/// `IDENTIFIER` matched globally: every `/[A-Za-z_]\w*/` in order, with its index.
pub fn identifier_matches(code: &[u16]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut index = 0;

    while index < code.len() {
        if is_letter(code[index]) || code[index] == u('_') {
            let start = index;

            index += 1;

            while index < code.len() && is_word(code[index]) {
                index += 1;
            }

            found.push((start, ascii(&code[start..index])));
            continue;
        }

        index += 1;
    }

    found
}

/// `identifiersIn`
pub fn identifiers_in(code: &[u16]) -> Vec<String> {
    identifier_matches(code)
        .into_iter()
        .map(|(_, name)| name)
        .collect()
}

fn is_blank(unit: Option<u16>) -> bool {
    matches!(unit, Some(0x20 | 0x09 | 0x0D))
}

/// `/[\w.:]/`
fn is_path_char(unit: Option<u16>) -> bool {
    unit.is_some_and(|unit| is_word(unit) || unit == u('.') || unit == u(':'))
}

fn skip_blanks_back(text: &[u16], end: usize) -> usize {
    let mut index = end;

    while index > 0 && end - index < GAP && is_blank(at(text, index - 1)) {
        index -= 1;
    }

    index
}

fn word_before(
    text: &[u16],
    end: usize,
    limit: usize,
    belongs: impl Fn(Option<u16>) -> bool,
) -> String {
    let mut start = end;

    while start > 0 && end - start < limit && belongs(at(text, start - 1)) {
        start -= 1;
    }

    ascii(slice(text, start, end))
}

/// `calleeBefore`: the name of the call a parenthesis opens.
pub fn callee_before(text: &[u16], paren: usize) -> String {
    let spaced = skip_blanks_back(text, paren);
    let marked = matches!(before(text, spaced), Some(0x21 | 0x3F));

    word_before(
        text,
        if marked { spaced - 1 } else { spaced },
        CALLEE_LENGTH,
        is_path_char,
    )
}

fn label_before(text: &[u16], open: usize) -> String {
    let prefixed = open - word_before(text, open, PREFIX_LIMIT, is_prefix_char).len();
    let spaced = skip_blanks_back(text, prefixed);
    let labeled = before(text, spaced) == Some(u(':'))
        && spaced.checked_sub(2).and_then(|at_| at(text, at_)) != Some(u(':'));

    word_before(
        text,
        if labeled {
            skip_blanks_back(text, spaced - 1)
        } else {
            spaced
        },
        NAME_LENGTH,
        is_identifier_char,
    )
}

fn assigns_at(text: &[u16], index: usize) -> bool {
    if text[index] == u('=') {
        return !matches!(before(text, index), Some(0x3D | 0x21 | 0x3C | 0x3E))
            && !matches!(at(text, index + 1), Some(0x3D | 0x3E | 0x7E));
    }

    text[index] == u('<') && at(text, index + 1) == Some(u('-'))
}

struct Binding {
    names: Arc<Vec<String>>,
    depth: usize,
}

struct BindingState {
    closers: Vec<u16>,
    callees: Vec<String>,
    binding: Option<Binding>,
    segment: usize,
    last: Option<u16>,
}

impl BindingState {
    fn depth(&self) -> usize {
        self.closers.len()
    }

    fn end_line(&mut self, index: usize) {
        if let Some(binding) = &self.binding
            && binding.depth == self.depth()
            && !matches!(self.last, Some(0x3D | 0x2B | 0x2E | 0x5C))
        {
            self.binding = None;
        }

        self.segment = index + 1;
    }

    fn open_bracket(&mut self, text: &[u16], index: usize, closer: u16) {
        let unit = text[index];

        self.closers.push(closer);
        self.callees.push(if unit == u('(') {
            callee_before(text, index)
        } else {
            String::new()
        });
        self.segment = index + 1;
        self.last = Some(unit);
    }

    fn close_bracket(&mut self, unit: u16) {
        self.last = Some(unit);

        if self.closers.last() != Some(&unit) {
            self.closers.clear();
            self.callees.clear();
            self.binding = None;
            return;
        }

        self.closers.pop();
        self.callees.pop();

        if self
            .binding
            .as_ref()
            .is_some_and(|binding| self.closers.len() < binding.depth)
        {
            self.binding = None;
        }
    }

    fn end_item(&mut self, index: usize, unit: u16) {
        if unit == u(';')
            || self
                .binding
                .as_ref()
                .is_some_and(|binding| binding.depth == self.depth())
        {
            self.binding = None;
        }

        self.segment = index + 1;
        self.last = Some(unit);
    }

    fn bind(&mut self, bare: &[u16], index: usize) {
        let names = identifiers_in(slice(bare, self.segment, index));
        let kept = names[names.len().saturating_sub(HEAD_NAMES)..].to_vec();

        self.binding = Some(Binding {
            names: Arc::new(kept),
            depth: self.depth(),
        });
        self.segment = index + 1;
        self.last = Some(u('='));
    }

    fn step(&mut self, source: &Reading, index: usize) {
        let text = &source.text;
        let unit = text[index];

        if is_blank(Some(unit)) {
            return;
        }

        if unit == u('\n') {
            return self.end_line(index);
        }

        if let Some(closer) = closer_of(Some(unit)) {
            return self.open_bracket(text, index, closer);
        }

        if is_closer(Some(unit)) {
            return self.close_bracket(unit);
        }

        if unit == u(',') || unit == u(';') {
            return self.end_item(index, unit);
        }

        if assigns_at(text, index) {
            return self.bind(&source.bare, index);
        }

        self.last = Some(unit);
    }
}

/// `BoundString`
#[derive(Clone, Debug)]
pub struct BoundString {
    pub token: Token,
    pub names: Arc<Vec<String>>,
    pub label: String,
    pub callee: String,
}

/// `boundStrings`: for each quoted string, the names its code binds it to.
pub fn bound_strings(source: &Reading) -> Vec<BoundString> {
    if source.language == Lang::Javascript {
        return Vec::new();
    }

    let text = &source.text;
    let no_names: Arc<Vec<String>> = Arc::new(Vec::new());
    let mut bound = Vec::new();
    let mut state = BindingState {
        closers: Vec::new(),
        callees: Vec::new(),
        binding: None,
        segment: 0,
        last: None,
    };
    let mut cursor = 0;

    for found in &source.tokens {
        for index in cursor..found.open {
            state.step(source, index);
        }

        cursor = found.end + found.flags.len() + 1;

        if found.kind == Kind::Comment {
            continue;
        }

        if text[found.open] == u('}') {
            state.close_bracket(u('}'));
        }

        if found.kind == Kind::Str && matches!(text[found.open], 0x22 | 0x27) {
            let positional = state
                .binding
                .as_ref()
                .is_none_or(|binding| binding.depth < state.depth());

            bound.push(BoundString {
                token: found.clone(),
                names: state.binding.as_ref().map_or_else(
                    || Arc::clone(&no_names),
                    |binding| Arc::clone(&binding.names),
                ),
                label: label_before(text, found.open),
                callee: if positional {
                    state.callees.last().cloned().unwrap_or_default()
                } else {
                    String::new()
                },
            });
        }

        state.last = Some(text[found.open]);
    }

    bound
}
