use super::epsilon::EpsilonAutomaton;
use super::kinds::{EXTRA_WORD, LINE, OTHER, WORD, mask_of};
use crate::fx::FxHashMap;
use crate::syntax::codeset::{CodeSet, lower_bound, subtract};
use crate::syntax::unicode::{basic_word, line_terminators, word_set};
use std::rc::Rc;

pub struct Alphabet {
    pub piece_sets: Vec<CodeSet>,
    pub piece_kinds: Vec<u32>,
    pub set_pieces: Vec<Vec<u32>>,
    pub set_kinds: Vec<u32>,
}

fn kind_sets(automaton: &EpsilonAutomaton) -> Vec<(CodeSet, u32)> {
    let uses = |kind: u32| automaton.kinds & mask_of(kind) != 0;
    let mut sets = Vec::new();

    if uses(LINE) {
        sets.push((line_terminators(), LINE));
    }

    if uses(EXTRA_WORD) {
        sets.push((subtract(&word_set(true, true), &basic_word()), EXTRA_WORD));
    }

    if uses(WORD) {
        sets.push((basic_word(), WORD));
    }

    sets
}

/// Splits the universe into the coarsest pieces that every consumed set and every assertion kind respects
pub fn partition_alphabet(automaton: &EpsilonAutomaton) -> Alphabet {
    let kinds = kind_sets(automaton);
    let sets: Vec<&CodeSet> = automaton.sets.iter().chain(kinds.iter().map(|(set, _)| set)).collect();
    let mut boundaries: Vec<u32> = vec![0, automaton.universe[1]];

    for set in &sets {
        boundaries.extend_from_slice(set);
    }

    boundaries.sort_unstable();
    boundaries.dedup();

    let mut members: Vec<Vec<u32>> = vec![Vec::new(); boundaries.len() - 1];

    for (index, set) in sets.iter().enumerate() {
        for range in set.chunks_exact(2) {
            let last = lower_bound(&boundaries, range[1]);

            for segment in members.iter_mut().take(last).skip(lower_bound(&boundaries, range[0])) {
                segment.push(index as u32);
            }
        }
    }

    let own_sets = automaton.sets.len() as u32;
    let mut piece_ids: FxHashMap<Vec<u32>, usize> = FxHashMap::default();
    let mut piece_sets: Vec<Vec<u32>> = Vec::new();
    let mut piece_kinds = Vec::new();
    let mut set_pieces: Vec<Vec<u32>> = vec![Vec::new(); automaton.sets.len()];

    for (segment, owners) in members.into_iter().enumerate() {
        let start = boundaries[segment];
        let end = boundaries[segment + 1];

        if let Some(&known) = piece_ids.get(&owners) {
            let set = &mut piece_sets[known];

            if set.last() == Some(&start) {
                *set.last_mut().expect("a boundary") = end;
            } else {
                set.extend_from_slice(&[start, end]);
            }

            continue;
        }

        let piece = piece_sets.len() as u32;
        let kind_owner = owners.iter().find(|&&owner| owner >= own_sets);

        piece_sets.push(vec![start, end]);
        piece_kinds.push(kind_owner.map_or(OTHER, |&owner| kinds[(owner - own_sets) as usize].1));

        for &owner in &owners {
            if owner < own_sets {
                set_pieces[owner as usize].push(piece);
            }
        }

        piece_ids.insert(owners, piece as usize);
    }

    let set_kinds = set_pieces
        .iter()
        .map(|pieces| pieces.iter().fold(0, |mask, &piece| mask | mask_of(piece_kinds[piece as usize])))
        .collect();

    Alphabet {
        piece_sets: piece_sets.into_iter().map(Rc::from).collect(),
        piece_kinds,
        set_pieces,
        set_kinds,
    }
}
