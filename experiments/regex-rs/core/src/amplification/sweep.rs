//! Orders the boundaries of spread paths and sums them into canonical vectors, one per representative piece

use super::spread::{ScoreChoice, ScoreScratch, grown};
use super::vectors::emit_run;
use super::walk::ScoreWalk;
use std::rc::Rc;

const BOUNDARY_SLOTS: f64 = 16_777_216.0;

const GENERATION_LIMIT: i32 = i32::MAX;

const INSERTION_LIMIT: usize = 24;

const DENSE_FACTOR: i64 = 8;

const MASK_WIDTH: usize = 32;

fn place_event(scratch: &mut ScoreScratch, event: usize, position: i32, path: usize, delta: f64) {
    scratch.event_positions[event] = position;
    scratch.event_pieces[event] = scratch.path_pieces[path];
    scratch.event_deltas[event] = delta;
}

/// Orders the boundaries by position, keeping the paths in their order within a position
fn counting_sort_events(scratch: &mut ScoreScratch, low: i32, high: i32) {
    let span = (high - low) as usize;

    grown(&mut scratch.position_slots, span + 2, 0);
    scratch.position_slots[..span + 2].fill(0);

    for path in 0..scratch.path_count {
        scratch.position_slots[(scratch.path_starts[path] - low + 1) as usize] += 1;
        scratch.position_slots[(scratch.path_ends[path] - low + 1) as usize] += 1;
    }

    for position in 1..=span + 1 {
        scratch.position_slots[position] += scratch.position_slots[position - 1];
    }

    for path in 0..scratch.path_count {
        let (start, end, value) = (scratch.path_starts[path], scratch.path_ends[path], scratch.path_values[path]);
        let start_slot = (start - low) as usize;
        let event = scratch.position_slots[start_slot] as usize;

        place_event(scratch, event, start, path, value);
        scratch.position_slots[start_slot] += 1;

        let end_slot = (end - low) as usize;
        let event = scratch.position_slots[end_slot] as usize;

        place_event(scratch, event, end, path, -value);
        scratch.position_slots[end_slot] += 1;
    }
}

fn insertion_sort(keys: &mut [f64]) {
    for index in 1..keys.len() {
        let key = keys[index];
        let mut cursor = index;

        while cursor > 0 && keys[cursor - 1] > key {
            keys[cursor] = keys[cursor - 1];
            cursor -= 1;
        }

        keys[cursor] = key;
    }
}

/// Orders the boundaries of every spread path by position, then by path, the order a sweep sums them in
pub fn sort_events(scratch: &mut ScoreScratch) -> usize {
    let count = scratch.path_count * 2;

    if count > scratch.event_keys.len() {
        grown(&mut scratch.event_keys, count, 0.0);
        grown(&mut scratch.event_pieces, count, 0);
        grown(&mut scratch.event_positions, count, 0);
        grown(&mut scratch.event_deltas, count, 0.0);
    }

    if count == 0 {
        return 0;
    }

    let mut low = scratch.path_starts[0];
    let mut high = scratch.path_ends[0];

    for path in 1..scratch.path_count {
        low = low.min(scratch.path_starts[path]);
        high = high.max(scratch.path_ends[path]);
    }

    if count > INSERTION_LIMIT && (high as i64 - low as i64) <= count as i64 * DENSE_FACTOR {
        counting_sort_events(scratch, low, high);
        return count;
    }

    for path in 0..scratch.path_count {
        scratch.event_keys[path * 2] = scratch.path_starts[path] as f64 * BOUNDARY_SLOTS + (path * 2) as f64;
        scratch.event_keys[path * 2 + 1] = scratch.path_ends[path] as f64 * BOUNDARY_SLOTS + (path * 2 + 1) as f64;
    }

    if count <= INSERTION_LIMIT {
        insertion_sort(&mut scratch.event_keys[..count]);
    } else {
        scratch.event_keys[..count].sort_unstable_by(f64::total_cmp);
    }

    for event in 0..count {
        let key = scratch.event_keys[event];
        let position = (key / BOUNDARY_SLOTS).floor();
        let slot = (key - position * BOUNDARY_SLOTS) as i64;
        let path = (slot >> 1) as usize;
        let value = scratch.path_values[path];

        place_event(scratch, event, position as i32, path, if slot & 1 == 0 { value } else { -value });
    }

    count
}

fn reserve_generations(scratch: &mut ScoreScratch, needed: usize) {
    if (scratch.generation as i64 + needed as i64) < GENERATION_LIMIT as i64 {
        return;
    }

    scratch.split_stamps.fill(0);
    scratch.touched_stamps.fill(0);
    scratch.class_stamps.fill(0);
    scratch.generation = 0;
}

fn next_generation(scratch: &mut ScoreScratch) -> i32 {
    scratch.generation += 1;
    scratch.generation
}

