use std::{
    fmt::{self, Write},
    str::FromStr,
};

use crate::{parser::utils::valid_key_sequence_cow, properties::fold_line, value_types::ValueType};

use super::{
    parameters::{Parameter, parameters},
    parsed_string::ParseString,
    utils::property_key,
};
use nom::{
    Finish, IResult, Parser,
    branch::alt,
    bytes::complete::tag,
    character::complete::{line_ending, multispace0},
    combinator::{cut, opt},
    error::{ContextError, ParseError, context},
    sequence::{preceded, separated_pair},
};

#[cfg(test)]
use nom::error::ErrorKind;
use nom_language::error::{VerboseError, convert_error};

/// [RFC-5545](https://datatracker.ietf.org/doc/html/rfc5545) states that the following
/// "MAY occur more than once" in a VEVENT, VTODO, VJOURNAL, and VFREEBUSY.
/// Note: A VJOURNAL can also contain multiple DECRIPTION but this is not covered here.
const MULTIS: [&str; 13] = [
    "ATTACH",
    "ATTENDEE",
    "CATEGORIES",
    "COMMENT",
    "CONTACT",
    "EXDATE",
    "FREEBUSY",
    "IANA-PROP",
    "RDATE",
    "RELATED-TO",
    "REQUEST-STATUS",
    "RESOURCES",
    "X-PROP",
];

/// Zero-copy version of [`crate::properties::Property`]
#[derive(PartialEq, Eq, Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Property<'a> {
    pub name: ParseString<'a>,
    pub val: ParseString<'a>,
    pub params: Vec<Parameter<'a>>,
}

impl<'a> Property<'a> {
    pub fn new_ref(key: &'a str, val: &'a str) -> Property<'a> {
        Property {
            name: key.into(),
            val: val.into(),
            params: vec![],
        }
    }
}

impl Property<'_> {
    pub(crate) fn fmt_write<W: Write>(&self, out: &mut W) -> Result<(), fmt::Error> {
        // A nice starting capacity for the majority of content lines
        let mut line = String::with_capacity(150);

        write!(line, "{}", self.name.as_str())?;
        for Parameter { key, val } in &self.params {
            if let Some(val) = val {
                let val = crate::properties::replace_line_breaks(val.as_str());
                // The parser strips the quotes, so put them back where they are needed.
                // A comma is only quoted in `CN`, elsewhere it can separate the values
                // of a list, like in `FEATURE=AUDIO,VIDEO`.
                let is_common_name = key.as_str().eq_ignore_ascii_case("CN");
                if val.contains([':', ';']) || (is_common_name && val.contains(',')) {
                    let quoted = crate::Property::quote_special_chars(&val);
                    write!(line, ";{}={}", key.as_str(), quoted)?;
                } else {
                    write!(line, ";{}={}", key.as_str(), val)?;
                }
            } else {
                write!(line, ";{}", key.as_str())?;
            }
        }
        // TEXT is unescaped when parsing.
        match determin_value_type(&self.name, &self.params) {
            Some(ValueType::Text) if !crate::value_types::is_text_list(self.name.as_str()) => {
                write!(line, ":{}", crate::text::escape_text(self.val.as_str()))?
            }
            _ => write!(
                line,
                ":{}",
                crate::properties::replace_line_breaks(self.val.as_str())
            )?,
        }
        write_crlf!(out, "{}", fold_line(&line))?;
        Ok(())
    }

    pub(crate) fn is_multi_property(&self) -> bool {
        MULTIS
            .iter()
            .any(|name| self.name.as_str().eq_ignore_ascii_case(name))
    }

    /// `X-` properties and those not defined in RFC 5545, like `CONFERENCE` or `IMAGE`.
    /// They may occur more than once, but usually they don't.
    pub(crate) fn is_extension(&self) -> bool {
        let name = self.name.as_str();
        name.get(..2)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("X-"))
            || ValueType::by_name(name).is_none()
    }
}

impl fmt::Display for Property<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fmt_write(f)
    }
}

impl<'i> TryFrom<&'i str> for Property<'i> {
    type Error = String;

    fn try_from(input: &'i str) -> Result<Self, Self::Error> {
        property(input)
            .finish()
            .map(|(_, x)| x)
            .map_err(|e: VerboseError<&str>| format!("error: {}", convert_error(input, e.clone())))
    }
}

