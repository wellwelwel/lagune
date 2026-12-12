//! Canonical vectors: runs `[start, end, value]` that give every state in `[start, end)` the same count

use super::layout::ScoreLayout;
use super::spread::ScoreScratch;

/// Appends a run to a vector, merging it into the last run when they touch and hold the same value
pub fn emit_run(runs: &mut Vec<f64>, length: usize, start: f64, end: f64, value: f64) -> usize {
    if length > 0 && runs[length - 2] == start && runs[length - 1] == value {
        runs[length - 2] = end;
        return length;
    }

    if runs.len() < length + 3 {
        runs.resize(length + 3, 0.0);
    }

    runs[length] = start;
    runs[length + 1] = end;
    runs[length + 2] = value;
    length + 3
}

/// Finds the first run of a canonical vector that ends after the position, or the vector's length
fn first_run_after(runs: &[f64], size: usize, position: f64) -> usize {
    let (mut low, mut high) = (0, size / 3);

    while low < high {
        let middle = (low + high) >> 1;

        if runs[middle * 3 + 1] <= position {
            low = middle + 1;
        } else {
            high = middle;
        }
    }

    low * 3
}

/// Tells whether raising [low, high) to its peak leaves a canonical vector as it is
fn raises_nothing(runs: &[f64], first: usize, last: usize, low: f64, high: f64) -> bool {
    first == last && runs[first] <= low && runs[first + 1] >= high
}

/// Rewrites a vector so every state from low to high holds the peak, keeping the runs on either side
fn raise_span(scratch: &mut ScoreScratch, slot: usize, size: usize, low: f64, high: f64, peak: f64) -> usize {
    let mut out = std::mem::take(&mut scratch.spare);
    let current = &scratch.runs[slot];
    let mut written = 0;
    let mut run = 0;

    while run < size && current[run] < low {
        written = emit_run(&mut out, written, current[run], current[run + 1].min(low), current[run + 2]);
        run += 3;
    }

    written = emit_run(&mut out, written, low, high, peak);

    let mut run = first_run_after(current, size, high);

    while run < size {
        written = emit_run(&mut out, written, current[run].max(high), current[run + 1], current[run + 2]);
        run += 3;
    }

    scratch.spare = std::mem::replace(&mut scratch.runs[slot], out);
    written
}

/// Raises every state of a quiet run to the most any of them holds, forgetting how much of the run is left
pub fn quieten_slot(scratch: &mut ScoreScratch, slot: usize, length: usize, quiet: &[i32]) -> usize {
    let mut size = length;

    for range in quiet.chunks_exact(2) {
        let (start, end) = (range[0] as f64, range[1] as f64);
        let current = &scratch.runs[slot];
        let first = first_run_after(current, size, start);
        let mut last = first;
        let mut peak = 0.0f64;
        let mut run = first;

        while run < size && current[run] < end {
            peak = peak.max(current[run + 2]);
            last = run;
            run += 3;
        }

        if peak <= 0.0 || raises_nothing(current, first, last, start, end) {
            continue;
        }

        size = raise_span(scratch, slot, size, start, end, peak);
    }

    size
}

/// Tells whether some range, the ranges ordered by where they start, meets two runs of a canonical vector
fn meets_two_runs(runs: &[f64], size: usize, ranges: &[i32]) -> bool {
    if size <= 3 {
        return false;
    }

    let mut run = 0;

    for range in ranges.chunks_exact(2) {
        let end = range[1] as f64;

        while run < size && runs[run + 1] <= range[0] as f64 {
            run += 3;
        }

        if run + 3 < size && runs[run] < end && runs[run + 3] < end {
            return true;
        }
    }

    false
}

pub fn ordered_ranges(ranges: &[i32]) -> Vec<i32> {
    let mut pairs: Vec<[i32; 2]> = ranges.chunks_exact(2).map(|range| [range[0], range[1]]).collect();

    pairs.sort_by_key(|pair| pair[0]);
    pairs.into_iter().flatten().collect()
}

/// Raises the states of a steady run that still read the input to the most any of them holds, keeping how much of the run is left
pub fn level_slot(scratch: &mut ScoreScratch, slot: usize, length: usize, level: &[i32], ordered: &[i32]) -> usize {
    if !meets_two_runs(&scratch.runs[slot], length, ordered) {
        return length;
    }

    let mut size = length;

    for range in level.chunks_exact(2) {
        let (start, end) = (range[0] as f64, range[1] as f64);
        let current = &scratch.runs[slot];
        let first = first_run_after(current, size, start);
        let mut last = first;
        let mut high = start;
        let mut peak = 0.0f64;
        let mut run = first;

        while run < size && current[run] < end {
            high = current[run + 1].min(end);
            peak = peak.max(current[run + 2]);
            last = run;
            run += 3;
        }

        if peak <= 0.0 {
            continue;
        }

        let low = current[first].max(start);

        if raises_nothing(current, first, last, low, high) {
            continue;
        }

        size = raise_span(scratch, slot, size, low, high, peak);
    }

    size
}

pub fn start_value(layout: &ScoreLayout, runs: &[f64]) -> f64 {
    let mut best = 0.0f64;
    let mut run = 0;

    for &state in &layout.start_order {
        let state = state as f64;

        while run < runs.len() && runs[run + 1] <= state {
            run += 3;
        }

        if run < runs.len() && runs[run] <= state {
            best = best.max(runs[run + 2]);
        }
    }

    best
}

pub fn total_of(runs: &[f64]) -> f64 {
    runs.chunks_exact(3)
        .map(|run| (run[1] - run[0]) * run[2])
        .sum()
}
