//! Spreads what a vector holds back along the grouped steps, or advances a frontier forward along them

use super::walk::{GAIN, MIRROR, SHIFT, ScoreSegments, ScoreWalk, mirror_axis};
use crate::automaton::intern::RunTable;
use std::rc::Rc;

const EXACT_SUMS: f64 = 9_007_199_254_740_992.0;

pub struct ScoreChoice {
    pub pieces: Vec<i32>,
    pub masks: Vec<u32>,
}

/// Buffers one spread, sort, and sweep reuse: what lies past a count is stale and never read
pub struct ScoreScratch {
    pub incidences: usize,
    pub path_count: usize,
    pub path_pieces: Vec<i32>,
    pub path_starts: Vec<i32>,
    pub path_ends: Vec<i32>,
    pub path_values: Vec<f64>,
    pub gain_count: usize,
    pub gain_pieces: Vec<i32>,
    pub gain_loops: Vec<i32>,
    pub gain_values: Vec<f64>,
    pub event_keys: Vec<f64>,
    pub event_pieces: Vec<i32>,
    pub event_positions: Vec<i32>,
    pub event_deltas: Vec<f64>,
    pub position_slots: Vec<i32>,
    pub runs: Vec<Vec<f64>>,
    pub run_lengths: Vec<usize>,
    pub levels: Vec<f64>,
    pub previous: Vec<i32>,
    pub readers: Vec<u32>,
    pub spare: Vec<f64>,
    pub labels: Vec<i32>,
    pub split_stamps: Vec<i32>,
    pub split_targets: Vec<i32>,
    pub touched_stamps: Vec<i32>,
    pub touched: Vec<i32>,
    pub touched_count: usize,
    pub choice_table: RunTable<i32>,
    pub choices: Vec<Rc<ScoreChoice>>,
    pub class_stamps: Vec<i32>,
    pub class_labels: Vec<i32>,
    pub generation: i32,
    pub representatives: Vec<i32>,
}

pub fn create_scratch() -> ScoreScratch {
    ScoreScratch {
        incidences: 0,
        path_count: 0,
        path_pieces: vec![0; 64],
        path_starts: vec![0; 64],
        path_ends: vec![0; 64],
        path_values: vec![0.0; 64],
        gain_count: 0,
        gain_pieces: vec![0; 16],
        gain_loops: vec![0; 16],
        gain_values: vec![0.0; 16],
        event_keys: vec![0.0; 128],
        event_pieces: vec![0; 128],
        event_positions: vec![0; 128],
        event_deltas: vec![0.0; 128],
        position_slots: vec![0; 256],
        runs: Vec::new(),
        run_lengths: vec![0; 32],
        levels: vec![0.0; 32],
        previous: vec![0; 32],
        readers: vec![0; 64],
        spare: Vec::new(),
        labels: vec![0; 64],
        split_stamps: vec![0; 64],
        split_targets: vec![0; 64],
        touched_stamps: vec![0; 64],
        touched: Vec::new(),
        touched_count: 0,
        choice_table: RunTable::new(),
        choices: Vec::new(),
        class_stamps: vec![0; 64],
        class_labels: vec![0; 64],
        generation: 0,
        representatives: vec![0; 64],
    }
}

/// Grows a buffer to hold at least `size` entries, doubling like the typed arrays it mirrors
pub fn grown<T: Copy>(buffer: &mut Vec<T>, size: usize, fill: T) {
    if size <= buffer.len() {
        return;
    }

    let length = size.max(buffer.len() * 2);

    buffer.resize(length, fill);
}

fn reserve_paths(scratch: &mut ScoreScratch, extra: usize) {
    let size = scratch.path_count + extra;

    if size <= scratch.path_pieces.len() {
        return;
    }

    grown(&mut scratch.path_pieces, size, 0);
    grown(&mut scratch.path_starts, size, 0);
    grown(&mut scratch.path_ends, size, 0);
    grown(&mut scratch.path_values, size, 0.0);
}

pub fn push_path(scratch: &mut ScoreScratch, pieces: i32, start: i32, end: i32, value: f64) {
    let path = scratch.path_count;

    reserve_paths(scratch, 1);
    scratch.path_pieces[path] = pieces;
    scratch.path_starts[path] = start;
    scratch.path_ends[path] = end;
    scratch.path_values[path] = value;
    scratch.path_count = path + 1;
}

