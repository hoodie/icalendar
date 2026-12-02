use icalendar::{Alarm, Calendar, Component, Event, Todo};
use jiff::{Timestamp, ToSpan as _, civil::date, tz::TimeZone};

#[test]
fn jiff_wire_forms_round_trip() {
    let stamp: Timestamp = "2026-03-14T12:00:00Z".parse().unwrap();
    let event = Event::new()
        .uid("all-day@example.com")
        .timestamp(stamp)
        .starts(date(2026, 3, 15))
        .ends(date(2026, 3, 16))
        .alarm(
            Alarm::display("Reminder")
                .before_start(10.minutes())
                .repeat(4, 1.minute())
                .uid("alarm@example.com")
                .timestamp(stamp)
                .done(),
        )
        .done();
    let todo = Todo::new()
        .uid("floating@example.com")
        .timestamp(stamp)
        .starts(date(2026, 3, 15).at(18, 45, 0, 0))
        .due(date(2026, 3, 16).at(18, 45, 0, 0))
        .done();
    let zone = TimeZone::get("Europe/Berlin").unwrap();
    let calendar = Calendar::new()
        .timezone(&zone)
        .unwrap()
        .ttl(1.day())
        .unwrap()
        .push(event)
        .push(todo)
        .done();
    let wire = calendar.to_string();
    assert!(wire.contains("REFRESH-INTERVAL;VALUE=DURATION:P1D\r\n"));
    assert!(wire.contains("DTSTART;VALUE=DATE:20260315\r\n"));
    assert!(wire.contains("DTEND;VALUE=DATE:20260316\r\n"));
    assert!(wire.contains("DTSTART:20260315T184500\r\n"));
    assert!(wire.contains("DUE:20260316T184500\r\n"));
    assert!(wire.contains("TRIGGER;RELATED=START:-PT10M\r\n"));
    assert!(wire.contains("DURATION:PT1M\r\n"));
    assert!(wire.contains("REPEAT:4\r\n"));
    assert!(wire.contains("X-WR-TIMEZONE:Europe/Berlin\r\n"));

    #[cfg(feature = "parser")]
    {
        let parsed: Calendar = wire.parse().unwrap();
        assert_eq!(parsed.get_timezone_resolved(), Some(zone.clone()));
        assert_eq!(
            parsed
                .calendar_todos()
                .next()
                .unwrap()
                .start()
                .unwrap()
                .time_zone(),
            &zone
        );
        assert_eq!(
            parsed
                .events()
                .next()
                .unwrap()
                .components()
                .first()
                .unwrap()
                .property_value("REPEAT"),
            Some("4")
        );
        assert_eq!(
            parsed
                .events()
                .next()
                .unwrap()
                .components()
                .first()
                .unwrap()
                .property_value("DURATION"),
            Some("PT1M")
        );
        assert_eq!(
            parsed.events().next().unwrap().get_start(),
            calendar.events().next().unwrap().get_start()
        );
        assert_eq!(
            parsed.todos().next().unwrap().get_due(),
            calendar.todos().next().unwrap().get_due()
        );
    }
}
