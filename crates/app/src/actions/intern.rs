// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

//! The ids made at run time, interned (decision 98).

use std::collections::HashSet;
use std::sync::{LazyLock, Mutex, PoisonError};

/// Every text interned so far, each leaked once.
static TEXTS: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Mutex::default);

/// `text` as a `&'static str`: the one interned for the same text, or the text leaked once
/// and interned. Every id the app did not compile in goes through it, a tool's generated
/// action's (its words too), a cursor's or a workspace's, so the texts live for the whole
/// run, each stored once however often it comes back, the memory bounded by the number of
/// distinct texts.
pub fn intern(text: &str) -> &'static str {
    let mut texts = TEXTS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(interned) = texts.get(text) {
        return interned;
    }
    let interned: &'static str = Box::leak(text.into());
    texts.insert(interned);
    interned
}

#[cfg(test)]
mod tests {
    use super::intern;

    /// The same text, however it was made, gives the same `&'static str`; two texts two.
    #[test]
    fn a_text_is_interned_once() {
        let first = intern("intern-test-one");
        let again = intern(&format!("intern-test-{}", "one"));
        assert!(std::ptr::eq(first, again));
        let other = intern("intern-test-two");
        assert!(!std::ptr::eq(first, other));
        assert_eq!((first, other), ("intern-test-one", "intern-test-two"));
    }
}
