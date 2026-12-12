//! `hooks/regex/source.ts`: a file read into its strings, comments, and slash-delimited literals,
//! with the `code` and `bare` views that blank them while keeping every offset.

use crate::core::language::{CommentSpec, Lang, comment_spec};
use crate::hook::lexer::{BACKSLASH, NEWLINE, is_quote, read_literal};
use crate::wide::{at, before, index_of, last_index_of, starts_with_at, u, units};

const JAVASCRIPT_FLAGS: &str = "dgimsuvy";

const LINE_COMMENT_LENGTH: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Comment,
    Str,
    Text,
    Slash,
}

/// `SourceToken`
#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Kind,
    pub open: usize,
    pub end: usize,
    pub interpolated: bool,
    pub flags: String,
}

fn token(kind: Kind, open: usize, end: usize, interpolated: bool) -> Token {
    Token {
        kind,
        open,
        end,
        interpolated,
        flags: String::new(),
    }
}

/// `SourceReading`
pub struct Reading {
    pub language: Lang,
    pub text: Vec<u16>,
    pub code: Vec<u16>,
    pub bare: Vec<u16>,
    pub tokens: Vec<Token>,
}

fn reads_slashes(language: Lang) -> bool {
    matches!(
        language,
        Lang::Javascript | Lang::Ruby | Lang::Elixir | Lang::Crystal | Lang::Perl
    )
}

fn triple_quoted(language: Lang) -> bool {
    matches!(
        language,
        Lang::Python
            | Lang::Kotlin
            | Lang::Swift
            | Lang::Java
            | Lang::Scala
            | Lang::Elixir
            | Lang::Julia
            | Lang::Nim
            | Lang::Dart
            | Lang::Csharp
    )
}

/// `INTERPOLATIONS[language]`: the quotes whose strings interpolate `#{`.
fn interpolating_quotes(language: Lang) -> Option<&'static [u16]> {
    match language {
        Lang::Ruby | Lang::Crystal => Some(&[0x22, 0x60]),
        Lang::Elixir => Some(&[0x22, 0x27]),
        _ => None,
    }
}

fn opens_javascript_regex(text: &[u16], slash: usize) -> bool {
    let mut index = slash;

    while index > 0 && (text[index - 1] == u(' ') || text[index - 1] == u('\t')) {
        index -= 1;
    }

    index == 0
        || matches!(
            text[index - 1],
            0x28 | 0x2C
                | 0x3D
                | 0x3A
                | 0x21
                | 0x26
                | 0x7C
                | 0x3F
                | 0x7B
                | 0x3B
                | 0x5B
                | 0x3E
                | 0x0A
        )
}

/// `slashLiteralEnd`: where the slash-delimited literal opened at `open` closes on its own line.
pub fn slash_literal_end(text: &[u16], open: usize, reads_classes: bool) -> Option<usize> {
    let mut in_class = false;
    let mut index = open + 1;

    while index < text.len() {
        let unit = text[index];

        if unit == BACKSLASH {
            index += 2;
            continue;
        }

        if unit == u('/') && !in_class {
            return Some(index);
        }

        if unit == NEWLINE {
            return None;
        }

        if reads_classes && (unit == u('[') || unit == u(']')) {
            in_class = unit == u('[');
        }

        index += 1;
    }

    None
}

fn read_flags(text: &[u16], from: usize) -> String {
    let mut end = from;

    while end < text.len()
        && JAVASCRIPT_FLAGS
            .bytes()
            .any(|flag| u16::from(flag) == text[end])
    {
        end += 1;
    }

    text[from.min(end)..end]
        .iter()
        .map(|&unit| char::from(unit as u8))
        .collect()
}

/// `slashAt`: the slash-delimited literal opened at an index, or none where the slash opens none.
pub fn slash_at(text: &[u16], open: usize, language: Lang) -> Option<Token> {
    let javascript = language == Lang::Javascript;

    if javascript && !opens_javascript_regex(text, open) {
        return None;
    }

    let end = slash_literal_end(text, open, javascript)?;
    let flags = if javascript {
        read_flags(text, end + 1)
    } else {
        String::new()
    };

    Some(Token {
        kind: Kind::Slash,
        open,
        end,
        interpolated: false,
        flags,
    })
}

