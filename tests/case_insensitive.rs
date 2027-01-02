#![cfg(feature = "parser")]
use icalendar::{
    Calendar, CalendarComponent, CalendarDateTime, Class, Component, DatePerhapsTime, parser,
};
use jiff::civil::date;
use pretty_assertions::assert_eq;

const LOWERCASE: &str = "\
begin:vcalendar\r
version:2.0\r
begin:vevent\r
uid:1\r
dtstamp:20260101T000000Z\r
summary:Lunch\\, late\r
class:private\r
dtstart;value=date:20260102\r
dtend;tzid=Europe/Madrid:20260103T100000\r
comment:one\r
comment:two\r
attendee;cn=Jane;role=chair:mailto:jane@example.com\r
begin:valarm\r
action:AUDIO\r
trigger:-PT15M\r
end:valarm\r
end:vevent\r
end:vcalendar\r
";

#[test]
fn lowercase_names_are_found() {
    let calendar: Calendar = LOWERCASE.parse().unwrap();
    assert_eq!(calendar.property_value("VERSION"), Some("2.0"));

    let event = calendar.events().next().expect("an event");
    assert_eq!(event.get_uid(), Some("1"));
    assert_eq!(event.get_summary(), Some("Lunch, late"));
    assert_eq!(event.get_class(), Some(Class::Private));
    assert_eq!(
        event.get_start(),
        Some(DatePerhapsTime::Date(date(2026, 1, 2)))
    );
    assert_eq!(
        event.get_end(),
        Some(DatePerhapsTime::DateTime(CalendarDateTime::WithTimezone {
            date_time: date(2026, 1, 3).at(10, 0, 0, 0),
            tzid: "Europe/Madrid".into(),
        }))
    );
    assert_eq!(event.multi_properties()["COMMENT"].len(), 2);
    assert_eq!(event.get_attendees()[0].cn.as_deref(), Some("Jane"));
    assert_eq!(event.components()[0].component_kind(), "VALARM");
}

#[test]
fn case_of_begin_and_end_can_differ() {
    let calendar: Calendar = "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nEND:vtodo\r\nEnd:VCalendar\r\n"
        .parse()
        .unwrap();
    assert!(matches!(
        calendar.components.as_slice(),
        [CalendarComponent::Todo(_)]
    ));
}

#[test]
fn values_keep_their_case() {
    let calendar: Calendar = LOWERCASE.parse().unwrap();
    let written = calendar.to_string();
    for line in [
        "SUMMARY:Lunch\\, late\r\n",
        "DTSTART;VALUE=date:20260102\r\n",
        "ATTENDEE;CN=Jane;ROLE=chair:mailto:jane@example.com\r\n",
    ] {
        assert!(written.contains(line), "{written}");
    }
}

#[test]
fn parser_keeps_the_names_of_the_input() {
    let calendar = parser::read_calendar(LOWERCASE).unwrap();
    assert_eq!(calendar.properties[0].name, "version");
    assert_eq!(calendar.components[0].name, "vevent");
}
