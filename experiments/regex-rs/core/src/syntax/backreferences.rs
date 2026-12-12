//! Expands backreferences to captures of a few known values into one tree per value

use super::codeset::{CodeSet, expand_points, point_set};
use super::parser::ParsedPattern;
use super::tree::{Captures, Node, NodeRef, char_node, index_of, some_node};
use super::unicode::case_closure;
use indexmap::IndexMap;
use std::rc::Rc;

const SPLIT_LIMIT: usize = 8;

const CASE_LIMIT: usize = 16;

type Strings = Vec<Vec<CodeSet>>;

type ValueKey = Vec<Vec<u32>>;

fn point_count(set: &[u32]) -> u64 {
    set.chunks_exact(2).map(|range| (range[1] - range[0]) as u64).sum()
}

fn product(left: &Strings, right: &Strings) -> Option<Strings> {
    if left.len() * right.len() > SPLIT_LIMIT {
        return None;
    }

    Some(
        left.iter()
            .flat_map(|head| {
                right.iter().map(move |tail| {
                    let mut string = head.clone();

                    string.extend(tail.iter().cloned());
                    string
                })
            })
            .collect(),
    )
}

fn small_language(node: &Node) -> Option<Strings> {
    match node {
        Node::Empty => Some(vec![Vec::new()]),
        Node::Char(set) => {
            if point_count(set) > SPLIT_LIMIT as u64 {
                return None;
            }

            Some(expand_points(set).into_iter().map(|point| vec![point_set(point)]).collect())
        }
        Node::Sequence(items) => {
            let mut strings: Option<Strings> = Some(vec![Vec::new()]);

            for item in items {
                let language = strings.as_ref().and_then(|_| small_language(item));

                strings = match (strings, language) {
                    (Some(strings), Some(language)) => product(&strings, &language),
                    _ => None,
                };
            }

            strings
        }
        Node::Alternation(branches) => {
            let languages: Vec<Option<Strings>> = branches.iter().map(|branch| small_language(branch)).collect();

            if languages.iter().any(Option::is_none) {
                return None;
            }

            let strings: Strings = languages.into_iter().flatten().flatten().collect();

            (strings.len() <= SPLIT_LIMIT).then_some(strings)
        }
        Node::Repeat { body, min, max, .. } => {
            if !max.is_finite() || *max > SPLIT_LIMIT as f64 {
                return None;
            }

            let body = small_language(body)?;
            let mut strings = Vec::new();
            let mut power: Option<Strings> = Some(vec![Vec::new()]);
            let mut count = 0.0;

            while count <= *max {
                let Some(current) = power else {
                    break;
                };

                if count >= *min {
                    strings.extend(current.iter().cloned());
                }

                power = product(&current, &body);
                count += 1.0;
            }

            (strings.len() <= SPLIT_LIMIT).then_some(strings)
        }
        _ => None,
    }
}

fn literal(string: &[CodeSet], folded: bool, unicode: bool) -> NodeRef {
    if string.is_empty() {
        return Rc::new(Node::Empty);
    }

    Rc::new(Node::Sequence(
        string
            .iter()
            .map(|set| {
                char_node(if folded {
                    case_closure(set, unicode)
                } else {
                    Rc::clone(set)
                })
            })
            .collect(),
    ))
}

fn replace_references(node: &NodeRef, capture: u32, replacement: &NodeRef) -> NodeRef {
    match &**node {
        Node::Backreference(captures) => {
            if captures.len() == 1 && captures[0] == capture {
                Rc::clone(replacement)
            } else {
                Rc::clone(node)
            }
        }
        Node::Sequence(items) => Rc::new(Node::Sequence(
            items
                .iter()
                .map(|item| replace_references(item, capture, replacement))
                .collect(),
        )),
        Node::Alternation(branches) => Rc::new(Node::Alternation(
            branches
                .iter()
                .map(|branch| replace_references(branch, capture, replacement))
                .collect(),
        )),
        Node::Repeat { body, min, max, lazy } => Rc::new(Node::Repeat {
            body: replace_references(body, capture, replacement),
            min: *min,
            max: *max,
            lazy: *lazy,
        }),
        Node::Look { behind, negative, body } => Rc::new(Node::Look {
            behind: *behind,
            negative: *negative,
            body: replace_references(body, capture, replacement),
        }),
        Node::Uncertain(body) => Rc::new(Node::Uncertain(replace_references(body, capture, replacement))),
        _ => Rc::clone(node),
    }
}

