//! Confirms a witness on the real engine order

use super::layout::{ScoreLayout, reader_for};
use crate::automaton::lookahead::{lookahead_along, runs_in_order};
use crate::automaton::ordered::StepEvent;
use crate::budget::{Work, WorkMeter};
use crate::fx::FxIndexMap;

/// Counts the paths that read one concrete input to its end in backtracking order
fn count_along(layout: &ScoreLayout, input: &[u32], length: usize, cap: f64, meter: &WorkMeter) -> Work<f64> {
    let ordered = &layout.ordered;
    let lookahead = lookahead_along(ordered, reader_for(layout), input, meter)?;
    let mut blocked = Vec::new();
    let mut frontier: FxIndexMap<u32, f64> = ordered.starts.iter().map(|&state| (state, 1.0)).collect();

    for index in 0..length {
        let mut next: FxIndexMap<u32, f64> = FxIndexMap::default();

        meter.spend(frontier.len() + 1)?;

        for (&state, &count) in &frontier {
            blocked.clear();

            let events = ordered.states[state as usize].events.get(&input[index]);

            for event in events.map(Vec::as_slice).unwrap_or(&[]) {
                if !runs_in_order(event, &lookahead, index, index + 1, &mut blocked) {
                    continue;
                }

                let StepEvent::Move { target, .. } = event else {
                    continue;
                };
                let total = next.get(target).copied().unwrap_or(0.0) + count;

                next.insert(*target, total.min(cap));
            }
        }

        frontier = next;
    }

    let total: f64 = frontier.values().sum();

    Ok(total.min(cap))
}

/// Confirms a witness on the real engine order, trying an end of input and one character of each kind after it
pub fn confirms(layout: &ScoreLayout, witness: &[u32], ceiling: f64, meter: &WorkMeter) -> Work<bool> {
    let kinds = &layout.alphabet.piece_kinds;
    let mut followers: Vec<Vec<u32>> = vec![Vec::new()];
    let mut seen = Vec::new();

    for &kind in kinds {
        if seen.contains(&kind) {
            continue;
        }

        seen.push(kind);
        followers.push(vec![kinds.iter().position(|&other| other == kind).unwrap_or(0) as u32]);
    }

    for follower in followers {
        let mut input = witness.to_vec();

        input.extend_from_slice(&follower);

        if count_along(layout, &input, witness.len(), ceiling + 1.0, meter)? > ceiling {
            return Ok(true);
        }
    }

    Ok(false)
}