impl From<Property<'_>> for crate::Property {
    fn from(parsed: Property<'_>) -> Self {
        Self {
            // names are case-insensitive, the getters expect uppercase
            key: parsed.name.as_ref().to_ascii_uppercase(),
            val: parsed.val.as_ref().to_owned(),
            params: parsed
                .params
                .into_iter()
                .map(|p| (p.key.as_ref().to_ascii_uppercase(), p.into()))
                .collect(),
        }
    }
}

impl From<crate::Property> for Property<'static> {
    fn from(property: crate::Property) -> Self {
        Property {
            name: property.key().to_owned().into(),
            val: property.value().to_owned().into(),
            params: property
                .params()
                .values()
                .cloned()
                .map(Into::into)
                .collect(),
        }
    }
}

impl FromStr for crate::Property {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Property::try_from(s)?.into())
    }
}

#[test]
fn properties() {
    assert_parser!(
        property,
        "KEY:VALUE\n",
        Property {
            name: "KEY".into(),
            val: "VALUE".into(),
            params: vec![]
        }
    );

    assert_parser!(
        property,
        "KEY1;foo=bar:VALUE\n",
        Property {
            name: "KEY1".into(),
            val: "VALUE".into(),
            params: vec![Parameter::new_ref("foo", Some("bar"))]
        }
    );

    assert_parser!(
        property,
        "KEY2;foo=bar:VALUE space separated\n",
        Property {
            name: "KEY2".into(),
            val: "VALUE space separated".into(),
            params: vec![Parameter::new_ref("foo", Some("bar"))]
        }
    );

    assert_parser!(
        property,
        "KEY2;foo=bar:important:VALUE\n",
        Property {
            name: "KEY2".into(),
            val: "important:VALUE".into(),
            params: vec![Parameter::new_ref("foo", Some("bar"))]
        }
    );
}

#[test]
fn text_property_value_is_unescaped() {
    assert_eq!(
        "DESCRIPTION:https\\://example.com\n"
            .parse::<crate::Property>()
            .map(|p| p.val)
            .unwrap(),
        "https://example.com"
    );

    assert_parser!(
        property,
        "DESCRIPTION:https\\://example.com\n",
        Property {
            name: "DESCRIPTION".into(),
            val: "https://example.com".into(),
            params: Default::default()
        }
    );
}

#[test]
fn text_roundtrip_is_lossless() {
    // Serialize then parse must return the original TEXT value unchanged.
    fn roundtrip(original: &str) -> String {
        let serialized: String = crate::Property::new("SUMMARY", original)
            .try_into()
            .unwrap();
        serialized
            .parse::<crate::Property>()
            .unwrap()
            .value()
            .to_string()
    }

    let corpus = [
        "plain text",
        "Hello, world; test:value",
        r"a\nb",         // literal backslash-n, not a newline
        r"a\Nb",         // literal backslash-N, not a newline
        r"a\:b",         // literal backslash before a colon
        r"C:\next\node", // Windows path
        r"back\\slash",
        "comma,semicolon;colon:end",
        "newline\nhere",
        "trailing backslash\\",
        r"mix \, \; \\ \n done",
        "üni¢ode ☃ \\ , ; \n",
    ];
    for original in corpus {
        assert_eq!(
            roundtrip(original),
            original,
            "round-trip changed {original:?}"
        );
    }
}

#[test]
fn text_list_values_keep_their_separators() {
    let input = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nCATEGORIES:Work,Personal\r\nRESOURCES:Projector,Room A\\, 2nd floor\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let calendar: crate::Calendar = input.parse().unwrap();
    let output = calendar.to_string();
    assert!(output.contains("CATEGORIES:Work,Personal\r\n"), "{output}");
    assert!(
        output.contains("RESOURCES:Projector,Room A\\, 2nd floor\r\n"),
        "{output}"
    );
}

