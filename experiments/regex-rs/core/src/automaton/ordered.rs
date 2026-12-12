//! Removes ε-moves, turning the automaton into prioritized per-piece steps between closures

use super::alphabet::Alphabet;
use super::epsilon::{EpsilonAutomaton, Transition};
use super::graph::{Digraph, reach, to_digraph};
use super::kinds::{ALL_KINDS, BOUNDARY, allowed_after, mask_of};
use super::past::{Past, forget};
use crate::budget::{Work, WorkMeter};
use crate::fx::{FxHashMap, FxHashSet, FxIndexMap};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClosureGate {
    pub look: u32,
    pub negative: bool,
    pub past: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ClosureItem {
    Consume {
        state: u32,
        kinds: u32,
        certain: bool,
        marks: Rc<[u32]>,
        gates: Rc<[ClosureGate]>,
    },
    Accept {
        certain: bool,
        gates: Rc<[ClosureGate]>,
    },
    Success {
        context: u32,
        kinds: u32,
        certain: bool,
        gates: Rc<[ClosureGate]>,
    },
}

#[derive(Clone)]
struct ClosurePath {
    state: u32,
    allowed: u32,
    loops: Rc<[u32]>,
    certain: bool,
    marks: Rc<[u32]>,
    gates: Rc<[ClosureGate]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepGate {
    pub state: u32,
    pub negative: bool,
    pub depth: u32,
}

#[derive(Debug, Clone)]
pub enum StepEvent {
    Move {
        target: u32,
        certain: bool,
        context: u32,
        prefix: bool,
        gates: Rc<[StepGate]>,
    },
    Stop {
        context: u32,
        gates: Rc<[StepGate]>,
    },
}

impl StepEvent {
    #[inline]
    pub fn gates(&self) -> &[StepGate] {
        match self {
            StepEvent::Move { gates, .. } | StepEvent::Stop { gates, .. } => gates,
        }
    }
}

pub struct StateExit {
    pub kinds: u32,
    pub gates: Rc<[StepGate]>,
}

pub struct OrderedState {
    pub past: u32,
    pub context: u32,
    pub items: Rc<Vec<ClosureItem>>,
    pub marks: Vec<u32>,
    pub exits: Vec<StateExit>,
    pub events: FxIndexMap<u32, Vec<StepEvent>>,
}

pub struct OrderedAutomaton {
    pub states: Vec<OrderedState>,
    pub starts: Vec<u32>,
}

fn appended<T: Copy>(list: &[T], value: T) -> Rc<[T]> {
    let mut longer = Vec::with_capacity(list.len() + 1);

    longer.extend_from_slice(list);
    longer.push(value);
    Rc::from(longer)
}

fn recalled_kinds(past: &Past, past_state: u32, tracked: u32, negative: bool) -> u32 {
    let holds = past.holds[past_state as usize][tracked as usize];

    if negative { ALL_KINDS & !holds } else { holds }
}

fn closure_step(
    automaton: &EpsilonAutomaton,
    alphabet: &Alphabet,
    past: &Past,
    past_state: u32,
    path: &ClosurePath,
    out: &mut Vec<ClosureItem>,
    pending: &mut Vec<ClosurePath>,
) {
    let mut next = |path: ClosurePath| pending.push(path);

    match &automaton.transitions[path.state as usize] {
        Transition::Split(targets) => {
            for &target in targets.iter().rev() {
                next(ClosurePath {
                    state: target,
                    ..path.clone()
                });
            }
        }
        Transition::Assert { assertion, target } => next(ClosurePath {
            state: *target,
            allowed: path.allowed
                & allowed_after(
                    assertion.test,
                    assertion.multiline,
                    assertion.unicode_word,
                    past.kinds[past_state as usize],
                ),
            ..path.clone()
        }),
        Transition::Enter { loop_id, target } => {
            if !path.loops.contains(loop_id) {
                next(ClosurePath {
                    state: *target,
                    loops: appended(&path.loops, *loop_id),
                    ..path.clone()
                });
            }
        }
        Transition::Exit { loop_id, target } => {
            if !path.loops.contains(loop_id) {
                next(ClosurePath {
                    state: *target,
                    ..path.clone()
                });
            }
        }
        Transition::Doubt { target } => next(ClosurePath {
            state: *target,
            certain: false,
            ..path.clone()
        }),
        Transition::Invoke { look, target } => next(ClosurePath {
            state: *target,
            certain: false,
            marks: appended(&path.marks, *look),
            ..path.clone()
        }),
        Transition::Recall {
            look,
            tracked,
            negative,
            target,
        } => next(ClosurePath {
            state: *target,
            allowed: if past.recalling {
                path.allowed & recalled_kinds(past, past_state, *tracked, *negative)
            } else {
                path.allowed
            },
            certain: path.certain && past.recalling,
            marks: appended(&path.marks, *look),
            ..path.clone()
        }),
        Transition::Gate { look, negative, target } => next(ClosurePath {
            state: *target,
            gates: appended(
                &path.gates,
                ClosureGate {
                    look: *look,
                    negative: *negative,
                    past: past_state,
                },
            ),
            ..path.clone()
        }),
        Transition::Consume { set, certain, .. } => {
            if alphabet.set_kinds[*set as usize] & path.allowed != 0 {
                out.push(ClosureItem::Consume {
                    state: path.state,
                    kinds: path.allowed,
                    certain: path.certain && *certain,
                    marks: Rc::clone(&path.marks),
                    gates: Rc::clone(&path.gates),
                });
            }
        }
        Transition::Accept => {
            if path.allowed & mask_of(BOUNDARY) != 0 {
                out.push(ClosureItem::Accept {
                    certain: path.certain,
                    gates: Rc::clone(&path.gates),
                });
            }
        }
        Transition::Success { context } => out.push(ClosureItem::Success {
            context: *context,
            kinds: path.allowed,
            certain: path.certain,
            gates: Rc::clone(&path.gates),
        }),
        Transition::Recalled { .. } | Transition::Dead => {}
    }
}

fn collect_closure(
    automaton: &EpsilonAutomaton,
    alphabet: &Alphabet,
    past: &Past,
    past_state: u32,
    state: u32,
    meter: &WorkMeter,
) -> Work<Vec<ClosureItem>> {
    let mut out = Vec::new();
    let empty: Rc<[u32]> = Rc::from(Vec::new());
    let mut pending = vec![ClosurePath {
        state,
        allowed: ALL_KINDS,
        loops: Rc::clone(&empty),
        certain: true,
        marks: empty,
        gates: Rc::from(Vec::new()),
    }];

    while let Some(path) = pending.pop() {
        meter.spend(1)?;

        if path.allowed == 0 {
            continue;
        }

        closure_step(automaton, alphabet, past, past_state, &path, &mut out, &mut pending);
    }

    Ok(out)
}

fn successors_of(transition: &Transition) -> &[u32] {
    match transition {
        Transition::Split(targets) => targets,
        Transition::Accept | Transition::Success { .. } | Transition::Recalled { .. } | Transition::Dead => &[],
        Transition::Assert { target, .. }
        | Transition::Consume { target, .. }
        | Transition::Enter { target, .. }
        | Transition::Exit { target, .. }
        | Transition::Doubt { target }
        | Transition::Invoke { target, .. }
        | Transition::Recall { target, .. }
        | Transition::Gate { target, .. } => std::slice::from_ref(target),
    }
}

fn leads_to_recall(automaton: &EpsilonAutomaton) -> Vec<bool> {
    let size = automaton.transitions.len();
    let mut predecessors: Vec<Vec<u32>> = vec![Vec::new(); size];
    let recalls = automaton
        .transitions
        .iter()
        .enumerate()
        .filter(|(_, transition)| matches!(transition, Transition::Recall { .. }))
        .map(|(state, _)| state);

    for (state, transition) in automaton.transitions.iter().enumerate() {
        for &target in successors_of(transition) {
            predecessors[target as usize].push(state as u32);
        }
    }

    reach(size, recalls, |state, visit| {
        visit.extend(predecessors[state].iter().map(|&source| source as usize));
    })
}

fn push_event(events: &mut FxIndexMap<u32, Vec<StepEvent>>, piece: u32, event: StepEvent) {
    events.entry(piece).or_default().push(event);
}

struct OrderedBuilder<'a> {
    automaton: &'a EpsilonAutomaton,
    alphabet: &'a Alphabet,
    past: &'a Past,
    meter: &'a WorkMeter,
    ahead: Option<Vec<bool>>,
    closure_ids: FxHashMap<u64, u32>,
    closure_items: Vec<Rc<Vec<ClosureItem>>>,
    closure_signatures: Vec<u32>,
    signature_ids: FxHashMap<Rc<Vec<ClosureItem>>, u32>,
    state_ids: FxHashMap<(u32, u32, u32), u32>,
    states: Vec<OrderedState>,
    queue: Vec<u32>,
}

impl OrderedBuilder<'_> {
    fn past_at(&self, past_state: u32, state: u32) -> u32 {
        match &self.ahead {
            Some(ahead) if !ahead[state as usize] => forget(self.past, past_state),
            _ => past_state,
        }
    }

    fn closure_of(&mut self, past_state: u32, state: u32) -> Work<u32> {
        let key = past_state as u64 * self.automaton.transitions.len() as u64 + state as u64;

        if let Some(&cached) = self.closure_ids.get(&key) {
            return Ok(cached);
        }

        let items = Rc::new(collect_closure(
            self.automaton,
            self.alphabet,
            self.past,
            past_state,
            state,
            self.meter,
        )?);
        let next_signature = self.signature_ids.len() as u32;
        let signature = *self.signature_ids.entry(Rc::clone(&items)).or_insert(next_signature);
        let id = self.closure_items.len() as u32;

        self.closure_ids.insert(key, id);
        self.closure_items.push(items);
        self.closure_signatures.push(signature);
        Ok(id)
    }

    fn intern(&mut self, past_state: u32, state: u32, context: u32) -> Work<u32> {
        let closure = self.closure_of(past_state, state)? as usize;
        let remembered = self.past.recalling && past_state < self.past.forgotten;
        let key = (
            self.closure_signatures[closure],
            context,
            if remembered { past_state + 1 } else { 0 },
        );

        if let Some(&known) = self.state_ids.get(&key) {
            return Ok(known);
        }

        let items = Rc::clone(&self.closure_items[closure]);
        let mut seen = FxHashSet::default();
        let marks = items
            .iter()
            .filter_map(|item| match item {
                ClosureItem::Consume { marks, .. } => Some(marks.iter().copied()),
                _ => None,
            })
            .flatten()
            .filter(|&mark| seen.insert(mark))
            .collect();

        self.states.push(OrderedState {
            past: past_state,
            context,
            items,
            marks,
            exits: Vec::new(),
            events: FxIndexMap::default(),
        });
        self.meter.spend(1)?;

        let id = self.states.len() as u32 - 1;

        self.state_ids.insert(key, id);
        self.queue.push(id);
        Ok(id)
    }

    fn resolve(&mut self, gates: &[ClosureGate]) -> Work<Rc<[StepGate]>> {
        let mut resolved = Vec::with_capacity(gates.len());

        for gate in gates {
            let look = &self.automaton.gates[gate.look as usize];
            let (start, context, depth) = (look.start, look.context, look.depth);
            let past_state = self.past_at(gate.past, start);

            resolved.push(StepGate {
                state: self.intern(past_state, start, context)?,
                negative: gate.negative,
                depth,
            });
        }

        Ok(Rc::from(resolved))
    }

    fn expand(&mut self, id: u32) -> Work<()> {
        let (items, state_context, state_past) = {
            let state = &self.states[id as usize];

            (Rc::clone(&state.items), state.context, state.past)
        };
        let mut exits = Vec::new();
        let mut events: FxIndexMap<u32, Vec<StepEvent>> = FxIndexMap::default();

        for item in items.iter() {
            match item {
                ClosureItem::Accept { certain, gates } => {
                    if !certain {
                        continue;
                    }

                    let gates = self.resolve(gates)?;

                    if state_context == 0 {
                        exits.push(StateExit {
                            kinds: mask_of(BOUNDARY),
                            gates,
                        });
                    }
                }
                ClosureItem::Success {
                    context,
                    kinds,
                    certain,
                    gates,
                } => {
                    if !certain {
                        continue;
                    }

                    let gates = self.resolve(gates)?;

                    if *context == state_context {
                        exits.push(StateExit {
                            kinds: *kinds,
                            gates: Rc::clone(&gates),
                        });
                    }

                    for (piece, &kind) in self.alphabet.piece_kinds.iter().enumerate() {
                        if kinds & mask_of(kind) != 0 {
                            push_event(
                                &mut events,
                                piece as u32,
                                StepEvent::Stop {
                                    context: *context,
                                    gates: Rc::clone(&gates),
                                },
                            );
                        }
                    }
                }
                ClosureItem::Consume {
                    state,
                    kinds,
                    certain,
                    gates,
                    ..
                } => {
                    let Transition::Consume {
                        set,
                        target,
                        context,
                        prefix,
                        ..
                    } = self.automaton.transitions[*state as usize]
                    else {
                        continue;
                    };
                    let gates = self.resolve(gates)?;

                    for &piece in &self.alphabet.set_pieces[set as usize] {
                        let kind = self.alphabet.piece_kinds[piece as usize];

                        if kinds & mask_of(kind) == 0 {
                            continue;
                        }

                        let advanced = self.past.next[state_past as usize * self.past.pieces + piece as usize];
                        let past_state = self.past_at(advanced, target);
                        let target_state = self.intern(past_state, target, context)?;

                        push_event(
                            &mut events,
                            piece,
                            StepEvent::Move {
                                target: target_state,
                                certain: *certain,
                                context,
                                prefix,
                                gates: Rc::clone(&gates),
                            },
                        );
                        self.meter.spend(1)?;
                    }
                }
            }
        }

        let state = &mut self.states[id as usize];

        state.exits = exits;
        state.events = events;
        Ok(())
    }
}

