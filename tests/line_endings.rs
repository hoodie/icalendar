#![cfg(feature = "parser")]
use icalendar::{Calendar, Component};
use pretty_assertions::assert_eq;

const LINES: [&str; 8] = [
    "BEGIN:VCALENDAR",
    "VERSION:2.0",
    "BEGIN:VEVENT",
    "SUMMARY:Lunch",
    "LOCATION:Room 1",
    "UID:1",
    "END:VEVENT",
    "END:VCALENDAR",
];

fn assert_parsed(input: &str) {
    let calendar: Calendar = input
        .parse()
        .unwrap_or_else(|error| panic!("{input:?}: {error}"));
    assert_eq!(calendar.property_value("VERSION"), Some("2.0"), "{input:?}");

    let event = calendar.events().next().expect("an event");
    assert_eq!(event.get_summary(), Some("Lunch"), "{input:?}");
    assert_eq!(event.get_location(), Some("Room 1"), "{input:?}");
    assert_eq!(event.get_uid(), Some("1"), "{input:?}");
}

#[test]
fn every_mix_of_line_endings_is_parsed() {
    for mix in 0..1u32 << LINES.len() {
        let input: String = LINES
            .iter()
            .enumerate()
            .map(|(i, line)| format!("{line}{}", if mix >> i & 1 == 1 { "\r\n" } else { "\n" }))
            .collect();
        assert_parsed(&input);
    }
}

#[test]
fn last_line_ending_can_be_missing() {
    assert_parsed(&LINES.join("\n"));
    assert_parsed(&LINES.join("\r\n"));
}

#[test]
fn single_property_without_line_ending() {
    let property: icalendar::Property = "SUMMARY:Lunch".parse().unwrap();
    assert_eq!(property.value(), "Lunch");
}
