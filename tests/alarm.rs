use icalendar::*;
use pretty_assertions::assert_eq;

/// Taken from https://datatracker.ietf.org/doc/html/rfc5545
/// some properties have been removed or reordered
const EXPECTED_CAL_CONTENT: &str = "\
BEGIN:VCALENDAR\r
VERSION:2.0\r
PRODID:ICALENDAR-RS\r
CALSCALE:GREGORIAN\r
BEGIN:VTODO\r
DTSTAMP:19980130T134500Z\r
DTSTART:19980130T134500Z\r
DUE:19980415T000000\r
SEQUENCE:2\r
STATUS:NEEDS-ACTION\r
SUMMARY:Submit Income Taxes\r
UID:uid4@example.com\r
BEGIN:VALARM\r
ACTION:AUDIO\r
DTSTAMP:19980130T134500Z\r
DURATION:PT3600S\r
REPEAT:4\r
TRIGGER;VALUE=DATE-TIME:19980403T120000Z\r
UID:OverwriteForConsistency\r
END:VALARM\r
END:VTODO\r
END:VCALENDAR\r
";

#[test]
fn directional_builders_match_reusable_triggers() {
    for (alarm, trigger, related, offset) in [
        (
            Alarm::audio().before_start(1.minute()),
            Trigger::before_start(1.minute()),
            "START",
            "-PT1M",
        ),
        (
            Alarm::audio().after_start(1.minute()),
            Trigger::after_start(1.minute()),
            "START",
            "PT1M",
        ),
        (
            Alarm::audio().before_end(1.minute()),
            Trigger::before_end(1.minute()),
            "END",
            "-PT1M",
        ),
        (
            Alarm::audio().after_end(1.minute()),
            Trigger::after_end(1.minute()),
            "END",
            "PT1M",
        ),
    ] {
        let property = alarm.properties().get("TRIGGER").unwrap();
        assert_eq!(property.value(), offset);
        assert_eq!(property.params().get("RELATED").unwrap().value(), related);
        assert_eq!(property, &Property::from(trigger));
        assert!(trigger.as_date_time().is_none());
        assert_eq!(Trigger::try_from(property), Ok(trigger));
        assert_eq!(
            Alarm::display("Reminder")
                .trigger(trigger)
                .property_value("DESCRIPTION"),
            Some("Reminder")
        );
    }
}

#[test]
fn zero_intervals_trigger_at_the_reference_time() {
    for alarm in [
        Alarm::audio().before_start(0.seconds()),
        Alarm::audio().after_start(0.seconds()),
        Alarm::audio().before_end(0.seconds()),
        Alarm::audio().after_end(0.seconds()),
    ] {
        assert_eq!(alarm.property_value("TRIGGER"), Some("PT0S"));
    }
}

#[test]
fn negative_intervals_reverse_direction_without_validation() {
    for (alarm, expected) in [
        (Alarm::audio().before_start(-1.minute()), "PT1M"),
        (Alarm::audio().after_start(-1.minute()), "-PT1M"),
        (Alarm::audio().before_end(-1.minute()), "PT1M"),
        (Alarm::audio().after_end(-1.minute()), "-PT1M"),
    ] {
        assert_eq!(alarm.property_value("TRIGGER"), Some(expected));
    }
}

#[test]
fn absolute_triggers_use_utc_and_can_be_reused() {
    let timestamp: Timestamp = "2026-03-15T18:45:00Z".parse().unwrap();
    let trigger = Trigger::at(timestamp);
    assert_eq!(trigger.as_date_time(), Some(&timestamp));
    assert!(trigger.as_duration().is_none());
    assert_eq!(trigger.related(), None);
    let direct = Alarm::audio().at(timestamp);
    let reused = Alarm::audio().trigger(trigger);
    let property = direct.properties().get("TRIGGER").unwrap();
    assert_eq!(property, reused.properties().get("TRIGGER").unwrap());
    assert_eq!(property.value(), "20260315T184500Z");
    assert_eq!(property.params().get("VALUE").unwrap().value(), "DATE-TIME");
    assert!(!property.params().contains_key("RELATED"));
    assert_eq!(Trigger::try_from(property), Ok(trigger));
}

#[test]
fn parsed_relative_triggers_preserve_omitted_and_explicit_relationships() {
    for related in [None, Some("START"), Some("END")] {
        for value in ["-PT10M", "PT0S", "PT10M"] {
            let mut property = Property::new("TRIGGER", value);
            if let Some(related) = related {
                property.add_parameter("RELATED", related);
            }
            let trigger = Trigger::try_from(&property).unwrap();
            assert_eq!(
                trigger.related(),
                related.map(|value| value.parse().unwrap())
            );
            assert_eq!(Property::from(trigger), property);
        }
    }
}

