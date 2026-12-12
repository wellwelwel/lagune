//! `hooks/regex/pool.ts`: every distinct reading judged once, spread across threads when the load
//! and the cores make it pay off. Results are keyed by reading, so scheduling never shows.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::hook::extract::Candidate;
use crate::wide::lossy;

const WORKER_LIMIT: usize = 8;
const READINGS_PER_WORKER: usize = 8;

/// `RegexVerdict`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verdict {
    Safe,
    Unsafe,
    Undetermined,
    Invalid,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Safe => "safe",
            Verdict::Unsafe => "unsafe",
            Verdict::Undetermined => "undetermined",
            Verdict::Invalid => "invalid regex",
        }
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// `RegexAssessment`: `reason` and `scope` are present only for unsafe and undetermined, and `scope` is `"search"`, `"whole match"`, or none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub verdict: Verdict,
    pub reason: Option<String>,
    pub scope: Option<String>,
}

/// What judges one reading: its source, its flags, and the repetition limit.
pub type Assess<'a> = &'a (dyn Fn(&str, &str, Option<u64>) -> Assessment + Sync);

fn available_parallelism() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
}

/// Maps the items on up to `threads` threads, each result in its item's place.
fn map_on<T: Sync, R: Send>(items: &[T], threads: usize, work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    if threads < 2 || items.len() < 2 {
        return items.iter().map(work).collect();
    }

    let next = AtomicUsize::new(0);
    let mut slots: Vec<Option<R>> = items.iter().map(|_| None).collect();

    std::thread::scope(|scope| {
        let lanes: Vec<_> = (0..threads.min(items.len()))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();

                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);

                        let Some(item) = items.get(index) else {
                            break done;
                        };

                        done.push((index, work(item)));
                    }
                })
            })
            .collect();

        for lane in lanes {
            match lane.join() {
                Ok(done) => {
                    for (index, result) in done {
                        slots[index] = Some(result);
                    }
                }
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
    });

    slots.into_iter().flatten().collect()
}

/// Maps file work across the available cores, results in input order.
pub fn par_map<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    map_on(items, available_parallelism(), work)
}

/// `workersFor`
fn workers_for(readings: usize) -> usize {
    WORKER_LIMIT
        .min(available_parallelism() / 2)
        .min(readings / READINGS_PER_WORKER)
}

/// `assessReadings`: each reading judged once, the longest sources first across workers as the pool queues them.
pub fn assess_readings(
    readings: Vec<(Vec<u16>, Candidate)>,
    repetition_limit: Option<u64>,
    assess: Assess,
) -> HashMap<Vec<u16>, Assessment> {
    let workers = workers_for(readings.len());
    let mut queue = readings;

    if workers >= 2 {
        queue.sort_by_key(|(_, candidate)| std::cmp::Reverse(candidate.source.len()));
    }

    let judged = map_on(&queue, workers, |(_, candidate)| {
        assess(
            &lossy(&candidate.source),
            &candidate.flags,
            repetition_limit,
        )
    });

    queue.into_iter().map(|(key, _)| key).zip(judged).collect()
}