#[test]
fn text_list_vec_roundtrip() {
    use crate::{Component, Event, Todo};
    let tricky = vec!["Room A, 2nd floor", "a;b", r"back\slash", "plain"];
    let calendar = crate::Calendar::new()
        .push(
            Event::new()
                .uid("1")
                .categories(["Work", "Personal"])
                .categories(vec![String::from("Extra")])
                .resources(&tricky)
                .done(),
        )
        .push(Todo::new().uid("2").categories(&tricky).done())
        .done();
    let output = calendar.to_string();
    assert!(output.contains("CATEGORIES:Work,Personal\r\n"), "{output}");
    assert!(
        output.contains(r"RESOURCES:Room A\, 2nd floor,a\;b,back\\slash,plain"),
        "{output}"
    );

    let parsed: crate::Calendar = output.parse().unwrap();
    let event = parsed.components.first().unwrap().as_event().unwrap();
    assert_eq!(
        event.get_categories().unwrap(),
        ["Work", "Personal", "Extra"]
    );
    assert_eq!(event.get_resources().unwrap(), tricky);
    let todo = parsed.components.get(1).unwrap().as_todo().unwrap();
    assert_eq!(todo.get_categories().unwrap(), tricky);
    assert_eq!(todo.get_resources(), None);
}

#[test]
fn text_list_parsed_from_input() {
    let input = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nRESOURCES:Projector,Room A\\, 2nd floor\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let calendar: crate::Calendar = input.parse().unwrap();
    let event = calendar.components.first().unwrap().as_event().unwrap();
    assert_eq!(
        event.get_resources().unwrap(),
        ["Projector", "Room A, 2nd floor"]
    );
}

#[test]
fn text_list_merges_repeated_lines_from_input() {
    let input = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nCATEGORIES:Work,Personal\r\nCATEGORIES:Urgent\\, maybe\r\nCATEGORIES:Later\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let calendar: crate::Calendar = input.parse().unwrap();
    let event = calendar.components.first().unwrap().as_event().unwrap();
    assert_eq!(
        event.get_categories().unwrap(),
        ["Work", "Personal", "Urgent, maybe", "Later"]
    );
}

#[test]
fn property_escape_url_as_url() {
    assert_eq!(
        "URL:https://example.com\n"
            .parse::<crate::Property>()
            .map(|p| p.val)
            .unwrap(),
        "https://example.com"
    );

    assert_parser!(
        property,
        "URL:https://example.com\n",
        Property {
            name: "URL".into(),
            val: "https://example.com".into(),
            params: Default::default()
        }
    );
}

#[test]
fn property_escape_description_as_text() {
    assert_parser!(
        property,
        "DESCRIPTION;foo=bar:VALUE\\n newline separated\n",
        Property {
            name: "DESCRIPTION".into(),
            val: "VALUE\n newline separated".into(),
            params: vec![Parameter::new_ref("foo", Some("bar"))]
        }
    );
}

#[test]
fn property_escape_by_value_param() {
    assert_parser!(
        property,
        "FOO;VALUE=TEXT:VALUE\\n newline separated\n",
        Property {
            name: "FOO".into(),
            val: "VALUE\n newline separated".into(),
            params: vec![Parameter::new_ref("VALUE", Some("TEXT"))]
        }
    );

    assert_parser!(
        property,
        "FOO_AS_TEXT;VALUE=TEXT:https\\://example.com\n",
        Property {
            name: "FOO_AS_TEXT".into(),
            val: "https://example.com".into(),
            params: vec![Parameter::new_ref("VALUE", Some("TEXT"))]
        }
    );
    assert_parser!(
        property,
        "FOO_AS_URL;VALUE=URL:https\\://example.com\n",
        Property {
            name: "FOO_AS_URL".into(),
            val: "https\\://example.com".into(),
            params: vec![Parameter::new_ref("VALUE", Some("URL"))]
        }
    );
}

#[test]
fn property_with_dash() {
    assert_parser!(
        property,
        "X-HOODIE-KEY:VALUE\n",
        Property {
            name: "X-HOODIE-KEY".into(),
            val: "VALUE".into(),
            params: vec![]
        }
    );
}

#[test]
fn parse_properties_from_rfc() {
    assert_parser!(
        property,
        "home.tel;type=fax,voice,msg:+49 3581 123456\n",
        Property {
            name: "home.tel".into(),
            val: "+49 3581 123456".into(),
            params: vec![Parameter::new_ref("type", Some("fax,voice,msg"),)]
        }
    );

    assert_parser!(
        property,
        "email;internet:mb@goerlitz.de\n",
        Property {
            name: "email".into(),
            val: "mb@goerlitz.de".into(),
            params: vec![Parameter::new_ref("internet", None,)]
        }
    );
}

