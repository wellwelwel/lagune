//! What the matcher remembers of the text it already read: the kind of the last character, and which recalled lookbehind bodies it ends with

use super::alphabet::Alphabet;
use super::epsilon::{EpsilonAutomaton, Transition};
use super::kinds::{ALL_KINDS, BOUNDARY, KINDS, allowed_after, mask_of};
use crate::fx::{FxHashMap, FxHashSet};

const PAST_LIMIT: usize = 256;

pub struct Past {
    pub recalling: bool,
    pub kinds: Vec<u32>,
    pub next: Vec<u32>,
    pub pieces: usize,
    pub holds: Vec<Vec<u32>>,
    pub starts: Vec<u32>,
    pub forgotten: u32,
}

#[derive(Clone, Copy)]
struct RecallItem {
    state: u32,
    allowed: u32,
}

fn starts_at_beginning(automaton: &EpsilonAutomaton) -> bool {
    automaton.start_kinds == [BOUNDARY]
}

fn close_over(automaton: &EpsilonAutomaton, seeds: Vec<RecallItem>, kind: u32) -> (Vec<RecallItem>, Vec<u32>) {
    let mut seen = FxHashSet::default();
    let mut items = Vec::new();
    let mut holds = vec![0u32; automaton.recalls.len()];
    let mut pending = seeds;

    while let Some(item) = pending.pop() {
        if item.allowed == 0 {
            continue;
        }

        let key = item.state as u64 * (ALL_KINDS as u64 + 1) + item.allowed as u64;

        if !seen.insert(key) {
            continue;
        }

        match &automaton.transitions[item.state as usize] {
            Transition::Split(targets) => {
                pending.extend(targets.iter().map(|&target| RecallItem {
                    state: target,
                    allowed: item.allowed,
                }));
            }
            Transition::Assert { assertion, target } => pending.push(RecallItem {
                state: *target,
                allowed: item.allowed
                    & allowed_after(assertion.test, assertion.multiline, assertion.unicode_word, kind),
            }),
            Transition::Enter { target, .. } | Transition::Exit { target, .. } => pending.push(RecallItem {
                state: *target,
                allowed: item.allowed,
            }),
            Transition::Consume { .. } => items.push(item),
            Transition::Recalled { tracked } => holds[*tracked as usize] |= item.allowed,
            _ => {}
        }
    }

    (items, holds)
}

/// A past that remembers only the kind of the last character read
pub fn kind_past(automaton: &EpsilonAutomaton, alphabet: &Alphabet) -> Past {
    Past {
        recalling: false,
        kinds: KINDS.to_vec(),
        next: KINDS.iter().flat_map(|_| alphabet.piece_kinds.iter().copied()).collect(),
        pieces: alphabet.piece_kinds.len(),
        holds: KINDS.iter().map(|_| Vec::new()).collect(),
        starts: automaton.start_kinds.clone(),
        forgotten: 0,
    }
}

/// Maps a past state to the plain state that keeps only the kind of its last character
#[inline]
pub fn forget(past: &Past, state: u32) -> u32 {
    if state >= past.forgotten {
        state
    } else {
        past.forgotten + past.kinds[state as usize]
    }
}

/// Tracks which recalled bodies the text read so far ends with, per kind of the next character, or None once the tracking outgrows its budget
pub fn recall_past(automaton: &EpsilonAutomaton, alphabet: &Alphabet) -> Option<Past> {
    let pieces = alphabet.piece_kinds.len();
    let members: Vec<FxHashSet<u32>> = alphabet
        .set_pieces
        .iter()
        .map(|list| list.iter().copied().collect())
        .collect();
    let restarts: Vec<RecallItem> = automaton
        .recalls
        .iter()
        .map(|&state| RecallItem {
            state,
            allowed: ALL_KINDS,
        })
        .collect();
    let mut ids: FxHashMap<(u32, Vec<u32>, Vec<u64>), u32> = FxHashMap::default();
    let mut kinds: Vec<u32> = Vec::new();
    let mut item_sets: Vec<Vec<RecallItem>> = Vec::new();
    let mut holds: Vec<Vec<u32>> = Vec::new();
    let mut next: Vec<u32> = Vec::new();

    let mut intern = |kind: u32, mut seeds: Vec<RecallItem>, kinds: &mut Vec<u32>, item_sets: &mut Vec<Vec<RecallItem>>, holds: &mut Vec<Vec<u32>>| -> Option<u32> {
        seeds.extend_from_slice(&restarts);

        let (items, closed_holds) = close_over(automaton, seeds, kind);
        let mut listed: Vec<u64> = items
            .iter()
            .map(|item| item.state as u64 * (ALL_KINDS as u64 + 1) + item.allowed as u64)
            .collect();

        listed.sort_unstable();

        let key = (kind, closed_holds.clone(), listed);

        if let Some(&known) = ids.get(&key) {
            return Some(known);
        }

        if kinds.len() >= PAST_LIMIT {
            return None;
        }

        ids.insert(key, kinds.len() as u32);
        kinds.push(kind);
        item_sets.push(items);
        holds.push(closed_holds);
        Some(kinds.len() as u32 - 1)
    };

    let advance = |items: &[RecallItem], piece: usize| -> Vec<RecallItem> {
        items
            .iter()
            .filter_map(|item| match &automaton.transitions[item.state as usize] {
                Transition::Consume { set, target, .. }
                    if item.allowed & mask_of(alphabet.piece_kinds[piece]) != 0
                        && members[*set as usize].contains(&(piece as u32)) =>
                {
                    Some(RecallItem {
                        state: *target,
                        allowed: ALL_KINDS,
                    })
                }
                _ => None,
            })
            .collect()
    };

    intern(BOUNDARY, Vec::new(), &mut kinds, &mut item_sets, &mut holds);

    let mut head = 0;

    while head < kinds.len() {
        for piece in 0..pieces {
            let seeds = advance(&item_sets[head], piece);
            let target = intern(alphabet.piece_kinds[piece], seeds, &mut kinds, &mut item_sets, &mut holds)?;

            next.push(target);
        }

        head += 1;
    }

    let forgotten = kinds.len() as u32;

    for _ in KINDS {
        next.extend(alphabet.piece_kinds.iter().map(|&kind| forgotten + kind));
    }

    let starts = if starts_at_beginning(automaton) {
        vec![0]
    } else {
        (0..forgotten).collect()
    };

    kinds.extend_from_slice(&KINDS);
    holds.extend(KINDS.iter().map(|_| vec![0; automaton.recalls.len()]));

    Some(Past {
        recalling: true,
        kinds,
        next,
        pieces,
        holds,
        starts,
        forgotten,
    })
}
