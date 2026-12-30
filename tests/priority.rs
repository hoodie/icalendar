use icalendar::{Component, Event};
use pretty_assertions::assert_eq;

#[test]
fn priority_ranges_from_0_to_9() {
    for priority in 0..=9 {
        let event = Event::new().priority(priority).done();
        assert_eq!(event.get_priority(), Some(priority));
    }
    assert_eq!(Event::new().priority(10).get_priority(), Some(9));

    for value in ["10", "11", "-1", ""] {
        let event = Event::new().add_property("PRIORITY", value).done();
        assert_eq!(event.get_priority(), None, "{value}");
    }
}
