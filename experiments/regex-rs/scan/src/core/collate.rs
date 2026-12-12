//! `String.prototype.localeCompare` with no locale, which Node answers with ICU's root
//! collation at tertiary strength (the `en-US` default here). ICU4X carries the same CLDR rules.

use std::cmp::Ordering;
use std::sync::LazyLock;

use icu_collator::options::CollatorOptions;
use icu_collator::{Collator, CollatorBorrowed};

static COLLATOR: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
    Collator::try_new(Default::default(), CollatorOptions::default())
        .unwrap_or_else(|error| panic!("the compiled root collation data loads: {error}"))
});

/// `left.localeCompare(right)` for strings Rust can hold.
pub fn compare_str(left: &str, right: &str) -> Ordering {
    COLLATOR.compare(left, right)
}

/// `left.localeCompare(right)` for any JavaScript string, unpaired surrogates included.
pub fn compare_units(left: &[u16], right: &[u16]) -> Ordering {
    COLLATOR.compare_utf16(left, right)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Compares with the signs Node's `localeCompare` gave for the pairs a file lists, when
    /// `LAGUNE_COLLATION_CASES` names one: `[[leftUnits, rightUnits, sign], ...]`.
    #[test]
    fn agrees_with_node() {
        let Ok(path) = std::env::var("LAGUNE_COLLATION_CASES") else {
            return;
        };
        let cases: Vec<(Vec<u16>, Vec<u16>, i8)> =
            serde_json::from_str(&std::fs::read_to_string(path).expect("cases")).expect("json");
        let differing: Vec<String> = cases
            .iter()
            .filter(|(left, right, sign)| compare_units(left, right) as i8 != *sign)
            .map(|(left, right, sign)| format!("{left:x?} {right:x?} node {sign}"))
            .collect();

        assert!(
            differing.is_empty(),
            "{} of {} differ:\n{}",
            differing.len(),
            cases.len(),
            differing[..differing.len().min(20)].join("\n")
        );
    }
}