fn push_gain(scratch: &mut ScoreScratch, pieces: i32, loop_id: i32, value: f64) {
    let gain = scratch.gain_count;

    if gain == scratch.gain_pieces.len() {
        grown(&mut scratch.gain_pieces, gain + 1, 0);
        grown(&mut scratch.gain_loops, gain + 1, 0);
        grown(&mut scratch.gain_values, gain + 1, 0.0);
    }

    scratch.gain_pieces[gain] = pieces;
    scratch.gain_loops[gain] = loop_id;
    scratch.gain_values[gain] = value;
    scratch.gain_count = gain + 1;
}

fn first_segment(segments: &ScoreSegments, position: i32) -> usize {
    let (mut low, mut high) = (0, segments.count);

    while low < high {
        let middle = (low + high) >> 1;

        if segments.ends[middle] <= position {
            low = middle + 1;
        } else {
            high = middle;
        }
    }

    low
}

fn opening_slot(segments: &ScoreSegments, index: usize, first: usize) -> usize {
    (if index == first {
        segments.offsets[index]
    } else {
        segments.open_offsets[index]
    }) as usize
}

fn closing_slot(segments: &ScoreSegments, index: usize, first: usize) -> usize {
    (if index == first {
        segments.offsets[index + 1]
    } else {
        segments.open_offsets[index + 1]
    }) as usize
}

fn member_at(segments: &ScoreSegments, index: usize, first: usize, slot: usize) -> usize {
    (if index == first {
        segments.members[slot]
    } else {
        segments.open_members[slot]
    }) as usize
}

#[inline]
fn run_at(runs: &[f64], run: usize) -> (i32, i32, f64) {
    (runs[run] as i32, runs[run + 1] as i32, runs[run + 2])
}

/// Spreads a vector back one group per run, telling whether its sums match the segment by segment spread
fn spread_merged(walk: &ScoreWalk, runs: &[f64], scratch: &mut ScoreScratch) -> bool {
    let segments = &walk.segments;
    let groups = &walk.groups;
    let mut largest = 0.0f64;
    let mut incidences = 0usize;

    scratch.path_count = 0;
    scratch.gain_count = 0;

    for run in (0..runs.len()).step_by(3) {
        let (start, end, value) = run_at(runs, run);
        let first = first_segment(segments, start);
        let mut index = first;

        while index < segments.count && segments.starts[index] < end {
            let last = closing_slot(segments, index, first);
            let opening = opening_slot(segments, index, first);

            incidences += (segments.offsets[index + 1] - segments.offsets[index]) as usize;
            reserve_paths(scratch, last.saturating_sub(opening));

            let mut path = scratch.path_count;

            for slot in opening..last {
                let group = member_at(segments, index, first, slot);
                let amount = value * groups.multiplicities[group] as f64;
                let source = groups.sources[group];
                let target = groups.targets[group];

                if groups.kinds[group] == GAIN {
                    push_gain(scratch, groups.pieces[group], source, amount);
                    continue;
                }

                largest = largest.max(amount);
                scratch.path_pieces[path] = groups.pieces[group];
                scratch.path_values[path] = amount;

                match groups.kinds[group] {
                    SHIFT => {
                        scratch.path_starts[path] = start.max(target) + source - target;
                        scratch.path_ends[path] = end.min(target + groups.lengths[group]) + source - target;
                    }
                    MIRROR => {
                        let axis = mirror_axis(groups, group);

                        scratch.path_starts[path] = axis - end.min(target + groups.lengths[group]);
                        scratch.path_ends[path] = axis - start.max(target);
                    }
                    _ => {
                        scratch.path_starts[path] = source;
                        scratch.path_ends[path] = source + groups.lengths[group];
                    }
                }

                path += 1;
            }

            scratch.path_count = path;
            index += 1;
        }
    }

    scratch.incidences = incidences;
    2.0 * incidences as f64 * largest < EXACT_SUMS
}

/// Spreads what each state of a vector reads back to the states and search positions whose steps lead to it
fn spread_segments(walk: &ScoreWalk, runs: &[f64], scratch: &mut ScoreScratch) {
    let segments = &walk.segments;
    let groups = &walk.groups;

    scratch.path_count = 0;
    scratch.gain_count = 0;

    for run in (0..runs.len()).step_by(3) {
        let (start, end, value) = run_at(runs, run);
        let mut index = first_segment(segments, start);

        while index < segments.count && segments.starts[index] < end {
            let low = start.max(segments.starts[index]);
            let high = end.min(segments.ends[index]);

            for slot in segments.offsets[index] as usize..segments.offsets[index + 1] as usize {
                let group = segments.members[slot] as usize;
                let amount = value * groups.multiplicities[group] as f64;
                let kind = groups.kinds[group];
                let source = groups.sources[group];

                if kind == GAIN {
                    push_gain(scratch, groups.pieces[group], source, amount);
                    continue;
                }

                if kind == SHIFT {
                    let offset = source - groups.targets[group];

                    push_path(scratch, groups.pieces[group], low + offset, high + offset, amount);
                    continue;
                }

                if kind == MIRROR {
                    let axis = mirror_axis(groups, group);

                    push_path(scratch, groups.pieces[group], axis - high, axis - low, amount);
                    continue;
                }

                push_path(scratch, groups.pieces[group], source, source + groups.lengths[group], amount);
            }

            index += 1;
        }
    }

    scratch.incidences = scratch.path_count + scratch.gain_count;
}

