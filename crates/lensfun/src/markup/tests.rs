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
use super::{Handler, parse, unescape};

/// What a parse delivered, one line an event.
#[derive(Default)]
struct Record {
    events: Vec<String>,
}

impl Handler for Record {
    type Error = String;

    fn start_element(&mut self, name: &str, attributes: &[(String, String)]) -> Result<(), String> {
        let attributes: Vec<_> = attributes
            .iter()
            .map(|(key, value)| format!("{key}={value:?}"))
            .collect();
        self.events
            .push(format!("<{name} {}>", attributes.join(" ")));
        Ok(())
    }

    fn end_element(&mut self, name: &str) -> Result<(), String> {
        self.events.push(format!("</{name}>"));
        Ok(())
    }

    fn text(&mut self, element: &str, text: &str) -> Result<(), String> {
        self.events.push(format!("{element}: {text:?}"));
        Ok(())
    }

    fn markup_error(&self, message: String) -> String {
        message
    }
}

fn events(source: &str) -> Vec<String> {
    let mut record = Record::default();
    parse(source, &mut record).unwrap();
    record.events
}

#[test]
fn text_is_delivered_before_every_markup_even_empty() {
    let events = events("<?xml version=\"1.0\"?>\n<a x=\"1\"><b/><c>t<!-- note -->u</c>\n</a>\n");
    assert_eq!(
        events,
        [
            r#"<a x="1">"#,
            r#"a: """#,
            "<b >",
            "</b>",
            r#"a: """#,
            "<c >",
            r#"c: "t""#,
            r#"c: "u""#,
            "</c>",
            r#"a: "\n""#,
            "</a>",
        ]
    );
}

#[test]
fn text_no_markup_follows_is_never_delivered() {
    // lensfun never ends the parse, so input that stops inside an element, a tag or a
    // comment is no error.
    assert_eq!(events("<a>t"), ["<a >"]);
    assert_eq!(events("<a><b x=\"1"), ["<a >", r#"a: """#]);
    assert_eq!(events("<a>t<!-- c"), ["<a >", r#"a: "t""#]);
    assert_eq!(events(""), Vec::<String>::new());
}

#[test]
fn entities_and_line_ends_are_unescaped_as_gmarkup_does() {
    assert_eq!(
        events("<a>x &amp; &lt;&gt;&quot;&apos; &#65;&#x42;\r\ny\rz</a>")[1],
        r#"a: "x & <>\"' AB\ny\nz""#
    );
    assert_eq!(
        events("<a v=\"1\t2\n3\r\n4&#9;\"/>")[0],
        r#"<a v="1 2 3 4\t">"#
    );
}

#[test]
fn unescape_refuses_what_gmarkup_refuses() {
    for raw in [
        "&foo;",
        "&#0;",
        "&#xD800;",
        "&#xFFFE;",
        "&#x110000;",
        "&#;",
        "&#x;",
        "&amp",
    ] {
        assert!(unescape(raw, false).is_err(), "{raw:?}");
    }
    assert_eq!(unescape("&#x10FFFF;&#233;", false).unwrap(), "\u{10FFFF}é");
}

#[test]
fn markup_gmarkup_refuses_is_an_error() {
    for source in [
        "x<a/>",
        "<a/>x",
        "<a></b>",
        "<a>&nope;</a>",
        "<a>a & b</a>",
        "</a>",
    ] {
        let mut record = Record::default();
        assert!(parse(source, &mut record).is_err(), "{source:?}");
    }
}

#[test]
fn white_space_outside_the_element_is_passed_over() {
    assert_eq!(events(" \r\n<a/>\n\t"), ["<a >", "</a>"]);
}
