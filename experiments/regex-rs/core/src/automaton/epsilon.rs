//! Compiles an oriented tree into an ordered ε-automaton

use super::job::{AutomatonJob, Direction, JobScope};
use super::kinds::{BOUNDARY, EXTRA_WORD, KINDS, LINE, OTHER, WORD, is_line_test, mask_of};
use super::shape::shape_of;
use crate::budget::{Work, WorkMeter};
use crate::fx::FxHashMap;
use crate::syntax::codeset::{CodeSet, range_set};
use crate::syntax::tree::{
    Assertion, Captures, Node, NodeRef, alternation_of, can_match_empty, char_node, empty_node, reverse_node,
    some_node,
};
use crate::syntax::unicode::universe_limit;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub enum Transition {
    Split(Vec<u32>),
    Assert {
        assertion: Assertion,
        target: u32,
    },
    Consume {
        set: u32,
        target: u32,
        context: u32,
        certain: bool,
        prefix: bool,
    },
    Enter {
        loop_id: u32,
        target: u32,
    },
    Exit {
        loop_id: u32,
        target: u32,
    },
    Doubt {
        target: u32,
    },
    Invoke {
        look: u32,
        target: u32,
    },
    Recall {
        look: u32,
        tracked: u32,
        negative: bool,
        target: u32,
    },
    Recalled {
        tracked: u32,
    },
    Gate {
        look: u32,
        negative: bool,
        target: u32,
    },
    Accept,
    Success {
        context: u32,
    },
    Dead,
}

pub struct SeparateLook {
    pub body: NodeRef,
    pub direction: Direction,
}

pub struct GateLook {
    pub start: u32,
    pub context: u32,
    pub depth: u32,
}

pub struct EpsilonAutomaton {
    pub transitions: Vec<Transition>,
    pub start: u32,
    pub start_kinds: Vec<u32>,
    pub sets: Vec<CodeSet>,
    pub looks: Vec<SeparateLook>,
    pub gates: Vec<GateLook>,
    pub recalls: Vec<u32>,
    pub kinds: u32,
    pub universe: CodeSet,
}

#[derive(Clone, Copy)]
struct BuildScope {
    context: u32,
    certain: bool,
}

type Fragment = (u32, u32);

struct Builder<'a> {
    transitions: Vec<Transition>,
    set_ids: FxHashMap<CodeSet, u32>,
    sets: Vec<CodeSet>,
    loops: u32,
    contexts: u32,
    looks: Vec<SeparateLook>,
    gates: Vec<GateLook>,
    captures: &'a Captures,
    direction: Direction,
    keeps_lines: bool,
    copying: Vec<u32>,
    universe: CodeSet,
    recalling: bool,
    recalls: Vec<u32>,
    meter: &'a WorkMeter,
}