fn count_references(node: &Node, capture: u32) -> usize {
    match node {
        Node::Backreference(captures) => usize::from(captures.contains(&capture)),
        Node::Sequence(items) => items.iter().map(|item| count_references(item, capture)).sum(),
        Node::Alternation(branches) => branches.iter().map(|branch| count_references(branch, capture)).sum(),
        Node::Repeat { body, .. } | Node::Look { body, .. } | Node::Uncertain(body) => count_references(body, capture),
        _ => 0,
    }
}

fn references_after(node: &Node, capture: u32, body: &NodeRef) -> usize {
    match node {
        Node::Sequence(items) => {
            let position = index_of(items, body);

            items
                .iter()
                .enumerate()
                .map(|(index, item)| match position {
                    Some(position) if index == position => 0,
                    Some(position) if index > position => count_references(item, capture),
                    _ => references_after(item, capture, body),
                })
                .sum()
        }
        Node::Alternation(branches) => branches.iter().map(|branch| references_after(branch, capture, body)).sum(),
        Node::Repeat { body: inner, .. } | Node::Look { body: inner, .. } | Node::Uncertain(inner) => {
            references_after(inner, capture, body)
        }
        _ => 0,
    }
}

fn value_key(string: &[CodeSet], pattern: &ParsedPattern) -> ValueKey {
    string
        .iter()
        .map(|set| {
            if pattern.flags.ignore_case {
                case_closure(set, pattern.flags.unicode).to_vec()
            } else {
                set.to_vec()
            }
        })
        .collect()
}

fn is_prefix_of(key: &ValueKey, other: &ValueKey) -> bool {
    key.is_empty() || (other.len() > key.len() && other[..key.len()] == key[..])
}

fn prefix_free(keys: &[&ValueKey]) -> bool {
    keys.iter().enumerate().all(|(index, key)| {
        keys.iter()
            .enumerate()
            .all(|(other_index, other)| other_index == index || !is_prefix_of(key, other))
    })
}

fn unique_values(strings: Strings, pattern: &ParsedPattern) -> IndexMap<ValueKey, Vec<CodeSet>> {
    let mut unique = IndexMap::new();

    for string in strings {
        unique.insert(value_key(&string, pattern), string);
    }

    unique
}

fn distribute(node: &NodeRef, capture: u32, body: &NodeRef, values: &[NodeRef]) -> NodeRef {
    match &**node {
        Node::Sequence(items) => {
            let position = index_of(items, body);
            let distributed: Vec<NodeRef> = items
                .iter()
                .enumerate()
                .map(|(index, item)| match position {
                    Some(position) if index >= position => Rc::clone(item),
                    _ => distribute(item, capture, body, values),
                })
                .collect();

            let Some(position) = position else {
                return Rc::new(Node::Sequence(distributed));
            };

            let rest = &items[position + 1..];
            let branches = values
                .iter()
                .map(|value| {
                    let mut sequence = vec![Rc::clone(value)];

                    sequence.extend(rest.iter().map(|item| replace_references(item, capture, value)));
                    Rc::new(Node::Sequence(sequence))
                })
                .collect();
            let mut kept = distributed[..position].to_vec();

            kept.push(Rc::new(Node::Alternation(branches)));
            Rc::new(Node::Sequence(kept))
        }
        Node::Alternation(branches) => Rc::new(Node::Alternation(
            branches
                .iter()
                .map(|branch| distribute(branch, capture, body, values))
                .collect(),
        )),
        Node::Repeat { body: inner, min, max, lazy } => Rc::new(Node::Repeat {
            body: distribute(inner, capture, body, values),
            min: *min,
            max: *max,
            lazy: *lazy,
        }),
        Node::Look { behind, negative, body: inner } => Rc::new(Node::Look {
            behind: *behind,
            negative: *negative,
            body: distribute(inner, capture, body, values),
        }),
        Node::Uncertain(inner) => Rc::new(Node::Uncertain(distribute(inner, capture, body, values))),
        _ => Rc::clone(node),
    }
}

