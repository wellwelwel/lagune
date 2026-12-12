//! Amplification: how many backtracking paths the attempts of a search pile up on one input

pub mod attempts;
pub mod chains;
pub mod confirmation;
pub mod layout;
pub mod moves;
pub mod pairs;
pub mod score;
pub mod spread;
pub mod sweep;
pub mod vectors;
pub mod walk;

use crate::automaton::job::AutomatonJob;
use crate::automaton::lookahead::{Lookahead, lookahead_from};
use crate::budget::{CapReached, Work, WorkMeter};
use crate::syntax::tree::{Node, some_node};
use attempts::attempt_bound;
use chains::{quiet_ranges, steady_ranges};
use confirmation::confirms;
use layout::{ScoreLayout, consulted_for, layout_of, reader_for, sure_of};
use score::{WalkOptions, walk_score};
use std::rc::Rc;
use walk::walk_of;

const EXACT_NODES: usize = 20_000;

const LOOSE_NODES: usize = 200_000;

const LEVEL_NODES: usize = 700_000;

/// Settles a score past the ceiling: by a witness the engine order confirms, or by walking the input that follows
fn past_ceiling(layout: &ScoreLayout, witness: &[u32], ceiling: f64, meter: &WorkMeter) -> Work<f64> {
    if confirms(layout, witness, ceiling, meter)? {
        return Ok(ceiling + 1.0);
    }

    let lookahead = lookahead_from(
        reader_for(layout),
        &layout.ordered,
        &layout.alphabet,
        consulted_for(layout),
        meter,
    )?;
    let precise = walk_score(
        layout,
        &lookahead,
        ceiling + 1.0,
        meter,
        WalkOptions {
            limit: EXACT_NODES,
            quiet: &[],
            level: &[],
        },
    )?;

    if precise.complete || precise.score > ceiling {
        return Ok(precise.score);
    }

    Err(CapReached)
}

/// Bounds a score by a walk with every steady run leveled, or Infinity once the walk outgrows its limits
fn walk_bound(layout: &ScoreLayout, sure: &Lookahead, room: f64, meter: &WorkMeter) -> Work<f64> {
    let level = steady_ranges(&walk_of(layout, sure, 0));
    let walk = walk_score(
        layout,
        sure,
        room + 1.0,
        meter,
        WalkOptions {
            limit: LEVEL_NODES,
            quiet: &[],
            level: &level,
        },
    )?;

    Ok(if walk.complete { walk.score } else { f64::INFINITY })
}

fn search_bound(job: &AutomatonJob, room: f64) -> Work<f64> {
    let layout = layout_of(job)?;
    let sure = sure_of(&layout);
    let bound = attempt_bound(&layout, &sure, room + 1.0, job.meter)?;

    if bound <= room {
        return Ok(bound);
    }

    walk_bound(&layout, &sure, room, job.meter)
}

fn is_backreference(node: &Node) -> bool {
    matches!(node, Node::Backreference(_))
}

/// Bounds a score with every steady run leveled, a top-level alternation by the sum of its branches
fn leveled_bound(job: &AutomatonJob, layout: &ScoreLayout, sure: &Lookahead, ceiling: f64) -> Work<f64> {
    let Node::Alternation(branches) = &*job.root else {
        return walk_bound(layout, sure, ceiling, job.meter);
    };

    if some_node(&job.root, &mut is_backreference) {
        return walk_bound(layout, sure, ceiling, job.meter);
    }

    let mut total = 0.0;

    for branch in branches {
        let branch_job = AutomatonJob {
            root: Rc::clone(branch),
            ..job.clone()
        };

        total += search_bound(&branch_job, ceiling - total)?;

        if total > ceiling {
            return Ok(total);
        }
    }

    Ok(total)
}

/// Tells whether a search scores past the ceiling, settling it by the cheapest sound means that reaches a verdict
pub fn amplifies(job: &AutomatonJob, ceiling: f64) -> Work<bool> {
    let cap = ceiling + 1.0;
    let layout = layout_of(job)?;
    let sure = sure_of(&layout);

    if attempt_bound(&layout, &sure, cap, job.meter)? <= ceiling {
        return Ok(false);
    }

    let exact = walk_score(
        &layout,
        &sure,
        cap,
        job.meter,
        WalkOptions {
            limit: EXACT_NODES,
            quiet: &[],
            level: &[],
        },
    )?;

    if exact.complete {
        return Ok(false);
    }

    if exact.score > ceiling {
        return Ok(past_ceiling(&layout, &exact.witness, ceiling, job.meter)? > ceiling);
    }

    if leveled_bound(job, &layout, &sure, ceiling)? <= ceiling {
        return Ok(false);
    }

    let quiet = quiet_ranges(&walk_of(&layout, &sure, 0));
    let loose = walk_score(
        &layout,
        &sure,
        cap,
        job.meter,
        WalkOptions {
            limit: LOOSE_NODES,
            quiet: &quiet,
            level: &[],
        },
    )?;

    if loose.complete {
        return Ok(false);
    }

    if loose.score > ceiling {
        return Ok(past_ceiling(&layout, &loose.witness, ceiling, job.meter)? > ceiling);
    }

    Err(CapReached)
}