#[test]
fn repeat_sets_count_and_interval_together() {
    let unchecked = Alarm::display("Reminder")
        .before_start(10.minutes())
        .repeat(4, 1.minute());
    let checked = Alarm::display("Reminder")
        .before_start(10.minutes())
        .try_repeat(4, 1.minute())
        .unwrap();
    for alarm in [unchecked, checked] {
        assert_eq!(alarm.property_value("REPEAT"), Some("4"));
        assert_eq!(alarm.property_value("DURATION"), Some("PT1M"));
    }
}

#[test]
fn try_repeat_accepts_signed_duration() {
    let alarm = Alarm::audio()
        .before_start(1.minute())
        .try_repeat(2, jiff::SignedDuration::from_secs(30))
        .unwrap();
    assert_eq!(alarm.property_value("REPEAT"), Some("2"));
    assert_eq!(alarm.property_value("DURATION"), Some("PT30S"));
}

#[test]
fn try_repeat_normalizes_mixed_week_intervals() {
    let alarm = Alarm::audio()
        .before_start(1.minute())
        .try_repeat(2, 1.week().days(1))
        .unwrap();
    assert_eq!(alarm.property_value("DURATION"), Some("P8D"));
}

#[test]
fn try_repeat_rejects_invalid_intervals_and_counts() {
    for interval in [
        0.seconds(),
        -1.minute(),
        1.month(),
        1.year(),
        1.millisecond(),
    ] {
        assert!(
            Alarm::audio()
                .before_start(1.minute())
                .try_repeat(1, interval)
                .is_err()
        );
    }
    assert!(
        Alarm::audio()
            .before_start(1.minute())
            .try_repeat(0, 1.minute())
            .is_err()
    );
}

#[test]
fn relative_alarm_calendar_matches_wire_format() {
    let timestamp: Timestamp = "2026-03-15T12:00:00Z".parse().unwrap();
    let event = Event::new()
        .uid("event@example.com")
        .timestamp(timestamp)
        .starts(timestamp)
        .lasts(1.hour())
        .alarm(
            Alarm::display("Wrap up")
                .before_end(1.minute())
                .repeat(4, 1.minute())
                .uid("alarm@example.com")
                .timestamp(timestamp)
                .done(),
        )
        .done();
    let wire = Calendar::from(event).to_string();
    assert_eq!(
        wire,
        concat!(
            "BEGIN:VCALENDAR\r\n",
            "VERSION:2.0\r\n",
            "PRODID:ICALENDAR-RS\r\n",
            "CALSCALE:GREGORIAN\r\n",
            "BEGIN:VEVENT\r\n",
            "DTSTAMP:20260315T120000Z\r\n",
            "DTSTART:20260315T120000Z\r\n",
            "DURATION:PT1H\r\n",
            "UID:event@example.com\r\n",
            "BEGIN:VALARM\r\n",
            "ACTION:DISPLAY\r\n",
            "DESCRIPTION:Wrap up\r\n",
            "DTSTAMP:20260315T120000Z\r\n",
            "DURATION:PT1M\r\n",
            "REPEAT:4\r\n",
            "TRIGGER;RELATED=END:-PT1M\r\n",
            "UID:alarm@example.com\r\n",
            "END:VALARM\r\n",
            "END:VEVENT\r\n",
            "END:VCALENDAR\r\n",
        )
    );
    #[cfg(feature = "parser")]
    {
        let parsed: Calendar = wire.parse().unwrap();
        assert_eq!(parsed.to_string(), wire);
    }
}

#[test]
fn test_alarm_to_string() {
    let mut calendar = Calendar::new();
    let todo = Todo::new()
        .uid("uid4@example.com")
        .add_property("DTSTAMP", "19980130T134500Z")
        .sequence(2)
        .starts(
            date(1998, 1, 30)
                .at(13, 45, 0, 0)
                .in_tz("UTC")
                .unwrap()
                .timestamp(),
        )
        .due(date(1998, 4, 15).at(0, 0, 0, 0))
        .status(TodoStatus::NeedsAction)
        .summary("Submit Income Taxes")
        .append_component(
            Alarm::audio()
                .at(date(1998, 4, 3)
                    .at(12, 0, 0, 0)
                    .in_tz("UTC")
                    .unwrap()
                    .timestamp())
                .repeat(4, 3600.seconds())
                .uid("OverwriteForConsistency")
                .add_property("DTSTAMP", "19980130T134500Z")
                .done(),
        )
        .done();
    calendar.push(todo);
    assert_eq!(calendar.to_string(), EXPECTED_CAL_CONTENT);

    #[cfg(feature = "parser")]
    {
        use std::str::FromStr;

        let reparse = Calendar::from_str(&calendar.to_string()).unwrap();
        println!("{reparse:?}");
    }
}
