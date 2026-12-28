#[cfg(feature = "parser")]
use icalendar::CalendarComponent;
use icalendar::{Calendar, Property, Venue};
#[cfg(feature = "parser")]
use pretty_assertions::assert_eq;

const TEXT: &str = "Sales, North; Q1\nDraft\\Review";
const ESCAPED: &str = r"Sales\, North\; Q1\nDraft\\Review";

#[test]
fn calendar_name_is_escaped() {
    let calendar = Calendar::new().name(TEXT).done();
    let serialized = calendar.to_string();

    assert!(serialized.contains(&format!("\r\nNAME:{ESCAPED}\r\n")));
    assert!(serialized.contains(&format!("\r\nX-WR-CALNAME:{ESCAPED}\r\n")));

    #[cfg(feature = "parser")]
    {
        let reparsed: Calendar = serialized.parse().unwrap();
        assert_eq!(reparsed.get_name(), Some(TEXT));
    }
}

#[test]
fn venue_address_is_escaped() {
    let venue = Venue::new()
        .street_address(TEXT)
        .extended_address(TEXT)
        .locality(TEXT)
        .region(TEXT)
        .country(TEXT)
        .postal_code(TEXT)
        .done();
    let serialized = Calendar::from([venue]).to_string();
    for property in [
        "STREET-ADDRESS",
        "EXTENDED-ADDRESS",
        "LOCALITY",
        "REGION",
        "COUNTRY",
        "POSTAL-CODE",
    ] {
        assert!(
            serialized.contains(&format!("\r\n{property}:{ESCAPED}\r\n")),
            "missing or incorrectly escaped {property}"
        );
    }

    #[cfg(feature = "parser")]
    {
        let reparsed: Calendar = serialized.parse().unwrap();
        let CalendarComponent::Venue(venue) = &reparsed.components[0] else {
            panic!("expected a venue");
        };
        assert_eq!(venue.get_street_address(), Some(TEXT));
        assert_eq!(venue.get_extended_address(), Some(TEXT));
        assert_eq!(venue.get_locality(), Some(TEXT));
        assert_eq!(venue.get_region(), Some(TEXT));
        assert_eq!(venue.get_country(), Some(TEXT));
        assert_eq!(venue.get_postal_code(), Some(TEXT));
    }
}

#[test]
fn unknown_properties_stay_raw() {
    let calendar = Calendar::empty()
        .append_property(Property::new("REFRESH-RULE", "A=1;B=2,3"))
        .done();
    assert!(calendar.to_string().contains("REFRESH-RULE:A=1;B=2,3\r\n"));
}