/// `nextFinder`: a cached `indexOf` that only searches again once its last answer falls behind.
struct NextFinder {
    closer: Vec<u16>,
    searched: bool,
    found: Option<usize>,
}

impl NextFinder {
    fn new(closer: &str) -> Self {
        NextFinder {
            closer: units(closer),
            searched: false,
            found: None,
        }
    }

    fn from(&mut self, text: &[u16], from: usize) -> Option<usize> {
        if !self.searched || self.found.is_some_and(|found| found < from) {
            self.found = index_of(text, &self.closer, from);
            self.searched = true;
        }

        self.found
    }
}

struct Tokenizer<'a> {
    text: &'a [u16],
    language: Lang,
    spec: &'static CommentSpec,
    line_leaders: Vec<Vec<u16>>,
    block: Option<(Vec<u16>, Vec<u16>)>,
    newline: NextFinder,
    closer: NextFinder,
    judged: Option<usize>,
    last_opener: Option<usize>,
    interpolation: Option<&'static [u16]>,
    opener: Vec<u16>,
    quotes: Vec<u16>,
    depths: Vec<i64>,
}

impl Tokenizer<'_> {
    fn block_end(&mut self, index: usize) -> Option<usize> {
        let (opener, closer) = self.block.as_ref()?;

        if !starts_with_at(self.text, opener, index as isize) {
            return None;
        }

        let body = index + opener.len();
        let close = self.closer.from(self.text, body)?;

        if Some(close) != self.judged {
            self.last_opener =
                last_index_of(self.text, opener, close as isize - opener.len() as isize);
            self.judged = Some(close);
        }

        if self.last_opener.is_some_and(|last| last >= body) {
            None
        } else {
            Some(close + closer.len() - 1)
        }
    }

    fn opens_line_comment(&self, index: usize, leader: &[u16]) -> bool {
        starts_with_at(self.text, leader, index as isize)
            && (leader.len() > 1
                || matches!(
                    before(self.text, index),
                    None | Some(0x20 | 0x09 | 0x0A | 0x0D)
                ))
            && !(leader == [u('#')] && at(self.text, index + 1) == Some(u('[')))
    }

    /// `commentFinder`: where the comment opened at an index ends.
    fn comment_end(&mut self, index: usize) -> Option<usize> {
        if let Some(end) = self.block_end(index) {
            return Some(end);
        }

        if !self
            .line_leaders
            .iter()
            .any(|leader| self.opens_line_comment(index, leader))
        {
            return None;
        }

        let newline = self.newline.from(self.text, index);
        let last = newline.unwrap_or(self.text.len()) - 1;

        if last - index > LINE_COMMENT_LENGTH {
            None
        } else {
            Some(last)
        }
    }

    /// `blockDelimiterAt`: the backquote of a Go raw string, or a triple quote, as a unit and its length.
    fn block_delimiter_at(&self, index: usize) -> Option<(u16, usize)> {
        let quote = self.text[index];

        if quote == u('`') {
            return (self.language == Lang::Go).then_some((quote, 1));
        }

        (triple_quoted(self.language) && starts_with_at(self.text, &[quote; 3], index as isize))
            .then_some((quote, 3))
    }

    /// `textFinder`: the string opened at an index that runs past its own line.
    fn text_at(&mut self, open: usize) -> Option<Token> {
        let (quote, length) = self.block_delimiter_at(open)?;
        let delimiter = vec![quote; length];
        let close = index_of(self.text, &delimiter, open + length);
        let newline = self.newline.from(self.text, open);

        match (close, newline) {
            (Some(close), Some(newline)) if newline <= close => {
                Some(token(Kind::Text, open, close + length - 1, false))
            }
            _ => None,
        }
    }

    fn chunk_end(&self, from: usize, quote: Option<u16>) -> Option<usize> {
        let mut index = from;

        while index < self.text.len() {
            let unit = self.text[index];

            if unit == BACKSLASH {
                index += 2;
                continue;
            }

            if Some(unit) == quote || starts_with_at(self.text, &self.opener, index as isize) {
                return Some(index);
            }

            if unit == NEWLINE {
                return None;
            }

            index += 1;
        }

        None
    }

    fn chunk_at(&mut self, open: usize, quote: Option<u16>) -> Option<Token> {
        let Some(end) = self.chunk_end(open + 1, quote) else {
            self.quotes.clear();
            self.depths.clear();
            return None;
        };

        if Some(self.text[end]) != quote {
            self.quotes.extend(quote);
            self.depths.push(0);
        }

        Some(token(Kind::Str, open, end, true))
    }

    fn string_at(&mut self, open: usize) -> Option<Token> {
        let (interpolated, end) = read_literal(self.text, open)?;

        if interpolated
            && self
                .interpolation
                .is_some_and(|quotes| quotes.contains(&self.text[open]))
        {
            return self.chunk_at(open, Some(self.text[open]));
        }

        Some(token(Kind::Str, open, end, interpolated))
    }

    fn brace_at(&mut self, index: usize) -> Option<Token> {
        let last = self.depths.len().checked_sub(1)?;

        self.depths[last] += if self.text[index] == u('{') { 1 } else { -1 };

        if self.depths[last] > 0 {
            return None;
        }

        self.depths.pop();

        let quote = self.quotes.pop();

        self.chunk_at(index, quote)
    }

    fn starts(&self, unit: u16) -> bool {
        is_quote(Some(unit))
            || self
                .spec
                .line
                .iter()
                .any(|leader| u16::from(leader.as_bytes()[0]) == unit)
            || self
                .spec
                .block
                .is_some_and(|(opener, _)| u16::from(opener.as_bytes()[0]) == unit)
            || (reads_slashes(self.language) && unit == u('/'))
            || (self.interpolation.is_some() && (unit == u('{') || unit == u('}')))
    }

    fn token_at(&mut self, index: usize) -> Option<Token> {
        let unit = self.text[index];

        if is_quote(Some(unit)) {
            return match self.text_at(index) {
                Some(found) => Some(found),
                None => self.string_at(index),
            };
        }

        if unit == u('{') || unit == u('}') {
            return self.brace_at(index);
        }

        if let Some(end) = self.comment_end(index) {
            return Some(token(Kind::Comment, index, end, false));
        }

        if reads_slashes(self.language) && unit == u('/') {
            slash_at(self.text, index, self.language)
        } else {
            None
        }
    }
}

