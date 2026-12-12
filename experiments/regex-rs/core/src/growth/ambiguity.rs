//! Whether a product graph lets backtracking explode exponentially, and how many loops it can chain

use super::product::{Product, label_class, label_piece};
use crate::automaton::graph::{component_links, is_cyclic, reach, strongly_connected, to_digraph};
use crate::automaton::intern::KeyIndex;
use crate::budget::{CapReached, Work, WorkMeter};
use crate::fx::{FxHashMap, FxHashSet, FxIndexMap};
use std::rc::Rc;

const PAIRWISE_LIMIT: usize = 16;

const DIAGONAL: u8 = 1;

const APART: u8 = 2;

const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrowthReport {
    pub exponential: bool,
    pub degree: u32,
}

type ClassTargets = FxIndexMap<u32, Vec<u32>>;

type NodeSteps = FxIndexMap<u32, ClassTargets>;

type GroupSteps = FxHashMap<u32, Rc<NodeSteps>>;

type PieceClasses = FxIndexMap<u32, FxHashSet<u32>>;

#[inline]
fn pair_key(left: u32, right: u32, width: u64) -> u64 {
    left as u64 * width + right as u64
}

#[inline]
fn triple_key(first: u32, second: u32, third: u32, width: u64) -> u64 {
    (first as u64 * width + second as u64) * width + third as u64
}

fn node_steps(product: &Product, node: u32, keep: &dyn Fn(u32) -> bool) -> NodeSteps {
    let graph = &product.graph;
    let mut by_piece = NodeSteps::default();

    for edge in graph.edges(node as usize) {
        let target = graph.targets[edge];

        if !keep(target) {
            continue;
        }

        let piece = label_piece(product, graph.labels[edge]);
        let klass = label_class(product, graph.labels[edge]);

        by_piece.entry(piece).or_default().entry(klass).or_default().push(target);
    }

    by_piece
}

fn steps_within(product: &Product, nodes: &[u32], keep: &dyn Fn(u32) -> bool) -> GroupSteps {
    nodes
        .iter()
        .map(|&node| (node, Rc::new(node_steps(product, node, keep))))
        .collect()
}

fn some_targets(steps: &GroupSteps, predicate: fn(&[u32]) -> bool) -> bool {
    steps
        .values()
        .any(|by_piece| by_piece.values().any(|by_class| by_class.values().any(|targets| predicate(targets))))
}

fn forks(targets: &[u32]) -> bool {
    targets.len() > 1
}

fn repeats(targets: &[u32]) -> bool {
    if targets.len() > PAIRWISE_LIMIT {
        let distinct: FxHashSet<u32> = targets.iter().copied().collect();

        return distinct.len() != targets.len();
    }

    (1..targets.len()).any(|index| targets[..index].contains(&targets[index]))
}

struct Exploration<'a> {
    index: KeyIndex,
    sources: Vec<u32>,
    targets: Vec<u32>,
    parts: Vec<u32>,
    meter: &'a WorkMeter,
}

impl<'a> Exploration<'a> {
    fn new(meter: &'a WorkMeter) -> Self {
        Self {
            index: KeyIndex::default(),
            sources: Vec::new(),
            targets: Vec::new(),
            parts: Vec::new(),
            meter,
        }
    }

    /// Numbers a node of the exploration the first time it is reached, keeping its walkers' states
    fn reach_key(&mut self, key: u64, first: u32, second: u32, third: u32) -> Work<u32> {
        let known = self.index.count() as u32;
        let entry = self.index.intern(key);

        if entry < known {
            return Ok(entry);
        }

        self.parts.extend_from_slice(&[first, second, third]);
        self.meter.spend(1)?;
        Ok(entry)
    }

    fn follow(&mut self, head: u32, key: u64, first: u32, second: u32, third: u32) -> Work<()> {
        let target = self.reach_key(key, first, second, third)?;

        self.sources.push(head);
        self.targets.push(target);
        self.meter.spend(1)
    }

    fn follow_pairs(&mut self, head: u32, width: u64, left_targets: &[u32], right_targets: Option<&Vec<u32>>) -> Work<()> {
        let Some(right_targets) = right_targets else {
            return Ok(());
        };

        for &left_target in left_targets {
            for &right_target in right_targets {
                self.follow(head, pair_key(left_target, right_target, width), left_target, right_target, 0)?;
            }
        }

        Ok(())
    }

    fn follow_triples(
        &mut self,
        head: u32,
        width: u64,
        first_targets: &[u32],
        second_targets: &[u32],
        third_targets: Option<&Vec<u32>>,
    ) -> Work<()> {
        let Some(third_targets) = third_targets else {
            return Ok(());
        };

        for &next_first in first_targets {
            for &next_second in second_targets {
                for &next_third in third_targets {
                    self.follow(
                        head,
                        triple_key(next_first, next_second, next_third, width),
                        next_first,
                        next_second,
                        next_third,
                    )?;
                }
            }
        }

        Ok(())
    }

