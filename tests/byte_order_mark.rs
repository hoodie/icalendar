#![cfg(feature = "parser")]
use icalendar::{
    Calendar, Component,
    parser::{read_calendar, unfold},
};
use pretty_assertions::assert_eq;

// What `read_to_string` gives for a file saved with a UTF-8 byte order mark.
const WITH_BOM: &str = "\u{feff}BEGIN:VCALENDAR\r
VERSION:2.0\r
BEGIN:VEVENT\r
UID:1\r
DTSTAMP:20260101T000000Z\r
SUMMARY:Team meeting\r
END:VEVENT\r
END:VCALENDAR\r
";

#[test]
fn calendar_with_byte_order_mark_parses() {
    let calendar: Calendar = WITH_BOM.parse().unwrap();
    let event = calendar.components[0].as_event().unwrap();
    assert_eq!(event.get_summary(), Some("Team meeting"));
}

#[test]
fn read_calendar_with_byte_order_mark() {
    let unfolded = unfold(WITH_BOM);
    let calendar = read_calendar(&unfolded).unwrap();
    assert_eq!(calendar.components.len(), 1);
    assert_eq!(calendar.components[0].name, "VEVENT");
}
