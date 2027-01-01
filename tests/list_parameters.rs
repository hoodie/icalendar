use icalendar::Property;
use pretty_assertions::assert_eq;

fn write(property: Property) -> String {
    property.try_into().unwrap()
}

#[test]
fn feature_and_display_are_lists() {
    let conference = Property::new("CONFERENCE", "https://example.com/1")
        .add_parameter("FEATURE", "AUDIO,VIDEO")
        .add_parameter("VALUE", "URI")
        .done();
    assert_eq!(
        write(conference),
        "CONFERENCE;FEATURE=AUDIO,VIDEO;VALUE=URI:https://example.com/1\r\n"
    );

    let image = Property::new("IMAGE", "https://example.com/1.png")
        .add_parameter("DISPLAY", "BADGE,THUMBNAIL")
        .add_parameter("VALUE", "URI")
        .done();
    assert_eq!(
        write(image),
        "IMAGE;DISPLAY=BADGE,THUMBNAIL;VALUE=URI:https://example.com/1.png\r\n"
    );
}

#[test]
fn commas_of_other_parameters_are_quoted() {
    let property = Property::new("CONFERENCE", "https://example.com/1")
        .add_parameter("LABEL", "Audio, video")
        .done();
    assert_eq!(
        write(property),
        "CONFERENCE;LABEL=\"Audio, video\":https://example.com/1\r\n"
    );
}

#[test]
#[cfg(feature = "parser")]
fn parsed_list_is_written_unchanged() {
    let line = "CONFERENCE;FEATURE=AUDIO,VIDEO;VALUE=URI:https://example.com/1\r\n";
    assert_eq!(write(line.parse().unwrap()), line);
}
