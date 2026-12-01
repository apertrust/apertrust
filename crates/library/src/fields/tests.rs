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

use super::*;
use crate::clock::MachineId;

fn clock(when: u64) -> Clock {
    Clock {
        when,
        counter: 0,
        machine: MachineId::UNKNOWN,
    }
}

fn entry(field: &str, when: Option<u64>, value: Option<FieldValue>) -> FieldEntry {
    FieldEntry {
        field: field.to_owned(),
        clock: when.map(clock),
        value,
    }
}

fn alt(text: &str) -> FieldValue {
    FieldValue::LangAlt(vec![(DEFAULT_LANGUAGE.to_owned(), text.to_owned())])
}

#[test]
fn every_field_is_known_by_its_property_in_order() {
    let properties: Vec<&str> = FIELDS.iter().map(|def| def.property).collect();
    let mut sorted = properties.clone();
    sorted.sort_unstable();
    assert_eq!(properties, sorted);
    for def in FIELDS {
        assert_eq!(field(def.property), Some(def));
        let prefix = def.property.split(':').next().unwrap();
        assert!(!prefix.is_empty() && def.property.len() > prefix.len() + 1);
    }
    let ids: std::collections::BTreeSet<&str> = FIELDS.iter().map(|def| def.id).collect();
    assert_eq!(ids.len(), FIELDS.len());
    assert_eq!(
        field("dc:title").map(|def| def.kind),
        Some(FieldKind::LangAlt)
    );
    assert_eq!(field("dc:subject"), None);
    let lines: Vec<&str> = (FIELDS.iter().filter(|def| def.lines))
        .map(|def| def.id)
        .collect();
    assert_eq!(lines, ["notes", "description"]);
    assert!(field("apertrust:notes").unwrap().private);
    // The Metadata tool's 33 and the rating's three.
    let typed = FIELDS.iter().filter(|def| !is_rating(def.property));
    assert_eq!((typed.count(), FIELDS.len()), (33, 36));
}

#[test]
fn each_value_reads_back_as_written() {
    let values = [
        (FieldKind::Stars, FieldValue::Stars(0)),
        (FieldKind::Stars, FieldValue::Stars(5)),
        (FieldKind::Marked, FieldValue::Marked(true)),
        (FieldKind::Marked, FieldValue::Marked(false)),
        (FieldKind::Labels, FieldValue::Labels(0)),
        (FieldKind::Labels, FieldValue::Labels(0b1_0101)),
        (FieldKind::Text, FieldValue::Text("Alfama".to_owned())),
        (FieldKind::LangAlt, alt("Morning market")),
        (
            FieldKind::LangAlt,
            FieldValue::LangAlt(vec![
                ("x-default".to_owned(), "Harbour".to_owned()),
                ("de".to_owned(), "Hafen".to_owned()),
            ]),
        ),
        (FieldKind::Seq, FieldValue::List(vec!["Ana".to_owned()])),
        (
            FieldKind::Bag,
            FieldValue::List(vec!["a".to_owned(), "b".to_owned()]),
        ),
        (FieldKind::Date, FieldValue::Date("2026-07-04".to_owned())),
    ];
    for (kind, value) in values {
        assert!(value.is(kind));
        assert_eq!(FieldValue::read(&value.node(kind), kind), Some(value));
    }
    let wrong = [
        (FieldKind::Stars, Node::simple("6")),
        (FieldKind::Stars, Node::simple("-1")),
        (FieldKind::Marked, Node::simple("true")),
        (
            FieldKind::Labels,
            Node::array(ArrayKind::Seq, vec![Node::simple("5")]),
        ),
        (FieldKind::Labels, Node::array(ArrayKind::Bag, vec![])),
        (FieldKind::Labels, Node::simple("1")),
        (FieldKind::LangAlt, Node::simple("bare")),
        (
            FieldKind::LangAlt,
            Node::array(ArrayKind::Alt, vec![Node::simple("no language")]),
        ),
        (
            FieldKind::Seq,
            Node::array(ArrayKind::Bag, vec![Node::simple("a")]),
        ),
        (
            FieldKind::Bag,
            Node::array(ArrayKind::Bag, vec![Node::with_lang("a", "de")]),
        ),
        (FieldKind::Date, Node::simple("4 July")),
        (
            FieldKind::Text,
            Node::array(ArrayKind::Seq, vec![Node::simple("a")]),
        ),
    ];
    for (kind, node) in wrong {
        assert_eq!(FieldValue::read(&node, kind), None, "{node:?}");
    }
}