#[test]
fn parse_property_with_breaks() {
    let sample_0 =
        "DESCRIPTION:Hey, I'm gonna have a party\\n BYOB: Bring your own beer.\\n Hendrik\\n\n";

    let expectation = Property {
        name: "DESCRIPTION".into(),
        val: "Hey, I'm gonna have a party\n BYOB: Bring your own beer.\n Hendrik\n".into(),
        params: vec![],
    };

    assert_parser!(property, sample_0, expectation);
}

#[test]
fn parse_invalid_property() {
    let sample_0 = "END;RELTYPE=:c605e4e8-8ea3-4315-b139-19394ab3ced6\n";
    use nom::error::ErrorKind::*;
    use nom_language::error::VerboseErrorKind::*;
    pretty_assertions::assert_eq!(
        property::<VerboseError<&str>>(sample_0),
        Err(nom::Err::Failure(VerboseError {
            errors: vec![
                (
                    "END;RELTYPE=:c605e4e8-8ea3-4315-b139-19394ab3ced6\n",
                    Nom(Satisfy)
                ),
                (
                    "END;RELTYPE=:c605e4e8-8ea3-4315-b139-19394ab3ced6\n",
                    Context("property cannot be END or BEGIN")
                ),
                (
                    "END;RELTYPE=:c605e4e8-8ea3-4315-b139-19394ab3ced6\n",
                    Context("property")
                )
            ]
        }))
    );
}

#[test]
fn parse_property_with_colon() {
    let sample_0 = "RELATED-TO;RELTYPE=:c605e4e8-8ea3-4315-b139-19394ab3ced6\n";

    let expectation = Property {
        name: "RELATED-TO".into(),
        val: "c605e4e8-8ea3-4315-b139-19394ab3ced6".into(),
        params: vec![Parameter {
            key: "RELTYPE".into(),
            val: None,
        }],
    };

    assert_parser!(property, sample_0, expectation);
}

#[test]
fn parse_property_with_no_value() {
    let sample_0 = "X-NO-VALUE";

    let expectation = Property {
        name: "X-NO-VALUE".into(),
        val: "".into(),
        params: vec![],
    };

    assert_parser!(property, sample_0, expectation);
}

fn determin_value_type(name: &ParseString, params: &[Parameter]) -> Option<ValueType> {
    params
        .iter()
        .find(|param| param.key.as_str().eq_ignore_ascii_case("VALUE"))
        .and_then(|Parameter { val, .. }| val.as_ref())
        .and_then(|typ| ValueType::from_str(typ.as_str()).ok())
        .or_else(|| ValueType::by_name(name.as_str()))
}

/// Everything up to the end of the line, which is either CRLF or LF.
///
/// The line ending can be missing, so that a single property can be parsed.
fn property_value<'i, E>(input: &'i str) -> IResult<&'i str, &'i str, E>
where
    E: ParseError<&'i str>,
{
    let line_end = input.find('\n').unwrap_or(input.len());
    let line = &input[..line_end];
    let value = if line_end < input.len() {
        line.strip_suffix('\r').unwrap_or(line)
    } else {
        line
    };
    Ok((&input[value.len()..], value))
}

pub fn property<'i, E>(input: &'i str) -> IResult<&'i str, Property<'i>, E>
where
    E: ParseError<&'i str> + ContextError<&'i str>,
{
    context(
        "property",
        cut((
            alt((
                separated_pair(
                    (
                        // preceded(multispace0, alpha_or_dash), // key
                        cut(context(
                            // this must be interpreted as component by `component()`
                            // if you get here at all then the parser is in a wrong state
                            "property cannot be END or BEGIN",
                            preceded(multispace0, property_key).map(ParseString::from),
                        )), // key
                        parameters, // params
                    ),
                    context("property separator", tag(":")), // separator
                    context("property value", property_value.map(ParseString::from)),
                ),
                context(
                    "no-value property",
                    valid_key_sequence_cow.map(|key| ((key, vec![]), ParseString::from(""))), // key and nothing else
                ),
            )),
            opt(line_ending),
        )
            .map(|(((name, params), val), _)| {
                let val = if crate::value_types::is_text_list(name.as_str()) {
                    val
                } else if let Some(value_type) = determin_value_type(&name, &params) {
                    val.unescape_by_value_type(value_type)
                } else {
                    val
                };

                Property { name, val, params }
            })),
    )
    .parse(input)
}
