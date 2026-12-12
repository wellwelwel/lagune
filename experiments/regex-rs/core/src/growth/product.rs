use crate::automaton::graph::{Digraph, to_digraph};
use crate::automaton::lookahead::{Lookahead, predecessors_of, runs_in_order};
use crate::automaton::ordered::{OrderedAutomaton, StepEvent};
use crate::budget::{Work, WorkMeter};
use crate::fx::FxHashMap;

pub struct Product {
    pub graph: Digraph,
    pub wildcard: u32,
}

/// The piece of the alphabet a product edge label reads
#[inline]
pub fn label_piece(product: &Product, label: u32) -> u32 {
    label / (product.wildcard + 1)
}

/// The class of the input left to read that a product edge label assumes
#[inline]
pub fn label_class(product: &Product, label: u32) -> u32 {
    label % (product.wildcard + 1)
}

struct ProductBuilder<'a> {
    lookahead: &'a Lookahead,
    leads_to_cycle: &'a [bool],
    needs_class: &'a [bool],
    meter: &'a WorkMeter,
    wildcard: u32,
    stride: u32,
    node_ids: FxHashMap<u64, u32>,
    node_state: Vec<u32>,
    node_class: Vec<u32>,
    sources: Vec<u32>,
    targets: Vec<u32>,
    labels: Vec<u32>,
    blocked: Vec<u32>,
}

impl ProductBuilder<'_> {
    fn node_of(&mut self, state: u32, klass: u32) -> Work<u32> {
        let key = state as u64 * self.stride as u64 + klass as u64;

        if let Some(&known) = self.node_ids.get(&key) {
            return Ok(known);
        }

        let node = self.node_state.len() as u32;

        self.node_ids.insert(key, node);
        self.node_state.push(state);
        self.node_class.push(klass);
        self.meter.spend(1)?;
        Ok(node)
    }

    /// Links a node along the steps that run in backtracking order to those that can reach a cycle
    fn connect(&mut self, node: u32, events: &[StepEvent], piece: u32, klass: u32) -> Work<()> {
        let next = (klass % self.wildcard) as usize;
        let current = (self.node_class[node as usize] % self.wildcard) as usize;

        self.blocked.clear();

        for event in events {
            if !runs_in_order(event, self.lookahead, current, next, &mut self.blocked) {
                continue;
            }

            let StepEvent::Move { target, .. } = event else {
                continue;
            };

            if !self.leads_to_cycle[*target as usize] {
                continue;
            }

            let target_class = if self.needs_class[*target as usize] { klass } else { self.wildcard };
            let target_node = self.node_of(*target, target_class)?;

            self.sources.push(node);
            self.targets.push(target_node);
            self.labels.push(piece * self.stride + klass);
            self.meter.spend(1)?;
        }

        Ok(())
    }
}

/// Pairs every prioritized state that can reach a cycle with the class of the input left to read, or the wildcard once no decision ahead depends on it
pub fn build_product(
    ordered: &OrderedAutomaton,
    lookahead: &Lookahead,
    leads_to_cycle: &[bool],
    needs_class: &[bool],
    meter: &WorkMeter,
) -> Work<Product> {
    let wildcard = lookahead.class_count as u32;
    let mut builder = ProductBuilder {
        lookahead,
        leads_to_cycle,
        needs_class,
        meter,
        wildcard,
        stride: wildcard + 1,
        node_ids: FxHashMap::default(),
        node_state: Vec::new(),
        node_class: Vec::new(),
        sources: Vec::new(),
        targets: Vec::new(),
        labels: Vec::new(),
        blocked: Vec::new(),
    };

    for &start in &ordered.starts {
        if !leads_to_cycle[start as usize] {
            continue;
        }

        if !needs_class[start as usize] {
            builder.node_of(start, wildcard)?;
            continue;
        }

        for klass in 0..wildcard {
            builder.node_of(start, klass)?;
        }
    }

    let mut node = 0;

    while node < builder.node_state.len() {
        let state = &ordered.states[builder.node_state[node] as usize];
        let klass = builder.node_class[node];

        for (&piece, events) in &state.events {
            if klass == wildcard {
                builder.connect(node as u32, events, piece, wildcard)?;
                continue;
            }

            for &next in predecessors_of(lookahead, klass as usize, piece as usize) {
                builder.connect(node as u32, events, piece, next)?;
            }
        }

        node += 1;
    }

    Ok(Product {
        graph: to_digraph(builder.node_state.len(), &builder.sources, &builder.targets, &builder.labels),
        wildcard,
    })
}
