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

//! C's `atof` and `atoi` in the C locale, as lensfun reads every number of its database:
//! `database.cpp` sets `LC_NUMERIC` to "C" while it parses, and `GuessParameters` while it
//! reads a lens's name.
//!
//! `atof` is `strtod` of the longest prefix C reads as a number, 0 where there is none;
//! the caller rounds the double to a float where lensfun's field is one, as C's assignment
//! does. Rust's own parser is correctly rounded, as glibc's and the macOS libc's `strtod`
//! are, so a decimal reads to the same double.

/// C's `isspace` in the C locale: space, tab, line feed, vertical tab, form feed and
/// carriage return.
pub(crate) fn is_c_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// C's `atof(text)` in the C locale: leading white space skipped, then a sign, then a
/// decimal number with an optional exponent, a hexadecimal one with an optional binary
/// exponent, `inf`, `infinity` or `nan`, each read as far as it goes; 0 where none starts.
pub(crate) fn atof(text: &str) -> f64 {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() && is_c_space(bytes[at]) {
        at += 1;
    }
    let negative = match bytes.get(at) {
        Some(b'-') => {
            at += 1;
            true
        }
        Some(b'+') => {
            at += 1;
            false
        }
        _ => false,
    };
    let magnitude = unsigned(&text[at..]).unwrap_or(0.0);
    if negative { -magnitude } else { magnitude }
}

/// The number at the start of `text`, with no sign or white space before it, or `None`
/// where no number starts there.
fn unsigned(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    let starts = |word: &str| {
        bytes.len() >= word.len() && bytes[..word.len()].eq_ignore_ascii_case(word.as_bytes())
    };
    if starts("infinity") || starts("inf") {
        return Some(f64::INFINITY);
    }
    if starts("nan") {
        return Some(f64::NAN);
    }
    if starts("0x") && hexadecimal_digits_follow(&bytes[2..]) {
        return Some(hexadecimal(&bytes[2..]));
    }
    let end = decimal_end(bytes)?;
    text[..end].parse().ok()
}

/// Where the decimal number at the start of `bytes` ends: digits with at most one point,
/// at least one digit, then an exponent where `e` or `E`, a sign and a digit follow.
fn decimal_end(bytes: &[u8]) -> Option<usize> {
    let mut at = 0;
    let mut digits = 0;
    while at < bytes.len() && bytes[at].is_ascii_digit() {
        at += 1;
        digits += 1;
    }
    if bytes.get(at) == Some(&b'.') {
        at += 1;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let mut exponent = at + 1;
        if matches!(bytes.get(exponent), Some(b'+' | b'-')) {
            exponent += 1;
        }
        if bytes.get(exponent).is_some_and(u8::is_ascii_digit) {
            at = exponent;
            while at < bytes.len() && bytes[at].is_ascii_digit() {
                at += 1;
            }
        }
    }
    Some(at)
}

/// Whether a hexadecimal number's digits start `bytes`, after its `0x`: a digit, or a
/// point and a digit. Otherwise C reads the `0` alone.
fn hexadecimal_digits_follow(bytes: &[u8]) -> bool {
    match bytes {
        [first, ..] if first.is_ascii_hexdigit() => true,
        [b'.', second, ..] => second.is_ascii_hexdigit(),
        _ => false,
    }
}

/// The hexadecimal number whose digits start `bytes`, after its `0x`, with its optional
/// binary exponent. Its first 61 bits or so are kept exactly; a non-zero digit past them
/// sets the lowest bit, so the conversion to a double still rounds to nearest as `strtod`
/// does, but for a result below the smallest normal double.
fn hexadecimal(bytes: &[u8]) -> f64 {
    let mut mantissa: u64 = 0;
    let mut exponent: i64 = 0;
    let mut sticky = false;
    let mut at = 0;
    let mut point = false;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte == b'.' && !point {
            point = true;
        } else if let Some(digit) = (byte as char).to_digit(16) {
            if mantissa >> 60 == 0 {
                mantissa = mantissa * 16 + u64::from(digit);
                if point {
                    exponent -= 4;
                }
            } else {
                sticky |= digit != 0;
                if !point {
                    exponent += 4;
                }
            }
        } else {
            break;
        }
        at += 1;
    }
    if matches!(bytes.get(at), Some(b'p' | b'P')) {
        let mut digits = at + 1;
        let negative = bytes.get(digits) == Some(&b'-');
        if matches!(bytes.get(digits), Some(b'+' | b'-')) {
            digits += 1;
        }
        if bytes.get(digits).is_some_and(u8::is_ascii_digit) {
            let mut binary: i64 = 0;
            while let Some(digit) = bytes.get(digits).filter(|byte| byte.is_ascii_digit()) {
                binary = binary
                    .saturating_mul(10)
                    .saturating_add(i64::from(digit - b'0'));
                digits += 1;
            }
            exponent = exponent.saturating_add(if negative { -binary } else { binary });
        }
    }
    if sticky {
        mantissa |= 1;
    }
    // The conversion rounds to nearest, as strtod rounds the mantissa.
    scale_by_power_of_two(mantissa as f64, exponent)
}

/// `value × 2^exponent`, in steps that keep each factor a normal double.
fn scale_by_power_of_two(mut value: f64, mut exponent: i64) -> f64 {
    const STEP: i64 = 1000;
    while exponent > STEP {
        value *= 2f64.powi(STEP as i32);
        exponent -= STEP;
    }
    while exponent < -STEP {
        value *= 2f64.powi(-STEP as i32);
        exponent += STEP;
    }
    // Within ±1000 by the loops above.
    value * 2f64.powi(exponent as i32)
}

/// C's `atoi(text)`: leading white space skipped, a sign, then decimal digits, 0 where
/// none follow. A value beyond an `int` saturates, where C's is undefined.
pub(crate) fn atoi(text: &str) -> i32 {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() && is_c_space(bytes[at]) {
        at += 1;
    }
    let negative = bytes.get(at) == Some(&b'-');
    if matches!(bytes.get(at), Some(b'+' | b'-')) {
        at += 1;
    }
    let mut value: i64 = 0;
    while let Some(digit) = bytes.get(at).filter(|byte| byte.is_ascii_digit()) {
        value = value
            .saturating_mul(10)
            .saturating_add(i64::from(digit - b'0'));
        at += 1;
    }
    let value = if negative { -value } else { value };
    i32::try_from(value).unwrap_or(if negative { i32::MIN } else { i32::MAX })
}

#[cfg(test)]
mod tests;
