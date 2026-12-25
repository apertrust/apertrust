// apertrust-lensfun, a Rust port of the lensfun library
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

use super::{find_sorted, insert_sorted, insert_unique};

/// An entry of a key, which the comparator reads, and a tag, which it does not.
type Entry = (i32, char);

fn by_key(a: &Entry, b: &Entry) -> i32 {
    a.0 - b.0
}

#[test]
fn insert_sorted_keeps_the_list_sorted() {
    let mut list: Vec<Entry> = Vec::new();
    for key in [5, 1, 4, 2, 3, 0, 6] {
        insert_sorted(&mut list, (key, 'x'), by_key);
    }
    assert_eq!(
        list.iter().map(|entry| entry.0).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4, 5, 6]
    );
}

#[test]
fn an_equal_item_goes_after_the_equal_entry_the_search_meets() {
    // The search's first probe is the middle entry, b, so the new one goes after it, not
    // after the last of the equal entries.
    let mut list: Vec<Entry> = vec![(1, 'a'), (2, 'a'), (2, 'b'), (2, 'c'), (3, 'a')];
    assert_eq!(insert_sorted(&mut list, (2, 'n'), by_key), 3);
    assert_eq!(
        list,
        [(1, 'a'), (2, 'a'), (2, 'b'), (2, 'n'), (2, 'c'), (3, 'a')]
    );
}

#[test]
fn insert_unique_replaces_every_equal_entry() {
    let mut list: Vec<Entry> = vec![(1, 'a'), (2, 'a'), (3, 'a')];
    assert_eq!(insert_unique(&mut list, (2, 'n'), by_key), 1);
    assert_eq!(list, [(1, 'a'), (2, 'n'), (3, 'a')]);
    assert_eq!(insert_unique(&mut list, (4, 'n'), by_key), 3);
    assert_eq!(insert_unique(&mut list, (0, 'n'), by_key), 0);
    assert_eq!(list, [(0, 'n'), (1, 'a'), (2, 'n'), (3, 'a'), (4, 'n')]);
}

#[test]
fn a_comparator_that_is_not_transitive_keeps_lensfun_s_steps() {
    // lensfun's crop factors compare equal within 0.01, so 1.000 and 1.012 differ, though
    // each equals 1.006. Which survive depends on the order they come in, as in lensfun.
    let close = |a: &f32, b: &f32| ((a - b) * 100.0) as i32;
    let mut list = Vec::new();
    for crop in [1.0, 1.012, 1.006] {
        insert_unique(&mut list, crop, close);
    }
    assert_eq!(list, [1.006]);
    let mut list = Vec::new();
    for crop in [1.006, 1.0, 1.012] {
        insert_unique(&mut list, crop, close);
    }
    assert_eq!(list, [1.0, 1.012]);
}

#[test]
fn find_sorted_finds_an_equal_entry_by_binary_search() {
    let list: Vec<Entry> = vec![(1, 'a'), (3, 'a'), (3, 'b'), (5, 'a')];
    let key = |entry: &Entry, key: &i32| entry.0 - key;
    assert_eq!(find_sorted(&list, &1, key), Some(0));
    assert_eq!(find_sorted(&list, &5, key), Some(3));
    // The first of the equal entries the search meets.
    assert_eq!(find_sorted(&list, &3, key), Some(1));
    assert_eq!(find_sorted(&list, &4, key), None);
    assert_eq!(find_sorted(&[] as &[Entry], &4, key), None);
}
