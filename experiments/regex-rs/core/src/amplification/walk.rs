//! Bundles the steps that survive for one class of the input that follows, by the pieces they read

use super::layout::{NO_LOOP, ScoreLayout, remembered};
use super::moves::{ScoreMoveTable, moves_of, state_count_of};
use crate::automaton::lookahead::Lookahead;
use crate::fx::FxHashMap;
use crate::syntax::codeset::lower_bound;
use std::rc::Rc;

const MULTIPLICITY_SLOTS: i64 = 1 << 21;

pub const SHIFT: u8 = 0;

const FAN: u8 = 1;

pub const GAIN: u8 = 2;

pub const MIRROR: u8 = 3;

struct ScoreBundles {
    gains: Vec<u8>,
    sources: Vec<i32>,
    targets: Vec<i32>,
    multiplicities: Vec<i32>,
    pieces: Vec<Vec<u32>>,
}

struct BundleStreaks {
    sorted: Vec<usize>,
    lengths: Vec<usize>,
}

pub struct ScoreGroups {
    pub count: usize,
    pub kinds: Vec<u8>,
    pub sources: Vec<i32>,
    pub targets: Vec<i32>,
    pub multiplicities: Vec<i32>,
    pub pieces: Vec<i32>,
    pub lengths: Vec<i32>,
}

pub struct ScoreSegments {
    pub count: usize,
    pub starts: Vec<i32>,
    pub ends: Vec<i32>,
    pub offsets: Vec<i32>,
    pub members: Vec<i32>,
    pub open_offsets: Vec<i32>,
    pub open_members: Vec<i32>,
}

pub struct ScoreWalk {
    pub piece_count: usize,
    pub loop_count: usize,
    pub groups: ScoreGroups,
    pub segments: ScoreSegments,
    pub sources: ScoreSegments,
    pub piece_sets: Vec<u8>,
    pub piece_offsets: Vec<i32>,
    pub piece_items: Vec<i32>,
    pub loop_classes: Vec<i32>,
    pub loop_class_count: usize,
    pub loop_next: Vec<i32>,
}

/// Bundles the steps of every state by where they lead and how many of them lead there, listing the pieces each bundle reads
fn collect_bundles(layout: &ScoreLayout, moves: &ScoreMoveTable) -> ScoreBundles {
    let ScoreLayout { order, loop_index, .. } = layout;
    let mut bundles = ScoreBundles {
        gains: Vec::new(),
        sources: Vec::new(),
        targets: Vec::new(),
        multiplicities: Vec::new(),
        pieces: Vec::new(),
    };
    let mut bundle_of: FxHashMap<i64, usize> = FxHashMap::default();
    let mut owners: Vec<usize> = Vec::new();
    let mut stamps = vec![0i32; order.len() + 1];
    let mut counts = vec![0i32; order.len() + 1];
    let mut distinct: Vec<usize> = Vec::new();
    let mut generation = 0;

    for state in 0..state_count_of(moves) {
        let gain = u8::from(loop_index[state] != NO_LOOP);
        let source = if gain == 1 { loop_index[state] } else { order[state] };

        for entry in moves.entry_offsets[state] as usize..moves.entry_offsets[state + 1] as usize {
            let piece = moves.entry_pieces[entry];

            generation += 1;
            distinct.clear();

            for item in moves.target_offsets[entry] as usize..moves.target_offsets[entry + 1] as usize {
                let slot = (order[moves.targets[item] as usize] + 1) as usize;

                if stamps[slot] != generation {
                    stamps[slot] = generation;
                    counts[slot] = 0;
                    distinct.push(slot);
                }

                counts[slot] += 1;
            }

            for &slot in &distinct {
                let key = (slot as i64 - 1) * MULTIPLICITY_SLOTS + counts[slot] as i64;
                let mut bundle = bundle_of.get(&key).copied();

                if bundle.is_none_or(|bundle| owners[bundle] != state) {
                    let fresh = bundles.sources.len();

                    bundle_of.insert(key, fresh);
                    owners.push(state);
                    bundles.gains.push(gain);
                    bundles.sources.push(source);
                    bundles.targets.push(slot as i32 - 1);
                    bundles.multiplicities.push(counts[slot]);
                    bundles.pieces.push(Vec::new());
                    bundle = Some(fresh);
                }

                bundles.pieces[bundle.expect("a bundle")].push(piece);
            }
        }
    }

    bundles
}

