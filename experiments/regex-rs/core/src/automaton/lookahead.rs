//! What the input left to read decides: which prioritized states would already succeed on it

use super::alphabet::Alphabet;
use super::graph::reach;
use super::intern::RunTable;
use super::kinds::{BOUNDARY, mask_of};
use super::ordered::{OrderedAutomaton, StepEvent, StepGate};
use crate::budget::{Work, WorkMeter};
use crate::fx::{FxHashMap, FxHashSet};
use std::sync::atomic::{AtomicUsize, Ordering};

const STAMP_LIMIT: i32 = 1 << 30;

static LOOKAHEAD_IDS: AtomicUsize = AtomicUsize::new(0);

pub struct Lookahead {
    pub id: usize,
    pub blind: bool,
    pub class_count: usize,
    pub pieces: usize,
    pub predecessors: Vec<Vec<u32>>,
    pub members: Vec<FxHashSet<u32>>,
    pub back: Vec<u32>,
}

pub struct GatedEdge {
    pub source: u32,
    pub target: u32,
    pub gates: std::rc::Rc<[StepGate]>,
    pub depth: u32,
}

pub struct ReverseReader {
    pub plain: Vec<FxHashMap<u32, Vec<u32>>>,
    pub gated: Vec<Vec<GatedEdge>>,
    pub start: Vec<u32>,
}

struct BackScratch {
    marks: Vec<i32>,
    seen: Vec<i32>,
    generation: i32,
}

fn next_id() -> usize {
    LOOKAHEAD_IDS.fetch_add(1, Ordering::Relaxed)
}

fn forward_edges(
    ordered: &OrderedAutomaton,
    alphabet: &Alphabet,
    state: usize,
    mut visit: impl FnMut(u32, u32, &std::rc::Rc<[StepGate]>),
    no_gates: &std::rc::Rc<[StepGate]>,
) {
    let sink = ordered.states.len();

    if state == sink {
        for piece in 0..alphabet.piece_kinds.len() {
            visit(piece as u32, sink as u32, no_gates);
        }

        return;
    }

    let current = &ordered.states[state];

    for (&piece, list) in &current.events {
        for event in list {
            if let StepEvent::Move {
                target,
                certain: true,
                context,
                gates,
                ..
            } = event
                && *context == current.context
            {
                visit(piece, *target, gates);
            }
        }
    }

    for exit in &current.exits {
        for (piece, &kind) in alphabet.piece_kinds.iter().enumerate() {
            if exit.kinds & mask_of(kind) != 0 {
                visit(piece as u32, sink as u32, &exit.gates);
            }
        }
    }
}

fn depth_of(gates: &[StepGate]) -> u32 {
    gates.iter().map(|gate| gate.depth).max().unwrap_or(0)
}

fn holds(gates: &[StepGate], accepting: &FxHashSet<u32>) -> bool {
    gates.iter().all(|gate| accepting.contains(&gate.state) != gate.negative)
}

fn reverse_edges(
    ordered: &OrderedAutomaton,
    alphabet: &Alphabet,
    included: &[bool],
) -> (Vec<FxHashMap<u32, Vec<u32>>>, Vec<Vec<GatedEdge>>) {
    let no_gates: std::rc::Rc<[StepGate]> = std::rc::Rc::from(Vec::new());
    let mut plain: Vec<FxHashMap<u32, Vec<u32>>> = vec![FxHashMap::default(); alphabet.piece_kinds.len()];
    let mut gated: Vec<Vec<GatedEdge>> = (0..alphabet.piece_kinds.len()).map(|_| Vec::new()).collect();

    for (state, _) in included.iter().enumerate().filter(|(_, included)| **included) {
        forward_edges(
            ordered,
            alphabet,
            state,
            |piece, target, gates| {
                if !gates.is_empty() {
                    gated[piece as usize].push(GatedEdge {
                        source: state as u32,
                        target,
                        gates: std::rc::Rc::clone(gates),
                        depth: depth_of(gates),
                    });
                    return;
                }

                plain[piece as usize].entry(target).or_default().push(state as u32);
            },
            &no_gates,
        );
    }

    for edges in &mut gated {
        edges.sort_by_key(|edge| edge.depth);
    }

    (plain, gated)
}

impl BackScratch {
    fn new(size: usize) -> Self {
        Self {
            marks: vec![0; size],
            seen: vec![0; size],
            generation: 0,
        }
    }

    fn reserve_stamps(&mut self) -> i32 {
        if self.generation >= STAMP_LIMIT {
            self.marks.fill(0);
            self.seen.fill(0);
            self.generation = 0;
        }

        self.generation += 2;
        self.generation
    }
}

fn holds_in(gates: &[StepGate], seen: &[i32], stamp: i32) -> bool {
    gates
        .iter()
        .all(|gate| (seen[gate.state as usize] == stamp) != gate.negative)
}