/// What a person types, trimmed, lists split and joined with "; ", a language
/// alternative's other languages kept, and shown back as typed.
#[test]
fn each_kind_typed_and_shown_back() {
    let field = |kind| def("t", NAMESPACE, "t:t", kind);
    let typed = |kind, text: &str| FieldValue::from_typed(&field(kind), text, None);
    assert_eq!(
        typed(FieldKind::Text, "  Alfama \n"),
        Ok(Some(FieldValue::Text("Alfama".to_owned())))
    );
    assert_eq!(typed(FieldKind::Text, "   "), Ok(None));
    // A pasted line break is a space where the field takes none, and kept where it does.
    let pasted = FieldValue::Text("Morning market Alfama".to_owned());
    assert_eq!(
        typed(FieldKind::Text, "Morning market\nAlfama"),
        Ok(Some(pasted))
    );
    let notes = FieldDef {
        lines: true,
        ..field(FieldKind::Text)
    };
    let kept = FieldValue::from_typed(&notes, "a\nb", None);
    assert_eq!(kept, Ok(Some(FieldValue::Text("a\nb".to_owned()))));
    let creators = typed(FieldKind::Seq, " Ana Sousa ;; Rui ; ")
        .unwrap()
        .unwrap();
    assert_eq!(
        creators,
        FieldValue::List(vec!["Ana Sousa".to_owned(), "Rui".to_owned()])
    );
    assert_eq!(creators.shown(), "Ana Sousa; Rui");
    assert_eq!(typed(FieldKind::Bag, " ; ; "), Ok(None));
    let german = FieldValue::LangAlt(vec![
        ("x-default".to_owned(), "Harbour".to_owned()),
        ("de".to_owned(), "Hafen".to_owned()),
    ]);
    let retyped = FieldValue::from_typed(&field(FieldKind::LangAlt), " Port ", Some(&german));
    assert_eq!(
        retyped,
        Ok(Some(FieldValue::LangAlt(vec![
            ("x-default".to_owned(), "Port".to_owned()),
            ("de".to_owned(), "Hafen".to_owned()),
        ])))
    );
    assert_eq!(german.shown(), "Harbour");
    assert_eq!(
        typed(FieldKind::Marked, "True"),
        Ok(Some(FieldValue::Marked(true)))
    );
    assert_eq!(typed(FieldKind::Marked, "yes"), Err(TypedError::NotMarked));
    assert_eq!(
        typed(FieldKind::Date, " 2026-07-04 "),
        Ok(Some(FieldValue::Date("2026-07-04".to_owned())))
    );
    assert_eq!(
        typed(FieldKind::Date, "4 July 2026"),
        Err(TypedError::NotADate)
    );
    assert_eq!(typed(FieldKind::Stars, "3"), Err(TypedError::NotTyped));
}

#[test]
fn xmp_dates_and_what_is_none() {
    for date in [
        "2026",
        "2026-07",
        "2026-07-04",
        "2024-02-29",
        "2026-07-04T08:10",
        "2026-07-04T08:10:01",
        "2026-07-04T08:10:01.25",
        "2026-07-04T08:10Z",
        "2026-07-04T08:10:01+01:00",
        "2026-07-04T08:10:01.5-05:30",
    ] {
        assert!(is_date(date), "{date}");
    }
    for not in [
        "",
        "26",
        "2026-7-4",
        "2026-13",
        "2026-02-29",
        "2026-04-31",
        "2026-07T08:10",
        "2026-07-04T8:10",
        "2026-07-04T24:00",
        "2026-07-04T08:10.5",
        "2026-07-04T08:10:01.",
        "2026-07-04T08:10+1",
        "2026-07-04T08:10Z01:00",
        "04/07/2026",
        "2026-07-04 08:10",
    ] {
        assert!(!is_date(not), "{not}");
    }
}

#[test]
fn a_reject_keeps_the_stars() {
    let mut entries = Vec::new();
    set(&mut entries, RATING, Some(FieldValue::Stars(3)), clock(1));
    set(
        &mut entries,
        REJECTED,
        Some(FieldValue::Marked(true)),
        clock(2),
    );
    set(
        &mut entries,
        COLOUR_LABELS,
        Some(FieldValue::Labels(0b1001)),
        clock(3),
    );
    let rating = Rating::of(&entries);
    assert_eq!(
        rating,
        Rating {
            stars: 3,
            rejected: true,
            labels: 0b1001
        }
    );
    assert_eq!(rating.darktable(), -1);
    set(
        &mut entries,
        REJECTED,
        Some(FieldValue::Marked(false)),
        clock(4),
    );
    assert_eq!(Rating::of(&entries).darktable(), 3);
    // In the order of their properties, whatever the order set.
    let order: Vec<&str> = entries.iter().map(|e| e.field.as_str()).collect();
    assert_eq!(order, [REJECTED, COLOUR_LABELS, RATING]);
}