fn streak_lengths(sorted: &[usize], continues: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    let mut lengths: Vec<usize> = Vec::new();

    for index in 0..sorted.len() {
        if index > 0 && continues(sorted[index - 1], sorted[index]) {
            *lengths.last_mut().expect("a streak") += 1;
        } else {
            lengths.push(1);
        }
    }

    lengths
}

/// Splits the steps, ordered by piece set, multiplicity, and key, into streaks whose sources climb by one as their targets move by the step
fn streaks_by(bundles: &ScoreBundles, piece_ids: &[i32], edges: &[usize], keys: &[i32], step: i32) -> BundleStreaks {
    let ScoreBundles {
        sources,
        targets,
        multiplicities,
        ..
    } = bundles;
    let mut sorted = edges.to_vec();

    sorted.sort_by(|&left, &right| {
        piece_ids[left]
            .cmp(&piece_ids[right])
            .then(multiplicities[left].cmp(&multiplicities[right]))
            .then(keys[left].cmp(&keys[right]))
            .then(sources[left].cmp(&sources[right]))
    });

    let lengths = streak_lengths(&sorted, |previous, edge| {
        piece_ids[previous] == piece_ids[edge]
            && multiplicities[previous] == multiplicities[edge]
            && sources[edge] == sources[previous] + 1
            && targets[edge] == targets[previous] + step
    });

    BundleStreaks { sorted, lengths }
}

fn singles_of(streaks: &BundleStreaks) -> Vec<usize> {
    let mut singles = Vec::new();
    let mut start = 0;

    for &length in &streaks.lengths {
        if length == 1 {
            singles.push(streaks.sorted[start]);
        }

        start += length;
    }

    singles
}

fn run_count(streaks: &BundleStreaks) -> usize {
    streaks.lengths.iter().filter(|&&length| length > 1).count()
}

fn place(groups: &mut ScoreGroups, group: &mut usize, bundles: &ScoreBundles, piece_ids: &[i32], edge: usize, kind: u8, length: usize) {
    let at = *group;

    groups.kinds[at] = kind;
    groups.sources[at] = bundles.sources[edge];
    groups.targets[at] = if kind == MIRROR {
        bundles.targets[edge] - length as i32 + 1
    } else {
        bundles.targets[edge]
    };
    groups.multiplicities[at] = bundles.multiplicities[edge];
    groups.pieces[at] = piece_ids[edge];
    groups.lengths[at] = length as i32;
    *group += 1;
}

fn place_runs(
    groups: &mut ScoreGroups,
    group: &mut usize,
    bundles: &ScoreBundles,
    piece_ids: &[i32],
    streaks: &BundleStreaks,
    kind: u8,
    single: bool,
) {
    let mut start = 0;

    for &length in &streaks.lengths {
        if (length > 1) != single {
            place(groups, group, bundles, piece_ids, streaks.sorted[start], kind, length);
        }

        start += length;
    }
}

/// Bundles steps that move a range of states together, onto the next range, onto it in reverse, or into one shared state
fn group_bundles(bundles: &ScoreBundles, piece_ids: &[i32]) -> ScoreGroups {
    let ScoreBundles { sources, targets, .. } = bundles;
    let mut edges = Vec::new();
    let mut gains = Vec::new();

    for bundle in 0..sources.len() {
        if bundles.gains[bundle] == 1 {
            gains.push(bundle);
        } else {
            edges.push(bundle);
        }
    }

    let shift_offsets: Vec<i32> = sources.iter().zip(targets).map(|(source, target)| target - source).collect();
    let mirror_sums: Vec<i32> = sources.iter().zip(targets).map(|(source, target)| target + source).collect();
    let shifted = streaks_by(bundles, piece_ids, &edges, &shift_offsets, 1);
    let fanned = streaks_by(bundles, piece_ids, &singles_of(&shifted), targets, 0);
    let mirrored = streaks_by(bundles, piece_ids, &singles_of(&fanned), &mirror_sums, -1);
    let count = run_count(&shifted) + run_count(&fanned) + mirrored.lengths.len() + gains.len();
    let mut groups = ScoreGroups {
        count,
        kinds: vec![0; count],
        sources: vec![0; count],
        targets: vec![0; count],
        multiplicities: vec![0; count],
        pieces: vec![0; count],
        lengths: vec![0; count],
    };
    let mut group = 0;

    place_runs(&mut groups, &mut group, bundles, piece_ids, &shifted, SHIFT, false);
    place_runs(&mut groups, &mut group, bundles, piece_ids, &fanned, FAN, false);
    place_runs(&mut groups, &mut group, bundles, piece_ids, &mirrored, MIRROR, false);
    place_runs(&mut groups, &mut group, bundles, piece_ids, &mirrored, FAN, true);

    for gain in gains {
        place(&mut groups, &mut group, bundles, piece_ids, gain, GAIN, 1);
    }

    groups
}

