//! Bounds a search's score by the attempts that fit at once times the paths one attempt holds

use super::chains::chain_ranges;
use super::layout::ScoreLayout;
use super::moves::{ScoreMoveTable, entry_of, moves_of, state_count_of, targets_end, targets_start};
use super::pairs::{create_pairs, lives_of, outlives};
use super::spread::{ScoreScratch, advance_into, create_scratch, push_path, spread_into};
use super::sweep::{blind_representatives_into, gains_into, reset_slots, sort_events, sweep_every, sweep_pieces};
use super::vectors::{quieten_slot, start_value, total_of};
use super::walk::{GAIN, ScoreWalk, walk_of};
use crate::automaton::intern::RunTable;
use crate::automaton::kinds::KIND_COUNT;
use crate::automaton::lookahead::Lookahead;
use crate::budget::{Work, WorkMeter};
use crate::fx::FxIndexMap;

const ATTEMPT_FRONTIERS: usize = 20_000;

const HORIZON: i32 = 64;

type Opening = FxIndexMap<u32, Vec<u32>>;

fn depths_of(moves: &ScoreMoveTable, roots: &[u32]) -> Option<Vec<i32>> {
    let targets = &moves.targets;
    let size = state_count_of(moves);
    let mut depth = vec![-1i32; size];
    let mut open = vec![false; size];
    let mut stack_states = vec![0usize; size];
    let mut stack_slots = vec![0usize; size];

    for &root in roots {
        let root = root as usize;

        if depth[root] != -1 {
            continue;
        }

        let mut height = 1;

        stack_states[0] = root;
        stack_slots[0] = targets_start(moves, root);
        open[root] = true;

        while height > 0 {
            let state = stack_states[height - 1];
            let slot = stack_slots[height - 1];

            if slot < targets_end(moves, state) {
                let target = targets[slot] as usize;

                stack_slots[height - 1] = slot + 1;

                if open[target] {
                    return None;
                }

                if depth[target] != -1 {
                    continue;
                }

                open[target] = true;
                stack_states[height] = target;
                stack_slots[height] = targets_start(moves, target);
                height += 1;
                continue;
            }

            let mut deepest = 0;

            for edge in targets_start(moves, state)..targets_end(moves, state) {
                deepest = deepest.max(depth[targets[edge] as usize] + 1);
            }

            depth[state] = deepest;
            open[state] = false;
            height -= 1;
        }
    }

    Some(depth)
}

fn merge_targets(opening: &mut Opening, piece: u32, targets: &[u32]) {
    let merged = opening.entry(piece).or_default();

    for &target in targets {
        if !merged.contains(&target) {
            merged.push(target);
        }
    }
}

struct Lifetimes<'a> {
    moves: &'a ScoreMoveTable,
    entry_counts: Vec<u8>,
    entry_kinds: Vec<u32>,
    openings: FxIndexMap<u32, Opening>,
    pairs: super::pairs::PairTable,
    longest: Vec<i32>,
    meter: &'a WorkMeter,
}

impl Lifetimes<'_> {
    fn opening_of(&self, older: usize) -> Opening {
        let mut opening = Opening::default();

        for entry in 0..self.entry_counts[older] as usize {
            let kind = self.entry_kinds[older * KIND_COUNT + entry];

            if let Some(kind_opening) = self.openings.get(&kind) {
                for (&piece, targets) in kind_opening {
                    merge_targets(&mut opening, piece, targets);
                }
            }
        }

        opening
    }

    fn longest_from(&mut self, older: usize) -> Work<i32> {
        if self.longest[older] != -1 {
            return Ok(self.longest[older]);
        }

        let moves = self.moves;
        let mut best = 0;

        for (piece, young_targets) in self.opening_of(older) {
            let Some(old) = entry_of(moves, older, piece) else {
                continue;
            };

            for item in moves.target_offsets[old] as usize..moves.target_offsets[old + 1] as usize {
                for &young_target in &young_targets {
                    let lives = if outlives(moves, &mut self.pairs, moves.targets[item], young_target, HORIZON, self.meter)? {
                        HORIZON
                    } else {
                        lives_of(&self.pairs, moves.targets[item], young_target)
                    };

                    best = best.max(lives);
                }
            }
        }

        self.longest[older] = best;
        Ok(best)
    }
}