impl Builder<'_> {
    fn add_state(&mut self) -> Work<u32> {
        self.transitions.push(Transition::Dead);
        self.meter.spend(1)?;
        Ok(self.transitions.len() as u32 - 1)
    }

    fn link(&mut self, state: u32, transition: Transition) {
        self.transitions[state as usize] = transition;
    }

    fn set_id(&mut self, set: &CodeSet) -> u32 {
        if let Some(&known) = self.set_ids.get(set) {
            return known;
        }

        self.sets.push(Rc::clone(set));
        self.set_ids.insert(Rc::clone(set), self.sets.len() as u32 - 1);
        self.sets.len() as u32 - 1
    }

    fn empty_fragment(&mut self) -> Work<Fragment> {
        let state = self.add_state()?;

        Ok((state, state))
    }

    fn consume_fragment(&mut self, set: &CodeSet, scope: BuildScope) -> Work<Fragment> {
        let start = self.add_state()?;
        let end = self.add_state()?;
        let set = self.set_id(set);

        self.link(
            start,
            Transition::Consume {
                set,
                target: end,
                context: scope.context,
                certain: scope.certain,
                prefix: false,
            },
        );
        Ok((start, end))
    }

    fn chain(&mut self, fragments: &[Fragment]) -> Fragment {
        for index in 1..fragments.len() {
            self.link(fragments[index - 1].1, Transition::Split(vec![fragments[index].0]));
        }

        (fragments[0].0, fragments[fragments.len() - 1].1)
    }

    fn sequence_fragment(&mut self, items: &[NodeRef], scope: BuildScope) -> Work<Fragment> {
        if items.is_empty() {
            return self.empty_fragment();
        }

        let fragments = items
            .iter()
            .map(|item| self.build_node(item, scope))
            .collect::<Work<Vec<_>>>()?;

        Ok(self.chain(&fragments))
    }

    fn alternation_fragment(&mut self, branches: &[NodeRef], scope: BuildScope) -> Work<Fragment> {
        let fragments = branches
            .iter()
            .map(|branch| self.build_node(branch, scope))
            .collect::<Work<Vec<_>>>()?;
        let start = self.add_state()?;
        let end = self.add_state()?;

        self.link(start, Transition::Split(fragments.iter().map(|&(branch_start, _)| branch_start).collect()));

        for &(_, branch_end) in &fragments {
            self.link(branch_end, Transition::Split(vec![end]));
        }

        Ok((start, end))
    }

    fn star_fragment(&mut self, body: &NodeRef, lazy: bool, scope: BuildScope) -> Work<Fragment> {
        let (body_start, body_end) = self.build_node(body, scope)?;
        let loop_id = self.loops;
        let start = self.add_state()?;
        let entry = self.add_state()?;
        let leave = self.add_state()?;
        let end = self.add_state()?;

        self.loops += 1;
        self.link(start, Transition::Split(if lazy { vec![leave, entry] } else { vec![entry, leave] }));
        self.link(entry, Transition::Enter { loop_id, target: body_start });
        self.link(body_end, Transition::Split(vec![start]));
        self.link(leave, Transition::Exit { loop_id, target: end });
        Ok((start, end))
    }

    fn plus_fragment(&mut self, body: &NodeRef, lazy: bool, scope: BuildScope) -> Work<Fragment> {
        let (body_start, body_end) = self.build_node(body, scope)?;
        let loop_id = self.loops;
        let again = self.add_state()?;
        let leave = self.add_state()?;
        let end = self.add_state()?;

        self.loops += 1;
        self.link(body_end, Transition::Split(if lazy { vec![leave, again] } else { vec![again, leave] }));
        self.link(again, Transition::Enter { loop_id, target: body_start });
        self.link(leave, Transition::Exit { loop_id, target: end });
        Ok((body_start, end))
    }

    fn optional_iteration(&mut self, (body_start, body_end): Fragment, next: u32, end: u32, lazy: bool) -> Work<u32> {
        let loop_id = self.loops;
        let start = self.add_state()?;
        let entry = self.add_state()?;

        self.loops += 1;
        self.link(start, Transition::Split(if lazy { vec![end, entry] } else { vec![entry, end] }));
        self.link(entry, Transition::Enter { loop_id, target: body_start });
        self.link(body_end, Transition::Exit { loop_id, target: next });
        Ok(start)
    }

    fn nested_optional(&mut self, body: &NodeRef, depth: f64, lazy: bool, scope: BuildScope) -> Work<Fragment> {
        let end = self.add_state()?;
        let mut start = end;
        let mut level = 0.0;

        while level < depth {
            let fragment = self.build_node(body, scope)?;

            start = self.optional_iteration(fragment, start, end, lazy)?;
            level += 1.0;
        }

        Ok((start, end))
    }

    fn repeat_fragment(&mut self, body: &NodeRef, min: f64, max: f64, lazy: bool, scope: BuildScope) -> Work<Fragment> {
        if max == 0.0 {
            return self.empty_fragment();
        }

        if min == 0.0 && max == f64::INFINITY {
            return self.star_fragment(body, lazy, scope);
        }

        if min == 1.0 && max == f64::INFINITY {
            return self.plus_fragment(body, lazy, scope);
        }

        self.meter.ensure_affordable(if max == f64::INFINITY { min } else { max })?;

        let mut fragments = Vec::with_capacity(min as usize + 1);

        for _ in 0..min as usize {
            fragments.push(self.build_node(body, scope)?);
        }

        if min == max {
            return Ok(self.chain(&fragments));
        }

        let rest = if max == f64::INFINITY {
            self.star_fragment(body, lazy, scope)?
        } else {
            self.nested_optional(body, max - min, lazy, scope)?
        };

        fragments.push(rest);
        Ok(self.chain(&fragments))
    }

    fn assertion_fragment(&mut self, assertion: Assertion) -> Work<Fragment> {
        if is_line_test(assertion.test) && !self.keeps_lines {
            return self.empty_fragment();
        }

        let start = self.add_state()?;
        let end = self.add_state()?;

        self.link(start, Transition::Assert { assertion, target: end });
        Ok((start, end))
    }

    fn is_inline(&self, behind: bool) -> bool {
        behind == (self.direction == Direction::Backward)
    }

    fn is_recalled(&self, body: &Node) -> bool {
        self.recalling && is_plain(body)
    }

    fn is_regular(&self, node: &Node) -> bool {
        !some_node(node, &mut |inner| match inner {
            Node::Backreference(_) | Node::Uncertain(_) => true,
            Node::Look { behind, body, .. } => !self.is_inline(*behind) && !self.is_recalled(body),
            _ => false,
        })
    }

    fn recall_fragment(&mut self, behind: bool, negative: bool, body: &NodeRef, (start, end): Fragment) -> Work<Fragment> {
        let look = self.looks.len() as u32;

        self.looks.push(SeparateLook {
            body: reverse_node(body),
            direction: if behind { Direction::Backward } else { Direction::Forward },
        });

        if !self.is_recalled(body) {
            self.link(start, Transition::Invoke { look, target: end });
            return Ok((start, end));
        }

        let tracked = self.recalls.len() as u32;
        let (body_start, body_end) = self.build_node(
            body,
            BuildScope {
                context: 0,
                certain: true,
            },
        )?;

        self.recalls.push(body_start);
        self.link(body_end, Transition::Recalled { tracked });
        self.link(
            start,
            Transition::Recall {
                look,
                tracked,
                negative,
                target: end,
            },
        );
        Ok((start, end))
    }

    fn look_fragment(&mut self, behind: bool, negative: bool, body: &NodeRef, scope: BuildScope) -> Work<Fragment> {
        let start = self.add_state()?;
        let end = self.add_state()?;

        if !self.is_inline(behind) {
            return self.recall_fragment(behind, negative, body, (start, end));
        }

        self.contexts += 1;

        let context = self.contexts;
        let nested = self.gates.len();
        let (body_start, body_end) = self.build_node(
            body,
            BuildScope {
                context,
                certain: scope.certain,
            },
        )?;
        let resume = self.add_state()?;

        self.link(body_end, Transition::Success { context });
        self.link(start, Transition::Split(vec![body_start, resume]));

        if !self.is_regular(body) {
            self.link(resume, Transition::Doubt { target: end });
            return Ok((start, end));
        }

        let depth = 1 + self.gates[nested..].iter().map(|gate| gate.depth).max().unwrap_or(0);
        let look = self.gates.len() as u32;

        self.link(resume, Transition::Gate { look, negative, target: end });
        self.gates.push(GateLook {
            start: body_start,
            context,
            depth,
        });
        Ok((start, end))
    }

    fn uncertain_fragment(&mut self, body: &NodeRef, scope: BuildScope) -> Work<Fragment> {
        let start = self.add_state()?;
        let (body_start, body_end) = self.build_node(
            body,
            BuildScope {
                certain: false,
                ..scope
            },
        )?;

        self.link(start, Transition::Doubt { target: body_start });
        Ok((start, body_end))
    }

    fn orient(&self, body: &NodeRef) -> NodeRef {
        match self.direction {
            Direction::Forward => Rc::clone(body),
            Direction::Backward => reverse_node(body),
        }
    }

    fn backreference_fragment(&mut self, captures: &[u32], scope: BuildScope) -> Work<Fragment> {
        if captures.iter().any(|index| self.copying.contains(index)) {
            let anything = Rc::new(Node::Repeat {
                body: char_node(Rc::clone(&self.universe)),
                min: 0.0,
                max: f64::INFINITY,
                lazy: false,
            });

            return self.uncertain_fragment(&anything, scope);
        }

        let bodies = captures
            .iter()
            .map(|index| self.orient(&self.captures.get(index).cloned().unwrap_or_else(empty_node)))
            .collect();
        let copy = alternation_of(bodies);
        let guarded = if can_match_empty(&copy) {
            copy
        } else {
            Rc::new(Node::Alternation(vec![copy, empty_node()]))
        };

        self.copying.extend_from_slice(captures);

        let fragment = self.uncertain_fragment(&guarded, scope);

        self.copying.truncate(self.copying.len() - captures.len());
        fragment
    }

    fn build_node(&mut self, node: &NodeRef, scope: BuildScope) -> Work<Fragment> {
        match &**node {
            Node::Empty => self.empty_fragment(),
            Node::Char(set) => self.consume_fragment(set, scope),
            Node::Sequence(items) => self.sequence_fragment(items, scope),
            Node::Alternation(branches) => self.alternation_fragment(branches, scope),
            Node::Repeat { body, min, max, lazy } => self.repeat_fragment(body, *min, *max, *lazy, scope),
            Node::Assertion(assertion) => self.assertion_fragment(*assertion),
            Node::Look { behind, negative, body } => self.look_fragment(*behind, *negative, body, scope),
            Node::Backreference(captures) => self.backreference_fragment(captures, scope),
            Node::Uncertain(body) => self.uncertain_fragment(body, scope),
        }
    }

    fn search_loop(&mut self, body_start: u32) -> Work<u32> {
        let loop_id = self.loops;
        let start = self.add_state()?;
        let entry = self.add_state()?;
        let step = self.add_state()?;
        let leave = self.add_state()?;
        let universe = Rc::clone(&self.universe);
        let set = self.set_id(&universe);

        self.loops += 1;
        self.link(start, Transition::Split(vec![leave, entry]));
        self.link(entry, Transition::Enter { loop_id, target: step });
        self.link(
            step,
            Transition::Consume {
                set,
                target: start,
                context: 0,
                certain: true,
                prefix: true,
            },
        );
        self.link(leave, Transition::Exit { loop_id, target: body_start });
        Ok(start)
    }
}

