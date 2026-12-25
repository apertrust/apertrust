// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/database.cpp)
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

//! GLib's `GMarkup` parser as `lfDatabase::Load` drives it, restated over quick-xml's
//! events, so the reader's handlers see what lensfun's see:
//!
//! - an element's start with its attributes, then its end; an empty element's start and
//!   end in turn;
//! - the text before every `<` inside the document's element, each time, even where it is
//!   empty, with the innermost open element as its context, and never text that no `<`
//!   follows;
//! - text and attribute values unescaped as `GMarkup` unescapes them: `&lt;`, `&gt;`,
//!   `&amp;`, `&quot;`, `&apos;` and character references, any other entity refused; in text
//!   a carriage return, alone or before a line feed, read as a line feed; in an attribute
//!   value a tab, a line feed or a carriage return as a space;
//! - comments, processing instructions, CDATA sections and declarations passed over, as
//!   lensfun gives `GMarkup` no handler for them;
//! - outside the document's element, white space alone.
//!
//! lensfun never calls `g_markup_parse_context_end_parse`, so input that ends inside an
//! element, a tag or a comment is no error: what it had read stands, the text before the
//! last `<` included.

use quick_xml::Reader;
use quick_xml::errors::{Error as XmlError, SyntaxError};
use quick_xml::events::{BytesStart, Event};

/// An attribute: its name and its value, unescaped.
pub(crate) type Attribute = (String, String);

/// The callbacks lensfun gives `GMarkup`: `_xml_start_element`, `_xml_end_element` and
/// `_xml_text`. An error stops the parse, as a `GError` set in one does.
pub(crate) trait Handler {
    type Error;

    /// An element's start, with its attributes in order, unescaped.
    fn start_element(&mut self, name: &str, attributes: &[Attribute]) -> Result<(), Self::Error>;

    /// An element's end.
    fn end_element(&mut self, name: &str) -> Result<(), Self::Error>;

    /// The text before a `<`, unescaped, in `element`, the innermost one open.
    fn text(&mut self, element: &str, text: &str) -> Result<(), Self::Error>;

    /// The error for markup `GMarkup` refuses.
    fn markup_error(&self, message: String) -> Self::Error;
}

/// Parses `source` as `g_markup_parse_context_parse` does, calling `handler` for each
/// element and text. Returns the error and the byte offset it was found at.
pub(crate) fn parse<H: Handler>(source: &str, handler: &mut H) -> Result<(), (usize, H::Error)> {
    let mut reader = Reader::from_str(source);
    let config = reader.config_mut();
    config.trim_text(false);
    config.check_end_names = true;
    config.expand_empty_elements = false;

    // GMarkup's stack of open elements, and the text read since the last markup.
    let mut open: Vec<String> = Vec::new();
    let mut text = String::new();
    loop {
        let at = reader.buffer_position() as usize;
        let event = match reader.read_event() {
            Ok(event) => event,
            // The `<` was read, so its text was delivered; the rest waits for input.
            Err(XmlError::Syntax(syntax)) if input_ended(&syntax) => {
                return flush(&open, &mut text, handler).map_err(|error| (at, error));
            }
            Err(error) => {
                let at = reader.error_position() as usize;
                return Err((at, handler.markup_error(error.to_string())));
            }
        };
        let fail = |error| (at, error);
        match event {
            Event::Text(content) => {
                if open.is_empty() {
                    if !content
                        .bytes()
                        .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
                    {
                        let message = "text outside the document's element".to_owned();
                        return Err(fail(handler.markup_error(message)));
                    }
                } else {
                    text.push_str(&content);
                }
            }
            Event::GeneralRef(reference) => {
                if open.is_empty() {
                    let message = "an entity outside the document's element".to_owned();
                    return Err(fail(handler.markup_error(message)));
                }
                text.push('&');
                text.push_str(&reference);
                text.push(';');
            }
            Event::Start(start) => {
                flush(&open, &mut text, handler).map_err(fail)?;
                let (name, attributes) = element(&start, handler).map_err(fail)?;
                open.push(name);
                handler
                    .start_element(open.last().map_or("", String::as_str), &attributes)
                    .map_err(fail)?;
            }
            Event::Empty(start) => {
                flush(&open, &mut text, handler).map_err(fail)?;
                let (name, attributes) = element(&start, handler).map_err(fail)?;
                handler.start_element(&name, &attributes).map_err(fail)?;
                handler.end_element(&name).map_err(fail)?;
            }
            Event::End(end) => {
                flush(&open, &mut text, handler).map_err(fail)?;
                let name = open.pop().unwrap_or_else(|| end.name().as_ref().to_owned());
                handler.end_element(&name).map_err(fail)?;
            }
            Event::Comment(_)
            | Event::CData(_)
            | Event::Decl(_)
            | Event::PI(_)
            | Event::DocType(_) => {
                flush(&open, &mut text, handler).map_err(fail)?;
            }
            Event::Eof => return Ok(()),
        }
    }
}