/// Reads, for each distance between two starts up to the first that reaches the horizon, how many characters the two attempts can read together
fn lifetimes_of(
    layout: &ScoreLayout,
    moves: &ScoreMoveTable,
    first_states: &[u32],
    length: usize,
    meter: &WorkMeter,
) -> Work<Vec<i32>> {
    let size = state_count_of(moves);
    let kinds = &layout.alphabet.piece_kinds;
    let mut entry_masks = vec![0u8; size];
    let mut entry_counts = vec![0u8; size];
    let mut entry_kinds = vec![0u32; size * KIND_COUNT];
    let mut openings: FxIndexMap<u32, Opening> = FxIndexMap::default();

    for entry in 0..moves.entry_pieces.len() {
        for item in moves.target_offsets[entry] as usize..moves.target_offsets[entry + 1] as usize {
            let target = moves.targets[item] as usize;
            let kind = kinds[moves.entry_pieces[entry] as usize];

            if entry_masks[target] & (1 << kind) != 0 {
                continue;
            }

            entry_masks[target] |= 1 << kind;
            entry_kinds[target * KIND_COUNT + entry_counts[target] as usize] = kind;
            entry_counts[target] += 1;
        }
    }

    for &state in &layout.loop_states {
        let state = state as usize;

        for loop_entry in moves.loop_offsets[state] as usize..moves.loop_offsets[state + 1] as usize {
            let kind = kinds[moves.loop_pieces[loop_entry] as usize];
            let target = moves.loop_targets[loop_entry] as usize;
            let mut opening = openings.get(&kind).cloned().unwrap_or_default();

            for entry in moves.entry_offsets[target] as usize..moves.entry_offsets[target + 1] as usize {
                merge_targets(
                    &mut opening,
                    moves.entry_pieces[entry],
                    &moves.targets[moves.target_offsets[entry] as usize..moves.target_offsets[entry + 1] as usize],
                );
            }

            openings.insert(kind, opening);
        }
    }

    let mut state = Lifetimes {
        moves,
        entry_counts,
        entry_kinds,
        openings,
        pairs: create_pairs(),
        longest: vec![-1; size],
        meter,
    };
    let mut lifetimes = vec![0i32; length];
    let mut stamps = vec![0usize; size];
    let mut layer: Vec<u32> = first_states.to_vec();
    let mut next: Vec<u32> = Vec::new();
    let mut distance = 1;

    while distance < length && !layer.is_empty() {
        for &older in &layer {
            lifetimes[distance] = lifetimes[distance].max(state.longest_from(older as usize)?);
        }

        if lifetimes[distance] == HORIZON {
            break;
        }

        meter.spend(layer.len())?;
        next.clear();

        for &current in &layer {
            for edge in targets_start(moves, current as usize)..targets_end(moves, current as usize) {
                let target = moves.targets[edge];

                if stamps[target as usize] == distance {
                    continue;
                }

                stamps[target as usize] = distance;
                next.push(target);
            }
        }

        std::mem::swap(&mut layer, &mut next);
        distance += 1;
    }

    Ok(lifetimes)
}

/// Counts the most attempts alive at once, given how far apart two attempts must start to read a length together
fn packed_attempts(lifetimes: &[i32], length: usize) -> f64 {
    let mut spacing = vec![f64::INFINITY; HORIZON as usize + 1];

    for distance in (1..lifetimes.len()).rev() {
        for shared in 1..=lifetimes[distance].max(0) as usize {
            spacing[shared] = distance as f64;
        }
    }

    let mut attempts = 0.0;
    let mut depth = 1.0f64;

    while depth <= length as f64 {
        attempts += 1.0;
        depth += spacing[depth.min(HORIZON as f64) as usize];
    }

    attempts
}

/// Opens the frontiers of one attempt: its first steps from the search loop, or the start when nothing searches
fn open_frontiers(
    layout: &ScoreLayout,
    walk: &ScoreWalk,
    cap: f64,
    scratch: &mut ScoreScratch,
    visit: &mut dyn FnMut(&ScoreScratch, usize, usize),
) {
    let groups = &walk.groups;

    scratch.gain_count = 0;

    if layout.loop_states.is_empty() {
        scratch.path_count = 0;

        for &state in &layout.start_states {
            push_path(scratch, -1, state, state + 1, 1.0);
        }

        let events = sort_events(scratch);

        sweep_every(scratch, events, cap);
        visit(scratch, 0, scratch.run_lengths[0]);
        return;
    }

    for loop_id in 0..layout.loop_states.len() {
        scratch.path_count = 0;

        for group in 0..groups.count {
            if groups.kinds[group] == GAIN && groups.sources[group] == loop_id as i32 {
                push_path(
                    scratch,
                    groups.pieces[group],
                    groups.targets[group],
                    groups.targets[group] + 1,
                    groups.multiplicities[group] as f64,
                );
            }
        }

        let events = sort_events(scratch);
        let choice = blind_representatives_into(walk, scratch);

        sweep_pieces(scratch, walk, events, &choice, cap);

        for index in 0..choice.pieces.len() {
            visit(scratch, index, scratch.run_lengths[index]);
        }
    }
}

fn record_total(seen: &mut RunTable<f64>, most: &mut f64, scratch: &ScoreScratch, slot: usize, length: usize) {
    if length == 0 {
        return;
    }

    let runs = &scratch.runs[slot][..length];

    if seen.find(0, runs).is_some() {
        return;
    }

    let id = seen.add(0, runs);

    *most = most.max(total_of(&seen.runs[id as usize]));
}

