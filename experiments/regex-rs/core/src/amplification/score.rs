//! Scores the most paths the attempts of a search pile up on one input, walking every input backward from its end

use super::layout::{NO_LOOP, ScoreLayout};
use super::spread::{ScoreScratch, create_scratch, spread_into};
use super::sweep::{gains_into, representatives_into, sort_events, sweep_pieces};
use super::vectors::{level_slot, ordered_ranges, quieten_slot, start_value};
use super::walk::{ScoreWalk, walk_of};
use crate::automaton::intern::RunTable;
use crate::automaton::lookahead::Lookahead;
use crate::budget::{Work, WorkMeter};
use std::rc::Rc;

pub struct WalkOptions<'a> {
    pub limit: usize,
    pub quiet: &'a [i32],
    pub level: &'a [i32],
}

pub struct WalkOutcome {
    pub score: f64,
    pub complete: bool,
    pub witness: Vec<u32>,
}

struct ScoreNodes {
    table: RunTable<f64>,
    parents: Vec<i32>,
    pieces: Vec<i32>,
    step_starts: Vec<usize>,
    step_ends: Vec<usize>,
    expanded: Vec<bool>,
    values: Vec<i32>,
    via: Vec<i32>,
}

struct ScoreSteps {
    count: usize,
    targets: Vec<u32>,
    pieces: Vec<i32>,
    gains: Vec<i32>,
}

struct ScoreState<'a> {
    layout: &'a ScoreLayout,
    lookahead: &'a Lookahead,
    cap: f64,
    meter: &'a WorkMeter,
    quiet: &'a [i32],
    level: &'a [i32],
    level_order: Vec<i32>,
    loops: usize,
    walks: Vec<Option<Rc<ScoreWalk>>>,
    nodes: ScoreNodes,
    steps: ScoreSteps,
    scratch: ScoreScratch,
    dirty: Vec<u32>,
    best: f64,
    best_node: u32,
}

impl ScoreState<'_> {
    fn score_at(&self, node: usize) -> f64 {
        let mut score = 0.0f64;

        for &start_loop in &self.layout.start_loops {
            score = score.max(self.nodes.values[node * self.loops + start_loop as usize] as f64);
        }

        score.max(start_value(self.layout, &self.nodes.table.runs[node]))
    }

    fn record_best(&mut self, node: u32) {
        let score = self.score_at(node as usize);

        if score <= self.best {
            return;
        }

        self.best = score;
        self.best_node = node;
    }

    fn intern_node(&mut self, klass: i32, runs: &[f64], parent: i32, piece: i32) -> Work<u32> {
        if let Some(known) = self.nodes.table.find(klass, runs) {
            return Ok(known);
        }

        let nodes = &mut self.nodes;
        let node = nodes.table.add(klass, runs);

        nodes.parents.push(parent);
        nodes.pieces.push(piece);
        nodes.step_starts.push(0);
        nodes.step_ends.push(0);
        nodes.expanded.push(false);
        nodes.values.resize(nodes.values.len() + self.loops, 0);
        nodes.via.resize(nodes.via.len() + self.loops * 3, -1);
        self.meter.spend(1 + runs.len())?;
        self.record_best(node);
        Ok(node)
    }

    fn walk_for(&mut self, klass: usize) -> Work<Rc<ScoreWalk>> {
        if let Some(known) = &self.walks[klass] {
            return Ok(Rc::clone(known));
        }

        let walk = walk_of(self.layout, self.lookahead, klass as u32);

        self.meter.spend(self.layout.ordered.states.len())?;
        self.walks[klass] = Some(Rc::clone(&walk));
        Ok(walk)
    }

    fn relax(&mut self, from: usize, step: usize, walk: &ScoreWalk) -> bool {
        let loops = self.loops;
        let target = self.steps.targets[step] as usize;
        let piece = self.steps.pieces[step] as usize;
        let values = &mut self.nodes.values;
        let via = &mut self.nodes.via;
        let mut changed = false;

        for loop_id in 0..loops {
            let next = walk.loop_next[piece * loops + loop_id];
            let carried = if next == NO_LOOP {
                0.0
            } else {
                values[from * loops + next as usize] as f64
            };
            let value = (self.steps.gains[step * loops + loop_id] as f64 + carried).min(self.cap);
            let slot = target * loops + loop_id;

            if value <= values[slot] as f64 {
                continue;
            }

            values[slot] = value as i32;
            via[slot * 3] = from as i32;
            via[slot * 3 + 1] = next;
            via[slot * 3 + 2] = piece as i32;
            changed = true;
        }

        changed
    }

    fn propagate(&mut self, from: usize, walk: &ScoreWalk) -> Work<()> {
        let last = self.nodes.step_ends[from];

        for step in self.nodes.step_starts[from]..last {
            self.meter.spend(1)?;

            if !self.relax(from, step, walk) {
                continue;
            }

            let target = self.steps.targets[step];

            self.record_best(target);

            if self.nodes.expanded[target as usize] {
                self.dirty.push(target);
            }
        }

        Ok(())
    }

    fn expand(&mut self, node: usize) -> Work<()> {
        let klass = self.nodes.table.klasses[node] as usize;
        let walk = self.walk_for(klass)?;
        let lookahead = self.lookahead;
        let priors = klass * lookahead.pieces;
        let runs = Rc::clone(&self.nodes.table.runs[node]);

        spread_into(&walk, &runs, &mut self.scratch);
        self.meter.spend(1 + self.scratch.incidences)?;

        let events = sort_events(&mut self.scratch);
        let choice = representatives_into(
            &walk,
            &mut self.scratch,
            &lookahead.back,
            priors,
            lookahead.class_count,
            klass as i32,
        );

        sweep_pieces(&mut self.scratch, &walk, events, &choice, self.cap);
        self.nodes.step_starts[node] = self.steps.count;

        for (index, &piece) in choice.pieces.iter().enumerate() {
            let step = self.steps.count;
            let loops = self.loops;

            if self.steps.targets.len() <= step {
                self.steps.targets.resize(step + 1, 0);
                self.steps.pieces.resize(step + 1, 0);
            }

            if self.steps.gains.len() < (step + 1) * loops {
                self.steps.gains.resize((step + 1) * loops, 0);
            }

            gains_into(&self.scratch, &walk, piece, self.cap, &mut self.steps.gains, step * loops);

            let run_length = self.scratch.run_lengths[index];
            let quieted = quieten_slot(&mut self.scratch, index, run_length, self.quiet);
            let length = level_slot(&mut self.scratch, index, quieted, self.level, &self.level_order);
            let slot_runs = std::mem::take(&mut self.scratch.runs[index]);
            let interned = self.intern_node(
                lookahead.back[priors + piece as usize] as i32,
                &slot_runs[..length],
                node as i32,
                piece,
            );

            self.scratch.runs[index] = slot_runs;

            let target = interned?;

            self.steps.targets[step] = target;
            self.steps.pieces[step] = piece;
            self.steps.count = step + 1;
        }

        self.nodes.step_ends[node] = self.steps.count;
        self.nodes.expanded[node] = true;
        self.propagate(node, &walk)
    }

    /// Reads back the input whose attempts reach a node's count, from its first character to its last
    fn witness_of(&self, node: usize) -> Vec<u32> {
        let nodes = &self.nodes;
        let loops = self.loops;
        let score = self.score_at(node);
        let mut pieces = Vec::new();
        let mut loop_id = NO_LOOP;
        let mut current = node;

        for &start_loop in &self.layout.start_loops {
            if nodes.values[node * loops + start_loop as usize] as f64 == score {
                loop_id = start_loop;
                break;
            }
        }

        while pieces.len() <= nodes.table.count() {
            let slot = if loop_id == NO_LOOP {
                0
            } else {
                (current * loops + loop_id as usize) * 3
            };
            let previous = if loop_id == NO_LOOP {
                nodes.parents[current]
            } else {
                nodes.via[slot]
            };

            if previous == -1 {
                break;
            }

            pieces.push(if loop_id == NO_LOOP {
                nodes.pieces[current] as u32
            } else {
                nodes.via[slot + 2] as u32
            });

            if loop_id != NO_LOOP {
                loop_id = nodes.via[slot + 1];
            }

            current = previous as usize;
        }

        pieces
    }
}

