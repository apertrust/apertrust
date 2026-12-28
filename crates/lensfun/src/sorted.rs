// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/auxfun.cpp)
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.

//! lensfun's sorted arrays (`auxfun.cpp`): its binary-search insertion, its insertion of a
//! unique entry and its binary search, restated step by step, so a list keeps lensfun's order and its ties fall
//! where lensfun's do. The comparators are lensfun's, each returning a negative number, 0 or
//! a positive one, and are called as lensfun calls them, an entry of the list first and the
//! new item second.

/// `_lf_ptr_array_insert_sorted(array, item, compare)`: `item` inserted where a binary
/// search places it, after the entry it meets that compares equal, if any. Returns its
/// index.
pub(crate) fn insert_sorted<T>(
    list: &mut Vec<T>,
    item: T,
    compare: impl Fn(&T, &T) -> i32,
) -> usize {
    let at = sorted_position(list, &item, compare);
    list.insert(at, item);
    at
}

/// Where `_lf_ptr_array_insert_sorted` puts `item`: lensfun's binary search, with its
/// signed bounds, stopping at the first entry that compares equal and going after it.
fn sorted_position<T>(list: &[T], item: &T, compare: impl Fn(&T, &T) -> i32) -> usize {
    let mut m: isize = 0;
    let mut l: isize = 0;
    let mut r = list.len() as isize - 1;
    while l <= r {
        m = (l + r) / 2;
        let cmp = compare(&list[m as usize], item);
        if cmp == 0 {
            return m as usize + 1;
        } else if cmp < 0 {
            l = m + 1;
        } else {
            r = m - 1;
        }
    }
    if r == m {
        m += 1;
    }
    m as usize
}

/// `_lf_ptr_array_insert_unique(array, item, compare, dest)`: `item` inserted as
/// [`insert_sorted`] inserts it, then every entry next to it that compares equal to it
/// removed, so a later entry equal to an earlier one replaces it. Returns its index.
pub(crate) fn insert_unique<T>(
    list: &mut Vec<T>,
    item: T,
    compare: impl Fn(&T, &T) -> i32,
) -> usize {
    let at = insert_sorted(list, item, &compare);
    let mut before = at;
    while before > 0 && compare(&list[before - 1], &list[at]) == 0 {
        before -= 1;
    }
    let mut after = at + 1;
    while after < list.len() && compare(&list[after], &list[at]) == 0 {
        after += 1;
    }
    list.drain(at + 1..after);
    list.drain(before..at);
    before
}

/// `_lf_ptr_array_find_sorted(array, item, compare)`: the index of an entry that compares
/// equal to `item`, the first lensfun's binary search meets, or `None`.
pub(crate) fn find_sorted<T, I: ?Sized>(
    list: &[T],
    item: &I,
    compare: impl Fn(&T, &I) -> i32,
) -> Option<usize> {
    let mut l: isize = 0;
    let mut r = list.len() as isize - 1;
    while l <= r {
        let m = (l + r) / 2;
        let cmp = compare(&list[m as usize], item);
        if cmp == 0 {
            return Some(m as usize);
        } else if cmp < 0 {
            l = m + 1;
        } else {
            r = m - 1;
        }
    }
    None
}

#[cfg(test)]
mod tests;
