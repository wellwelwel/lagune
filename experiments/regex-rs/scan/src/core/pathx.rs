//! Node's `path.posix` functions, ported line for line. They only ever compare `/` and `.`,
//! both ASCII, so working on UTF-8 bytes gives the same results as Node's UTF-16 indexes.

const SLASH: u8 = b'/';
const DOT: u8 = b'.';

fn normalize_string(path: &[u8], allow_above_root: bool) -> Vec<u8> {
    let mut res: Vec<u8> = Vec::new();
    let mut last_segment_length: usize = 0;
    let mut last_slash: isize = -1;
    let mut dots: i32 = 0;
    let mut code: u8 = 0;
    let mut index: usize = 0;

    while index <= path.len() {
        if index < path.len() {
            code = path[index];
        } else if code == SLASH {
            break;
        } else {
            code = SLASH;
        }

        if code == SLASH {
            if last_slash == index as isize - 1 || dots == 1 {
                // NOOP
            } else if dots == 2 {
                let collapses = res.len() < 2
                    || last_segment_length != 2
                    || res[res.len() - 1] != DOT
                    || res[res.len() - 2] != DOT;

                if collapses {
                    if res.len() > 2 {
                        match res.iter().rposition(|&byte| byte == SLASH) {
                            None => {
                                res.clear();
                                last_segment_length = 0;
                            }
                            Some(last_slash_index) => {
                                res.truncate(last_slash_index);
                                let previous = res.iter().rposition(|&byte| byte == SLASH);
                                last_segment_length = (res.len() as isize
                                    - 1
                                    - previous.map_or(-1, |at| at as isize))
                                    as usize;
                            }
                        }

                        last_slash = index as isize;
                        dots = 0;
                        index += 1;
                        continue;
                    } else if !res.is_empty() {
                        res.clear();
                        last_segment_length = 0;
                        last_slash = index as isize;
                        dots = 0;
                        index += 1;
                        continue;
                    }
                }

                if allow_above_root {
                    if res.is_empty() {
                        res.extend_from_slice(b"..");
                    } else {
                        res.extend_from_slice(b"/..");
                    }

                    last_segment_length = 2;
                }
            } else {
                let segment = &path[(last_slash + 1) as usize..index];

                if !res.is_empty() {
                    res.push(SLASH);
                }

                res.extend_from_slice(segment);
                last_segment_length = (index as isize - last_slash - 1) as usize;
            }

            last_slash = index as isize;
            dots = 0;
        } else if code == DOT && dots != -1 {
            dots += 1;
        } else {
            dots = -1;
        }

        index += 1;
    }

    res
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

/// `path.isAbsolute`.
pub fn is_absolute(path: &str) -> bool {
    path.as_bytes().first() == Some(&SLASH)
}

/// `path.normalize`.
pub fn normalize(path: &str) -> String {
    let bytes = path.as_bytes();

    if bytes.is_empty() {
        return ".".to_string();
    }

    let absolute = bytes[0] == SLASH;
    let trailing = bytes[bytes.len() - 1] == SLASH;
    let mut normalized = normalize_string(bytes, !absolute);

    if normalized.is_empty() {
        if absolute {
            return "/".to_string();
        }

        return if trailing { "./" } else { "." }.to_string();
    }

    if trailing {
        normalized.push(SLASH);
    }

    if absolute {
        normalized.insert(0, SLASH);
    }

    text(normalized)
}

/// `path.join`.
pub fn join(parts: &[&str]) -> String {
    let kept: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|part| !part.is_empty())
        .collect();

    if kept.is_empty() {
        return ".".to_string();
    }

    normalize(&kept.join("/"))
}

/// `path.join(a, b)`.
pub fn join2(left: &str, right: &str) -> String {
    join(&[left, right])
}

fn process_cwd() -> String {
    std::env::current_dir().map_or_else(
        |_| String::new(),
        |path| path.to_string_lossy().into_owned(),
    )
}

/// `path.resolve`.
pub fn resolve(parts: &[&str]) -> String {
    let mut resolved = String::new();
    let mut absolute = false;
    let cwd = process_cwd();
    let mut index = parts.len() as isize - 1;

    while index >= -1 && !absolute {
        let path = if index >= 0 {
            parts[index as usize]
        } else {
            cwd.as_str()
        };

        index -= 1;

        if path.is_empty() {
            continue;
        }

        resolved = format!("{path}/{resolved}");
        absolute = path.as_bytes()[0] == SLASH;
    }

    let normalized = text(normalize_string(resolved.as_bytes(), !absolute));

    if absolute {
        return format!("/{normalized}");
    }

    if normalized.is_empty() {
        ".".to_string()
    } else {
        normalized
    }
}

