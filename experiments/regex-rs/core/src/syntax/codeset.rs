//! Character sets as sorted boundary lists: `[start, end, start, end, ...]`, each pair a half-open range

use std::rc::Rc;

pub type CodeSet = Rc<[u32]>;

pub const LEGACY_LIMIT: u32 = 0x10000;

pub const UNICODE_LIMIT: u32 = 0x110000;

thread_local! {
    static EMPTY: CodeSet = Rc::from(Vec::new());
}

pub fn empty_set() -> CodeSet {
    EMPTY.with(Rc::clone)
}

fn toggle(boundaries: &mut Vec<u32>, point: u32) {
    if boundaries.last() == Some(&point) {
        boundaries.pop();
    } else {
        boundaries.push(point);
    }
}

#[inline]
fn combine(left: &[u32], right: &[u32], keep: impl Fn(bool, bool) -> bool) -> CodeSet {
    let mut boundaries = Vec::with_capacity(left.len() + right.len());
    let (mut left_index, mut right_index) = (0, 0);
    let (mut in_left, mut in_right) = (false, false);

    while left_index < left.len() || right_index < right.len() {
        let point = left
            .get(left_index)
            .copied()
            .unwrap_or(u32::MAX)
            .min(right.get(right_index).copied().unwrap_or(u32::MAX));

        if left.get(left_index) == Some(&point) {
            in_left = !in_left;
            left_index += 1;
        }

        if right.get(right_index) == Some(&point) {
            in_right = !in_right;
            right_index += 1;
        }

        if keep(in_left, in_right) != (boundaries.len() % 2 == 1) {
            toggle(&mut boundaries, point);
        }
    }

    Rc::from(boundaries)
}

pub fn range_set(start: u32, end: u32) -> CodeSet {
    if start < end {
        Rc::from(vec![start, end])
    } else {
        empty_set()
    }
}

pub fn point_set(point: u32) -> CodeSet {
    Rc::from(vec![point, point + 1])
}

pub fn union(left: &[u32], right: &[u32]) -> CodeSet {
    combine(left, right, |in_left, in_right| in_left || in_right)
}

pub fn intersect(left: &[u32], right: &[u32]) -> CodeSet {
    combine(left, right, |in_left, in_right| in_left && in_right)
}

pub fn subtract(left: &[u32], right: &[u32]) -> CodeSet {
    combine(left, right, |in_left, in_right| in_left && !in_right)
}

pub fn complement(set: &[u32], limit: u32) -> CodeSet {
    subtract(&range_set(0, limit), set)
}

pub fn from_points(points: &[u32]) -> CodeSet {
    let mut sorted = points.to_vec();

    sorted.sort_unstable();
    sorted.dedup();

    let mut boundaries = Vec::with_capacity(sorted.len() * 2);

    for point in sorted {
        toggle(&mut boundaries, point);
        boundaries.push(point + 1);
    }

    Rc::from(boundaries)
}

pub fn from_ranges(ranges: &[(u32, u32)]) -> CodeSet {
    ranges
        .iter()
        .fold(empty_set(), |set, &(start, end)| union(&set, &range_set(start, end)))
}

pub fn is_empty_set(set: &[u32]) -> bool {
    set.is_empty()
}

pub fn overlaps(left: &[u32], right: &[u32]) -> bool {
    !intersect(left, right).is_empty()
}

pub fn expand_points(set: &[u32]) -> Vec<u32> {
    let mut points = Vec::new();

    for range in set.chunks_exact(2) {
        points.extend(range[0]..range[1]);
    }

    points
}

/// Finds the first position of a sorted list whose value is not below the given one
pub fn lower_bound<T: PartialOrd + Copy>(sorted: &[T], value: T) -> usize {
    let (mut low, mut high) = (0, sorted.len());

    while low < high {
        let middle = (low + high) >> 1;

        if sorted[middle] < value {
            low = middle + 1;
        } else {
            high = middle;
        }
    }

    low
}

pub fn points_within(set: &[u32], sorted_points: &[u32]) -> Vec<u32> {
    let mut found = Vec::new();

    for range in set.chunks_exact(2) {
        let mut position = lower_bound(sorted_points, range[0]);

        while position < sorted_points.len() && sorted_points[position] < range[1] {
            found.push(sorted_points[position]);
            position += 1;
        }
    }

    found
}
