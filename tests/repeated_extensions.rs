#![cfg(feature = "parser")]
use icalendar::{Calendar, Component, Event};
use pretty_assertions::assert_eq;

fn parse_event(lines: &[&str]) -> Event {
    let calendar: Calendar = format!(
        "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\n{}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        lines.join("\r\n")
    )
    .parse()
    .unwrap();
    calendar.events().next().unwrap().clone()
}

#[test]
fn repeated_extensions_are_kept() {
    for lines in [
        ["X-LABEL:red", "X-LABEL:blue", "X-LABEL:green"],
        [
            "CONFERENCE;VALUE=URI:https://example.com/1",
            "CONFERENCE;VALUE=URI:tel:+1-412-555-0123",
            "CONFERENCE;VALUE=URI:https://example.com/2",
        ],
        [
            "IMAGE;VALUE=URI:https://example.com/1.png",
            "IMAGE;VALUE=URI:https://example.com/2.png",
            "IMAGE;VALUE=URI:https://example.com/3.png",
        ],
    ] {
        let event = parse_event(&lines);
        let written = event.to_string();
        for line in lines {
            assert_eq!(
                written.matches(&format!("{line}\r\n")).count(),
                1,
                "{written}"
            );
        }

        let key = lines[0].split([':', ';']).next().unwrap();
        assert!(lines[2].ends_with(event.property_value(key).unwrap()));
        assert_eq!(event.multi_properties()[key].len(), 2);
    }
}

#[test]
fn single_extension_is_not_a_multi_property() {
    let event = parse_event(&["X-LABEL:red", "CONFERENCE;VALUE=URI:https://example.com/1"]);
    assert_eq!(event.property_value("X-LABEL"), Some("red"));
    assert_eq!(
        event.property_value("CONFERENCE"),
        Some("https://example.com/1")
    );
    assert!(event.multi_properties().is_empty());
}

#[test]
fn last_value_of_other_properties_is_used() {
    let event = parse_event(&["SUMMARY:first", "SUMMARY:last"]);
    assert_eq!(event.get_summary(), Some("last"));
    assert!(event.multi_properties().is_empty());
}