pub fn spread_into(walk: &ScoreWalk, runs: &[f64], scratch: &mut ScoreScratch) {
    if spread_merged(walk, runs, scratch) {
        return;
    }

    spread_segments(walk, runs, scratch);
}

/// Advances a frontier one group per run, telling whether its sums match the segment by segment advance
fn advance_merged(walk: &ScoreWalk, runs: &[f64], scratch: &mut ScoreScratch) -> bool {
    let groups = &walk.groups;
    let sources = &walk.sources;
    let mut largest = 0.0f64;

    scratch.path_count = 0;
    scratch.gain_count = 0;
    scratch.incidences = 0;

    for run in (0..runs.len()).step_by(3) {
        let (start, end, value) = run_at(runs, run);
        let first = first_segment(sources, start);
        let mut index = first;

        while index < sources.count && sources.starts[index] < end {
            let last = closing_slot(sources, index, first);

            scratch.incidences += (sources.offsets[index + 1] - sources.offsets[index]) as usize;

            for slot in opening_slot(sources, index, first)..last {
                let group = member_at(sources, index, first, slot);
                let amount = value * groups.multiplicities[group] as f64;
                let source = groups.sources[group];
                let target = groups.targets[group];

                if groups.kinds[group] == SHIFT {
                    largest = largest.max(amount);
                    push_path(
                        scratch,
                        groups.pieces[group],
                        start.max(source) + target - source,
                        end.min(source + groups.lengths[group]) + target - source,
                        amount,
                    );
                    continue;
                }

                if groups.kinds[group] == MIRROR {
                    let axis = mirror_axis(groups, group);

                    largest = largest.max(amount);
                    push_path(
                        scratch,
                        groups.pieces[group],
                        axis - end.min(source + groups.lengths[group]),
                        axis - start.max(source),
                        amount,
                    );
                    continue;
                }

                let reach = source + groups.lengths[group];
                let total = amount * (end.min(reach) - start.max(source)) as f64;

                largest = largest.max(total);
                push_path(scratch, groups.pieces[group], target, target + 1, total);
            }

            index += 1;
        }
    }

    2.0 * scratch.incidences as f64 * largest < EXACT_SUMS
}

/// Moves what each state of a frontier holds onto the states its steps lead to, the forward twin of the spread
fn advance_segments(walk: &ScoreWalk, runs: &[f64], scratch: &mut ScoreScratch) {
    let groups = &walk.groups;
    let sources = &walk.sources;

    scratch.path_count = 0;
    scratch.gain_count = 0;

    for run in (0..runs.len()).step_by(3) {
        let (start, end, value) = run_at(runs, run);
        let mut index = first_segment(sources, start);

        while index < sources.count && sources.starts[index] < end {
            let low = start.max(sources.starts[index]);
            let high = end.min(sources.ends[index]);

            for slot in sources.offsets[index] as usize..sources.offsets[index + 1] as usize {
                let group = sources.members[slot] as usize;
                let amount = value * groups.multiplicities[group] as f64;
                let target = groups.targets[group];

                if groups.kinds[group] == SHIFT {
                    let offset = target - groups.sources[group];

                    push_path(scratch, groups.pieces[group], low + offset, high + offset, amount);
                    continue;
                }

                if groups.kinds[group] == MIRROR {
                    let axis = mirror_axis(groups, group);

                    push_path(scratch, groups.pieces[group], axis - high, axis - low, amount);
                    continue;
                }

                push_path(scratch, groups.pieces[group], target, target + 1, amount * (high - low) as f64);
            }

            index += 1;
        }
    }

    scratch.incidences = scratch.path_count;
}

pub fn advance_into(walk: &ScoreWalk, runs: &[f64], scratch: &mut ScoreScratch) {
    if advance_merged(walk, runs, scratch) {
        return;
    }

    advance_segments(walk, runs, scratch);
}
