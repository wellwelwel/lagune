use super::job::{AutomatonJob, JobScope};
use super::kinds::is_line_test;
use crate::syntax::tree::{AssertionTest, Node, some_node};

pub struct AutomatonShape {
    pub searches: bool,
    pub trails: bool,
    pub keeps_lines: bool,
}

fn is_line_assertion(node: &Node) -> bool {
    matches!(node, Node::Assertion(assertion) if is_line_test(assertion.test))
}

fn line_assertion_in_middle(node: &Node, is_begin: bool, is_end: bool) -> bool {
    match node {
        Node::Alternation(branches) => branches
            .iter()
            .any(|branch| line_assertion_in_middle(branch, is_begin, is_end)),
        Node::Sequence(items) => items.iter().enumerate().any(|(index, item)| {
            line_assertion_in_middle(item, is_begin && index == 0, is_end && index == items.len() - 1)
        }),
        Node::Repeat { body, .. } | Node::Look { body, .. } | Node::Uncertain(body) => {
            line_assertion_in_middle(body, false, false)
        }
        Node::Assertion(assertion) => match assertion.test {
            AssertionTest::Begin => !is_begin,
            AssertionTest::End => !is_end,
            _ => false,
        },
        _ => false,
    }
}

fn every_edge(node: &Node, at_start: bool, predicate: &dyn Fn(&Node) -> bool) -> bool {
    match node {
        Node::Alternation(branches) => branches.iter().all(|branch| every_edge(branch, at_start, predicate)),
        Node::Sequence(items) => {
            !items.is_empty() && every_edge(if at_start { &items[0] } else { &items[items.len() - 1] }, at_start, predicate)
        }
        Node::Empty => false,
        _ => predicate(node),
    }
}

fn strict_line(test: AssertionTest) -> impl Fn(&Node) -> bool {
    move |node| matches!(node, Node::Assertion(assertion) if assertion.test == test && !assertion.multiline)
}

fn any_line(test: AssertionTest) -> impl Fn(&Node) -> bool {
    move |node| matches!(node, Node::Assertion(assertion) if assertion.test == test)
}

fn not_line(test: AssertionTest) -> impl Fn(&Node) -> bool {
    move |node| !matches!(node, Node::Assertion(assertion) if assertion.test == test)
}

/// Decides whether the search loop wraps the pattern and whether its line anchors must stay explicit
fn anchoring(root: &Node, sticky: bool) -> AutomatonShape {
    let searches = !sticky && !every_edge(root, true, &strict_line(AssertionTest::Begin));
    let trails = !every_edge(root, false, &strict_line(AssertionTest::End));
    let multiline_anchor = some_node(root, &mut |node| {
        matches!(node, Node::Assertion(assertion) if is_line_test(assertion.test) && assertion.multiline)
    });
    let any_anchor = some_node(root, &mut is_line_assertion);
    let ragged = (!every_edge(root, true, &any_line(AssertionTest::Begin))
        && !every_edge(root, true, &not_line(AssertionTest::Begin)))
        || (!every_edge(root, false, &any_line(AssertionTest::End))
            && !every_edge(root, false, &not_line(AssertionTest::End)));
    let keeps_lines =
        sticky || multiline_anchor || (any_anchor && (line_assertion_in_middle(root, true, true) || ragged));

    AutomatonShape {
        searches,
        trails,
        keeps_lines,
    }
}

pub fn shape_of(job: &AutomatonJob) -> AutomatonShape {
    match job.scope {
        JobScope::Submatch => AutomatonShape {
            searches: false,
            trails: true,
            keeps_lines: true,
        },
        JobScope::Search => anchoring(&job.root, job.flags.sticky),
        JobScope::WholeMatch => AutomatonShape {
            searches: false,
            trails: false,
            ..anchoring(&job.root, false)
        },
    }
}
