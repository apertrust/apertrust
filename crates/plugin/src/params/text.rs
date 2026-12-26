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

//! A text parameter's check and cut (decision 169), which [`Param`](super::Param), a tool's
//! text control and an operation's own name handling share. A text is at most a number of
//! bytes of UTF-8 with no control character; the empty text is a value, and nothing is
//! trimmed or normalised.

/// Why a text is not a text parameter's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Its UTF-8 takes `bytes`, more than the parameter's most.
    TooLong { bytes: usize },
    /// It holds a control character (`char::is_control`, U+0000 to U+001F and U+007F to
    /// U+009F): a NUL would end darktable's string early, a tab or a line end would turn
    /// into a space when the XMP is read back, and most of them cannot be written in XML.
    Control,
}

/// Whether `text` is a value of a text parameter of at most `max_bytes` bytes.
pub fn check(text: &str, max_bytes: usize) -> Result<(), Fault> {
    if text.chars().any(char::is_control) {
        Err(Fault::Control)
    } else if text.len() > max_bytes {
        Err(Fault::TooLong { bytes: text.len() })
    } else {
        Ok(())
    }
}

/// `text` cut at the last character boundary within `max_bytes`, so it stays UTF-8: a
/// saved edit's text too long for its parameter, and darktable's `dt_strlcpy_to_fixed`
/// into a `char[N]`, which can cut a character in two.
pub fn cut(text: &str, max_bytes: usize) -> &str {
    let mut end = text.len().min(max_bytes);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_holds_the_bytes_and_refuses_control_characters() {
        // "é" takes two bytes: at 9 and 10 of an 11-byte text, straddling a limit of 10.
        let straddling = "abcdefghié";
        assert_eq!(straddling.len(), 11);
        for (text, max_bytes, expected) in [
            ("", 10, Ok(())),
            ("abcdefghij", 10, Ok(())),
            ("abcdefghijk", 10, Err(Fault::TooLong { bytes: 11 })),
            (straddling, 10, Err(Fault::TooLong { bytes: 11 })),
            (straddling, 11, Ok(())),
            (" leading and trailing ", 22, Ok(())),
            ("Canon EF 100mm f/2.8L Macro IS USM", 127, Ok(())),
            ("a\0b", 10, Err(Fault::Control)),
            ("a\u{1}b", 10, Err(Fault::Control)),
            ("a\tb", 10, Err(Fault::Control)),
            ("a\nb", 10, Err(Fault::Control)),
            ("a\rb", 10, Err(Fault::Control)),
            ("a\u{1f}b", 10, Err(Fault::Control)),
            ("a\u{7f}b", 10, Err(Fault::Control)),
            ("a\u{85}b", 10, Err(Fault::Control)),
            ("a\u{9f}b", 10, Err(Fault::Control)),
            // A control character is refused before the length is.
            ("abcdefghij\n", 10, Err(Fault::Control)),
            // The first characters past each control range are not control characters.
            ("a b", 10, Ok(())),
            ("a\u{a0}b", 10, Ok(())),
        ] {
            assert_eq!(
                check(text, max_bytes),
                expected,
                "{text:?} within {max_bytes}"
            );
        }
    }

    #[test]
    fn the_cut_keeps_whole_characters_of_one_to_four_bytes() {
        for (character, bytes) in [('a', 1), ('é', 2), ('€', 3), ('𝄞', 4)] {
            assert_eq!(character.len_utf8(), bytes);
            let text = format!("xy{character}");
            // Every limit within the character drops it; its last byte keeps it.
            for max_bytes in 2..2 + bytes {
                assert_eq!(cut(&text, max_bytes), "xy", "{character} at {max_bytes}");
            }
            assert_eq!(cut(&text, 2 + bytes), text, "{character}");
            assert_eq!(cut(&text, 100), text, "{character}");
            assert_eq!(cut(&text, 0), "", "{character}");
        }
    }
}
