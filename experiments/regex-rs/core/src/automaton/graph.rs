//! Plain directed graphs packed into adjacency arrays, with their strongly connected components

pub struct Digraph {
    pub size: usize,
    pub offsets: Vec<u32>,
    pub targets: Vec<u32>,
    pub labels: Vec<u32>,
}

pub struct Components {
    pub component: Vec<u32>,
    pub members: Vec<Vec<u32>>,
}

pub struct ComponentLinks {
    pub forward: Vec<Vec<u32>>,
    pub backward: Vec<Vec<u32>>,
}

impl Digraph {
    #[inline]
    pub fn edges(&self, node: usize) -> std::ops::Range<usize> {
        self.offsets[node] as usize..self.offsets[node + 1] as usize
    }
}

/// Packs an edge list into adjacency arrays, keeping parallel edges and their labels
pub fn to_digraph(size: usize, sources: &[u32], targets: &[u32], labels: &[u32]) -> Digraph {
    let mut offsets = vec![0u32; size + 1];

    for &source in sources {
        offsets[source as usize + 1] += 1;
    }

    for node in 0..size {
        offsets[node + 1] += offsets[node];
    }

    let mut cursor = offsets[..size].to_vec();
    let mut packed_targets = vec![0u32; sources.len()];
    let mut packed_labels = vec![0u32; sources.len()];

    for edge in 0..sources.len() {
        let source = sources[edge] as usize;
        let slot = cursor[source] as usize;

        packed_targets[slot] = targets[edge];
        packed_labels[slot] = labels[edge];
        cursor[source] += 1;
    }

    Digraph {
        size,
        offsets,
        targets: packed_targets,
        labels: packed_labels,
    }
}

/// Splits a graph into strongly connected components, numbered sinks first, listing each one's members when asked
pub fn strongly_connected(graph: &Digraph, listed: bool) -> Components {
    let size = graph.size;
    let mut order = vec![-1i32; size];
    let mut low = vec![0i32; size];
    let mut on_stack = vec![false; size];
    let mut component = vec![u32::MAX; size];
    let mut members: Vec<Vec<u32>> = Vec::new();
    let mut stack = Vec::with_capacity(size);
    let mut call_nodes: Vec<usize> = Vec::with_capacity(size);
    let mut call_edges: Vec<usize> = Vec::with_capacity(size);
    let mut counter = 0;
    let mut count = 0u32;

    for root in 0..size {
        if order[root] != -1 {
            continue;
        }

        order[root] = counter;
        low[root] = counter;
        counter += 1;
        stack.push(root);
        on_stack[root] = true;
        call_nodes.push(root);
        call_edges.push(graph.offsets[root] as usize);

        while let Some(&node) = call_nodes.last() {
            let top = call_edges.len() - 1;
            let edge = call_edges[top];

            if edge < graph.offsets[node + 1] as usize {
                let next = graph.targets[edge] as usize;

                call_edges[top] = edge + 1;

                if order[next] == -1 {
                    order[next] = counter;
                    low[next] = counter;
                    counter += 1;
                    stack.push(next);
                    on_stack[next] = true;
                    call_nodes.push(next);
                    call_edges.push(graph.offsets[next] as usize);
                } else if on_stack[next] {
                    low[node] = low[node].min(order[next]);
                }

                continue;
            }

            call_nodes.pop();
            call_edges.pop();

            if let Some(&parent) = call_nodes.last() {
                low[parent] = low[parent].min(low[node]);
            }

            if low[node] != order[node] {
                continue;
            }

            if listed {
                members.push(Vec::new());
            }

            loop {
                let member = stack.pop().expect("a member on the stack");

                on_stack[member] = false;
                component[member] = count;

                if listed {
                    members[count as usize].push(member as u32);
                }

                if member == node {
                    break;
                }
            }

            count += 1;
        }
    }

    Components { component, members }
}

fn has_self_loop(graph: &Digraph, node: usize) -> bool {
    graph.edges(node).any(|edge| graph.targets[edge] as usize == node)
}

/// Marks every node reachable from the seeds by following the given adjacency
pub fn reach(size: usize, seeds: impl IntoIterator<Item = usize>, mut neighbors: impl FnMut(usize, &mut Vec<usize>)) -> Vec<bool> {
    let mut seen = vec![false; size];
    let mut queue = Vec::new();
    let mut found = Vec::new();

    for seed in seeds {
        if seen[seed] {
            continue;
        }

        seen[seed] = true;
        queue.push(seed);
    }

    let mut head = 0;

    while head < queue.len() {
        found.clear();
        neighbors(queue[head], &mut found);

        for &next in &found {
            if seen[next] {
                continue;
            }

            seen[next] = true;
            queue.push(next);
        }

        head += 1;
    }

    seen
}

fn reverse_digraph(graph: &Digraph) -> Digraph {
    let mut sources = Vec::with_capacity(graph.targets.len());
    let mut targets = Vec::with_capacity(graph.targets.len());
    let mut labels = Vec::with_capacity(graph.targets.len());

    for node in 0..graph.size {
        for edge in graph.edges(node) {
            sources.push(graph.targets[edge]);
            targets.push(node as u32);
            labels.push(graph.labels[edge]);
        }
    }

    to_digraph(graph.size, &sources, &targets, &labels)
}

/// Tells whether a strongly connected group of nodes holds a cycle
pub fn is_cyclic(graph: &Digraph, group: &[u32]) -> bool {
    group.len() > 1 || has_self_loop(graph, group[0] as usize)
}

/// Marks the nodes that sit on a cycle
pub fn cyclic_states(graph: &Digraph, components: &Components) -> Vec<bool> {
    let mut cyclic = vec![false; graph.size];

    for group in &components.members {
        if is_cyclic(graph, group) {
            for &member in group {
                cyclic[member as usize] = true;
            }
        }
    }

    cyclic
}

/// Marks the nodes from which some marked node can still be reached
pub fn ancestors_of(graph: &Digraph, marked: &[bool]) -> Vec<bool> {
    let reversed = reverse_digraph(graph);
    let seeds = marked.iter().enumerate().filter(|(_, marked)| **marked).map(|(node, _)| node);

    reach(graph.size, seeds, |node, visit| {
        visit.extend(reversed.edges(node).map(|edge| reversed.targets[edge] as usize));
    })
}

/// Lists, without repeats, the components each component steps into and the components that step into it
pub fn component_links(graph: &Digraph, components: &Components) -> ComponentLinks {
    let count = components.members.len();
    let mut forward = vec![Vec::new(); count];
    let mut backward = vec![Vec::new(); count];
    let mut stamps = vec![u32::MAX; count];

    for (from, group) in components.members.iter().enumerate() {
        for &node in group {
            for edge in graph.edges(node as usize) {
                let to = components.component[graph.targets[edge] as usize] as usize;

                if to == from || stamps[to] == from as u32 {
                    continue;
                }

                stamps[to] = from as u32;
                forward[from].push(to as u32);
                backward[to].push(from as u32);
            }
        }
    }

    ComponentLinks { forward, backward }
}
