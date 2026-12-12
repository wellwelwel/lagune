//! How the backtracking work of an oriented tree grows with its input: exponentially, or as a polynomial of some degree

pub mod ambiguity;
pub mod product;

use crate::automaton::alphabet::Alphabet;
use crate::automaton::compile::{CompiledJob, compile};
use crate::automaton::epsilon::SeparateLook;
use crate::automaton::graph::{Components, Digraph, ancestors_of, cyclic_states, strongly_connected};
use crate::automaton::job::{AutomatonJob, JobScope};
use crate::automaton::lookahead::{lookahead_from, reader_of, sure_lookahead};
use crate::automaton::ordered::{OrderedAutomaton, build_ordered, consulted_states, deciding_states, ordered_graph};
use crate::budget::Work;
use crate::fx::{FxHashMap, FxHashSet};
use crate::syntax::codeset::{CodeSet, empty_set, overlaps, union};
use crate::syntax::tree::NodeRef;
pub use ambiguity::GrowthReport;
use ambiguity::assess_growth;
use product::build_product;
use std::cell::RefCell;
use std::rc::Rc;

const STEADY: GrowthReport = GrowthReport {
    exponential: false,
    degree: 0,
};

#[derive(Clone)]
pub struct JobReport {
    pub exponential: bool,
    pub degree: u32,
    pub cyclic_chars: CodeSet,
}

impl JobReport {
    pub fn growth(&self) -> GrowthReport {
        GrowthReport {
            exponential: self.exponential,
            degree: self.degree,
        }
    }
}

thread_local! {
    static LOOK_CACHE: RefCell<FxHashMap<usize, (NodeRef, JobReport)>> = RefCell::new(FxHashMap::default());
}

/// Drops the lookaround reports one analysis kept, once nothing reads them
pub fn forget_looks() {
    LOOK_CACHE.with(|cache| cache.borrow_mut().clear());
}

pub fn grows(growth: GrowthReport) -> bool {
    growth.exponential || growth.degree >= 2
}

/// Tells whether one growth is stronger than another: exponential first, then the higher degree
pub fn outgrows(left: GrowthReport, right: GrowthReport) -> bool {
    if left.exponential == right.exponential {
        left.degree > right.degree
    } else {
        left.exponential
    }
}

fn group_chars(graph: &Digraph, alphabet: &Alphabet, group: &[u32]) -> CodeSet {
    let inside: FxHashSet<u32> = group.iter().copied().collect();
    let mut chars = empty_set();

    for &node in group {
        for edge in graph.edges(node as usize) {
            if inside.contains(&graph.targets[edge]) {
                chars = union(&chars, &alphabet.piece_sets[graph.labels[edge] as usize]);
            }
        }
    }

    chars
}

fn cycle_chars(graph: &Digraph, alphabet: &Alphabet, components: &Components, keep: impl Fn(&[u32]) -> bool) -> CodeSet {
    components
        .members
        .iter()
        .filter(|group| keep(group))
        .fold(empty_set(), |chars, group| union(&chars, &group_chars(graph, alphabet, group)))
}

fn loops_before(
    ordered: &OrderedAutomaton,
    graph: &Digraph,
    components: &Components,
    cyclic: &[bool],
    alphabet: &Alphabet,
    look: u32,
) -> CodeSet {
    let marked: Vec<bool> = ordered.states.iter().map(|state| state.marks.contains(&look)).collect();
    let ancestors = ancestors_of(graph, &marked);

    cycle_chars(graph, alphabet, components, |group| {
        group
            .iter()
            .any(|&state| cyclic[state as usize] && ancestors[state as usize])
    })
}

fn precise_growth(
    job: &AutomatonJob,
    ordered: &OrderedAutomaton,
    alphabet: &Alphabet,
    graph: &Digraph,
    ancestors: &[bool],
) -> Work<GrowthReport> {
    let relevant = consulted_states(ordered, &|state| ancestors[state as usize]);
    let lookahead = lookahead_from(&reader_of(ordered, alphabet, &relevant), ordered, alphabet, &relevant, job.meter)?;
    let deciding = ancestors_of(graph, &deciding_states(ordered));

    assess_growth(
        &build_product(ordered, &lookahead, ancestors, &deciding, job.meter)?,
        job.meter,
    )
}

fn look_growth(report: &JobReport, repeated: bool) -> GrowthReport {
    if report.exponential {
        return GrowthReport {
            exponential: true,
            degree: report.degree,
        };
    }

    if repeated {
        return GrowthReport {
            exponential: false,
            degree: report.degree + 1,
        };
    }

    if grows(report.growth()) { report.growth() } else { STEADY }
}

fn judge(job: &AutomatonJob, compiled: &CompiledJob) -> Work<JobReport> {
    let CompiledJob { epsilon, alphabet, past } = compiled;
    let ordered = build_ordered(epsilon, alphabet, past, job.meter)?;
    let graph = ordered_graph(&ordered);
    let components = strongly_connected(&graph, true);
    let cyclic = cyclic_states(&graph, &components);
    let ancestors = ancestors_of(&graph, &cyclic);
    let blind = sure_lookahead(alphabet.piece_kinds.len(), FxHashSet::default());
    let coarse = assess_growth(
        &build_product(&ordered, &blind, &ancestors, &vec![false; ordered.states.len()], job.meter)?,
        job.meter,
    )?;
    let growth = if grows(coarse) {
        precise_growth(job, &ordered, alphabet, &graph, &ancestors)?
    } else {
        coarse
    };
    let cyclic_chars = if job.scope == JobScope::Submatch {
        cycle_chars(&graph, alphabet, &components, |group| {
            group.iter().any(|&state| cyclic[state as usize])
        })
    } else {
        empty_set()
    };

    if growth.exponential {
        return Ok(JobReport {
            exponential: true,
            degree: growth.degree,
            cyclic_chars,
        });
    }

    let mut strongest = growth;

    for (index, look) in epsilon.looks.iter().enumerate() {
        let report = analyze_look(look, job)?;
        let repeated = report.degree >= 1
            && overlaps(
                &loops_before(&ordered, &graph, &components, &cyclic, alphabet, index as u32),
                &report.cyclic_chars,
            );
        let candidate = look_growth(&report, repeated);

        if outgrows(candidate, strongest) {
            strongest = candidate;
        }
    }

    Ok(JobReport {
        exponential: strongest.exponential,
        degree: strongest.degree,
        cyclic_chars,
    })
}

/// Judges one oriented tree in its scope, refining lookbehinds only when the coarse automaton shows growth
pub fn analyze_job(job: &AutomatonJob) -> Work<JobReport> {
    let coarse = judge(job, &compile(job, false)?)?;

    if !grows(coarse.growth()) {
        return Ok(coarse);
    }

    let recalled = compile(job, true)?;

    if !recalled.past.recalling {
        return Ok(coarse);
    }

    judge(job, &recalled)
}

fn analyze_look(look: &SeparateLook, outer: &AutomatonJob) -> Work<JobReport> {
    let key = Rc::as_ptr(&look.body) as usize;

    if let Some(cached) = LOOK_CACHE.with(|cache| cache.borrow().get(&key).map(|(_, report)| report.clone())) {
        return Ok(cached);
    }

    let report = analyze_job(&AutomatonJob {
        root: Rc::clone(&look.body),
        captures: Rc::clone(&outer.captures),
        direction: look.direction,
        flags: outer.flags,
        scope: JobScope::Submatch,
        meter: outer.meter,
    })?;

    LOOK_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .insert(key, (Rc::clone(&look.body), report.clone()))
    });

    Ok(report)
}