    /// Follows the third walker's steps whose class agrees with the class the first two settled on, the wildcard agreeing with any
    #[allow(clippy::too_many_arguments)]
    fn follow_thirds(
        &mut self,
        head: u32,
        width: u64,
        wildcard: u32,
        joined: u32,
        first_targets: &[u32],
        second_targets: Option<&Vec<u32>>,
        third_by_class: &ClassTargets,
    ) -> Work<()> {
        let Some(second_targets) = second_targets else {
            return Ok(());
        };

        if joined == wildcard {
            for third_targets in third_by_class.values() {
                self.follow_triples(head, width, first_targets, second_targets, Some(third_targets))?;
            }

            return Ok(());
        }

        self.follow_triples(head, width, first_targets, second_targets, third_by_class.get(&joined))?;
        self.follow_triples(head, width, first_targets, second_targets, third_by_class.get(&wildcard))
    }

    fn groups(&self) -> Vec<u32> {
        let labels = vec![0u32; self.sources.len()];

        strongly_connected(
            &to_digraph(self.index.count(), &self.sources, &self.targets, &labels),
            false,
        )
        .component
    }

    #[inline]
    fn first_of(&self, node: usize) -> u32 {
        self.parts[node * 3]
    }

    #[inline]
    fn second_of(&self, node: usize) -> u32 {
        self.parts[node * 3 + 1]
    }

    #[inline]
    fn third_of(&self, node: usize) -> u32 {
        self.parts[node * 3 + 2]
    }
}

fn grows_exponentially(product: &Product, steps: &GroupSteps, members: &[u32], meter: &WorkMeter) -> Work<bool> {
    if some_targets(steps, repeats) {
        return Ok(true);
    }

    if !some_targets(steps, forks) {
        return Ok(false);
    }

    let width = product.graph.size as u64;
    let wildcard = product.wildcard;
    let mut exploration = Exploration::new(meter);

    for &node in members {
        exploration.reach_key(pair_key(node, node, width), node, node, 0)?;
    }

    let mut head = 0;

    while head < exploration.index.count() {
        let left_steps = steps.get(&exploration.first_of(head)).cloned();
        let right_steps = steps.get(&exploration.second_of(head)).cloned();

        if let (Some(left_steps), Some(right_steps)) = (left_steps, right_steps) {
            for (piece, left_by_class) in left_steps.iter() {
                let Some(right_by_class) = right_steps.get(piece) else {
                    continue;
                };

                for (&left_class, left_targets) in left_by_class {
                    if left_class == wildcard {
                        for right_targets in right_by_class.values() {
                            exploration.follow_pairs(head as u32, width, left_targets, Some(right_targets))?;
                        }

                        continue;
                    }

                    exploration.follow_pairs(head as u32, width, left_targets, right_by_class.get(&left_class))?;
                    exploration.follow_pairs(head as u32, width, left_targets, right_by_class.get(&wildcard))?;
                }
            }
        }

        head += 1;
    }

    let groups = exploration.groups();
    let mut sides = vec![0u8; exploration.index.count()];

    for node in 0..exploration.index.count() {
        sides[groups[node] as usize] |= if exploration.first_of(node) == exploration.second_of(node) {
            DIAGONAL
        } else {
            APART
        };
    }

    Ok(sides.contains(&(DIAGONAL | APART)))
}

#[allow(clippy::too_many_arguments)]
fn connects_two_loops(
    product: &Product,
    component: &[u32],
    members: &[Vec<u32>],
    source: usize,
    target: usize,
    between: &[bool],
    source_steps: &GroupSteps,
    target_steps: &GroupSteps,
    meter: &WorkMeter,
) -> Work<bool> {
    let width = product.graph.size as u64;

    if (width as f64) * (width as f64) * (width as f64) > MAX_SAFE_INTEGER {
        return Err(CapReached);
    }

    let wildcard = product.wildcard;
    let mut bridge: FxHashMap<u32, Rc<NodeSteps>> = FxHashMap::default();
    let mut exploration = Exploration::new(meter);
    let in_between = |node: u32| between[component[node as usize] as usize];

    for &first in &members[source] {
        for &third in &members[target] {
            exploration.reach_key(triple_key(first, first, third, width), first, first, third)?;
        }
    }

    let mut head = 0;

    while head < exploration.index.count() {
        let first = exploration.first_of(head);
        let second = exploration.second_of(head);
        let third = exploration.third_of(head);

        if second == third && component[second as usize] as usize == target {
            exploration.follow(head as u32, triple_key(first, first, second, width), first, first, second)?;
        }

        let first_steps = source_steps.get(&first).cloned();
        let second_steps = Rc::clone(
            bridge
                .entry(second)
                .or_insert_with(|| Rc::new(node_steps(product, second, &in_between))),
        );
        let third_steps = target_steps.get(&third).cloned();

        if let (Some(first_steps), Some(third_steps)) = (first_steps, third_steps) {
            for (piece, first_by_class) in first_steps.iter() {
                let (Some(second_by_class), Some(third_by_class)) = (second_steps.get(piece), third_steps.get(piece))
                else {
                    continue;
                };

                for (&first_class, first_targets) in first_by_class {
                    if first_class == wildcard {
                        for (&second_class, second_targets) in second_by_class {
                            exploration.follow_thirds(
                                head as u32,
                                width,
                                wildcard,
                                second_class,
                                first_targets,
                                Some(second_targets),
                                third_by_class,
                            )?;
                        }

                        continue;
                    }

                    exploration.follow_thirds(
                        head as u32,
                        width,
                        wildcard,
                        first_class,
                        first_targets,
                        second_by_class.get(&first_class),
                        third_by_class,
                    )?;
                    exploration.follow_thirds(
                        head as u32,
                        width,
                        wildcard,
                        first_class,
                        first_targets,
                        second_by_class.get(&wildcard),
                        third_by_class,
                    )?;
                }
            }
        }

        head += 1;
    }

    let groups = exploration.groups();

    for node in 0..exploration.index.count() {
        let first = exploration.first_of(node);
        let second = exploration.second_of(node);
        let third = exploration.third_of(node);

        if component[third as usize] as usize != target || first != second {
            continue;
        }

        if let Some(partner) = exploration.index.key_of(triple_key(first, third, third, width))
            && groups[partner as usize] == groups[node]
        {
            return Ok(true);
        }
    }

    Ok(false)
}

