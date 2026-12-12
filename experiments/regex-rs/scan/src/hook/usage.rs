//! `hooks/regex/usage.ts`: how a file builds its regexes, and the names its patterns are built from.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::core::language::Lang;
use crate::hook::bindings::{identifier_matches, identifiers_in};
use crate::hook::calls::{CallSite, call_matches, calls_of, calls_re2, methods_of};
use crate::hook::lexer::{
    PREFIX_LIMIT, closer_of, is_closer, is_quote, read_literal, skip_label, skip_space,
    static_literal_at,
};
use crate::hook::source::{Kind, Reading};
use crate::wide::{
    JS_SPACE, at, index_of_ascii, is_js_space, is_letter, is_word, mapped, run_length, slice, u,
};

const ARGUMENT_LENGTH: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Dynamic,
    StaticLiteral,
}

/// `RegexUsage`
#[derive(Clone, Debug, Default)]
pub struct RegexUsage {
    pub dynamic: bool,
    pub static_wrap: bool,
    pub receivers: Vec<Vec<String>>,
    pub reaching: Vec<String>,
}

/// One of `LITERAL_FORMS`, its JavaScript regexes translated for [`mapped`] text: `\b` as an ASCII
/// boundary, `\s` and `.` as JavaScript's sets, `\w` as ASCII.
struct LiteralForm {
    languages: &'static [Lang],
    static_form: Option<Regex>,
    dynamic_form: Option<Regex>,
}

fn compiled(pattern: &str) -> Regex {
    let pattern = pattern
        .replace(r"\s", JS_SPACE)
        .replace(r"\w", "[0-9A-Za-z_]")
        .replace(r"\b", r"(?-u:\b)")
        .replace(r"\\.", r"\\[^\n\r\u{2028}\u{2029}]");

    Regex::new(&pattern).unwrap_or_else(|error| panic!("a literal form compiles: {error}"))
}

