//! `core/git/config.ts`: the last value a Git config text sets for a key.

use crate::wide::js_trim_str;

fn is_comment_mark(character: char) -> bool {
    character == '#' || character == ';'
}

fn escape_of(character: Option<char>) -> Option<char> {
    match character? {
        '\\' => Some('\\'),
        '"' => Some('"'),
        'n' => Some('\n'),
        't' => Some('\t'),
        'b' => Some('\u{8}'),
        _ => None,
    }
}

fn unquote(raw: &str) -> Option<String> {
    let characters: Vec<char> = raw.chars().collect();
    let mut value = String::new();
    let mut pending_blanks = String::new();
    let mut quoted = false;
    let mut index = 0;

    while index < characters.len() {
        let character = characters[index];

        if !quoted && is_comment_mark(character) {
            break;
        }

        if !quoted && (character == ' ' || character == '\t') {
            if !value.is_empty() {
                pending_blanks.push(character);
            }

            index += 1;
            continue;
        }

        let escaped = if character == '\\' {
            Some(escape_of(characters.get(index + 1).copied())?)
        } else {
            None
        };

        if escaped.is_some() {
            index += 1;
        }

        value.push_str(&pending_blanks);

        if character != '"' {
            value.push(escaped.unwrap_or(character));
        }

        pending_blanks.clear();

        if character == '"' {
            quoted = !quoted;
        }

        index += 1;
    }

    if quoted { None } else { Some(value) }
}

/// `configValue`: the last value set for a key in a section without a subsection, both lowercase.
pub fn config_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut in_section = false;
    let mut found: Option<String> = None;

    for raw_line in text.split('\n') {
        let raw_line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let mut line = js_trim_str(raw_line);

        if line.starts_with('[') {
            let close = line.find(']')?;

            in_section = js_trim_str(&line[1..close]).to_lowercase() == section;
            line = js_trim_str(&line[close + 1..]);
        }

        if !in_section || line.is_empty() || line.starts_with(is_comment_mark) {
            continue;
        }

        let separator = line.find('=');
        let name = separator.map_or(line, |at| &line[..at]);

        if js_trim_str(name).to_lowercase() == key {
            found = separator.and_then(|at| unquote(&line[at + 1..]));
        }
    }

    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values() {
        let text = "[core]\n\texcludesFile = \"~/x y\" # c\n[extensions]\nobjectFormat=sha256\n";

        assert_eq!(
            config_value(text, "core", "excludesfile").as_deref(),
            Some("~/x y")
        );
        assert_eq!(
            config_value(text, "extensions", "objectformat").as_deref(),
            Some("sha256")
        );
        assert_eq!(config_value("[core\nx=1", "core", "x"), None);
    }
}
