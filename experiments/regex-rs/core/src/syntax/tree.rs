use super::codeset::CodeSet;
use indexmap::IndexMap;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub type NodeRef = Rc<Node>;

/// Captures in the order their groups close, each with the body it matched
pub type Captures = IndexMap<u32, NodeRef>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssertionTest {
    Begin,
    End,
    Word,
    NotWord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Assertion {
    pub test: AssertionTest,
    pub multiline: bool,
    pub unicode_word: bool,
}

#[derive(Debug)]
pub enum Node {
    Empty,
    Char(CodeSet),
    Sequence(Vec<NodeRef>),
    Alternation(Vec<NodeRef>),
    Repeat {
        body: NodeRef,
        min: f64,
        max: f64,
        lazy: bool,
    },
    Assertion(Assertion),
    Look {
        behind: bool,
        negative: bool,
        body: NodeRef,
    },
    Backreference(Vec<u32>),
    Uncertain(NodeRef),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MatchMode {
    pub ignore_case: bool,
    pub multiline: bool,
    pub dot_all: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PatternFlags {
    pub ignore_case: bool,
    pub multiline: bool,
    pub dot_all: bool,
    pub unicode: bool,
    pub sets: bool,
    pub sticky: bool,
}

thread_local! {
    static EMPTY_NODE: NodeRef = Rc::new(Node::Empty);
    static REVERSED: RefCell<HashMap<usize, (NodeRef, NodeRef)>> = RefCell::new(HashMap::new());
}

/// The one shared empty node, whose identity the backreference expansion compares
pub fn empty_node() -> NodeRef {
    EMPTY_NODE.with(Rc::clone)
}

pub fn char_node(set: CodeSet) -> NodeRef {
    Rc::new(Node::Char(set))
}

pub fn alternation_of(mut branches: Vec<NodeRef>) -> NodeRef {
    if branches.len() == 1 {
        return branches.pop().expect("one branch");
    }

    Rc::new(Node::Alternation(branches))
}

pub fn index_of(items: &[NodeRef], target: &NodeRef) -> Option<usize> {
    items.iter().position(|item| Rc::ptr_eq(item, target))
}

fn reverse_fresh(node: &NodeRef) -> NodeRef {
    match &**node {
        Node::Sequence(items) => Rc::new(Node::Sequence(items.iter().rev().map(reverse_node).collect())),
        Node::Alternation(branches) => Rc::new(Node::Alternation(branches.iter().map(reverse_node).collect())),
        Node::Repeat { body, min, max, lazy } => Rc::new(Node::Repeat {
            body: reverse_node(body),
            min: *min,
            max: *max,
            lazy: *lazy,
        }),
        Node::Look { behind, negative, body } => Rc::new(Node::Look {
            behind: *behind,
            negative: *negative,
            body: reverse_node(body),
        }),
        Node::Uncertain(body) => Rc::new(Node::Uncertain(reverse_node(body))),
        Node::Assertion(assertion) => match assertion.test {
            AssertionTest::Begin => Rc::new(Node::Assertion(Assertion {
                test: AssertionTest::End,
                ..*assertion
            })),
            AssertionTest::End => Rc::new(Node::Assertion(Assertion {
                test: AssertionTest::Begin,
                ..*assertion
            })),
            _ => Rc::clone(node),
        },
        _ => Rc::clone(node),
    }
}

/// Mirrors a tree into the order a backward matcher reads it, the same node always mirroring to the same tree
pub fn reverse_node(node: &NodeRef) -> NodeRef {
    let key = Rc::as_ptr(node) as usize;

    if let Some(reversed) = REVERSED.with(|cache| cache.borrow().get(&key).map(|(_, reversed)| Rc::clone(reversed))) {
        return reversed;
    }

    let reversed = reverse_fresh(node);

    REVERSED.with(|cache| {
        cache
            .borrow_mut()
            .insert(key, (Rc::clone(node), Rc::clone(&reversed)))
    });

    reversed
}

/// Drops the mirrored trees one analysis kept, once nothing reads them
pub fn forget_reversed() {
    REVERSED.with(|cache| cache.borrow_mut().clear());
}

pub fn can_match_empty(node: &Node) -> bool {
    match node {
        Node::Char(_) => false,
        Node::Sequence(items) => items.iter().all(|item| can_match_empty(item)),
        Node::Alternation(branches) => branches.iter().any(|branch| can_match_empty(branch)),
        Node::Repeat { body, min, .. } => *min == 0.0 || can_match_empty(body),
        Node::Uncertain(body) => can_match_empty(body),
        _ => true,
    }
}

pub fn some_node(node: &Node, predicate: &mut dyn FnMut(&Node) -> bool) -> bool {
    if predicate(node) {
        return true;
    }

    match node {
        Node::Sequence(items) => items.iter().any(|item| some_node(item, predicate)),
        Node::Alternation(branches) => branches.iter().any(|branch| some_node(branch, predicate)),
        Node::Repeat { body, .. } | Node::Look { body, .. } | Node::Uncertain(body) => some_node(body, predicate),
        _ => false,
    }
}

fn repeats_unbounded_within(node: &Node, captures: &Captures, visiting: &[u32]) -> bool {
    some_node(node, &mut |inner| match inner {
        Node::Repeat { max, .. } => *max == f64::INFINITY,
        Node::Backreference(indices) => indices.iter().any(|&index| {
            if visiting.contains(&index) {
                return true;
            }

            let mut deeper = visiting.to_vec();

            deeper.push(index);

            match captures.get(&index) {
                Some(body) => repeats_unbounded_within(body, captures, &deeper),
                None => false,
            }
        }),
        _ => false,
    })
}

/// Tells whether a tree can repeat without bound, directly or through what a backreference reads again
pub fn repeats_unbounded(node: &Node, captures: &Captures) -> bool {
    repeats_unbounded_within(node, captures, &[])
}
