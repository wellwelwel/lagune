//! The kinds of character an assertion tells apart: the edge of the input, a line terminator, a word character, and the rest

use crate::syntax::tree::AssertionTest;

pub const BOUNDARY: u32 = 0;

pub const LINE: u32 = 1;

pub const WORD: u32 = 2;

pub const EXTRA_WORD: u32 = 3;

pub const OTHER: u32 = 4;

pub const KIND_COUNT: usize = 5;

pub const KINDS: [u32; KIND_COUNT] = [0, 1, 2, 3, 4];

pub const ALL_KINDS: u32 = (1 << KIND_COUNT) - 1;

#[inline]
pub fn mask_of(kind: u32) -> u32 {
    1 << kind
}

pub fn is_line_test(test: AssertionTest) -> bool {
    matches!(test, AssertionTest::Begin | AssertionTest::End)
}

fn word_mask(unicode_word: bool) -> u32 {
    mask_of(WORD) | if unicode_word { mask_of(EXTRA_WORD) } else { 0 }
}

/// Lists which kinds the next character may have once an assertion holds after a character of the given kind
pub fn allowed_after(test: AssertionTest, multiline: bool, unicode_word: bool, previous: u32) -> u32 {
    match test {
        AssertionTest::Begin => {
            let at_line_start = previous == BOUNDARY || (multiline && previous == LINE);

            if at_line_start { ALL_KINDS } else { 0 }
        }
        AssertionTest::End => mask_of(BOUNDARY) | if multiline { mask_of(LINE) } else { 0 },
        AssertionTest::Word | AssertionTest::NotWord => {
            let words = word_mask(unicode_word);
            let after_word = words & mask_of(previous) != 0;
            let same_side = if after_word { words } else { ALL_KINDS & !words };
            let other_side = if after_word { ALL_KINDS & !words } else { words };

            if test == AssertionTest::Word { other_side } else { same_side }
        }
    }
}
