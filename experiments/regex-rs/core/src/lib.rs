pub mod amplification;
pub mod automaton;
pub mod budget;
pub mod fx;
pub mod growth;
pub mod regex;
pub mod syntax;
pub mod validate;

pub use regex::{Assessment, MatchScope, Verdict, assess, check};