/// Removes ε-moves, turning the automaton into prioritized per-piece steps between closures, each aware of the text it follows
pub fn build_ordered(
    automaton: &EpsilonAutomaton,
    alphabet: &Alphabet,
    past: &Past,
    meter: &WorkMeter,
) -> Work<OrderedAutomaton> {
    let mut builder = OrderedBuilder {
        automaton,
        alphabet,
        past,
        meter,
        ahead: if past.recalling { Some(leads_to_recall(automaton)) } else { None },
        closure_ids: FxHashMap::default(),
        closure_items: Vec::new(),
        closure_signatures: Vec::new(),
        signature_ids: FxHashMap::default(),
        state_ids: FxHashMap::default(),
        states: Vec::new(),
        queue: Vec::new(),
    };
    let mut starts = Vec::new();

    for &past_state in &past.starts {
        let past_state = builder.past_at(past_state, automaton.start);
        let start = builder.intern(past_state, automaton.start, 0)?;

        if !starts.contains(&start) {
            starts.push(start);
        }
    }

    let mut head = 0;

    while head < builder.queue.len() {
        let id = builder.queue[head];

        builder.expand(id)?;
        head += 1;
    }

    Ok(OrderedAutomaton {
        states: builder.states,
        starts,
    })
}

fn for_each_shadow(ordered: &OrderedAutomaton, mut visit: impl FnMut(u32, u32)) {
    let mut later_contexts = FxHashSet::default();

    for (source, state) in ordered.states.iter().enumerate() {
        for events in state.events.values() {
            later_contexts.clear();

            for event in events.iter().rev() {
                let StepEvent::Move {
                    target, certain, context, ..
                } = event
                else {
                    continue;
                };

                if *certain && later_contexts.contains(context) {
                    visit(source as u32, *target);
                }

                later_contexts.insert(*context);
            }
        }
    }
}