static LITERAL_FORMS: LazyLock<Vec<LiteralForm>> = LazyLock::new(|| {
    let form = |languages: &'static [Lang],
                static_form: Option<&str>,
                dynamic_form: Option<&str>| LiteralForm {
        languages,
        static_form: static_form.map(compiled),
        dynamic_form: dynamic_form.map(compiled),
    };

    vec![
        form(
            &[Lang::Perl],
            Some(r"(?:\bqr|\bm|=~\s{0,40}m?|\bs)/[^/\n]{0,500}/"),
            Some(r"(?:\bqr|\bm|=~\s{0,40}m?|\bs)/[^/\n]{0,500}\$(\w{1,64})"),
        ),
        form(
            &[Lang::Elixir],
            Some(r#"~r[/"{|]"#),
            Some(r"~r/(?:[^\n/\\]|\\.){0,500}#\{\s{0,8}@?(\w{0,64})"),
        ),
        form(
            &[Lang::Elixir],
            None,
            Some(r#"~r"(?:[^\n"\\]|\\.){0,500}#\{\s{0,8}@?(\w{0,64})"#),
        ),
        form(
            &[Lang::Elixir],
            None,
            Some(r"~r\{(?:[^\n{}\\]|\\.){0,500}#\{\s{0,8}@?(\w{0,64})"),
        ),
        form(
            &[Lang::Elixir],
            None,
            Some(r"~r\|(?:[^\n|\\]|\\.){0,500}#\{\s{0,8}@?(\w{0,64})"),
        ),
        form(&[Lang::Julia], Some(r#"\br"[^"\n]{0,500}""#), None),
        form(&[Lang::Clojure], Some(r##"#"[^"\n]{0,500}""##), None),
        form(&[Lang::Nim], Some(r#"\bre"[^"\n]{0,500}""#), None),
        form(
            &[Lang::Scala],
            Some(r#""[^"\n]{0,500}"\.r\b"#),
            Some(r#"\b[a-z]"[^"\n]{0,500}"\.r\b"#),
        ),
        form(
            &[Lang::Powershell],
            None,
            Some(r"-(?:match|replace)\s{1,40}\$(\w{0,64})"),
        ),
    ]
});

fn forms_of(language: Lang) -> impl Iterator<Item = &'static LiteralForm> {
    LITERAL_FORMS
        .iter()
        .filter(move |form| form.languages.contains(&language))
}

/// Whether a language has any literal form, so its code needs a [`mapped`] copy.
fn has_forms(language: Lang) -> bool {
    forms_of(language).next().is_some()
}

fn argument_shape(text: &[u16], start: usize, language: Lang) -> Shape {
    let Some(literal) = static_literal_at(text, start, language) else {
        return Shape::Dynamic;
    };
    let next = skip_space(text, literal.next);

    if matches!(at(text, next), Some(0x29 | 0x2C | 0x5D)) || skip_label(text, next) != next {
        Shape::StaticLiteral
    } else {
        Shape::Dynamic
    }
}

fn argument_end(bare: &[u16], start: usize) -> usize {
    let limit = bare.len().min(start + ARGUMENT_LENGTH);
    let mut depth: i64 = 0;
    let mut index = start;

    while index < limit {
        let unit = at(bare, index);

        if depth == 0 && (unit == Some(u(',')) || is_closer(unit)) {
            return index;
        }

        if closer_of(unit).is_some() {
            depth += 1;
        }

        if is_closer(unit) {
            depth -= 1;
        }

        index += 1;
    }

    limit
}

/// `receivedNames`: the names an argument hands over as values, leaving out a label, a qualifier, and a function it calls.
fn received_names(bare: &[u16], start: usize) -> Vec<String> {
    let argument = slice(bare, start, argument_end(bare, start));

    identifier_matches(argument)
        .into_iter()
        .filter(|(index, name)| {
            let after = at(argument, index + name.len());

            !(is_quote(after) || matches!(after, Some(0x28 | 0x2E | 0x3A)))
        })
        .map(|(_, name)| name)
        .collect()
}

fn literal_open(text: &[u16], start: usize) -> Option<usize> {
    let mut index = start;

    while index - start < ARGUMENT_LENGTH
        && matches!(at(text, index), Some(0x20 | 0x09 | 0x0D | 0x0A))
    {
        index += 1;
    }

    let prefixed = index;

    while index - prefixed < PREFIX_LIMIT
        && at(text, index).is_some_and(|unit| {
            is_letter(unit) || unit == u('@') || unit == u('#') || unit == u('$')
        })
    {
        index += 1;
    }

    is_quote(at(text, index)).then_some(index)
}

fn opens_unread_literal(text: &[u16], texts: &HashSet<usize>, start: usize) -> bool {
    literal_open(text, start)
        .is_some_and(|open| texts.contains(&open) || read_literal(text, open).is_none())
}

struct PatternArgument {
    site: CallSite,
    start: usize,
    shape: Shape,
    re2: bool,
}

fn pattern_arguments(source: &Reading, sites: &[CallSite]) -> Vec<PatternArgument> {
    sites
        .iter()
        .flat_map(|site| {
            call_matches(&source.code, site)
                .into_iter()
                .map(move |found| PatternArgument {
                    site: *site,
                    start: found.argument,
                    shape: argument_shape(&source.code, found.argument, source.language),
                    re2: calls_re2(&source.code, &found),
                })
        })
        .collect()
}

fn dynamic_names(
    source: &Reading,
    texts: &HashSet<usize>,
    written: &[PatternArgument],
) -> Vec<Vec<String>> {
    written
        .iter()
        .filter(|argument| {
            argument.shape == Shape::Dynamic
                && !opens_unread_literal(&source.text, texts, argument.start)
        })
        .map(|argument| received_names(&source.bare, argument.start))
        .collect()
}

/// `INTERPOLATED_NAME` matched globally: `/#\{\s{0,8}@{0,2}(\w{1,64})/g`.
fn interpolated_names(body: &[u16]) -> Vec<String> {
    let mut names = Vec::new();
    let mut from = 0;

    while let Some(start) = index_of_ascii(body, b"#{", from) {
        let mut index = start + 2;
        let spaces = run_length(body, index, is_js_space);

        if spaces <= 8 {
            index += spaces;

            let ats = run_length(body, index, |unit| unit == u('@'));

            if ats <= 2 {
                index += ats;

                let word = run_length(body, index, is_word).min(64);

                if word >= 1 {
                    names.push(crate::wide::ascii(&body[index..index + word]));
                    from = index + word;
                    continue;
                }
            }
        }

        from = start + 1;
    }

    names
}

fn interpolated_literals(source: &Reading) -> Vec<Vec<String>> {
    if !matches!(source.language, Lang::Ruby | Lang::Crystal) {
        return Vec::new();
    }

    source
        .tokens
        .iter()
        .filter(|found| found.kind == Kind::Slash)
        .map(|found| slice(&source.text, found.open + 1, found.end))
        .filter(|body| index_of_ascii(body, b"#{", 0).is_some())
        .map(interpolated_names)
        .collect()
}

fn dynamic_forms(code: &str, language: Lang) -> Vec<Vec<String>> {
    forms_of(language)
        .filter_map(|form| form.dynamic_form.as_ref())
        .flat_map(|dynamic| {
            dynamic.captures_iter(code).map(|captures| {
                let name: Vec<u16> = captures
                    .get(1)
                    .map_or(Vec::new(), |group| group.as_str().encode_utf16().collect());

                identifiers_in(&name)
            })
        })
        .collect()
}

/// `regexUsage`: how a file builds its regexes, and the names its patterns are built from, best-effort.
pub fn regex_usage(source: &Reading) -> RegexUsage {
    let language = source.language;
    let called = pattern_arguments(source, &calls_of(language));
    let mapped_code = has_forms(language).then(|| mapped(&source.code));
    let mut forms = interpolated_literals(source);

    if let Some(code) = &mapped_code {
        forms.extend(dynamic_forms(code, language));
    }

    let texts: HashSet<usize> = source
        .tokens
        .iter()
        .filter(|found| found.kind == Kind::Text)
        .map(|found| found.open)
        .collect();
    let mut receivers = dynamic_names(source, &texts, &called);

    receivers.extend(forms.iter().cloned());

    let methods = pattern_arguments(source, &methods_of(language));
    let mut reaching: Vec<String> = receivers.iter().flatten().cloned().collect();

    reaching.extend(
        dynamic_names(source, &texts, &methods)
            .into_iter()
            .flatten(),
    );

    let static_wrap = called.iter().any(|argument| {
        argument.site.has_literal_form && argument.shape == Shape::StaticLiteral && !argument.re2
    }) || mapped_code.as_ref().is_some_and(|code| {
        forms_of(language).any(|form| {
            form.static_form
                .as_ref()
                .is_some_and(|pattern| pattern.is_match(code))
        })
    });

    RegexUsage {
        dynamic: !forms.is_empty()
            || called
                .iter()
                .any(|argument| argument.shape == Shape::Dynamic),
        static_wrap,
        receivers,
        reaching,
    }
}