/// Labels each piece by the loop moves it shares, and by the class it leaves behind when the lookahead tells classes apart
fn base_labels(walk: &ScoreWalk, scratch: &mut ScoreScratch, priors: &[u32], offset: usize, class_count: usize) -> i32 {
    let piece_count = walk.piece_count;

    if class_count == 1 {
        scratch.labels[..piece_count].copy_from_slice(&walk.loop_classes[..piece_count]);
        return walk.loop_class_count as i32;
    }

    let span = walk.loop_class_count * class_count;

    grown(&mut scratch.class_stamps, span, 0);
    grown(&mut scratch.class_labels, span, 0);

    let generation = next_generation(scratch);
    let mut count = 0;

    for piece in 0..piece_count {
        let key = walk.loop_classes[piece] as usize * class_count + priors[offset + piece] as usize;

        if scratch.class_stamps[key] != generation {
            scratch.class_stamps[key] = generation;
            scratch.class_labels[key] = count;
            count += 1;
        }

        scratch.labels[piece] = scratch.class_labels[key];
    }

    count
}

fn split_by(walk: &ScoreWalk, scratch: &mut ScoreScratch, pieces: i32, next: i32) -> i32 {
    let start = walk.piece_offsets[pieces as usize] as usize;
    let end = walk.piece_offsets[pieces as usize + 1] as usize;
    let needed = next as usize + end - start;

    grown(&mut scratch.split_stamps, needed, 0);
    grown(&mut scratch.split_targets, needed, 0);

    let generation = next_generation(scratch);
    let mut fresh = next;

    for item in start..end {
        let piece = walk.piece_items[item] as usize;
        let old = scratch.labels[piece] as usize;

        if scratch.split_stamps[old] != generation {
            scratch.split_stamps[old] = generation;
            scratch.split_targets[old] = fresh;
            fresh += 1;
        }

        scratch.labels[piece] = scratch.split_targets[old];
    }

    fresh
}

/// Lists, sorted, the piece sets the spread paths and gains read
fn touched_into(walk: &ScoreWalk, scratch: &mut ScoreScratch) {
    grown(&mut scratch.touched_stamps, walk.piece_offsets.len() - 1, 0);

    let stamp = next_generation(scratch);
    let mut count = 0;
    let mut touch = |scratch: &mut ScoreScratch, pieces: i32| {
        if scratch.touched_stamps[pieces as usize] == stamp {
            return;
        }

        scratch.touched_stamps[pieces as usize] = stamp;

        if scratch.touched.len() <= count {
            scratch.touched.resize(count + 1, 0);
        }

        scratch.touched[count] = pieces;
        count += 1;
    };

    for path in 0..scratch.path_count {
        let pieces = scratch.path_pieces[path];

        touch(scratch, pieces);
    }

    for gain in 0..scratch.gain_count {
        let pieces = scratch.gain_pieces[gain];

        touch(scratch, pieces);
    }

    insertion_sort_i32(&mut scratch.touched[..count]);
    scratch.touched_count = count;
}

fn insertion_sort_i32(values: &mut [i32]) {
    for index in 1..values.len() {
        let value = values[index];
        let mut cursor = index;

        while cursor > 0 && values[cursor - 1] > value {
            values[cursor] = values[cursor - 1];
            cursor -= 1;
        }

        values[cursor] = value;
    }
}

/// Tells, for each piece set the spread reads, which representatives read it, one bit per representative
fn masks_of(walk: &ScoreWalk, scratch: &ScoreScratch, pieces: &[i32]) -> Vec<u32> {
    let piece_count = walk.piece_count;
    let touched_count = scratch.touched_count;
    let chunks = pieces.len().div_ceil(MASK_WIDTH);
    let mut masks = vec![0u32; chunks * touched_count];

    for chunk in 0..chunks {
        for index in 0..touched_count {
            let row = scratch.touched[index] as usize * piece_count;
            let width = MASK_WIDTH.min(pieces.len() - chunk * MASK_WIDTH);
            let mut mask = 0u32;

            for bit in 0..width {
                if walk.piece_sets[row + pieces[chunk * MASK_WIDTH + bit] as usize] == 1 {
                    mask |= 1 << bit;
                }
            }

            masks[chunk * touched_count + index] = mask;
        }
    }

    masks
}