/// Whether quick-xml stopped because the input ended inside markup, which `GMarkup` reads
/// as input still to come.
fn input_ended(error: &SyntaxError) -> bool {
    !matches!(error, SyntaxError::InvalidBangMarkup)
}

/// Delivers the text read since the last markup, if an element is open.
fn flush<H: Handler>(open: &[String], text: &mut String, handler: &mut H) -> Result<(), H::Error> {
    if let Some(element) = open.last() {
        let unescaped = unescape(text, false).map_err(|message| handler.markup_error(message))?;
        handler.text(element, &unescaped)?;
    }
    text.clear();
    Ok(())
}

/// An element's name and its attributes, every one in order, repeats kept, their values
/// unescaped.
fn element<H: Handler>(
    start: &BytesStart<'_>,
    handler: &H,
) -> Result<(String, Vec<Attribute>), H::Error> {
    let name = start.name().as_ref().to_owned();
    let mut attributes = Vec::new();
    for attribute in start.attributes().with_checks(false) {
        let attribute = attribute.map_err(|error| handler.markup_error(error.to_string()))?;
        let key = attribute.key.as_ref().to_owned();
        let value =
            unescape(&attribute.value, true).map_err(|message| handler.markup_error(message))?;
        attributes.push((key, value));
    }
    Ok((name, attributes))
}

/// `GMarkup`'s `unescape_gstring_inplace`: line ends normalised, then entities and
/// character references replaced, an unknown entity or a character XML does not permit
/// refused. In an attribute value (`attribute`), a tab, a line feed or a carriage return
/// becomes a space, a carriage return and line feed one space.
pub(crate) fn unescape(raw: &str, attribute: bool) -> Result<String, String> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            '\r' => {
                out.push(if attribute { ' ' } else { '\n' });
                if chars.peek().is_some_and(|&(_, next)| next == '\n') {
                    chars.next();
                }
            }
            '\t' | '\n' if attribute => out.push(' '),
            '&' => {
                let rest = &raw[at + 1..];
                let Some(end) = rest.find(';') else {
                    return Err("an entity that does not end with a semicolon".to_owned());
                };
                out.push(entity(&rest[..end])?);
                for _ in 0..=rest[..end].chars().count() {
                    chars.next();
                }
            }
            _ => out.push(c),
        }
    }
    Ok(out)
}

/// The character an entity or character reference stands for, its name between `&` and
/// `;`.
fn entity(name: &str) -> Result<char, String> {
    match name {
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "amp" => Ok('&'),
        "quot" => Ok('"'),
        "apos" => Ok('\''),
        _ => {
            let Some(number) = name.strip_prefix('#') else {
                return Err(format!("entity name '{name}' is not known"));
            };
            let code = match number.strip_prefix('x') {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => number.parse(),
            }
            .map_err(|_| format!("'{name}' is no character reference"))?;
            let permitted = matches!(code, 1..=0xD7FF | 0xE000..=0xFFFD | 0x1_0000..=0x10_FFFF);
            char::from_u32(code).filter(|_| permitted).ok_or_else(|| {
                format!("character reference '{name}' does not encode a permitted character")
            })
        }
    }
}

#[cfg(test)]
mod tests;