/// Lists the step targets whose success would cancel a later step
fn shadowing_targets(ordered: &OrderedAutomaton, keep: &dyn Fn(u32) -> bool, into: &mut FxHashSet<u32>) {
    for_each_shadow(ordered, |source, target| {
        if keep(source) {
            into.insert(target);
        }
    });
}

/// Marks the states whose next step depends on the input left to read, through a sibling or a lookahead
pub fn deciding_states(ordered: &OrderedAutomaton) -> Vec<bool> {
    let mut deciding = vec![false; ordered.states.len()];

    for_each_shadow(ordered, |source, _| deciding[source as usize] = true);

    for (id, state) in ordered.states.iter().enumerate() {
        if state
            .events
            .values()
            .any(|events| events.iter().any(|event| !event.gates().is_empty()))
        {
            deciding[id] = true;
        }
    }

    deciding
}

/// Lists the states that succeed whatever input follows
pub fn sure_states(ordered: &OrderedAutomaton, alphabet: &Alphabet) -> FxHashSet<u32> {
    let following = alphabet
        .piece_kinds
        .iter()
        .fold(mask_of(BOUNDARY), |mask, &kind| mask | mask_of(kind));

    ordered
        .states
        .iter()
        .enumerate()
        .filter(|(_, state)| {
            state
                .exits
                .iter()
                .any(|exit| exit.gates.is_empty() && exit.kinds & following == following)
        })
        .map(|(id, _)| id as u32)
        .collect()
}