fn distribution_values(root: &NodeRef, capture: u32, body: &NodeRef, pattern: &ParsedPattern) -> Option<Vec<NodeRef>> {
    let total = count_references(root, capture);
    let strings = if total == 0 { None } else { small_language(body) };
    let shared = some_node(root, &mut |node| {
        matches!(node, Node::Backreference(captures) if captures.len() > 1 && captures.contains(&capture))
    });

    let strings = strings?;

    if shared || references_after(root, capture, body) != total {
        return None;
    }

    let unique = unique_values(strings, pattern);

    if !prefix_free(&unique.keys().collect::<Vec<_>>()) {
        return None;
    }

    Some(
        unique
            .values()
            .map(|string| literal(string, pattern.flags.ignore_case, pattern.flags.unicode))
            .collect(),
    )
}

/// Expands each capture of a few prefix-free values into one branch per value, carrying its later backreferences
fn distribute_captures(pattern: &ParsedPattern) -> (NodeRef, usize) {
    let mut root = Rc::clone(&pattern.root);
    let mut factor = 1;

    for (&capture, body) in &pattern.captures {
        let Some(values) = distribution_values(&root, capture, body, pattern) else {
            continue;
        };

        if factor * values.len() > CASE_LIMIT {
            continue;
        }

        factor *= values.len();
        root = distribute(&root, capture, body, &values);
    }

    (root, factor)
}

struct CaseSplit {
    capture: u32,
    position: usize,
    strings: Strings,
}

fn splits_of(root: &NodeRef, captures: &Captures) -> Vec<CaseSplit> {
    let Node::Sequence(items) = &**root else {
        return Vec::new();
    };

    captures
        .iter()
        .filter_map(|(&capture, body)| {
            let position = index_of(items, body)?;
            let referenced = items[position + 1..].iter().any(|item| {
                some_node(item, &mut |node| {
                    matches!(node, Node::Backreference(indices) if indices.contains(&capture))
                })
            });

            if !referenced {
                return None;
            }

            let strings = small_language(body)?;

            Some(CaseSplit {
                capture,
                position,
                strings,
            })
        })
        .collect()
}

fn apply_split(items: &[NodeRef], split: &CaseSplit, string: &[CodeSet], pattern: &ParsedPattern) -> Vec<NodeRef> {
    let value = literal(string, pattern.flags.ignore_case, pattern.flags.unicode);

    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            if index == split.position {
                return Rc::clone(&value);
            }

            if index < split.position {
                return Rc::clone(item);
            }

            replace_references(item, split.capture, &value)
        })
        .collect()
}

/// Lists the trees to judge, each backreference to a capture of a few known values read as one of them
pub fn backreference_cases(pattern: &ParsedPattern) -> Vec<NodeRef> {
    let (root, factor) = distribute_captures(pattern);
    let mut cases: Vec<Vec<NodeRef>> = vec![match &*root {
        Node::Sequence(items) => items.clone(),
        _ => vec![Rc::clone(&root)],
    }];

    for split in splits_of(&root, &pattern.captures) {
        let unique = unique_values(split.strings.clone(), pattern);

        if factor * cases.len() * unique.len() > CASE_LIMIT {
            continue;
        }

        cases = cases
            .iter()
            .flat_map(|items| {
                unique
                    .values()
                    .map(|string| apply_split(items, &split, string, pattern))
                    .collect::<Vec<_>>()
            })
            .collect();
    }

    let is_sequence = matches!(*root, Node::Sequence(_));

    cases
        .into_iter()
        .map(|mut items| {
            if items.len() == 1 && !is_sequence {
                items.pop().expect("one item")
            } else {
                Rc::new(Node::Sequence(items))
            }
        })
        .collect()
}