/// Scores the most paths the attempts of a search pile up on one input, walking every input backward from its end
pub fn walk_score(
    layout: &ScoreLayout,
    lookahead: &Lookahead,
    cap: f64,
    meter: &WorkMeter,
    options: WalkOptions,
) -> Work<WalkOutcome> {
    let loops = layout.loop_states.len();
    let mut state = ScoreState {
        layout,
        lookahead,
        cap,
        meter,
        quiet: options.quiet,
        level: options.level,
        level_order: ordered_ranges(options.level),
        loops,
        walks: vec![None; lookahead.class_count],
        nodes: ScoreNodes {
            table: RunTable::new(),
            parents: Vec::new(),
            pieces: Vec::new(),
            step_starts: Vec::new(),
            step_ends: Vec::new(),
            expanded: Vec::new(),
            values: Vec::new(),
            via: Vec::new(),
        },
        steps: ScoreSteps {
            count: 0,
            targets: Vec::new(),
            pieces: Vec::new(),
            gains: Vec::new(),
        },
        scratch: create_scratch(),
        dirty: Vec::new(),
        best: 0.0,
        best_node: 0,
    };
    let full: Vec<f64> = if layout.state_count > 0 {
        vec![0.0, layout.state_count as f64, 1.0]
    } else {
        Vec::new()
    };

    for klass in 0..lookahead.class_count {
        let start = state.intern_node(klass as i32, &full, -1, -1)? as usize;

        state.nodes.values[start * loops..(start + 1) * loops].fill(1);
        state.record_best(start as u32);
    }

    let mut head = 0;

    while head < state.nodes.table.count() && state.best < cap {
        if state.nodes.table.count() > options.limit {
            return Ok(WalkOutcome {
                score: state.best,
                complete: false,
                witness: state.witness_of(state.best_node as usize),
            });
        }

        state.expand(head)?;

        while let Some(next) = state.dirty.pop() {
            if state.best >= cap {
                break;
            }

            let walk = state.walk_for(state.nodes.table.klasses[next as usize] as usize)?;

            state.propagate(next as usize, &walk)?;
        }

        head += 1;
    }

    Ok(WalkOutcome {
        score: state.best.min(cap),
        complete: state.best < cap,
        witness: state.witness_of(state.best_node as usize),
    })
}