/// Picks the first piece of each group of input pieces that act alike on what a vector holds
pub fn representatives_into(
    walk: &ScoreWalk,
    scratch: &mut ScoreScratch,
    priors: &[u32],
    offset: usize,
    class_count: usize,
    klass: i32,
) -> Rc<ScoreChoice> {
    let piece_count = walk.piece_count;

    reserve_generations(scratch, scratch.path_count + scratch.gain_count + 4);
    touched_into(walk, scratch);

    let touched_count = scratch.touched_count;

    if let Some(known) = scratch.choice_table.find(klass, &scratch.touched[..touched_count]) {
        return Rc::clone(&scratch.choices[known as usize]);
    }

    grown(&mut scratch.labels, piece_count, 0);
    grown(&mut scratch.representatives, piece_count, 0);

    let mut next = base_labels(walk, scratch, priors, offset, class_count);

    for index in 0..touched_count {
        let pieces = scratch.touched[index];

        next = split_by(walk, scratch, pieces, next);
    }

    grown(&mut scratch.split_stamps, next as usize, 0);

    let generation = next_generation(scratch);
    let mut count = 0;

    for piece in 0..piece_count {
        let label = scratch.labels[piece] as usize;

        if scratch.split_stamps[label] == generation {
            continue;
        }

        scratch.split_stamps[label] = generation;
        scratch.representatives[count] = piece as i32;
        count += 1;
    }

    let pieces = scratch.representatives[..count].to_vec();
    let masks = masks_of(walk, scratch, &pieces);
    let choice = Rc::new(ScoreChoice { pieces, masks });

    scratch.choice_table.add(klass, &scratch.touched[..touched_count]);
    scratch.choices.push(Rc::clone(&choice));
    choice
}

/// Picks the representatives for a walk whose lookahead tells no classes of the input apart
pub fn blind_representatives_into(walk: &ScoreWalk, scratch: &mut ScoreScratch) -> Rc<ScoreChoice> {
    representatives_into(walk, scratch, &[], 0, 1, 0)
}

pub fn reset_slots(scratch: &mut ScoreScratch, count: usize) {
    if count > scratch.levels.len() {
        grown(&mut scratch.run_lengths, count, 0);
        grown(&mut scratch.levels, count, 0.0);
        grown(&mut scratch.previous, count, 0);
    }

    while scratch.runs.len() < count {
        scratch.runs.push(Vec::new());
    }

    scratch.run_lengths[..count].fill(0);
    scratch.levels[..count].fill(0.0);
}

/// Adds one boundary to the vector a slot sums, capping what it emits
fn add_boundary(scratch: &mut ScoreScratch, slot: usize, position: i32, delta: f64, cap: f64) {
    let level = scratch.levels[slot];

    if level > 0.0 && position != scratch.previous[slot] {
        scratch.run_lengths[slot] = emit_run(
            &mut scratch.runs[slot],
            scratch.run_lengths[slot],
            scratch.previous[slot] as f64,
            position as f64,
            level.min(cap),
        );
    }

    scratch.levels[slot] = level + delta;
    scratch.previous[slot] = position;
}

/// Sums the sorted boundaries into one canonical vector per representative piece, each reading only the paths that hold it
pub fn sweep_pieces(scratch: &mut ScoreScratch, walk: &ScoreWalk, event_count: usize, choice: &ScoreChoice, cap: f64) {
    let count = choice.pieces.len();
    let touched_count = scratch.touched_count;

    reset_slots(scratch, count);
    grown(&mut scratch.readers, walk.piece_offsets.len() - 1, 0);

    let mut chunk = 0;

    while chunk * MASK_WIDTH < count {
        for index in 0..touched_count {
            let touched = scratch.touched[index] as usize;

            scratch.readers[touched] = choice.masks[chunk * touched_count + index];
        }

        for event in 0..event_count {
            let position = scratch.event_positions[event];
            let delta = scratch.event_deltas[event];
            let mut mask = scratch.readers[scratch.event_pieces[event] as usize];

            while mask != 0 {
                let slot = chunk * MASK_WIDTH + mask.trailing_zeros() as usize;

                add_boundary(scratch, slot, position, delta, cap);
                mask &= mask.wrapping_sub(1);
            }
        }

        chunk += 1;
    }
}

pub fn sweep_every(scratch: &mut ScoreScratch, event_count: usize, cap: f64) {
    reset_slots(scratch, 1);

    for event in 0..event_count {
        let (position, delta) = (scratch.event_positions[event], scratch.event_deltas[event]);

        add_boundary(scratch, 0, position, delta, cap);
    }
}

pub fn gains_into(scratch: &ScoreScratch, walk: &ScoreWalk, piece: i32, cap: f64, gains: &mut [i32], offset: usize) {
    let (piece_count, loop_count) = (walk.piece_count, walk.loop_count);

    gains[offset..offset + loop_count].fill(0);

    for gain in 0..scratch.gain_count {
        if walk.piece_sets[scratch.gain_pieces[gain] as usize * piece_count + piece as usize] == 0 {
            continue;
        }

        let slot = offset + scratch.gain_loops[gain] as usize;

        gains[slot] = (gains[slot] as f64 + scratch.gain_values[gain]).min(cap) as i32;
    }
}
