//! Lays out the search automaton for scoring, numbering the states of one attempt apart from the search loop

use super::moves::ScoreMoveTable;
use super::walk::ScoreWalk;
use crate::automaton::alphabet::Alphabet;
use crate::automaton::compile::{CompiledJob, compile};
use crate::automaton::job::AutomatonJob;
use crate::automaton::lookahead::{Lookahead, ReverseReader, reader_of, sure_lookahead};
use crate::automaton::ordered::{
    OrderedAutomaton, OrderedState, StepEvent, build_ordered, consulted_states, sure_states,
};
use crate::budget::Work;
use crate::fx::{FxHashMap, FxHashSet};
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

pub const NO_LOOP: i32 = -1;

pub struct ScoreLayout {
    pub ordered: OrderedAutomaton,
    pub alphabet: Alphabet,
    pub order: Vec<i32>,
    pub loop_index: Vec<i32>,
    pub loop_states: Vec<u32>,
    pub state_count: usize,
    pub start_loops: Vec<i32>,
    pub start_states: Vec<i32>,
    pub start_order: Vec<i32>,
    pub moves: RefCell<FxHashMap<(usize, u32), Rc<ScoreMoveTable>>>,
    pub walks: RefCell<FxHashMap<(usize, u32), Rc<ScoreWalk>>>,
    pub consulted: OnceCell<FxHashSet<u32>>,
    pub reader: OnceCell<ReverseReader>,
}

fn is_loop_state(state: &OrderedState) -> bool {
    state
        .events
        .values()
        .any(|events| events.iter().any(|event| matches!(event, StepEvent::Move { prefix: true, .. })))
}

fn raw_targets(state: &OrderedState) -> Vec<u32> {
    let mut pieces: Vec<u32> = state.events.keys().copied().collect();
    let mut targets = Vec::new();

    pieces.sort_unstable();

    for piece in pieces {
        for event in state.events.get(&piece).map(Vec::as_slice).unwrap_or(&[]) {
            if let StepEvent::Move {
                target, prefix: false, ..
            } = event
            {
                targets.push(*target);
            }
        }
    }

    targets
}

/// Numbers the states depth first along their preferred steps, giving the states of one bounded run consecutive numbers
fn renumber(targets: &[Vec<u32>], is_loop: &[bool], roots: &[u32]) -> Vec<i32> {
    let mut order = vec![-1i32; targets.len()];
    let mut stack_states = vec![0usize; targets.len()];
    let mut stack_indices = vec![0usize; targets.len()];
    let mut next = 0;

    let mut claim = |order: &mut Vec<i32>, state: usize| -> bool {
        if is_loop[state] || order[state] != -1 {
            return false;
        }

        order[state] = next;
        next += 1;
        true
    };

    let mut visit = |order: &mut Vec<i32>, root: usize| {
        if !claim(order, root) {
            return;
        }

        let mut depth = 1;

        stack_states[0] = root;
        stack_indices[0] = 0;

        while depth > 0 {
            let list = &targets[stack_states[depth - 1]];
            let index = stack_indices[depth - 1];

            if index == list.len() {
                depth -= 1;
                continue;
            }

            stack_indices[depth - 1] = index + 1;

            if !claim(order, list[index] as usize) {
                continue;
            }

            stack_states[depth] = list[index] as usize;
            stack_indices[depth] = 0;
            depth += 1;
        }
    };

    for &root in roots {
        visit(&mut order, root as usize);
    }

    for state in 0..targets.len() {
        visit(&mut order, state);
    }

    order
}

/// Lays out the search automaton, numbering the states one attempt passes through apart from the search loop
pub fn layout_of(job: &AutomatonJob) -> Work<ScoreLayout> {
    let CompiledJob { epsilon, alphabet, past } = compile(job, true)?;
    let ordered = build_ordered(&epsilon, &alphabet, &past, job.meter)?;
    let total = ordered.states.len();
    let targets: Vec<Vec<u32>> = ordered.states.iter().map(raw_targets).collect();
    let mut is_loop = vec![false; total];
    let mut loop_index = vec![NO_LOOP; total];
    let mut loop_states = Vec::new();
    let mut roots = Vec::new();
    let mut start_loops = Vec::new();
    let mut start_states = Vec::new();

    for state in 0..total {
        if !is_loop_state(&ordered.states[state]) {
            continue;
        }

        is_loop[state] = true;
        loop_index[state] = loop_states.len() as i32;
        loop_states.push(state as u32);
    }

    for &state in &loop_states {
        roots.extend_from_slice(&targets[state as usize]);
    }

    roots.extend_from_slice(&ordered.starts);

    let order = renumber(&targets, &is_loop, &roots);

    for &state in &ordered.starts {
        if is_loop[state as usize] {
            start_loops.push(loop_index[state as usize]);
        } else {
            start_states.push(order[state as usize]);
        }
    }

    let mut start_order = start_states.clone();

    start_order.sort_unstable();

    Ok(ScoreLayout {
        ordered,
        alphabet,
        order,
        loop_index,
        state_count: total - loop_states.len(),
        loop_states,
        start_loops,
        start_states,
        start_order,
        moves: RefCell::new(FxHashMap::default()),
        walks: RefCell::new(FxHashMap::default()),
        consulted: OnceCell::new(),
        reader: OnceCell::new(),
    })
}

/// The value a layout cache holds for one class of a lookahead, built the first time it is asked for
pub fn remembered<Value>(
    cache: &RefCell<FxHashMap<(usize, u32), Rc<Value>>>,
    lookahead: &Lookahead,
    klass: u32,
    build: impl FnOnce() -> Value,
) -> Rc<Value> {
    if let Some(known) = cache.borrow().get(&(lookahead.id, klass)) {
        return Rc::clone(known);
    }

    let value = Rc::new(build());

    cache.borrow_mut().insert((lookahead.id, klass), Rc::clone(&value));
    value
}

pub fn consulted_for(layout: &ScoreLayout) -> &FxHashSet<u32> {
    layout
        .consulted
        .get_or_init(|| consulted_states(&layout.ordered, &|_| true))
}

pub fn reader_for(layout: &ScoreLayout) -> &ReverseReader {
    layout
        .reader
        .get_or_init(|| reader_of(&layout.ordered, &layout.alphabet, consulted_for(layout)))
}

pub fn sure_of(layout: &ScoreLayout) -> Lookahead {
    sure_lookahead(
        layout.alphabet.piece_kinds.len(),
        sure_states(&layout.ordered, &layout.alphabet),
    )
}