#[test]
fn a_change_sets_only_what_it_changes() {
    let mut entries = Vec::new();
    let changed = |entries: &mut Vec<FieldEntry>, change: RatingChange, when| {
        let changes = change.apply(entries, clock(when));
        changes.into_iter().map(|c| c.field).collect::<Vec<_>>()
    };
    // No stars on a photo with none changes nothing.
    assert!(changed(&mut entries, RatingChange::Stars(0), 1).is_empty());
    assert_eq!(changed(&mut entries, RatingChange::Stars(3), 2), [RATING]);
    assert_eq!(
        changed(&mut entries, RatingChange::Rejected(true), 3),
        [REJECTED]
    );
    // A star takes the reject back, the stars as they were.
    assert_eq!(changed(&mut entries, RatingChange::Stars(3), 4), [REJECTED]);
    let label = |label, on| RatingChange::Label { label, on };
    assert_eq!(changed(&mut entries, label(0, true), 5), [COLOUR_LABELS]);
    assert!(changed(&mut entries, label(0, true), 6).is_empty());
    assert!(changed(&mut entries, label(9, true), 6).is_empty());
    assert_eq!(changed(&mut entries, label(4, true), 7), [COLOUR_LABELS]);
    assert_eq!(Rating::of(&entries).labels, 0b1_0001);
    assert_eq!(
        changed(&mut entries, RatingChange::ClearLabels, 8),
        [COLOUR_LABELS]
    );
    assert_eq!(
        Rating::of(&entries),
        Rating {
            stars: 3,
            rejected: false,
            labels: 0
        }
    );
    // Each changed field takes the change's clock.
    assert_eq!(entries.iter().map(|e| e.clock).max(), Some(Some(clock(8))));
    let stars = RatingChange::Stars(1);
    assert!(stars.same_kind(&RatingChange::Stars(4)));
    assert!(label(1, true).same_kind(&label(1, false)));
    assert!(!label(1, true).same_kind(&label(2, true)));
    assert!(!stars.same_kind(&RatingChange::Rejected(true)));
}

#[test]
fn joining_takes_the_later_clock_of_each_field_both_ways() {
    let ours = vec![
        entry(RATING, Some(5), Some(FieldValue::Stars(2))),
        entry(REJECTED, Some(1), Some(FieldValue::Marked(true))),
        entry("dc:title", Some(4), Some(alt("Ours"))),
    ];
    let theirs = vec![
        entry(RATING, Some(3), Some(FieldValue::Stars(4))),
        // A clear beats an older value.
        entry(REJECTED, Some(2), None),
        entry(COLOUR_LABELS, None, Some(FieldValue::Labels(1))),
        entry("dc:title", Some(6), Some(alt("Theirs"))),
        entry("photoshop:City", Some(1), None),
    ];
    let joined = join(&ours, &theirs);
    assert_eq!(joined, join(&theirs, &ours));
    assert_eq!(Rating::of(&joined).stars, 2);
    assert_eq!(value(&joined, REJECTED), None);
    assert_eq!(value(&joined, "dc:title"), Some(alt("Theirs")));
    // A cleared field is kept as an entry, so the clear goes on winning.
    assert!(joined.iter().any(|e| e.field == "photoshop:City"));
    // A value beats an older clear, and a value with a clock one with none.
    let later = [entry(REJECTED, Some(9), Some(FieldValue::Marked(true)))];
    assert_eq!(
        value(&join(&joined, &later), REJECTED),
        Some(FieldValue::Marked(true))
    );
    let clocked = [entry(COLOUR_LABELS, Some(1), Some(FieldValue::Labels(4)))];
    assert_eq!(
        value(&join(&clocked, &joined), COLOUR_LABELS),
        Some(FieldValue::Labels(4))
    );
}

#[test]
fn the_copy_s_name_is_set_and_joined_as_a_field() {
    let copy = |name: &str, when: Option<u64>| VirtualCopy {
        id: "00000000".to_owned(),
        number: "0".to_owned(),
        name: name.to_owned(),
        name_clock: when.map(clock),
        end: String::new(),
        clocks: Vec::new(),
        fields: Vec::new(),
        history: Vec::new(),
    };
    let mut ours = copy("", None);
    assert_eq!(value_in(&ours, COPY_NAME), None);
    set_in(
        &mut ours,
        COPY_NAME,
        Some(FieldValue::Text("Black and white".to_owned())),
        clock(3),
    );
    assert_eq!(
        value_in(&ours, COPY_NAME),
        Some(FieldValue::Text("Black and white".to_owned()))
    );
    set_in(&mut ours, "dc:title", Some(alt("A")), clock(4));
    assert_eq!(value_in(&ours, "dc:title"), Some(alt("A")));
    let theirs = copy("Warm", Some(2));
    let joined = join_name(&ours, &theirs);
    assert_eq!(joined, join_name(&theirs, &ours));
    assert_eq!(joined, ("Black and white".to_owned(), Some(clock(3))));
    // darktable's name, with no clock, loses to any set.
    assert_eq!(join_name(&copy("dt", None), &theirs).0, "Warm");
}