/// Splits one side of the steps into ranges that every group either covers whole or misses, each listing the groups that hold it
fn segments_of(span_starts: &[i32], span_ends: &[i32], members: &[usize]) -> ScoreSegments {
    let mut endpoints = Vec::with_capacity(members.len() * 2);

    for &member in members {
        endpoints.push(span_starts[member]);
        endpoints.push(span_ends[member]);
    }

    endpoints.sort_unstable();
    endpoints.dedup();

    let bounds = endpoints;
    let bound_count = bounds.len();
    let mut covered = vec![0i32; bound_count];
    let mut segment_of = vec![0i32; bound_count];

    for &member in members {
        let mut index = lower_bound(&bounds, span_starts[member]);

        while index < bound_count && bounds[index] < span_ends[member] {
            covered[index] += 1;
            index += 1;
        }
    }

    let mut count = 0usize;

    for index in 0..bound_count {
        segment_of[index] = if covered[index] > 0 { count as i32 } else { -1 };
        count += usize::from(covered[index] > 0);
    }

    let mut segments = ScoreSegments {
        count,
        starts: vec![0; count],
        ends: vec![0; count],
        offsets: vec![0; count + 1],
        members: Vec::new(),
        open_offsets: vec![0; count + 1],
        open_members: vec![0; members.len()],
    };

    for index in 0..bound_count {
        let Ok(segment) = usize::try_from(segment_of[index]) else {
            continue;
        };

        segments.starts[segment] = bounds[index];
        segments.ends[segment] = bounds.get(index + 1).copied().unwrap_or(0);
        segments.offsets[segment + 1] = segments.offsets[segment] + covered[index];
    }

    let mut cursor = segments.offsets[..count].to_vec();

    segments.members = vec![0; segments.offsets[count] as usize];

    for &member in members {
        let mut index = lower_bound(&bounds, span_starts[member]);

        while index < bound_count && bounds[index] < span_ends[member] {
            let segment = segment_of[index] as usize;

            segments.members[cursor[segment] as usize] = member as i32;
            cursor[segment] += 1;
            index += 1;
        }
    }

    for &member in members {
        let segment = segment_of[lower_bound(&bounds, span_starts[member])];

        segments.open_offsets[(segment + 1) as usize] += 1;
    }

    for segment in 0..count {
        segments.open_offsets[segment + 1] += segments.open_offsets[segment];
    }

    let mut opening = segments.open_offsets[..count].to_vec();

    for &member in members {
        let Ok(segment) = usize::try_from(segment_of[lower_bound(&bounds, span_starts[member])]) else {
            continue;
        };

        segments.open_members[opening[segment] as usize] = member as i32;
        opening[segment] += 1;
    }

    segments
}

fn target_segments(groups: &ScoreGroups) -> ScoreSegments {
    let mut ends = vec![0i32; groups.count];
    let mut members = Vec::with_capacity(groups.count);

    for group in 0..groups.count {
        ends[group] = groups.targets[group]
            + if groups.kinds[group] == SHIFT || groups.kinds[group] == MIRROR {
                groups.lengths[group]
            } else {
                1
            };
        members.push(group);
    }

    segments_of(&groups.targets, &ends, &members)
}

pub fn source_end(groups: &ScoreGroups, group: usize) -> i32 {
    groups.sources[group] + groups.lengths[group]
}

