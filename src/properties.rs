use std::borrow::Cow;
use std::{
    collections::BTreeMap,
    fmt::{self, Write},
    mem,
    str::FromStr,
};

use crate::value_types::ValueType;

pub mod attendee;

#[derive(Clone, Debug, PartialEq, Eq)]
/// key-value pairs inside of `Property`s
pub struct Parameter {
    key: String,
    val: String,
}

impl Parameter {
    /// Creates a new `Parameter`
    pub fn new(key: &str, val: &str) -> Self {
        Parameter {
            key: key.to_owned(),
            val: val.to_owned(),
        }
    }

    /// Returns a reference to the key field.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Returns a reference to the value field.
    pub fn value(&self) -> &str {
        &self.val
    }
}

impl From<(&str, &str)> for Parameter {
    fn from((key, val): (&str, &str)) -> Self {
        Parameter::new(key, val)
    }
}

pub type EntryParameters = BTreeMap<String, Parameter>;

#[derive(Clone, Debug, PartialEq, Eq)]
/// key-value pairs inside of `Component`s
pub struct Property {
    pub(crate) key: String,
    pub(crate) val: String,
    pub(crate) params: EntryParameters,
}

impl From<(&str, &str)> for Property {
    fn from((key, val): (&str, &str)) -> Self {
        Property::new(key, val)
    }
}

impl From<&mut Property> for Property {
    fn from(val: &mut Property) -> Self {
        val.to_owned()
    }
}

impl Property {
    /// Creates a new [`Property`] with the given `key` and `val` and no parameters.
    pub fn new(key: impl Into<String>, val: impl Into<String>) -> Self {
        Property {
            key: key.into(),
            val: val.into(),
            params: Default::default(),
        }
    }

    #[deprecated]
    /// Creates a new [`Property`] from already-owned `String` values.
    ///
    /// Prefer [`Property::new`] which accepts any `Into<String>`.
    pub fn new_pre_alloc(key: String, val: String) -> Self {
        Property {
            key,
            val,
            params: Default::default(),
        }
    }

    /// Returns a reference to the key field.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Returns a reference to the value field.
    pub fn value(&self) -> &str {
        &self.val
    }

    /// Returns a reference to the parameters.
    pub fn params(&self) -> &EntryParameters {
        &self.params
    }

    /// Produces a `Vec` of `Property` from an array of other types.
    pub fn from_array<P: Into<Property>, const N: usize>(array: [P; N]) -> Vec<Property> {
        array.into_iter().map(Into::into).collect::<Vec<_>>()
    }

    /// Returns the `VALUE` parameter, if any is specified.
    pub fn value_type(&self) -> Option<ValueType> {
        self.params
            .get("VALUE")
            .and_then(|p| ValueType::from_str(&p.val).ok())
            .or_else(|| ValueType::by_name(self.key()))
    }

    // /// Returns the value as a certain type
    // pub fn get_value<T>(&self) -> Result<T, E>
    // where
    //     T: std::str::FromStr,
    //     E: std::error::Error,
    //     <T as std::str::FromStr::Err>: E
    // {
    //     T::from_str(&self.val).ok()
    // }

    /// Returns the value as a certain type
    pub fn get_value_as<F, T>(&self, converter: F) -> Option<T>
    where
        F: Fn(&str) -> Option<T>,
    {
        converter(&self.val)
    }

    /// Returns the value of a parameter as a certain type
    pub fn get_param_as<F, T>(&self, key: &str, converter: F) -> Option<T>
    where
        F: Fn(&str) -> Option<T>,
    {
        self.params.get(key).and_then(|param| converter(&param.val))
    }

    /// Appends a new parameter.
    pub fn append_parameter<I: Into<Parameter>>(&mut self, into_parameter: I) -> &mut Self {
        let parameter = into_parameter.into();
        self.params.insert(parameter.key.clone(), parameter);
        self
    }

    /// Creates and appends a parameter.
    pub fn add_parameter(&mut self, key: &str, val: &str) -> &mut Self {
        self.append_parameter(Parameter::new(key, val));
        self
    }

    /// End of Builder Pattern.
    pub fn done(&mut self) -> Self {
        Property {
            key: mem::take(&mut self.key),
            val: mem::take(&mut self.val),
            params: mem::take(&mut self.params),
        }
    }