/// Lists the lookahead bodies the given states consult
fn gate_states(ordered: &OrderedAutomaton, keep: &dyn Fn(u32) -> bool, into: &mut FxHashSet<u32>) {
    for (id, state) in ordered.states.iter().enumerate() {
        if !keep(id as u32) {
            continue;
        }

        for exit in &state.exits {
            into.extend(exit.gates.iter().map(|gate| gate.state));
        }

        for events in state.events.values() {
            for event in events {
                into.extend(event.gates().iter().map(|gate| gate.state));
            }
        }
    }
}

/// Lays the prioritized steps out as a plain graph whose labels are the pieces they consume
pub fn ordered_graph(ordered: &OrderedAutomaton) -> Digraph {
    let mut sources = Vec::new();
    let mut targets = Vec::new();
    let mut labels = Vec::new();

    for (id, state) in ordered.states.iter().enumerate() {
        for (&piece, events) in &state.events {
            for event in events {
                if let StepEvent::Move { target, .. } = event {
                    sources.push(id as u32);
                    targets.push(*target);
                    labels.push(piece);
                }
            }
        }
    }

    to_digraph(ordered.states.len(), &sources, &targets, &labels)
}

/// Lists the states whose success the kept states consult, through a shadowed step or a lookahead gate
pub fn consulted_states(ordered: &OrderedAutomaton, keep: &dyn Fn(u32) -> bool) -> FxHashSet<u32> {
    let mut consulted = FxHashSet::default();

    shadowing_targets(ordered, keep, &mut consulted);
    gate_states(ordered, keep, &mut consulted);
    consulted
}
