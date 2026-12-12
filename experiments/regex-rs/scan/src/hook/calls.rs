//! `hooks/regex/calls.ts`: the regex APIs per language and where each call's pattern argument starts.

use crate::core::language::Lang;
use crate::hook::lexer::{
    closer_of, is_closer, is_identifier_char, is_quote, read_literal, skip_space,
};
use crate::wide::{at, before, index_of, starts_with_at, u, units};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opener {
    Paren,
    Declarator,
    Colon,
    Space,
}

/// `RegexCall` and `MethodCall` in one shape: a string method never has a literal form.
#[derive(Clone, Copy, Debug)]
pub struct CallSite {
    pub name: &'static str,
    pub argument_index: usize,
    pub has_literal_form: bool,
    pub opener: Opener,
}

use Lang::*;

const fn call(name: &'static str, argument_index: usize, has_literal_form: bool) -> CallSite {
    CallSite {
        name,
        argument_index,
        has_literal_form,
        opener: Opener::Paren,
    }
}

const fn opened(name: &'static str, opener: Opener, has_literal_form: bool) -> CallSite {
    CallSite {
        name,
        argument_index: 0,
        has_literal_form,
        opener,
    }
}

/// `REGEX_CALLS`, in order, with the languages each serves.
const REGEX_CALLS: &[(CallSite, &[Lang])] = &[
    (call("new RegExp", 0, true), &[Javascript]),
    (call("RegExp", 0, true), &[Javascript]),
    (call("RegExp", 0, false), &[Dart]),
    (call("re.compile", 0, false), &[Python]),
    (call("re.match", 0, false), &[Python]),
    (call("re.search", 0, false), &[Python]),
    (call("re.sub", 0, false), &[Python]),
    (call("re.findall", 0, false), &[Python]),
    (call("re.fullmatch", 0, false), &[Python]),
    (call("re.split", 0, false), &[Python]),
    (call("re.finditer", 0, false), &[Python]),
    (call("re.subn", 0, false), &[Python]),
    (call("re_path", 0, false), &[Python]),
    (call("regex.compile", 0, false), &[Python]),
    (call("Pattern.compile", 0, false), &[Java, Kotlin, Scala]),
    (call("Pattern.matches", 0, false), &[Java, Kotlin, Scala]),
    (call("new Regex", 0, false), &[Csharp, Scala]),
    (call("Regex.Match", 1, false), &[Csharp]),
    (call("Regex.Matches", 1, false), &[Csharp]),
    (call("Regex.IsMatch", 1, false), &[Csharp]),
    (call("Regex.Replace", 1, false), &[Csharp]),
    (call("Regex.Split", 1, false), &[Csharp]),
    (call("Regex", 0, false), &[Csharp, Kotlin, Julia]),
    (call("regexp.Compile", 0, false), &[Go]),
    (call("regexp.MustCompile", 0, false), &[Go]),
    (call("regexp.MatchString", 0, false), &[Go]),
    (call("regexp.Match", 0, false), &[Go]),
    (call("regexp.CompilePOSIX", 0, false), &[Go]),
    (call("regexp.MustCompilePOSIX", 0, false), &[Go]),
    (call("Regexp.new", 0, true), &[Ruby]),
    (call("Regexp.compile", 0, true), &[Ruby]),
    (call("preg_match_all", 0, false), &[Php]),
    (call("preg_match", 0, false), &[Php]),
    (call("preg_replace", 0, false), &[Php]),
    (call("preg_split", 0, false), &[Php]),
    (call("preg_replace_callback", 0, false), &[Php]),
    (call("preg_grep", 0, false), &[Php]),
    (call("Regex::new", 0, false), &[Rust]),
    (call("RegexBuilder::new", 0, false), &[Rust]),
    (opened("std::regex", Opener::Declarator, false), &[Cpp]),
    (call("NSRegularExpression", 0, false), &[Swift, Objc]),
    (
        opened("regularExpressionWithPattern", Opener::Colon, false),
        &[Swift, Objc],
    ),
    (call("[regex]::Match", 1, false), &[Powershell]),
    (call("[regex]::Matches", 1, false), &[Powershell]),
    (call("[regex]::IsMatch", 1, false), &[Powershell]),
    (call("[regex]::Replace", 1, false), &[Powershell]),
    (call("Regex.compile", 0, true), &[Elixir]),
    (call("Regex.compile!", 0, true), &[Elixir]),
    (call("grepl", 0, false), &[R]),
    (call("grep", 0, false), &[R]),
    (call("gsub", 0, false), &[R]),
    (call("sub", 0, false), &[R]),
    (call("gregexpr", 0, false), &[R]),
    (call("regexpr", 0, false), &[R]),
    (call("regexec", 0, false), &[R]),
    (opened("re-pattern", Opener::Space, true), &[Clojure]),
    (call("Regex.new", 0, true), &[Crystal]),
    (call("nre.re", 0, true), &[Nim]),
    (call("regex.regex_opt", 0, false), &[Vlang]),
    (call("regex", 0, false), &[Dlang]),
    (call("regcomp", 1, false), &[C, Cpp]),
    (call("pcre_compile", 0, false), &[C, Cpp]),
    (call("pcre2_compile", 0, false), &[C, Cpp]),
];