fn tokens_of(text: &[u16], language: Lang) -> Vec<Token> {
    let spec = comment_spec(language);
    let mut tokenizer = Tokenizer {
        text,
        language,
        spec,
        line_leaders: spec.line.iter().map(|leader| units(leader)).collect(),
        block: spec
            .block
            .map(|(opener, closer)| (units(opener), units(closer))),
        newline: NextFinder::new("\n"),
        closer: NextFinder::new(spec.block.map_or("", |(_, closer)| closer)),
        judged: None,
        last_opener: None,
        interpolation: interpolating_quotes(language),
        opener: units("#{"),
        quotes: Vec::new(),
        depths: Vec::new(),
    };
    let mut tokens = Vec::new();
    let mut index = 0;

    while index < text.len() {
        if tokenizer.starts(text[index])
            && let Some(found) = tokenizer.token_at(index)
        {
            index = found.end + found.flags.len();
            tokens.push(found);
        }

        index += 1;
    }

    tokens
}

fn blanked_span(text: &[u16], found: &Token) -> (usize, usize) {
    match found.kind {
        Kind::Comment => (found.open, found.end + 1),
        Kind::Str => (found.open + 1, found.end),
        _ => {
            let edge = if text[found.open] == u('`') { 1 } else { 3 };

            (found.open + edge, found.end + 1 - edge)
        }
    }
}

fn blank(view: &mut [u16], from: usize, to: usize) {
    for unit in &mut view[from..to] {
        if *unit != NEWLINE {
            *unit = u(' ');
        }
    }
}

/// `readSource`
pub fn read_source(text: Vec<u16>, language: Lang) -> Reading {
    let tokens = tokens_of(&text, language);
    let mut code = text.clone();
    let mut bare = text.clone();

    for found in &tokens {
        if found.kind == Kind::Slash {
            continue;
        }

        let (from, to) = blanked_span(&text, found);

        blank(&mut bare, from, to);

        if found.kind != Kind::Str {
            blank(&mut code, from, to);
        }
    }

    Reading {
        language,
        text,
        code,
        bare,
        tokens,
    }
}