fn source_segments(groups: &ScoreGroups) -> ScoreSegments {
    let mut ends = vec![0i32; groups.count];
    let mut members = Vec::with_capacity(groups.count);

    for group in 0..groups.count {
        if groups.kinds[group] == GAIN {
            continue;
        }

        ends[group] = source_end(groups, group);
        members.push(group);
    }

    segments_of(&groups.sources, &ends, &members)
}

fn refine_partition(blocks: &[i32], keys: &[i32], width: i64) -> Vec<i32> {
    let mut blocks_by_key: FxHashMap<i64, i32> = FxHashMap::default();

    blocks
        .iter()
        .zip(keys)
        .map(|(&block, &key)| {
            let fresh = blocks_by_key.len() as i32;

            *blocks_by_key.entry(block as i64 * width + key as i64).or_insert(fresh)
        })
        .collect()
}

/// Bundles the steps that survive for one class of the input that follows, by the pieces they read
fn build_walk(layout: &ScoreLayout, piece_count: usize, moves: &ScoreMoveTable) -> ScoreWalk {
    let ScoreLayout {
        loop_index, loop_states, ..
    } = layout;
    let loop_count = loop_states.len();
    let bundles = collect_bundles(layout, moves);
    let mut piece_ids = vec![0i32; bundles.sources.len()];
    let mut piece_keys: FxHashMap<&[u32], i32> = FxHashMap::default();
    let mut piece_lists: Vec<&[u32]> = Vec::new();

    for (bundle, pieces) in bundles.pieces.iter().enumerate() {
        if let Some(&known) = piece_keys.get(pieces.as_slice()) {
            piece_ids[bundle] = known;
            continue;
        }

        piece_ids[bundle] = piece_lists.len() as i32;
        piece_keys.insert(pieces, piece_lists.len() as i32);
        piece_lists.push(pieces);
    }

    let groups = group_bundles(&bundles, &piece_ids);
    let mut piece_sets = vec![0u8; piece_lists.len() * piece_count];
    let mut piece_offsets = vec![0i32; piece_lists.len() + 1];
    let mut loop_next = vec![NO_LOOP; piece_count * loop_count];
    let mut column = vec![0i32; piece_count];
    let mut loop_classes = vec![0i32; piece_count];

    for (piece_set, pieces) in piece_lists.iter().enumerate() {
        piece_offsets[piece_set + 1] = piece_offsets[piece_set] + pieces.len() as i32;

        for &piece in pieces.iter() {
            piece_sets[piece_set * piece_count + piece as usize] = 1;
        }
    }

    let piece_items: Vec<i32> = piece_lists.iter().flat_map(|pieces| pieces.iter().map(|&piece| piece as i32)).collect();

    for (loop_id, &state) in loop_states.iter().enumerate() {
        for entry in moves.loop_offsets[state as usize] as usize..moves.loop_offsets[state as usize + 1] as usize {
            loop_next[moves.loop_pieces[entry] as usize * loop_count + loop_id] =
                loop_index[moves.loop_targets[entry] as usize];
        }
    }

    for loop_id in 0..loop_count {
        for piece in 0..piece_count {
            column[piece] = loop_next[piece * loop_count + loop_id] + 1;
        }

        loop_classes = refine_partition(&loop_classes, &column, loop_count as i64 + 1);
    }

    let loop_class_count = loop_classes.iter().copied().fold(0, i32::max) as usize + 1;

    ScoreWalk {
        piece_count,
        loop_count,
        segments: target_segments(&groups),
        sources: source_segments(&groups),
        groups,
        piece_sets,
        piece_offsets,
        piece_items,
        loop_classes,
        loop_class_count,
        loop_next,
    }
}

pub fn walk_of(layout: &ScoreLayout, lookahead: &Lookahead, klass: u32) -> Rc<ScoreWalk> {
    remembered(&layout.walks, lookahead, klass, || {
        build_walk(layout, lookahead.pieces, &moves_of(layout, lookahead, klass))
    })
}

/// The axis of a mirrored group: [low, high) on one side lands on [axis - high, axis - low) on the other
pub fn mirror_axis(groups: &ScoreGroups, group: usize) -> i32 {
    groups.sources[group] + groups.targets[group] + groups.lengths[group]
}
