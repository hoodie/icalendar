use icalendar::{Alarm, Component, Event, Todo, Venue};
use jiff::ToSpan;

fn count(text: &str, name: &str) -> usize {
    text.lines().filter(|line| line.starts_with(name)).count()
}

#[test]
fn alarms_get_no_dtstamp_or_uid() {
    let event = Event::with_uid("event@example.com")
        .alarm(Alarm::display("soon").before_start(15.minutes()))
        .to_string();

    let alarm = &event[event.find("BEGIN:VALARM").unwrap()..];
    assert_eq!(count(alarm, "DTSTAMP:"), 0, "{alarm}");
    assert_eq!(count(alarm, "UID:"), 0, "{alarm}");
    assert_eq!(count(&event, "DTSTAMP:"), 1, "{event}");
}

#[test]
fn uid_and_dtstamp_of_an_alarm_are_kept() {
    let alarm = Alarm::display("soon")
        .before_start(15.minutes())
        .add_property("UID", "alarm@example.com")
        .add_property("DTSTAMP", "20260101T000000Z")
        .to_string();

    assert!(alarm.contains("UID:alarm@example.com\r\n"), "{alarm}");
    assert!(alarm.contains("DTSTAMP:20260101T000000Z\r\n"), "{alarm}");
}

#[test]
fn events_todos_and_venues_still_get_them() {
    for text in [
        Event::new().to_string(),
        Todo::new().to_string(),
        Venue::new().to_string(),
    ] {
        assert_eq!(count(&text, "DTSTAMP:"), 1, "{text}");
        assert_eq!(count(&text, "UID:"), 1, "{text}");
    }
}

#[test]
#[cfg(feature = "parser")]
fn time_zone_is_written_as_it_was_read() {
    let input = "\
BEGIN:VCALENDAR\r
VERSION:2.0\r
BEGIN:VTIMEZONE\r
TZID:Europe/Madrid\r
BEGIN:DAYLIGHT\r
DTSTART:19700329T020000\r
RRULE:FREQ=YEARLY;BYDAY=-1SU;BYMONTH=3\r
TZOFFSETFROM:+0100\r
TZOFFSETTO:+0200\r
END:DAYLIGHT\r
BEGIN:STANDARD\r
DTSTART:19701025T030000\r
RRULE:FREQ=YEARLY;BYDAY=-1SU;BYMONTH=10\r
TZOFFSETFROM:+0200\r
TZOFFSETTO:+0100\r
END:STANDARD\r
END:VTIMEZONE\r
END:VCALENDAR\r
";
    let calendar: icalendar::Calendar = input.parse().unwrap();
    assert_eq!(calendar.to_string(), input);
}