/// `STRING_METHODS`
const STRING_METHODS: &[(CallSite, &[Lang])] = &[
    (call(".match", 0, false), &[Javascript]),
    (call(".matchAll", 0, false), &[Javascript]),
    (call(".search", 0, false), &[Javascript]),
    (call(".matches", 0, false), &[Java, Kotlin, Scala]),
    (call(".replaceAll", 0, false), &[Java, Scala]),
    (call(".replaceFirst", 0, false), &[Java, Scala]),
    (call(".split", 0, false), &[Java, Scala]),
];

const RE2_RECEIVER: &str = "RE2::";

/// `callsOf`
pub fn calls_of(language: Lang) -> Vec<CallSite> {
    REGEX_CALLS
        .iter()
        .filter(|(_, languages)| languages.contains(&language))
        .map(|(site, _)| *site)
        .collect()
}

/// `methodsOf`: the string methods that compile their argument.
pub fn methods_of(language: Lang) -> Vec<CallSite> {
    STRING_METHODS
        .iter()
        .filter(|(_, languages)| languages.contains(&language))
        .map(|(site, _)| *site)
        .collect()
}

fn skip_declarator(text: &[u16], from: usize) -> usize {
    let mut index = skip_space(text, from);

    while index < text.len() && is_identifier_char(at(text, index)) {
        index += 1;
    }

    skip_space(text, index)
}

fn first_argument(text: &[u16], after_paren: usize) -> Option<usize> {
    (at(text, skip_space(text, after_paren)) != Some(u(')'))).then_some(after_paren)
}

fn is_word_boundary_match(text: &[u16], start: usize, name: &str) -> bool {
    let first = u16::from(name.as_bytes()[0]);

    if is_identifier_char(Some(first)) && is_identifier_char(before(text, start)) {
        return false;
    }

    !is_identifier_char(at(text, start + name.len()))
}

fn skip_arguments(text: &[u16], after_paren: usize, count: usize) -> Option<usize> {
    let mut index = after_paren;
    let mut depth = 0usize;
    let mut skipped = 0usize;

    while index < text.len() && skipped < count {
        let unit = at(text, index);

        if is_quote(unit) {
            let (_, end) = read_literal(text, index)?;

            index = end + 1;
            continue;
        }

        if closer_of(unit).is_some() {
            depth += 1;
        }

        if is_closer(unit) {
            if depth == 0 {
                return None;
            }

            depth -= 1;
        }

        if unit == Some(u(',')) && depth == 0 {
            skipped += 1;
        }

        index += 1;
    }

    (skipped == count).then_some(index)
}

fn argument_start(text: &[u16], after_name: usize, site: &CallSite) -> Option<usize> {
    match site.opener {
        Opener::Colon => {
            let colon = skip_space(text, after_name);

            (at(text, colon) == Some(u(':'))).then_some(colon + 1)
        }
        Opener::Space => {
            matches!(at(text, after_name), Some(0x20 | 0x09)).then(|| skip_space(text, after_name))
        }
        opener => {
            let paren = if opener == Opener::Declarator {
                skip_declarator(text, after_name)
            } else {
                skip_space(text, after_name)
            };

            if at(text, paren) != Some(u('(')) {
                return None;
            }

            if site.argument_index == 0 {
                first_argument(text, paren + 1)
            } else {
                skip_arguments(text, paren + 1, site.argument_index)
            }
        }
    }
}

/// `CallMatch`: where a call's name sits and where its pattern argument starts.
#[derive(Clone, Copy, Debug)]
pub struct CallMatch {
    pub name: usize,
    pub argument: usize,
}

/// `callMatches`: each call the text makes to the API.
pub fn call_matches(text: &[u16], site: &CallSite) -> Vec<CallMatch> {
    let name = units(site.name);
    let mut matches = Vec::new();
    let mut found = index_of(text, &name, 0);

    while let Some(start) = found {
        if is_word_boundary_match(text, start, site.name)
            && let Some(argument) = argument_start(text, start + name.len(), site)
        {
            matches.push(CallMatch {
                name: start,
                argument,
            });
        }

        found = index_of(text, &name, start + name.len());
    }

    matches
}

/// `callsRe2`: Ruby's re2 gem names its class `RE2::Regexp`, which compiles on RE2.
pub fn calls_re2(text: &[u16], found: &CallMatch) -> bool {
    starts_with_at(
        text,
        &units(RE2_RECEIVER),
        found.name as isize - RE2_RECEIVER.len() as isize,
    )
}