/// Lists, sorted, the states that reach one of the given states by reading one piece, gated steps once their lookaheads hold
fn step_back(states: &[u32], plain: &FxHashMap<u32, Vec<u32>>, gated: &[GatedEdge], scratch: &mut BackScratch) -> Vec<u32> {
    let stamp = scratch.reserve_stamps();
    let current = stamp - 1;
    let mut found = Vec::new();

    for &state in states {
        scratch.marks[state as usize] = current;
    }

    for &state in states {
        for &source in plain.get(&state).map(Vec::as_slice).unwrap_or(&[]) {
            if scratch.seen[source as usize] == stamp {
                continue;
            }

            scratch.seen[source as usize] = stamp;
            found.push(source);
        }
    }

    for edge in gated {
        if scratch.marks[edge.target as usize] != current || scratch.seen[edge.source as usize] == stamp {
            continue;
        }

        if !holds_in(&edge.gates, &scratch.seen, stamp) {
            continue;
        }

        scratch.seen[edge.source as usize] = stamp;
        found.push(edge.source);
    }

    found.sort_unstable();
    found
}

fn accepting_at_end(ordered: &OrderedAutomaton, included: &[bool]) -> Vec<u32> {
    let boundary = mask_of(BOUNDARY);
    let sink = ordered.states.len() as u32;
    let mut plain = FxHashSet::default();

    plain.insert(sink);

    for (id, state) in ordered.states.iter().enumerate() {
        if !included[id] {
            continue;
        }

        if state
            .exits
            .iter()
            .any(|exit| exit.kinds & boundary != 0 && exit.gates.is_empty())
        {
            plain.insert(id as u32);
        }
    }

    let mut gated_exits: Vec<(u32, &[StepGate], u32)> = Vec::new();

    for (id, state) in ordered.states.iter().enumerate() {
        if !included[id] {
            continue;
        }

        for exit in &state.exits {
            if exit.kinds & boundary != 0 && !exit.gates.is_empty() {
                gated_exits.push((id as u32, &exit.gates, depth_of(&exit.gates)));
            }
        }
    }

    gated_exits.sort_by_key(|&(_, _, depth)| depth);

    for (id, gates, _) in gated_exits {
        if holds(gates, &plain) {
            plain.insert(id);
        }
    }

    let mut start: Vec<u32> = plain.into_iter().collect();

    start.sort_unstable();
    start
}

fn minimize(outputs: &[Vec<u32>], next: &[u32], pieces: usize, meter: &WorkMeter) -> Work<Vec<u32>> {
    let mut first_ids: FxHashMap<&[u32], u32> = FxHashMap::default();
    let mut class_of: Vec<u32> = outputs
        .iter()
        .map(|output| {
            let fresh = first_ids.len() as u32;

            *first_ids.entry(output.as_slice()).or_insert(fresh)
        })
        .collect();
    let mut count = first_ids.len();
    let mut signature = vec![0u32; pieces + 1];

    loop {
        let mut ids: RunTable<u32> = RunTable::new();
        let mut refined = vec![0u32; outputs.len()];

        meter.spend(outputs.len() * pieces)?;

        for state in 0..outputs.len() {
            signature[0] = class_of[state];

            for piece in 0..pieces {
                signature[piece + 1] = class_of[next[state * pieces + piece] as usize];
            }

            refined[state] = ids.intern(0, &signature).0;
        }

        if ids.count() == count {
            return Ok(class_of);
        }

        class_of = refined;
        count = ids.count();
    }
}

/// Lays the prioritized steps out backward, keeping only what can reach the relevant states or the end of input
pub fn reader_of(ordered: &OrderedAutomaton, alphabet: &Alphabet, relevant: &FxHashSet<u32>) -> ReverseReader {
    let sink = ordered.states.len();
    let no_gates: std::rc::Rc<[StepGate]> = std::rc::Rc::from(Vec::new());
    let seeds: Vec<usize> = relevant.iter().map(|&state| state as usize).chain([sink]).collect();
    let included = reach(sink + 1, seeds, |state, visit| {
        forward_edges(
            ordered,
            alphabet,
            state,
            |_, target, gates| {
                visit.push(target as usize);
                visit.extend(gates.iter().map(|gate| gate.state as usize));
            },
            &no_gates,
        );
    });
    let (plain, gated) = reverse_edges(ordered, alphabet, &included);

    ReverseReader {
        plain,
        gated,
        start: accepting_at_end(ordered, &included),
    }
}

/// Reads one concrete input backward into a lookahead whose classes are its positions, each knowing the states that succeed on the input left from it
pub fn lookahead_along(ordered: &OrderedAutomaton, reader: &ReverseReader, input: &[u32], meter: &WorkMeter) -> Work<Lookahead> {
    let mut scratch = BackScratch::new(ordered.states.len() + 1);
    let mut accepting = vec![reader.start.clone()];

    for &piece in input.iter().rev() {
        let current = accepting.last().expect("a layer");

        meter.spend(current.len() + 1)?;

        let previous = step_back(current, &reader.plain[piece as usize], &reader.gated[piece as usize], &mut scratch);

        accepting.push(previous);
    }

    let members: Vec<FxHashSet<u32>> = accepting
        .into_iter()
        .rev()
        .map(|states| states.into_iter().collect())
        .collect();

    Ok(Lookahead {
        id: next_id(),
        blind: false,
        class_count: members.len(),
        pieces: reader.plain.len(),
        predecessors: Vec::new(),
        members,
        back: Vec::new(),
    })
}