#[test]
fn entries_read_back_as_written_a_cleared_one_kept() {
    let entries = vec![
        entry("Iptc4xmpCore:CiEmailWork", Some(5), None),
        entry(REJECTED, Some(2), None),
        entry(COLOUR_LABELS, Some(3), Some(FieldValue::Labels(0b11))),
        entry(
            "dc:creator",
            Some(4),
            Some(FieldValue::List(vec!["Ana".to_owned()])),
        ),
        entry("dc:title", Some(4), Some(alt("Morning market"))),
        entry(RATING, Some(1), Some(FieldValue::Stars(4))),
        entry("xmpRights:Marked", Some(6), Some(FieldValue::Marked(false))),
    ];
    let mut problems = Vec::new();
    assert_eq!(read(&node(&entries), "c", &mut problems), entries);
    assert_eq!(problems, []);
}

#[test]
fn what_cannot_be_read_is_a_problem_and_left_out() {
    let own =
        |local: &str, text: &str| Property::simple(Name::new("apertrust", NAMESPACE, local), text);
    let with_clock = |name: &str, more: Vec<Property>| {
        let mut fields = vec![own("field", name)];
        fields.extend(clock(1).fields().map(|(local, text)| own(local, &text)));
        fields.extend(more);
        Node::structure(fields)
    };
    let items = vec![
        with_clock("dc:subject", vec![]),
        Node::simple("loose"),
        Node::structure(vec![own("field", RATING), own("when", "never")]),
        with_clock(RATING, vec![own("value", "9")]),
        with_clock(RATING, vec![own("colour", "red")]),
        with_clock(REJECTED, vec![own("value", "True")]),
        with_clock(REJECTED, vec![own("value", "False")]),
        // A language alternative's value written as plain text.
        with_clock("dc:title", vec![own("value", "bare")]),
    ];
    let mut problems = Vec::new();
    let read = read(&Node::array(ArrayKind::Bag, items), "c", &mut problems);
    assert_eq!(
        read,
        [entry(REJECTED, Some(1), Some(FieldValue::Marked(true)))]
    );
    let what: Vec<&str> = (problems.iter())
        .map(|problem| match problem {
            Problem::Field { what, .. } => *what,
            _ => "",
        })
        .collect();
    assert_eq!(
        what,
        [
            "a field this build does not know",
            "an item that is no struct",
            "a clock that cannot be read",
            "a value of the wrong form",
            "what is not an entry's own",
            "a field twice",
            "a value of the wrong form",
        ]
    );
}

/// A member is the namespace's and its local name, whatever prefix it is written with:
/// one under another prefix reads, and the same member twice under two prefixes is a
/// problem, never one of them dropped by a save.
#[test]
fn a_member_twice_under_two_prefixes_is_a_problem() {
    let member = |prefix: &str, local: &str, text: &str| {
        Property::simple(Name::new(prefix, NAMESPACE, local), text)
    };
    let item = |more: Vec<Property>| {
        let mut fields = vec![member("apertrust", "field", RATING)];
        let clock = clock(1)
            .fields()
            .map(|(local, text)| member("apertrust", local, &text));
        fields.extend(clock);
        fields.extend(more);
        Node::structure(fields)
    };
    let mut problems = Vec::new();
    let other = item(vec![member("ap", "value", "3")]);
    let read_other = read(
        &Node::array(ArrayKind::Bag, vec![other]),
        "c",
        &mut problems,
    );
    assert_eq!(
        read_other,
        [entry(RATING, Some(1), Some(FieldValue::Stars(3)))]
    );
    assert_eq!(problems, []);
    let values = vec![
        member("apertrust", "value", "3"),
        member("ap", "value", "4"),
    ];
    let twice = item(values);
    let read_twice = read(
        &Node::array(ArrayKind::Bag, vec![twice]),
        "c",
        &mut problems,
    );
    assert_eq!(read_twice, []);
    assert!(
        matches!(
            &problems[..],
            [Problem::Field {
                what: "what is not an entry's own",
                ..
            }]
        ),
        "{problems:?}"
    );
}
