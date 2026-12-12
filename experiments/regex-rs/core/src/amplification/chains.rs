//! Runs of states that read one class in a row

use super::walk::{GAIN, SHIFT, ScoreGroups, ScoreWalk, source_end};

fn is_chain(groups: &ScoreGroups, group: usize) -> bool {
    groups.kinds[group] == SHIFT && groups.targets[group] == groups.sources[group] + 1
}

fn shares_piece(walk: &ScoreWalk, left: i32, right: i32) -> bool {
    let (left, right, count) = (left as usize, right as usize, walk.piece_count);

    (0..count).any(|piece| walk.piece_sets[left * count + piece] == 1 && walk.piece_sets[right * count + piece] == 1)
}

fn starts_attempt(walk: &ScoreWalk, pieces: i32) -> bool {
    let groups = &walk.groups;

    (0..groups.count).any(|group| groups.kinds[group] == GAIN && shares_piece(walk, groups.pieces[group], pieces))
}

fn splits_chain(walk: &ScoreWalk, chain: usize) -> bool {
    let groups = &walk.groups;
    let first = groups.sources[chain];
    let last = first + groups.lengths[chain];

    (0..groups.count).any(|group| {
        group != chain
            && groups.kinds[group] != GAIN
            && groups.sources[group] <= last
            && source_end(groups, group) > first
            && shares_piece(walk, groups.pieces[group], groups.pieces[chain])
    })
}

pub fn chain_ranges(walk: &ScoreWalk, keep: impl Fn(usize) -> bool) -> Vec<i32> {
    let groups = &walk.groups;
    let mut ranges = Vec::new();

    for group in 0..groups.count {
        if is_chain(groups, group) && keep(group) {
            ranges.push(groups.sources[group]);
            ranges.push(groups.sources[group] + groups.lengths[group] + 1);
        }
    }

    ranges
}

/// Lists the runs of states that read one class in a row and that no new attempt can start within
pub fn quiet_ranges(walk: &ScoreWalk) -> Vec<i32> {
    chain_ranges(walk, |group| !starts_attempt(walk, walk.groups.pieces[group]))
}

/// Lists the runs of states that read one class in a row and never split on it
pub fn steady_ranges(walk: &ScoreWalk) -> Vec<i32> {
    chain_ranges(walk, |group| !splits_chain(walk, group))
}
