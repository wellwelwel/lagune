//! `hooks/regex/cli.ts` `parseArgs`, with `node:util` `parseArgs` in strict mode ported over UTF-16
//! units so every option, value, and refusal reads as Node's does.

use std::collections::VecDeque;

use crate::wide::{index_of, lossy, u, units};

/// `RegexRequest`
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Check {
        patterns: Vec<String>,
        flags: String,
        repetition_limit: Option<u64>,
    },
    Scan {
        targets: Vec<String>,
        repetition_limit: Option<u64>,
    },
}

/// The hook's options, in declaration order; every one takes a string.
const OPTIONS: &[(&str, Option<char>, bool)] = &[
    ("pattern", Some('p'), true),
    ("flags", None, false),
    ("limit", Some('l'), false),
    ("dir", Some('d'), true),
    ("file", Some('f'), true),
];

const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

fn option_named(name: &[u16]) -> Option<&'static (&'static str, Option<char>, bool)> {
    OPTIONS.iter().find(|(long, _, _)| units(long) == name)
}

/// `findLongOptionForShort`: the long name an option registers for a short one, or the short one itself.
fn long_for_short(short: u16) -> Vec<u16> {
    OPTIONS
        .iter()
        .find(|(_, option_short, _)| {
            option_short.is_some_and(|option_short| u(option_short) == short)
        })
        .map_or_else(|| vec![short], |(long, _, _)| units(long))
}

fn takes_string(name: &[u16]) -> bool {
    option_named(name).is_some()
}

enum Token {
    Option {
        name: Vec<u16>,
        raw_name: Vec<u16>,
        value: Option<Vec<u16>>,
        inline_value: bool,
    },
    Positional(Vec<u16>),
    Terminator,
}

fn dashed(rest: &[u16]) -> Vec<u16> {
    let mut out = vec![u('-')];

    out.extend_from_slice(rest);
    out
}

/// `argsToTokens`
fn tokens_of(args: &[Vec<u16>]) -> Vec<Token> {
    let dash = u('-');
    let mut remaining: VecDeque<Vec<u16>> = args.iter().cloned().collect();
    let mut tokens = Vec::new();

    while let Some(arg) = remaining.pop_front() {
        if arg == units("--") {
            tokens.push(Token::Terminator);
            tokens.extend(remaining.drain(..).map(Token::Positional));
            break;
        }

        let short_led = arg.len() > 2 && arg[0] == dash && arg[1] != dash;

        // isLoneShortOption
        if arg.len() == 2 && arg[0] == dash && arg[1] != dash {
            let name = long_for_short(arg[1]);
            let value = if takes_string(&name) {
                remaining.pop_front()
            } else {
                None
            };

            tokens.push(Token::Option {
                name,
                raw_name: arg,
                value,
                inline_value: false,
            });
            continue;
        }

        // isShortOptionGroup
        if short_led && !takes_string(&long_for_short(arg[1])) {
            let mut expanded = Vec::new();

            for index in 1..arg.len() {
                let short = arg[index];

                if !takes_string(&long_for_short(short)) || index == arg.len() - 1 {
                    expanded.push(vec![dash, short]);
                } else {
                    expanded.push(dashed(&arg[index..]));
                    break;
                }
            }

            for item in expanded.into_iter().rev() {
                remaining.push_front(item);
            }

            continue;
        }

        // isShortOptionAndValue
        if short_led {
            tokens.push(Token::Option {
                name: long_for_short(arg[1]),
                raw_name: vec![dash, arg[1]],
                value: Some(arg[2..].to_vec()),
                inline_value: true,
            });
            continue;
        }

        let long_led = arg.len() > 2 && arg[0] == dash && arg[1] == dash;
        let has_equals_late = index_of(&arg, &[u('=')], 3).is_some();

        // isLoneLongOption
        if long_led && !has_equals_late {
            let name = arg[2..].to_vec();
            let value = if takes_string(&name) {
                remaining.pop_front()
            } else {
                None
            };

            tokens.push(Token::Option {
                name,
                raw_name: arg,
                value,
                inline_value: false,
            });
            continue;
        }

        // isLongOptionAndValue
        if long_led {
            let equals = index_of(&arg, &[u('=')], 0).unwrap_or(arg.len());
            let name = arg[2.min(equals)..equals].to_vec();
            let mut raw_name = units("--");

            raw_name.extend_from_slice(&name);

            tokens.push(Token::Option {
                name,
                raw_name,
                value: Some(arg[equals + 1..].to_vec()),
                inline_value: true,
            });
            continue;
        }

        tokens.push(Token::Positional(arg));
    }

    tokens
}

