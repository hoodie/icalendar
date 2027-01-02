#![cfg(feature = "parser")]
use icalendar::{Calendar, Component, Property, parser};
use pretty_assertions::assert_eq;

fn parameter(line: &str, name: &str) -> String {
    let property: Property = line
        .parse()
        .unwrap_or_else(|error| panic!("{line}: {error}"));
    property.params()[name].value().to_owned()
}

#[test]
fn quoted_and_unquoted_values_can_be_mixed() {
    for value in [
        r#""voice",fax"#,
        r#"voice,"a:b""#,
        r#""a:b",voice,"c;d""#,
        r#"voice,"a:b",fax"#,
        r#""a,b",voice"#,
    ] {
        let line = format!("X-PHONE;TYPE={value};PREF=1:tel:123");
        assert_eq!(parameter(&line, "TYPE"), value);
        assert_eq!(parameter(&line, "PREF"), "1");

        let property: Property = line.parse().unwrap();
        assert_eq!(property.value(), "tel:123");
        let written: String = property.try_into().unwrap();
        assert!(written.contains(&format!("TYPE={value}:")), "{written}");
        assert_eq!(
            parser::Property::try_from(line.as_str())
                .unwrap()
                .to_string(),
            format!("{line}\r\n")
        );
    }
}

#[test]
fn calendar_with_a_mixed_list_is_parsed() {
    let calendar: Calendar = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\n\
        X-PHONE;TYPE=\"voice\",fax:123\r\nSUMMARY:Lunch\r\n\
        END:VEVENT\r\nEND:VCALENDAR\r\n"
        .parse()
        .unwrap();
    let event = calendar.events().next().unwrap();
    assert_eq!(event.property_value("X-PHONE"), Some("123"));
    assert_eq!(event.get_summary(), Some("Lunch"));
}

#[test]
fn empty_quoted_value_is_empty() {
    let line = r#"ATTENDEE;CN="";ROLE=CHAIR:mailto:a@example.com"#;
    assert_eq!(parameter(line, "CN"), "");
    assert_eq!(parameter(line, "ROLE"), "CHAIR");
}

#[test]
fn other_values_are_read_as_before() {
    for (value, expected) in [
        ("voice,fax", "voice,fax"),
        (r#""Doe, John""#, "Doe, John"),
        (r#""a:b","c:d""#, r#""a:b","c:d""#),
        (r#"5" disk"#, r#"5" disk"#),
        (r#"John "Johnny" Doe"#, r#"John "Johnny" Doe"#),
        (r#""unclosed"#, r#""unclosed"#),
        ("a=b", "a=b"),
        ("", ""),
    ] {
        let line = format!("X-FOO;BAR={value};BAZ=1:x");
        assert_eq!(parameter(&line, "BAR"), expected, "{line}");
        assert_eq!(parameter(&line, "BAZ"), "1", "{line}");
    }
}