/// Finds the most paths one attempt holds at once, following every input until the frontiers repeat
fn attempt_paths(layout: &ScoreLayout, walk: &ScoreWalk, cap: f64, meter: &WorkMeter) -> Work<f64> {
    let mut scratch = create_scratch();
    let mut seen: RunTable<f64> = RunTable::new();
    let mut most = 0.0f64;

    open_frontiers(layout, walk, cap, &mut scratch, &mut |scratch, slot, length| {
        record_total(&mut seen, &mut most, scratch, slot, length)
    });

    let mut head = 0;

    while head < seen.count() && most < cap {
        if seen.count() > ATTEMPT_FRONTIERS {
            return Ok(f64::INFINITY);
        }

        let runs = std::rc::Rc::clone(&seen.runs[head]);

        advance_into(walk, &runs, &mut scratch);
        meter.spend(1 + scratch.incidences)?;

        let events = sort_events(&mut scratch);
        let choice = blind_representatives_into(walk, &mut scratch);

        sweep_pieces(&mut scratch, walk, events, &choice, cap);

        for index in 0..choice.pieces.len() {
            record_total(&mut seen, &mut most, &scratch, index, scratch.run_lengths[index]);
        }

        head += 1;
    }

    Ok(most.min(cap))
}

/// Bounds the paths one attempt holds at once by forgetting how much of every run is left
fn loose_paths(layout: &ScoreLayout, lookahead: &Lookahead, cap: f64, meter: &WorkMeter) -> Work<f64> {
    let walk = walk_of(layout, lookahead, 0);
    let quiet = chain_ranges(&walk, |_| true);
    let mut scratch = create_scratch();
    let mut seen: RunTable<f64> = RunTable::new();
    let mut gains = vec![0i32; walk.loop_count];
    let mut most = 0.0f64;

    let visit = |seen: &mut RunTable<f64>, most: &mut f64, scratch: &ScoreScratch, slot: usize, length: usize| {
        let runs = &scratch.runs[slot][..length];

        if seen.find(0, runs).is_some() {
            return;
        }

        let id = seen.add(0, runs);

        *most = most.max(start_value(layout, &seen.runs[id as usize]));
    };

    reset_slots(&mut scratch, 1);

    if scratch.runs[0].len() < 3 {
        scratch.runs[0].resize(3, 0.0);
    }

    scratch.runs[0][0] = 0.0;
    scratch.runs[0][1] = layout.state_count as f64;
    scratch.runs[0][2] = 1.0;

    let length = quieten_slot(&mut scratch, 0, 3, &quiet);

    visit(&mut seen, &mut most, &scratch, 0, length);

    let mut head = 0;

    while head < seen.count() && most < cap {
        if seen.count() > ATTEMPT_FRONTIERS {
            return Ok(f64::INFINITY);
        }

        let runs = std::rc::Rc::clone(&seen.runs[head]);

        spread_into(&walk, &runs, &mut scratch);
        meter.spend(1 + scratch.incidences)?;

        let events = sort_events(&mut scratch);
        let choice = blind_representatives_into(&walk, &mut scratch);

        sweep_pieces(&mut scratch, &walk, events, &choice, cap);

        for index in 0..choice.pieces.len() {
            gains_into(&scratch, &walk, choice.pieces[index], cap, &mut gains, 0);

            for &gain in &gains {
                most = most.max(gain as f64);
            }

            let run_length = scratch.run_lengths[index];
            let length = quieten_slot(&mut scratch, index, run_length, &quiet);

            visit(&mut seen, &mut most, &scratch, index, length);
        }

        head += 1;
    }

    Ok(most.min(cap))
}

fn first_states_of(layout: &ScoreLayout, moves: &ScoreMoveTable) -> Vec<u32> {
    let mut first_states: Vec<u32> = Vec::new();

    if layout.loop_states.is_empty() {
        for &state in &layout.ordered.starts {
            if !first_states.contains(&state) {
                first_states.push(state);
            }
        }

        return first_states;
    }

    let mut seen = crate::fx::FxHashSet::default();

    for &state in &layout.loop_states {
        for item in targets_start(moves, state as usize)..targets_end(moves, state as usize) {
            if seen.insert(moves.targets[item]) {
                first_states.push(moves.targets[item]);
            }
        }
    }

    first_states
}

/// Bounds the score by the attempts that fit at once times the paths one attempt holds
pub fn attempt_bound(layout: &ScoreLayout, lookahead: &Lookahead, cap: f64, meter: &WorkMeter) -> Work<f64> {
    let moves = moves_of(layout, lookahead, 0);
    let searching = !layout.loop_states.is_empty();
    let first_states = first_states_of(layout, &moves);
    let Some(depths) = depths_of(&moves, &first_states) else {
        return Ok(f64::INFINITY);
    };
    let strict = attempt_paths(layout, &walk_of(layout, lookahead, 0), cap, meter)?;
    let paths = if strict == f64::INFINITY {
        loose_paths(layout, lookahead, cap, meter)?
    } else {
        strict
    };

    if !searching {
        return Ok(paths);
    }

    let deepest = first_states
        .iter()
        .map(|&state| depths[state as usize])
        .fold(0, i32::max) as usize;
    let lifetimes = lifetimes_of(layout, &moves, &first_states, 1 + deepest, meter)?;

    Ok(1.0 + packed_attempts(&lifetimes, 1 + deepest) * paths)
}