    pub(crate) fn quote_special_chars(input: &str) -> String {
        // Already quoted (e.g. pre-quoted multi-value URI lists like
        // `"mailto:a@b.com","mailto:c@d.com"`): emit as-is to avoid
        // wrapping in an extra outer pair of double-quotes.
        if input.starts_with('"') && input.ends_with('"') || is_partly_quoted_list(input) {
            return input.to_string();
        }
        // RFC 5545 §3.1: COLON, SEMICOLON and COMMA must be quoted in a parameter value,
        // otherwise a comma splits the value into a list of values.
        if input.contains([':', ';', ',']) {
            let mut quoted = String::with_capacity(input.len() + 2);
            quoted.push('"');
            quoted.push_str(input);
            quoted.push('"');
            quoted
        } else {
            input.to_string()
        }
    }

    /// Writes this Property to `out`
    pub(crate) fn to_line(&self) -> Result<String, fmt::Error> {
        // A nice starting capacity for the majority of content lines
        let mut line = String::with_capacity(150);

        write!(line, "{}", self.key)?;
        for Parameter { key, val } in self.params.values() {
            let val = replace_line_breaks(val);
            if is_list_parameter(key) && !val.contains([':', ';']) {
                write!(line, ";{key}={val}")?;
            } else {
                write!(line, ";{}={}", key, Self::quote_special_chars(&val))?;
            }
        }
        let value_type = self.value_type();
        match value_type {
            Some(ValueType::Text) if !crate::value_types::is_text_list(&self.key) => {
                write!(line, ":{}", crate::text::escape_text(&self.val))?
            }
            _ => write!(line, ":{}", replace_line_breaks(&self.val))?,
        }
        Ok(line)
    }

    /// Writes this Property to `out`
    pub(crate) fn fmt_write<W: Write>(&self, out: &mut W) -> Result<(), fmt::Error> {
        let line = self.to_line()?;
        write_crlf!(out, "{}", fold_line(&line))?;
        Ok(())
    }
}

/// Parameters with a list of values that don't need quotes
/// ([RFC 7986, Section 6](https://datatracker.ietf.org/doc/html/rfc7986#section-6)).
/// Quoting the whole list would turn it into a single value.
fn is_list_parameter(name: &str) -> bool {
    name.eq_ignore_ascii_case("DISPLAY") || name.eq_ignore_ascii_case("FEATURE")
}

impl TryInto<String> for Property {
    type Error = fmt::Error;

    fn try_into(self) -> Result<String, Self::Error> {
        let mut out_string = String::new();
        self.fmt_write(&mut out_string)?;
        Ok(out_string)
    }
}

/// This property defines the access classification for a calendar component.
/// [RFC 5545, Section 3.8.1.3](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.1.3)
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Class {
    /// [`Public`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.1.3)
    Public,
    /// [`Private`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.1.3)
    Private,
    /// [`Confidential`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.1.3)
    Confidential,
}

impl Class {
    pub(crate) fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "PUBLIC" => Some(Self::Public),
            "PRIVATE" => Some(Self::Private),
            "CONFIDENTIAL" => Some(Self::Confidential),
            _ => None,
        }
    }
}