fn reachable_groups(start: usize, links: &[Vec<u32>], meter: &WorkMeter) -> Work<Vec<bool>> {
    meter.spend(links.len())?;

    Ok(reach(links.len(), [start], |group, visit| {
        visit.extend(links[group].iter().map(|&next| next as usize));
    }))
}

fn piece_classes_of(steps: &GroupSteps) -> PieceClasses {
    let mut pieces = PieceClasses::default();

    for by_piece in steps.values() {
        for (&piece, by_class) in by_piece.iter() {
            pieces.entry(piece).or_default().extend(by_class.keys().copied());
        }
    }

    pieces
}

fn shares_step(left: &PieceClasses, right: &PieceClasses, wildcard: u32) -> bool {
    left.iter().any(|(piece, left_classes)| {
        let Some(right_classes) = right.get(piece) else {
            return false;
        };

        left_classes.contains(&wildcard)
            || right_classes.contains(&wildcard)
            || left_classes.iter().any(|klass| right_classes.contains(klass))
    })
}

/// Reports whether a product graph lets backtracking explode exponentially, and how many loops it can chain
pub fn assess_growth(product: &Product, meter: &WorkMeter) -> Work<GrowthReport> {
    let graph = &product.graph;
    let wildcard = product.wildcard;
    let components = strongly_connected(graph, true);
    let component = &components.component;
    let members = &components.members;
    let count = members.len();
    let atomic: Vec<bool> = members.iter().map(|group| !is_cyclic(graph, group)).collect();
    let mut self_steps: Vec<Option<Rc<GroupSteps>>> = vec![None; count];

    let mut steps_of = |group: usize| -> Rc<GroupSteps> {
        Rc::clone(self_steps[group].get_or_insert_with(|| {
            Rc::new(steps_within(product, &members[group], &|target| {
                component[target as usize] as usize == group
            }))
        }))
    };

    for group in 0..count {
        if !atomic[group] && grows_exponentially(product, &steps_of(group), &members[group], meter)? {
            return Ok(GrowthReport {
                exponential: true,
                degree: 2,
            });
        }
    }

    let links = component_links(graph, &components);
    let piece_classes: Vec<PieceClasses> = (0..count)
        .map(|group| {
            if atomic[group] {
                PieceClasses::default()
            } else {
                piece_classes_of(&steps_of(group))
            }
        })
        .collect();
    let mut degrees = vec![0u32; count];
    let mut between = vec![false; count];

    for group in 0..count {
        let deepest = links.forward[group]
            .iter()
            .map(|&next| degrees[next as usize])
            .max()
            .unwrap_or(0);

        if deepest == 0 {
            degrees[group] = if atomic[group] { 0 } else { 1 };
            continue;
        }

        if atomic[group] {
            degrees[group] = deepest;
            continue;
        }

        let downstream = reachable_groups(group, &links.forward, meter)?;
        let mut chained = false;
        let mut target = 0;

        while target < count && !chained {
            if target == group
                || !downstream[target]
                || atomic[target]
                || degrees[target] != deepest
                || !shares_step(&piece_classes[group], &piece_classes[target], wildcard)
            {
                target += 1;
                continue;
            }

            let upstream = reachable_groups(target, &links.backward, meter)?;

            for middle in 0..count {
                between[middle] = downstream[middle] && upstream[middle];
            }

            chained = connects_two_loops(
                product,
                component,
                members,
                group,
                target,
                &between,
                &steps_of(group),
                &steps_of(target),
                meter,
            )?;
            target += 1;
        }

        degrees[group] = if chained { deepest + 1 } else { deepest };
    }

    Ok(GrowthReport {
        exponential: false,
        degree: degrees.into_iter().max().unwrap_or(0),
    })
}
