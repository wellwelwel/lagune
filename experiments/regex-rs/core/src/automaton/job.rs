use crate::budget::WorkMeter;
use crate::syntax::tree::{Captures, NodeRef, PatternFlags};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobScope {
    Search,
    WholeMatch,
    Submatch,
}

/// One oriented tree to judge in one scope, sharing its pattern's captures and work meter
#[derive(Clone)]
pub struct AutomatonJob<'a> {
    pub root: NodeRef,
    pub captures: Rc<Captures>,
    pub direction: Direction,
    pub flags: PatternFlags,
    pub scope: JobScope,
    pub meter: &'a WorkMeter,
}
