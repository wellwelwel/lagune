//! How many characters two attempts in a pair of states can read together

use super::moves::{ScoreMoveTable, entry_of};
use crate::budget::{Work, WorkMeter};
use crate::fx::FxHashMap;

#[derive(Default)]
pub struct PairTable {
    entries: FxHashMap<(u32, u32), usize>,
    lives: Vec<i32>,
    settled: Vec<bool>,
}

impl PairTable {
    fn find_pair(&self, older: u32, younger: u32) -> Option<usize> {
        self.entries.get(&(older, younger)).copied()
    }

    fn pair_of(&mut self, older: u32, younger: u32) -> usize {
        if let Some(known) = self.find_pair(older, younger) {
            return known;
        }

        let entry = self.lives.len();

        self.entries.insert((older, younger), entry);
        self.lives.push(1);
        self.settled.push(false);
        entry
    }
}

pub fn create_pairs() -> PairTable {
    PairTable::default()
}

pub fn lives_of(pairs: &PairTable, older: u32, younger: u32) -> i32 {
    pairs.find_pair(older, younger).map_or(1, |entry| pairs.lives[entry])
}

fn item_range(moves: &ScoreMoveTable, entry: usize) -> std::ops::Range<usize> {
    moves.target_offsets[entry] as usize..moves.target_offsets[entry + 1] as usize
}

/// Tells whether two attempts in a pair of states can read at least the given number of characters together
pub fn outlives(
    moves: &ScoreMoveTable,
    pairs: &mut PairTable,
    older: u32,
    younger: u32,
    required: i32,
    meter: &WorkMeter,
) -> Work<bool> {
    let entry = pairs.find_pair(older, younger);

    if let Some(entry) = entry
        && pairs.lives[entry] >= required
    {
        return Ok(true);
    }

    if entry.is_none() && required <= 1 {
        return Ok(true);
    }

    if let Some(entry) = entry
        && pairs.settled[entry]
    {
        return Ok(false);
    }

    let first = moves.entry_offsets[younger as usize] as usize;
    let last = moves.entry_offsets[younger as usize + 1] as usize;
    let mut children = 0usize;

    for young in first..last {
        if let Some(old) = entry_of(moves, older as usize, moves.entry_pieces[young]) {
            children += item_range(moves, old).len() * item_range(moves, young).len();
        }
    }

    meter.spend(1 + children)?;

    for young in first..last {
        let Some(old) = entry_of(moves, older as usize, moves.entry_pieces[young]) else {
            continue;
        };

        for old_item in item_range(moves, old) {
            for young_item in item_range(moves, young) {
                if outlives(
                    moves,
                    pairs,
                    moves.targets[old_item],
                    moves.targets[young_item],
                    required - 1,
                    meter,
                )? {
                    let pair = pairs.pair_of(older, younger);

                    pairs.lives[pair] = required;
                    return Ok(true);
                }
            }
        }
    }

    let mut longest = 0;

    for young in first..last {
        let Some(old) = entry_of(moves, older as usize, moves.entry_pieces[young]) else {
            continue;
        };

        for old_item in item_range(moves, old) {
            for young_item in item_range(moves, young) {
                longest = longest.max(lives_of(pairs, moves.targets[old_item], moves.targets[young_item]));
            }
        }
    }

    let settled_entry = pairs.pair_of(older, younger);

    pairs.lives[settled_entry] = 1 + longest;
    pairs.settled[settled_entry] = true;
    Ok(false)
}