#[derive(Default)]
struct Values {
    pattern: Option<Vec<Vec<u16>>>,
    flags: Option<Vec<u16>>,
    limit: Option<Vec<u16>>,
    dir: Vec<Vec<u16>>,
    file: Vec<Vec<u16>>,
}

/// `parseArgs` from `node:util` with this hook's options and `strict: true`.
fn parse_node_args(args: &[Vec<u16>]) -> Result<Values, String> {
    let mut values = Values::default();

    for token in tokens_of(args) {
        match token {
            Token::Terminator => {}
            Token::Positional(value) => {
                return Err(format!(
                    "Unexpected argument '{}'. This command does not take positional arguments",
                    lossy(&value)
                ));
            }
            Token::Option {
                name,
                raw_name,
                value,
                inline_value,
            } => {
                let raw = lossy(&raw_name);
                let Some(&(long, short, _)) = option_named(&name) else {
                    return Err(format!("Unknown option '{raw}'"));
                };
                let short_and_long = match short {
                    Some(short) => format!("-{short}, --{long}"),
                    None => format!("--{long}"),
                };
                let Some(value) = value else {
                    return Err(format!(
                        "Option '{short_and_long} <value>' argument missing"
                    ));
                };

                if !inline_value && value.len() > 1 && value[0] == u('-') {
                    let example = if raw.starts_with("--") {
                        format!("'{raw}=-XYZ'")
                    } else {
                        format!("'--{long}=-XYZ' or '{raw}-XYZ'")
                    };

                    return Err(format!(
                        "Option '{raw}' argument is ambiguous.\nDid you forget to specify the option argument for '{raw}'?\nTo specify an option argument starting with a dash use {example}."
                    ));
                }

                match long {
                    "pattern" => values.pattern.get_or_insert_with(Vec::new).push(value),
                    "flags" => values.flags = Some(value),
                    "limit" => values.limit = Some(value),
                    "dir" => values.dir.push(value),
                    _ => values.file.push(value),
                }
            }
        }
    }

    Ok(values)
}

/// `parseLimit`: a plain decimal integer JavaScript holds exactly.
fn parse_limit(raw: Option<&[u16]>) -> Result<Option<u64>, String> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let digits = !raw.is_empty() && raw.iter().all(|&unit| (u('0')..=u('9')).contains(&unit));
    let significant: Vec<u16> = raw
        .iter()
        .copied()
        .skip_while(|&unit| unit == u('0'))
        .collect();
    let value = (digits && significant.len() <= 16)
        .then(|| {
            significant
                .iter()
                .fold(0u64, |value, &digit| value * 10 + u64::from(digit - u('0')))
        })
        .filter(|&value| value <= MAX_SAFE_INTEGER);

    match value {
        Some(value) => Ok(Some(value)),
        None => Err(format!(
            "repetition limit must be a non-negative integer, got \"{}\"",
            lossy(raw)
        )),
    }
}

/// `parseArgs`: the flags read into a check or scan request, refusing conflicting modes.
pub fn parse_args(args: &[String]) -> Result<Request, String> {
    let wide: Vec<Vec<u16>> = args.iter().map(|arg| units(arg)).collect();
    let values = parse_node_args(&wide)?;
    let patterns = values.pattern.unwrap_or_default();
    let targets: Vec<String> = values
        .dir
        .iter()
        .chain(values.file.iter())
        .map(|target| lossy(target))
        .collect();
    let repetition_limit = parse_limit(values.limit.as_deref())?;

    if !patterns.is_empty() {
        if !targets.is_empty() {
            return Err("-p checks a pattern and cannot be combined with -d or -f".to_string());
        }

        return Ok(Request::Check {
            patterns: patterns.iter().map(|pattern| lossy(pattern)).collect(),
            flags: values.flags.as_deref().map(lossy).unwrap_or_default(),
            repetition_limit,
        });
    }

    if values.flags.is_some() {
        return Err(
            "--flags applies to -p patterns, a scan reads each literal with its own flags"
                .to_string(),
        );
    }

    Ok(Request::Scan {
        targets,
        repetition_limit,
    })
}
