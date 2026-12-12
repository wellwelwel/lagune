use super::alphabet::{Alphabet, partition_alphabet};
use super::epsilon::{EpsilonAutomaton, build_epsilon};
use super::job::AutomatonJob;
use super::past::{Past, kind_past, recall_past};
use crate::budget::Work;

pub struct CompiledJob {
    pub epsilon: EpsilonAutomaton,
    pub alphabet: Alphabet,
    pub past: Past,
}

/// Compiles a job, tracking what its lookbehinds read exactly when asked and when that tracking fits
pub fn compile(job: &AutomatonJob, recalling: bool) -> Work<CompiledJob> {
    let epsilon = build_epsilon(job, recalling)?;
    let alphabet = partition_alphabet(&epsilon);

    if epsilon.recalls.is_empty() {
        let past = kind_past(&epsilon, &alphabet);

        return Ok(CompiledJob { epsilon, alphabet, past });
    }

    match recall_past(&epsilon, &alphabet) {
        Some(past) => Ok(CompiledJob { epsilon, alphabet, past }),
        None => compile(job, false),
    }
}
