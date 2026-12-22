#![cfg(feature = "parser")]
use icalendar::{EventLike as _, parser::unfold};
use pretty_assertions::assert_eq;

const SAMPLE: &str = "\
BEGIN:VCALENDAR\r
VERSION:2.0\r
PRODID:ICALENDAR-RS\r
CALSCALE:GREGORIAN\r
BEGIN:VEVENT\r
CLASS:CONFIDENTIAL\r
DESCRIPTION:Description\r
DTEND:20140709T091011Z\r
DTSTAMP:20190307T181159\r
DTSTART:20140708T071011Z\r
LOCATION:Somewhere\r
PRIORITY:10\r
STATUS:TENTATIVE\r
SUMMARY:summary\r
UID:euid\r
END:VEVENT\r
BEGIN:VTODO\r
COMPLETED:20140709T091011Z\r
DTSTAMP:20190307T181159\r
DUE:20140708T091011\r
PERCENT-COMPLETE:95\r
SUMMARY:A Todo\r
UID:todouid\r
END:VTODO\r
BEGIN:VALARM\r
TRIGGER;RELATED=END:-P2D\r
ACTION:EMAIL\r
ATTENDEE:\"mailto:john_doe@example.com\"\r
SUMMARY:*** REMINDER: SEND AGENDA FOR WEEKLY STAFF MEETING ***\r
DESCRIPTION:A draft agenda needs to be sent out to the attendees to the wee\r
 kly managers meeting (MGR-LIST). Attached is a pointer the document templa\r
 te for the agenda file.\r
ATTACH;FMTTYPE=application/msword:http://example.com/templates/agenda.doc\r
END:VALARM\r
END:VCALENDAR\r
";

#[test]
fn reserialization() {
    let unfolded = unfold(SAMPLE);
    // print_with_lines(&unfolded);

    let parsed = icalendar::parser::read_calendar(&unfolded).unwrap();
    let reserialized = parsed.to_string();
    println!("{reserialized}");
    assert_eq!(SAMPLE, reserialized);
}

const ESCAPED: &str = r#"BEGIN:VCALENDAR
VERSION:2.0
PRODID:-//Example\, Inc.//EN
BEGIN:VEVENT
SUMMARY:Lunch\, then a walk\; bring shoes
DESCRIPTION;ALTREP="http://example.com/a.html":Line one\nLine two
LOCATION:C:\\new\\nice
COMMENT:a "quoted" word: fine
CATEGORIES:Work,Room A\, 2nd floor
RESOURCES:Projector,a\;b
X-NOTE;VALUE=TEXT:one\, two\nthree
X-LINK;VALUE=URI:http://example.com/a,b;c
URL:http://example.com/?a=1,2;b=3
REQUEST-STATUS:2.0;Success
CONFERENCE;VALUE=URI;FEATURE=AUDIO,VIDEO:https://example.com/call
ORGANIZER;CN="Doe; Jane":mailto:jane@example.com
ATTENDEE;CN="Doe, John":mailto:john@example.com
ATTENDEE;MEMBER="mailto:a@example.com","mailto:b@example.com":mailto:c@d.e
END:VEVENT
END:VCALENDAR
"#;

#[test]
fn reserialization_keeps_escapes_and_quotes() {
    let sample = ESCAPED.replace('\n', "\r\n");

    let reserialized = icalendar::parser::read_calendar(&sample)
        .unwrap()
        .to_string();
    assert_eq!(sample, reserialized);
}

#[test]
fn converted_calendar_is_written_like_the_original() {
    use icalendar::{Calendar, Component, Event, Property};

    let calendar = Calendar::new()
        .push(
            Event::new()
                .uid("1")
                .add_property("DTSTAMP", "20261222T120000Z")
                .summary("Lunch, then a walk; bring shoes")
                .description("Line one\nC:\\new\\nice")
                .location("Room \"A\", 2nd floor")
                .categories(["Work", "Room A, 2nd floor"])
                .append_property(
                    Property::new("ORGANIZER", "mailto:jane@example.com")
                        .add_parameter("CN", "Doe, Jane")
                        .add_parameter("DIR", "http://example.com/jane")
                        .done(),
                )
                .append_property(
                    Property::new("X-NOTE", "one, two\nthree")
                        .add_parameter("VALUE", "TEXT")
                        .done(),
                )
                .done(),
        )
        .done();

    let sorted_lines = |text: &str| {
        let mut lines: Vec<_> = text.lines().map(str::to_owned).collect();
        lines.sort();
        lines
    };

    let expected = calendar.to_string();
    let converted = icalendar::parser::Calendar::from(calendar).to_string();
    assert_eq!(sorted_lines(&expected), sorted_lines(&converted));
}