impl From<Class> for Property {
    fn from(val: Class) -> Self {
        Property {
            key: String::from("CLASS"),
            val: String::from(match val {
                Class::Public => "PUBLIC",
                Class::Private => "PRIVATE",
                Class::Confidential => "CONFIDENTIAL",
            }),
            params: Default::default(),
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
/// Encodes the status of an `Event`
/// [RFC 5545, Section 3.8.1.11](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.1.11)
pub enum EventStatus {
    /// Indicates event is tentative.
    Tentative,
    /// Indicates event is definite.
    Confirmed,
    /// Indicates event was cancelled.
    Cancelled,
    //Custom(&str)
}

impl FromStr for EventStatus {
    type Err = ();

    /// Parses the RFC 5545 value, e.g. `"CANCELLED"`. Case-insensitive.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_uppercase().as_str() {
            "TENTATIVE" => Ok(Self::Tentative),
            "CONFIRMED" => Ok(Self::Confirmed),
            "CANCELLED" => Ok(Self::Cancelled),
            _ => Err(()),
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
/// Encodes the status of a `Todo`
/// [RFC 5545, Section 3.8.1.11](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.1.11)
pub enum TodoStatus {
    /// Indicates to-do needs action.
    NeedsAction,
    /// Indicates to-do is completed.
    Completed,
    /// Indicates to-do is in process.
    InProcess,
    /// Indicates to-do was cancelled.
    Cancelled,
    //Custom(&str)
}

impl FromStr for TodoStatus {
    type Err = ();

    /// Parses the RFC 5545 value, e.g. `"NEEDS-ACTION"`. Case-insensitive.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_uppercase().as_str() {
            "NEEDS-ACTION" => Ok(Self::NeedsAction),
            "COMPLETED" => Ok(Self::Completed),
            "IN-PROCESS" => Ok(Self::InProcess),
            "CANCELLED" => Ok(Self::Cancelled),
            _ => Err(()),
        }
    }
}

//pub enum JournalStatus{
//    Draft,
//    Final,
//    Cancelled,
//    Custom(&str)
//}

impl From<EventStatus> for Property {
    fn from(val: EventStatus) -> Self {
        Property {
            key: String::from("STATUS"),
            val: String::from(match val {
                EventStatus::Tentative => "TENTATIVE",
                EventStatus::Confirmed => "CONFIRMED",
                EventStatus::Cancelled => "CANCELLED",
            }),
            params: Default::default(),
        }
    }
}

// TODO: why do we add this?
impl From<ValueType> for Parameter {
    fn from(val: ValueType) -> Self {
        Parameter {
            key: String::from("VALUE"),
            val: String::from(match val {
                ValueType::Binary => "BINARY",
                ValueType::Boolean => "BOOLEAN",
                ValueType::CalAddress => "CAL-ADDRESS",
                ValueType::Date => "DATE",
                ValueType::DateTime => "DATE-TIME",
                ValueType::Duration => "DURATION",
                ValueType::Float => "FLOAT",
                ValueType::Integer => "INTEGER",
                ValueType::Period => "PERIOD",
                ValueType::Recur => "RECUR",
                ValueType::Text => "TEXT",
                ValueType::Time => "TIME",
                ValueType::Uri => "URI",
                ValueType::UtcOffset => "UTC-OFFSET",
            }),
        }
    }
}

impl From<TodoStatus> for Property {
    fn from(val: TodoStatus) -> Self {
        Property::new(
            "STATUS",
            match val {
                TodoStatus::NeedsAction => "NEEDS-ACTION",
                TodoStatus::Completed => "COMPLETED",
                TodoStatus::InProcess => "IN-PROCESS",
                TodoStatus::Cancelled => "CANCELLED",
                //TodoStatus::Custom(s)   => "CU",
            },
        )
    }
}

impl From<jiff::Span> for Property {
    fn from(duration: jiff::Span) -> Self {
        Property::new(
            "DURATION",
            crate::components::duration::format_duration(duration)
                .unwrap_or_else(|_| duration.to_string()),
        )
    }
}

impl TryFrom<jiff::SignedDuration> for Property {
    type Error = String;

    fn try_from(duration: jiff::SignedDuration) -> Result<Self, Self::Error> {
        let span = crate::components::duration::span_from_signed(duration)?;
        Ok(span.into())
    }
}

/// A raw CR or LF would end the content line and start a new one, so where
/// they cannot be escaped, line breaks become spaces.
pub(crate) fn replace_line_breaks(value: &str) -> Cow<'_, str> {
    if value.contains(['\r', '\n']) {
        Cow::Owned(value.replace("\r\n", " ").replace(['\r', '\n'], " "))
    } else {
        Cow::Borrowed(value)
    }
}

/// Whether this is a list with quoted and unquoted values, like `voice,"a:b"`.
fn is_partly_quoted_list(input: &str) -> bool {
    let mut in_quotes = false;
    let mut items = input.split(|c| {
        in_quotes ^= c == '"';
        c == ',' && !in_quotes
    });
    input.contains('"')
        && items.all(|item| {
            let unquoted = item
                .strip_prefix('"')
                .and_then(|item| item.strip_suffix('"'));
            match unquoted {
                Some(value) => !value.contains('"'),
                None => !item.contains(['"', ':', ';']),
            }
        })
}

// Fold a content line as described in RFC 5545, Section 3.1
pub(crate) fn fold_line(line: &str) -> String {
    const LIMIT: usize = 75;
    let mut folded = String::with_capacity(line.len() + (line.len() / LIMIT * 3));
    let mut line_len = 0;

    for ch in line.chars() {
        let char_len = ch.len_utf8();
        if line_len + char_len > LIMIT {
            folded.push_str("\r\n ");
            // The continuation space counts towards the limit.
            line_len = 1;
        }
        folded.push(ch);
        line_len += char_len;
    }

    folded
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn line_breaks_cannot_start_a_new_content_line() {
        let prop = Property::new("URL", "http://example.com\r\nSUMMARY:injected")
            .add_parameter("X-NAME", "a\nb\rc")
            .done();

        assert_eq!(
            "URL;X-NAME=a b c:http://example.com SUMMARY:injected",
            prop.to_line().unwrap()
        );

        #[cfg(feature = "parser")]
        assert_eq!(
            "URL;X-NAME=a b c:http://example.com SUMMARY:injected\r\n",
            crate::parser::Property::from(prop).to_string()
        );
    }

    #[test]
    fn fold_line_short() {
        for line in ["", "This is a short line"] {
            assert_eq!(line, fold_line(line));
        }
    }

    #[test]
    fn fold_line_folds_on_char_boundary() {
        let line = "Content lines shouldn't be folded in the middle \
             of a UTF-8 character. 老虎.";

        let expected = "Content lines shouldn't be folded in the middle \
             of a UTF-8 character. 老\r\n 虎.";
        assert_eq!(expected, fold_line(line));
    }

    #[test]
    fn fold_line_continuation_lines_stay_within_limit() {
        // 150 octets: the second line holds the last 75 octets plus its leading space
        for len in [75, 76, 149, 150, 151, 224, 225, 300] {
            let line = "a".repeat(len);
            let folded = fold_line(&line);
            assert_eq!(folded.replace("\r\n ", ""), line);
            for part in folded.split("\r\n") {
                assert!(part.len() <= 75, "{len}: {} octets", part.len());
            }
        }
    }

    #[test]
    fn fold_line_preserves_whitespace_at_boundary() {
        let prefix = "a".repeat(75);
        let line = format!("{prefix} \t€");
        assert_eq!(fold_line(&line), format!("{prefix}\r\n  \t€"));
    }

    #[test]
    fn fold_line_preserves_unicode_and_whitespace() {
        for prefix_len in [0, 71, 72, 73, 74, 75] {
            for text in ["a", "é", "€", "🦀", " ", "\t", "\u{2003}"] {
                let line = format!("{}{}", "a".repeat(prefix_len), text.repeat(160));
                let folded = fold_line(&line);
                assert_eq!(folded.replace("\r\n ", ""), line);
                for part in folded.split("\r\n") {
                    assert!(
                        part.len() <= 75,
                        "{prefix_len}, {text:?}: {} octets",
                        part.len()
                    );
                }
            }
        }
    }

    #[test]
    fn quote_parameter_value_with_comma() {
        let prop = Property::new("ORGANIZER", "mailto:jdoe@example.com")
            .add_parameter("CN", "Doe, John")
            .done();

        let mut buf = String::new();
        prop.fmt_write(&mut buf).unwrap();
        assert_eq!(
            "ORGANIZER;CN=\"Doe, John\":mailto:jdoe@example.com\r\n",
            buf
        );
    }

    #[cfg(feature = "parser")]
    #[test]
    fn quote_parameter_value_with_comma_round_trips() {
        let prop = Property::new("ORGANIZER", "mailto:jdoe@example.com")
            .add_parameter("CN", "Doe, John")
            .done();

        let mut buf = String::new();
        prop.fmt_write(&mut buf).unwrap();

        let parsed: Property = buf.parse().unwrap();
        assert_eq!(parsed.value(), "mailto:jdoe@example.com");
        assert_eq!(
            parsed.params().get("CN").map(Parameter::value),
            Some("Doe, John")
        );
    }

    #[test]
    fn escape_special_characters_in_serialized_property() {
        let line = "\n\\;,:";
        let expected = r"\n\\\;\,:";

        let prop = Property::new("DESCRIPTION", line)
            .append_parameter(("VALUE", "TEXT"))
            .done();
        let expected = format!("DESCRIPTION;VALUE=TEXT:{expected}\r\n");

        let mut buf = String::new();
        prop.fmt_write(&mut buf).unwrap();
        assert_eq!(expected, buf);
    }

    #[test]
    fn no_raw_carriage_return_in_serialized_text_property() {
        let prop = Property::new("DESCRIPTION", "bare\rcr, crlf\r\nx");

        let mut buf = String::new();
        prop.fmt_write(&mut buf).unwrap();
        assert_eq!(buf, "DESCRIPTION:bare\\ncr\\, crlf\\nx\r\n");
    }

    #[cfg(feature = "parser")]
    #[test]
    fn preserve_spaces() {
        use crate::parser::unfold;
        let lines = [
            r#"01234567890123456789012345678901234567890123456789012345HERE_COMES_A_SPACE( )"#,
            r#"01234567890123456789012345678901234567890123456789012345HERE_COMES_A_SPACE( )<-----78901234567890123456789012345678901234567890123HERE_COMES_A_SPACE( )<---"#,
        ];
        for line in lines {
            let folded = fold_line(line);
            let unfolded = unfold(&folded);

            assert_eq!(line, unfolded);
        }
    }

    #[test]
    fn serialize_property() {
        let prop = Property::new("SUMMARY", "This is a summary");
        let expected = "SUMMARY:This is a summary\r\n";
        let mut buf = String::new();
        prop.fmt_write(&mut buf).unwrap();
        assert_eq!(expected, buf);
    }
}