fn is_plain(node: &Node) -> bool {
    !some_node(node, &mut |inner| {
        matches!(inner, Node::Backreference(_) | Node::Uncertain(_) | Node::Look { .. })
    })
}

fn kinds_in_use(transitions: &[Transition]) -> u32 {
    let mut mask = mask_of(BOUNDARY) | mask_of(OTHER);

    for transition in transitions {
        let Transition::Assert { assertion, .. } = transition else {
            continue;
        };
        let line_anchor = is_line_test(assertion.test);

        if line_anchor && assertion.multiline {
            mask |= mask_of(LINE);
        }

        if !line_anchor {
            mask |= mask_of(WORD);
        }

        if !line_anchor && assertion.unicode_word {
            mask |= mask_of(EXTRA_WORD);
        }
    }

    mask
}

fn starts_anywhere(job: &AutomatonJob) -> bool {
    job.scope == JobScope::Submatch || (job.scope == JobScope::Search && job.flags.sticky)
}

/// Compiles an oriented tree into an ordered ε-automaton for its scope, keeping the bodies of lookbehinds to track when recalling
pub fn build_epsilon(job: &AutomatonJob, recalling: bool) -> Work<EpsilonAutomaton> {
    let shape = shape_of(job);
    let mut builder = Builder {
        transitions: Vec::new(),
        set_ids: FxHashMap::default(),
        sets: Vec::new(),
        loops: 0,
        contexts: 0,
        looks: Vec::new(),
        gates: Vec::new(),
        captures: &job.captures,
        direction: job.direction,
        keeps_lines: shape.keeps_lines,
        copying: Vec::new(),
        universe: range_set(0, universe_limit(job.flags.unicode)),
        recalling,
        recalls: Vec::new(),
        meter: job.meter,
    };
    let (body_start, body_end) = builder.build_node(
        &job.root,
        BuildScope {
            context: 0,
            certain: true,
        },
    )?;

    builder.link(
        body_end,
        if shape.trails {
            Transition::Success { context: 0 }
        } else {
            Transition::Accept
        },
    );

    let start = if shape.searches {
        builder.search_loop(body_start)?
    } else {
        body_start
    };
    let kinds = kinds_in_use(&builder.transitions);
    let start_kinds = if starts_anywhere(job) {
        KINDS.iter().copied().filter(|&kind| kinds & mask_of(kind) != 0).collect()
    } else {
        vec![BOUNDARY]
    };

    Ok(EpsilonAutomaton {
        transitions: builder.transitions,
        start,
        start_kinds,
        sets: builder.sets,
        looks: builder.looks,
        gates: builder.gates,
        recalls: builder.recalls,
        kinds,
        universe: builder.universe,
    })
}
