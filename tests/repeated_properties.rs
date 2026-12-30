#![cfg(feature = "parser")]
use icalendar::{Calendar, CalendarComponent, Component};
use pretty_assertions::assert_eq;

fn parse(kind: &str, lines: &[&str]) -> Calendar {
    format!(
        "BEGIN:VCALENDAR\r\nBEGIN:{kind}\r\nUID:1\r\nDTSTAMP:20260101T000000Z\r\n{}\r\nEND:{kind}\r\nEND:VCALENDAR\r\n",
        lines.join("\r\n")
    )
    .parse()
    .unwrap()
}

fn multi_values(calendar: &Calendar, key: &str) -> Vec<String> {
    let multi_properties = match &calendar.components[0] {
        CalendarComponent::Event(event) => event.multi_properties(),
        CalendarComponent::Todo(todo) => todo.multi_properties(),
        other => panic!("unexpected component {other:?}"),
    };
    multi_properties
        .get(key)
        .into_iter()
        .flatten()
        .map(|property| property.value().to_owned())
        .collect()
}

#[test]
fn repeated_related_to_is_kept() {
    let lines = [
        "RELATED-TO:parent@example.com",
        "RELATED-TO;RELTYPE=SIBLING:sibling@example.com",
    ];

    for kind in ["VEVENT", "VTODO"] {
        let calendar = parse(kind, &lines);
        assert_eq!(
            multi_values(&calendar, "RELATED-TO"),
            ["parent@example.com", "sibling@example.com"]
        );

        let written = calendar.to_string();
        for line in lines {
            assert!(
                written.lines().any(|l| l == line),
                "{line} not in {written}"
            );
        }
    }
}

#[test]
fn repeated_request_status_is_kept() {
    for kind in ["VEVENT", "VTODO"] {
        let calendar = parse(
            kind,
            &[
                "REQUEST-STATUS:2.0;Success",
                "REQUEST-STATUS:3.7;Invalid calendar user",
            ],
        );
        assert_eq!(
            multi_values(&calendar, "REQUEST-STATUS"),
            ["2.0;Success", "3.7;Invalid calendar user"]
        );
    }
}

#[test]
fn request_status_is_written_as_read() {
    let lines = [
        "REQUEST-STATUS:2.0;Success",
        r"REQUEST-STATUS:2.8;Success\, RRULE ignored;RRULE:FREQ=DAILY\;COUNT=2",
    ];
    let calendar = parse("VEVENT", &lines);

    let written = calendar.to_string();
    let reserialized = icalendar::parser::read_calendar(&written)
        .unwrap()
        .to_string();
    for text in [written, reserialized] {
        let status_lines: Vec<_> = text
            .lines()
            .filter(|line| line.starts_with("REQUEST-STATUS"))
            .collect();
        assert_eq!(status_lines, lines);
    }
}

#[test]
fn other_properties_are_sorted_as_before() {
    let calendar = parse(
        "VEVENT",
        &["SUMMARY:Lunch", "COMMENT:first", "COMMENT:second"],
    );

    assert_eq!(multi_values(&calendar, "COMMENT"), ["first", "second"]);
    assert!(multi_values(&calendar, "SUMMARY").is_empty());
    let event = calendar.components[0].as_event().unwrap();
    assert_eq!(event.property_value("SUMMARY"), Some("Lunch"));
}