/// Builds, from a backward reader, the machine that tells for every remaining input which prioritized steps would already succeed
pub fn lookahead_from(
    reader: &ReverseReader,
    ordered: &OrderedAutomaton,
    alphabet: &Alphabet,
    relevant: &FxHashSet<u32>,
    meter: &WorkMeter,
) -> Work<Lookahead> {
    let pieces = alphabet.piece_kinds.len();
    let mut scratch = BackScratch::new(ordered.states.len() + 1);
    let mut table: RunTable<u32> = RunTable::new();
    let mut next: Vec<u32> = Vec::new();

    table.add(0, &reader.start);

    let mut head = 0;

    while head < table.count() {
        let current = std::rc::Rc::clone(&table.runs[head]);

        for piece in 0..pieces {
            let target = step_back(&current, &reader.plain[piece], &reader.gated[piece], &mut scratch);
            let known = table.find(0, &target);

            meter.spend(current.len() + 1)?;

            match known {
                Some(known) => next.push(known),
                None => {
                    next.push(table.count() as u32);
                    table.add(0, &target);
                }
            }
        }

        head += 1;
    }

    let outputs: Vec<Vec<u32>> = table
        .runs
        .iter()
        .map(|states| states.iter().copied().filter(|state| relevant.contains(state)).collect())
        .collect();
    let class_of = minimize(&outputs, &next, pieces, meter)?;
    let class_count = class_of.iter().copied().max().unwrap_or(0) as usize + 1;
    let mut representatives = vec![u32::MAX; class_count];

    for (state, &klass) in class_of.iter().enumerate() {
        if representatives[klass as usize] == u32::MAX {
            representatives[klass as usize] = state as u32;
        }
    }

    let mut predecessors: Vec<Vec<u32>> = vec![Vec::new(); class_count * pieces];
    let members = representatives
        .iter()
        .map(|&state| {
            table.runs[state as usize]
                .iter()
                .copied()
                .filter(|member| relevant.contains(member))
                .collect()
        })
        .collect();
    let mut back = vec![0u32; class_count * pieces];

    for (klass, &state) in representatives.iter().enumerate() {
        for piece in 0..pieces {
            let prior = class_of[next[state as usize * pieces + piece] as usize] as usize;

            back[klass * pieces + piece] = prior as u32;
            predecessors[prior * pieces + piece].push(klass as u32);
        }
    }

    Ok(Lookahead {
        id: next_id(),
        blind: false,
        class_count,
        pieces,
        predecessors,
        members,
        back,
    })
}

/// A one-class lookahead that knows only the states sure to succeed
pub fn sure_lookahead(pieces: usize, sure: FxHashSet<u32>) -> Lookahead {
    Lookahead {
        id: next_id(),
        blind: true,
        class_count: 1,
        pieces,
        predecessors: (0..pieces).map(|_| vec![0]).collect(),
        members: vec![sure],
        back: vec![0; pieces],
    }
}

#[inline]
fn accepts_in(lookahead: &Lookahead, state: u32, klass: usize) -> bool {
    lookahead.members[klass].contains(&state)
}

/// Tells whether the lookaheads a step depends on can hold for the input class it reads
#[inline]
fn gates_may_hold(lookahead: &Lookahead, gates: &[StepGate], klass: usize) -> bool {
    lookahead.blind || holds(gates, &lookahead.members[klass])
}

/// Tells whether the lookaheads a step depends on are known to hold for the input class it reads
#[inline]
fn gates_surely_hold(lookahead: &Lookahead, gates: &[StepGate], klass: usize) -> bool {
    gates.is_empty() || (!lookahead.blind && holds(gates, &lookahead.members[klass]))
}

/// Tells whether a step runs in backtracking order between the input classes before and after it, blocking the contexts it settles
#[inline]
pub fn runs_in_order(event: &StepEvent, lookahead: &Lookahead, current: usize, next: usize, blocked: &mut Vec<u32>) -> bool {
    match event {
        StepEvent::Stop { context, gates } => {
            if gates_surely_hold(lookahead, gates, current) {
                blocked.push(*context);
            }

            false
        }
        StepEvent::Move {
            target,
            certain,
            context,
            gates,
            ..
        } => {
            if blocked.contains(context) || !gates_may_hold(lookahead, gates, current) {
                return false;
            }

            if *certain && accepts_in(lookahead, *target, next) && gates_surely_hold(lookahead, gates, current) {
                blocked.push(*context);
            }

            true
        }
    }
}

#[inline]
pub fn predecessors_of(lookahead: &Lookahead, klass: usize, piece: usize) -> &[u32] {
    &lookahead.predecessors[klass * lookahead.pieces + piece]
}