/// `path.relative`.
pub fn relative(from: &str, to: &str) -> String {
    if from == to {
        return String::new();
    }

    let from = resolve(&[from]);
    let to = resolve(&[to]);

    if from == to {
        return String::new();
    }

    let from_bytes = from.as_bytes();
    let to_bytes = to.as_bytes();
    let from_start = 1usize;
    let from_end = from_bytes.len();
    let from_len = from_end - from_start;
    let to_start = 1usize;
    let to_len = to_bytes.len() - to_start;
    let length = from_len.min(to_len);
    let mut last_common_sep: isize = -1;
    let mut index = 0usize;

    while index < length {
        let from_code = from_bytes[from_start + index];

        if from_code != to_bytes[to_start + index] {
            break;
        } else if from_code == SLASH {
            last_common_sep = index as isize;
        }

        index += 1;
    }

    if index == length {
        if to_len > length {
            if to_bytes[to_start + index] == SLASH {
                return text(to_bytes[to_start + index + 1..].to_vec());
            }

            if index == 0 {
                return text(to_bytes[to_start + index..].to_vec());
            }
        } else if from_len > length {
            if from_bytes[from_start + index] == SLASH {
                last_common_sep = index as isize;
            } else if index == 0 {
                last_common_sep = 0;
            }
        }
    }

    let mut out = String::new();
    let mut cursor = (from_start as isize + last_common_sep + 1) as usize;

    while cursor <= from_end {
        if cursor == from_end || from_bytes[cursor] == SLASH {
            out.push_str(if out.is_empty() { ".." } else { "/.." });
        }

        cursor += 1;
    }

    let tail_start = (to_start as isize + last_common_sep) as usize;

    format!(
        "{out}{}",
        text(to_bytes[tail_start.min(to_bytes.len())..].to_vec())
    )
}

/// `path.dirname`.
pub fn dirname(path: &str) -> String {
    let bytes = path.as_bytes();

    if bytes.is_empty() {
        return ".".to_string();
    }

    let has_root = bytes[0] == SLASH;
    let mut end: isize = -1;
    let mut matched_slash = true;
    let mut index = bytes.len() as isize - 1;

    while index >= 1 {
        if bytes[index as usize] == SLASH {
            if !matched_slash {
                end = index;
                break;
            }
        } else {
            matched_slash = false;
        }

        index -= 1;
    }

    if end == -1 {
        return if has_root { "/" } else { "." }.to_string();
    }

    if has_root && end == 1 {
        return "//".to_string();
    }

    text(bytes[..end as usize].to_vec())
}

/// `path.basename` without a suffix.
pub fn basename(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut start = 0usize;
    let mut end: isize = -1;
    let mut matched_slash = true;
    let mut index = bytes.len() as isize - 1;

    while index >= 0 {
        if bytes[index as usize] == SLASH {
            if !matched_slash {
                start = index as usize + 1;
                break;
            }
        } else if end == -1 {
            matched_slash = false;
            end = index + 1;
        }

        index -= 1;
    }

    if end == -1 {
        return String::new();
    }

    text(bytes[start..end as usize].to_vec())
}

/// `path.extname`.
pub fn extname(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut start_dot: isize = -1;
    let mut start_part: isize = 0;
    let mut end: isize = -1;
    let mut matched_slash = true;
    let mut pre_dot_state = 0i32;
    let mut index = bytes.len() as isize - 1;

    while index >= 0 {
        let code = bytes[index as usize];

        if code == SLASH {
            if !matched_slash {
                start_part = index + 1;
                break;
            }

            index -= 1;
            continue;
        }

        if end == -1 {
            matched_slash = false;
            end = index + 1;
        }

        if code == DOT {
            if start_dot == -1 {
                start_dot = index;
            } else if pre_dot_state != 1 {
                pre_dot_state = 1;
            }
        } else if start_dot != -1 {
            pre_dot_state = -1;
        }

        index -= 1;
    }

    if start_dot == -1
        || end == -1
        || pre_dot_state == 0
        || (pre_dot_state == 1 && start_dot == end - 1 && start_dot == start_part + 1)
    {
        return String::new();
    }

    text(bytes[start_dot as usize..end as usize].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn behaves_like_node() {
        assert_eq!(join(&["/a/b", "../c", "./d/"]), "/a/c/d/");
        assert_eq!(join(&["a", ""]), "a");
        assert_eq!(join(&["/r", "."]), "/r");
        assert_eq!(relative("/a/b", "/a/b/c/d"), "c/d");
        assert_eq!(relative("/a/b", "/a/x"), "../x");
        assert_eq!(relative("/a/b", "/a/b"), "");
        assert_eq!(relative("/", "/a"), "a");
        assert_eq!(relative("/a", "/"), "..");
        assert_eq!(dirname("a/b.rs"), "a");
        assert_eq!(dirname("b.rs"), ".");
        assert_eq!(dirname("."), ".");
        assert_eq!(basename("/a/b/"), "b");
        assert_eq!(extname(".bashrc"), "");
        assert_eq!(extname("a/b.c.TS"), ".TS");
        assert_eq!(extname("a/.."), "");
        assert_eq!(extname("a."), ".");
        assert_eq!(resolve(&["/r", "x/../y"]), "/r/y");
        assert_eq!(resolve(&["/r", "/abs"]), "/abs");
        assert_eq!(normalize("a/../.."), "..");
    }
}
