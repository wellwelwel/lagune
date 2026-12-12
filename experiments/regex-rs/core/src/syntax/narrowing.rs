use super::codeset::{CodeSet, empty_set, intersect, subtract, union};
use super::tree::{Node, NodeRef, char_node};
use std::rc::Rc;

fn single_char_set(node: &Node) -> Option<CodeSet> {
    match node {
        Node::Char(set) => Some(Rc::clone(set)),
        Node::Sequence(items) if items.len() == 1 => single_char_set(&items[0]),
        Node::Alternation(branches) => {
            let mut set = empty_set();

            for branch in branches {
                set = union(&set, &single_char_set(branch)?);
            }

            Some(set)
        }
        _ => None,
    }
}

fn narrow(behind: bool, negative: bool, body: &Node, next: Option<&NodeRef>) -> Option<NodeRef> {
    let filter = if behind { None } else { single_char_set(body) }?;
    let next = next?;
    let restrict = |set: &CodeSet| {
        if negative {
            subtract(set, &filter)
        } else {
            intersect(set, &filter)
        }
    };

    if let Node::Char(set) = &**next {
        return Some(char_node(restrict(set)));
    }

    let Node::Repeat { body, min, max, lazy } = &**next else {
        return None;
    };

    if *min < 1.0 {
        return None;
    }

    let Node::Char(set) = &**body else {
        return None;
    };

    Some(Rc::new(Node::Sequence(vec![
        char_node(restrict(set)),
        Rc::new(Node::Repeat {
            body: Rc::clone(body),
            min: min - 1.0,
            max: max - 1.0,
            lazy: *lazy,
        }),
    ])))
}

/// Folds a lookahead that only ever inspects one character into the character step that follows it
pub fn fold_lookaheads(node: &NodeRef) -> NodeRef {
    match &**node {
        Node::Sequence(items) => {
            let mut folded: Vec<NodeRef> = Vec::with_capacity(items.len());

            for item in items.iter().rev() {
                let item = fold_lookaheads(item);
                let narrowed = match &*item {
                    Node::Look { behind, negative, body } => narrow(*behind, *negative, body, folded.last()),
                    _ => None,
                };

                match narrowed {
                    Some(narrowed) => *folded.last_mut().expect("a next item") = narrowed,
                    None => folded.push(item),
                }
            }

            folded.reverse();
            Rc::new(Node::Sequence(folded))
        }
        Node::Alternation(branches) => Rc::new(Node::Alternation(branches.iter().map(fold_lookaheads).collect())),
        Node::Repeat { body, min, max, lazy } => Rc::new(Node::Repeat {
            body: fold_lookaheads(body),
            min: *min,
            max: *max,
            lazy: *lazy,
        }),
        Node::Look { behind, negative, body } => Rc::new(Node::Look {
            behind: *behind,
            negative: *negative,
            body: fold_lookaheads(body),
        }),
        Node::Uncertain(body) => Rc::new(Node::Uncertain(fold_lookaheads(body))),
        _ => Rc::clone(node),
    }
}
