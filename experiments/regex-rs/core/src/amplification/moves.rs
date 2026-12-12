//! Where the surviving steps of every state lead for one class of the input that follows

use super::layout::{NO_LOOP, ScoreLayout, remembered};
use crate::automaton::lookahead::{Lookahead, runs_in_order};
use crate::automaton::ordered::{OrderedState, StepEvent};
use std::rc::Rc;

pub struct ScoreMoveTable {
    pub entry_offsets: Vec<u32>,
    pub entry_pieces: Vec<u32>,
    pub target_offsets: Vec<u32>,
    pub targets: Vec<u32>,
    pub loop_offsets: Vec<u32>,
    pub loop_pieces: Vec<u32>,
    pub loop_targets: Vec<u32>,
}

/// Lists where the surviving steps of every state lead for one class of the input that follows, the search loop's own step apart
fn table_of(states: &[OrderedState], lookahead: &Lookahead, klass: u32) -> ScoreMoveTable {
    let mut entry_offsets = vec![0u32; states.len() + 1];
    let mut loop_offsets = vec![0u32; states.len() + 1];
    let mut entry_pieces = Vec::new();
    let mut target_offsets = vec![0u32];
    let mut targets = Vec::new();
    let mut loop_pieces = Vec::new();
    let mut loop_targets = Vec::new();
    let mut blocked = Vec::new();

    for (index, state) in states.iter().enumerate() {
        for (&piece, events) in &state.events {
            let current = lookahead.back[klass as usize * lookahead.pieces + piece as usize] as usize;
            let first = targets.len();
            let mut loop_target = NO_LOOP;

            blocked.clear();

            for event in events {
                if !runs_in_order(event, lookahead, current, klass as usize, &mut blocked) {
                    continue;
                }

                let StepEvent::Move { target, prefix, .. } = event else {
                    continue;
                };

                if !prefix {
                    targets.push(*target);
                } else if loop_target == NO_LOOP {
                    loop_target = *target as i32;
                }
            }

            if targets.len() > first {
                entry_pieces.push(piece);
                target_offsets.push(targets.len() as u32);
            }

            if loop_target != NO_LOOP {
                loop_pieces.push(piece);
                loop_targets.push(loop_target as u32);
            }
        }

        entry_offsets[index + 1] = entry_pieces.len() as u32;
        loop_offsets[index + 1] = loop_pieces.len() as u32;
    }

    ScoreMoveTable {
        entry_offsets,
        entry_pieces,
        target_offsets,
        targets,
        loop_offsets,
        loop_pieces,
        loop_targets,
    }
}

pub fn moves_of(layout: &ScoreLayout, lookahead: &Lookahead, klass: u32) -> Rc<ScoreMoveTable> {
    remembered(&layout.moves, lookahead, klass, || {
        table_of(&layout.ordered.states, lookahead, klass)
    })
}

pub fn state_count_of(moves: &ScoreMoveTable) -> usize {
    moves.entry_offsets.len() - 1
}

pub fn targets_start(moves: &ScoreMoveTable, state: usize) -> usize {
    moves.target_offsets[moves.entry_offsets[state] as usize] as usize
}

pub fn targets_end(moves: &ScoreMoveTable, state: usize) -> usize {
    moves.target_offsets[moves.entry_offsets[state + 1] as usize] as usize
}

pub fn entry_of(moves: &ScoreMoveTable, state: usize, piece: u32) -> Option<usize> {
    (moves.entry_offsets[state] as usize..moves.entry_offsets[state + 1] as usize)
        .find(|&entry| moves.entry_pieces[entry] == piece)
}
