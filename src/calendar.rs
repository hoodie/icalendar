use crate::components::duration::{format_duration, parse_duration};
use jiff::{
    Span, Unit, ZonedDateTime,
    tz::{Disambiguation, TimeZone},
};
use std::{fmt, mem, ops::Deref};

use crate::{CalendarDateTime, DatePerhapsTime, Parameter, Property, components::*};

fn resolve_date(
    value: DatePerhapsTime,
    calendar_tz: Option<&str>,
    policy: Disambiguation,
) -> Option<ZonedDateTime> {
    let fallback = match &value {
        DatePerhapsTime::Date(_) | DatePerhapsTime::DateTime(CalendarDateTime::Floating(_)) => {
            TimeZone::get(calendar_tz?).ok()?
        }
        _ => TimeZone::UTC,
    };
    value.to_zoned_datetime_with(&fallback, policy)
}

fn resolve_duration_end(
    start: Option<DatePerhapsTime>,
    duration: Option<&str>,
    calendar_tz: Option<&str>,
    policy: Disambiguation,
) -> Option<ZonedDateTime> {
    let start = resolve_date(start?, calendar_tz, policy)?;
    start.checked_add(parse_duration(duration?)?).ok()
}

fn calendar_length(start: ZonedDateTime, mut end: ZonedDateTime) -> Option<Span> {
    // Jiff requires a common time zone to count calendar days.
    if end.time_zone() != start.time_zone() {
        end = end.with_time_zone(start.time_zone().clone());
    }
    start.until((Unit::Day, &end)).ok()
}

/// Accepted by [`Calendar::timezone`].
///
/// Implemented for:
/// - `&str` and `String` — stored unchanged, including custom TZIDs
/// - `&TimeZone` — requires an IANA name; fixed-offset and unnamed zones are rejected
///
/// This trait is sealed; you cannot implement it for your own types.
pub trait IntoTimezoneId: private::Sealed {
    /// Convert into a timezone identifier, failing if a Jiff zone has no IANA name.
    fn into_timezone_id(self) -> Result<String, String>;
}

mod private {
    pub trait Sealed {}
    impl Sealed for &str {}
    impl Sealed for String {}
    impl Sealed for &super::TimeZone {}
}

impl IntoTimezoneId for &str {
    fn into_timezone_id(self) -> Result<String, String> {
        Ok(self.to_owned())
    }
}

impl IntoTimezoneId for String {
    fn into_timezone_id(self) -> Result<String, String> {
        Ok(self)
    }
}

impl IntoTimezoneId for &TimeZone {
    fn into_timezone_id(self) -> Result<String, String> {
        self.iana_name()
            .map(str::to_owned)
            .ok_or_else(|| "calendar timezone must have an IANA name".into())
    }
}

mod calendar_component;

pub use calendar_component::CalendarComponent;

/// Represents a calendar
///
///
/// ### create calendar from an array of calendar events
/// You can create a [`Calendar`] in a few different ways.
/// ```
/// # use icalendar::*;
/// let todo1 = Todo::new();
/// let todo2 = Todo::new();
///
/// let calendar = Calendar::from([todo1, todo2])
///     .name("things that need to get done")
///     .print();
/// ```
///
/// ### push events into a calendar
/// ```
/// # use icalendar::*;
/// let todo = Todo::new();
/// let event = Event::new();
///
/// let mut calendar = Calendar::new();
/// calendar.push(todo);
/// calendar.push(event);
/// calendar.print();
/// ```
///
/// ## Container semantics
///
/// ### collect into a calendar from an `iterator` of calendar events
/// ```
/// # use icalendar::*;
/// let todo1 = Todo::new();
/// let todo2 = Todo::new();
///
/// let cal_from_iterator = vec![todo1, todo2]
///     .into_iter()
///     .collect::<Calendar>();
/// ```
///
/// ### `Calendar` is a container for `CalendarComponent`
/// ```
/// # use icalendar::*;
/// let todo1 = Todo::new();
/// let todo2 = Todo::new();
///
/// let calendar = Calendar::from([todo1, todo2]);
/// for element in calendar.iter() {
/// // ...
/// }
/// ```
///
///
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(into = "crate::parser::Calendar"))]
#[cfg_attr(feature = "serde", serde(from = "crate::parser::Calendar"))]
pub struct Calendar {
    /// Top-level calendar properties
    pub properties: Vec<Property>,
    /// Events, Todos and Venues defined in the calendar
    pub components: Vec<CalendarComponent>,
}

impl Default for Calendar {
    fn default() -> Self {
        Self {
            properties: Property::from_array([
                ("VERSION", "2.0"),
                ("PRODID", "ICALENDAR-RS"),
                ("CALSCALE", "GREGORIAN"),
            ]),
            components: Default::default(),
        }
    }
}

impl<U> Extend<U> for Calendar
where
    U: Into<CalendarComponent>,
{
    /// Extends this `Calendar` with the elements of an iterator.
    fn extend<T>(&mut self, other: T)
    where
        T: IntoIterator<Item = U>,
    {
        Calendar::extend(self, other);
    }
}

impl Calendar {
    /// Creates a new Calendar.
    pub fn new() -> Self {
        Default::default()
    }

    /// Produces a calendar without any default properties.
    ///
    /// [`Calendar::new()`] and [`Calendar::default()`] will prefill the properties `VERSION`, `PRODID` and `CALSCALE`, this method does not.
    /// ```
    /// assert_eq!(icalendar::Calendar::empty().properties.len(), 0);
    /// ```
    pub fn empty() -> Self {
        Self {
            properties: Default::default(),
            components: Default::default(),
        }
    }

    #[deprecated(note = "Use .push() instead")]
    #[doc(hidden)]
    pub fn add<T: Into<CalendarComponent>>(&mut self, component: T) -> &mut Self {
        self.push(component)
    }

    /// Moves all the elements of other into Self, leaving other empty.
    pub fn append(&mut self, other: &mut Calendar) {
        self.components.append(&mut other.components);
    }

    /// Append a given `Property` to the `Calendar`
    pub fn append_property(&mut self, property: impl Into<Property>) -> &mut Self {
        self.properties.push(property.into());
        self
    }

    /// Gets the value of a property.
    pub fn property_value(&self, key: &str) -> Option<&str> {
        Some(
            self.properties
                .iter()
                .find(|property| property.key() == key)?
                .value(),
        )
    }

    /// Extends this `Calendar` with the elements of an iterator.
    pub fn extend<T, U>(&mut self, other: T)
    where
        T: IntoIterator<Item = U>,
        U: Into<CalendarComponent>,
    {
        self.components.extend(other.into_iter().map(Into::into));
    }

    /// Appends an element to the back of the `Calendar`.
    pub fn push<T: Into<CalendarComponent>>(&mut self, component: T) -> &mut Self {
        self.components.push(component.into());
        self
    }

    /// Set the [`NAME`](https://datatracker.ietf.org/doc/html/rfc7986#section-5.1) and `X-WR-CALNAME` properties.
    ///
    /// `NAME` is from [RFC 7986](https://datatracker.ietf.org/doc/html/rfc7986).
    /// `X-WR-CALNAME` is the Apple iCal extension; most clients understand it.
    pub fn name(&mut self, name: &str) -> &mut Self {
        self.append_property(Property::new("NAME", name));
        self.append_property(Property::new("X-WR-CALNAME", name));
        self
    }

    /// Gets the value of the `NAME` or `X-WR-CALNAME` property.
    pub fn get_name(&self) -> Option<&str> {
        self.property_value("NAME")
            .or_else(|| self.property_value("X-WR-CALNAME"))
    }

    /// Set the [`DESCRIPTION`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.1.5) and `X-WR-CALDESC` `Property`s
    pub fn description(&mut self, description: &str) -> &mut Self {
        self.append_property(Property::new("DESCRIPTION", description));
        self.append_property(Property::new("X-WR-CALDESC", description));
        self
    }

    /// Gets the value of the `DESCRIPTION` or `X-WR-CALDESC` property.
    pub fn get_description(&self) -> Option<&str> {
        self.property_value("DESCRIPTION")
            .or_else(|| self.property_value("X-WR-CALDESC"))
    }

    /// Set the `X-WR-TIMEZONE` property (the calendar's default timezone).
    ///
    /// Strings are stored as-is to preserve custom TZIDs. A Jiff [`TimeZone`]
    /// must have an IANA name; fixed-offset and unnamed zones return an error
    /// without modifying the calendar.
    ///
    /// ```
    /// # use icalendar::{Calendar, jiff::tz::TimeZone};
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let zone = TimeZone::get("Europe/Berlin")?;
    /// let cal = Calendar::new().timezone(&zone)?.done();
    /// assert_eq!(cal.get_timezone(), Some("Europe/Berlin"));
    /// assert_eq!(cal.get_timezone_resolved(), Some(zone));
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// With Jiff's `static` feature, `jiff::tz::get!("Europe/Berlin")` provides
    /// a compile-time-checked zone instead of runtime lookup.
    pub fn timezone(&mut self, timezone: impl IntoTimezoneId) -> Result<&mut Self, String> {
        let timezone = timezone.into_timezone_id()?;
        self.append_property(Property::new("X-WR-TIMEZONE", timezone));
        Ok(self)
    }

    /// Returns the `X-WR-TIMEZONE` value, or `None` if unset.
    ///
    /// Older versions of this crate wrote `TIMEZONE-ID` instead. That property is no
    /// longer read here - use [`property_value("TIMEZONE-ID")`](Calendar::property_value)
    /// if you need to handle those old calendars.
    pub fn get_timezone(&self) -> Option<&str> {
        self.property_value("X-WR-TIMEZONE")
    }

    /// Resolve `X-WR-TIMEZONE` using Jiff's timezone database.
    ///
    /// Returns `None` if unset or unknown to Jiff. Custom TZIDs remain available
    /// through [`Calendar::get_timezone`]; embedded `VTIMEZONE` definitions are
    /// not used for resolution.
    pub fn get_timezone_resolved(&self) -> Option<TimeZone> {
        TimeZone::get(self.get_timezone()?).ok()
    }

    /// Set `REFRESH-INTERVAL` and `X-PUBLISHED-TTL` if the duration is valid.
    pub fn ttl<D: TryInto<Span>>(&mut self, duration: D) -> Result<&mut Self, String>
    where
        D::Error: fmt::Display,
    {
        let duration = duration.try_into().map_err(|error| error.to_string())?;
        let duration_string = format_duration(duration)?;
        if !duration.is_positive() {
            return Err("TTL must be positive".into());
        }
        self.append_property(
            Property::new("REFRESH-INTERVAL", &duration_string)
                .append_parameter(Parameter::new("VALUE", "DURATION"))
                .done(),
        );
        self.append_property(Property::new("X-PUBLISHED-TTL", &duration_string));
        Ok(self)
    }

    /// Gets the value of the `REFRESH-INTERVAL` or `X-PUBLISHED-TTL` property.
    pub fn get_ttl(&self) -> Option<Span> {
        self.property_value("REFRESH-INTERVAL")
            .and_then(parse_duration)
            .filter(Span::is_positive)
            .or_else(|| {
                self.property_value("X-PUBLISHED-TTL")
                    .and_then(parse_duration)
                    .filter(Span::is_positive)
            })
    }

    /// End of builder pattern.
    /// copies over everything
    pub fn done(&mut self) -> Self {
        Calendar {
            properties: mem::take(&mut self.properties),
            components: mem::take(&mut self.components),
        }
    }

    /// Writes `Calendar` into a `Writer` using `std::fmt`.
    fn fmt_write<W: fmt::Write>(&self, out: &mut W) -> Result<(), fmt::Error> {
        write_crlf!(out, "BEGIN:VCALENDAR")?;
        for property in &self.properties {
            property.fmt_write(out)?;
        }

        for component in &self.components {
            component.fmt_write(out)?;
        }
        write_crlf!(out, "END:VCALENDAR")?;
        Ok(())
    }

    /// Prints to stdout
    pub fn print(&self) -> Result<(), fmt::Error> {
        print_crlf!("{}", self);
        Ok(())
    }

    /// Returns an iterator over all `Event` components.
    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.components
            .iter()
            .filter_map(|component| match component {
                CalendarComponent::Event(event) => Some(event),
                _ => None,
            })
    }

    /// Returns an iterator over all mutable `Event` components.
    pub fn events_mut(&mut self) -> impl Iterator<Item = &mut Event> {
        self.components
            .iter_mut()
            .filter_map(|component| match component {
                CalendarComponent::Event(event) => Some(event),
                _ => None,
            })
    }

    /// Returns an iterator over all `Todo` components.
    pub fn todos(&self) -> impl Iterator<Item = &Todo> {
        self.components
            .iter()
            .filter_map(|component| match component {
                CalendarComponent::Todo(todo) => Some(todo),
                _ => None,
            })
    }

    /// Returns an iterator over all mutable `Todo` components.
    pub fn todos_mut(&mut self) -> impl Iterator<Item = &mut Todo> {
        self.components
            .iter_mut()
            .filter_map(|component| match component {
                CalendarComponent::Todo(todo) => Some(todo),
                _ => None,
            })
    }

    /// Like [`events()`](Calendar::events) but each item carries the calendar's timezone.
    pub fn calendar_events(&self) -> impl Iterator<Item = CalendarEvent<'_>> {
        let tz = self.get_timezone();
        self.events().map(move |event| CalendarEvent {
            event,
            calendar_tz: tz,
        })
    }

    /// Like [`todos()`](Calendar::todos) but each item carries the calendar's timezone.
    pub fn calendar_todos(&self) -> impl Iterator<Item = CalendarTodo<'_>> {
        let tz = self.get_timezone();
        self.todos().map(move |todo| CalendarTodo {
            todo,
            calendar_tz: tz,
        })
    }
}

/// Borrowed view of an [`Event`] paired with its calendar's timezone.
///
/// Obtained from [`Calendar::calendar_events`]. The timezone is available to
/// resolve floating calendar values.
///
/// ## Serialisation
///
/// Doesn't implement `Serialize`/`Deserialize` - it's a view, not owned data.
/// Serialise the inner event via [`.event()`](CalendarEvent::event).
#[derive(Debug, Clone, Copy)]
pub struct CalendarEvent<'a> {
    event: &'a Event,
    calendar_tz: Option<&'a str>,
}

impl<'a> CalendarEvent<'a> {
    /// The underlying event.
    pub fn event(&self) -> &'a Event {
        self.event
    }

    /// The calendar's timezone, if one was set.
    pub fn calendar_tz(&self) -> Option<&str> {
        self.calendar_tz
    }

    /// Resolve `DTSTART` using the calendar timezone for floating and date-only values.
    pub fn start(&self) -> Option<ZonedDateTime> {
        self.start_with(Disambiguation::Compatible)
    }

    /// Resolve `DTSTART` with the specified gap and fold policy.
    pub fn start_with(&self, policy: Disambiguation) -> Option<ZonedDateTime> {
        resolve_date(self.event.get_start()?, self.calendar_tz, policy)
    }

    /// Resolve the end from `DTEND` or `DTSTART` plus `DURATION`, using the calendar timezone.
    ///
    /// For the stored `DURATION` alone, see [`Event::get_duration`].
    pub fn end(&self) -> Option<ZonedDateTime> {
        self.end_with(Disambiguation::Compatible)
    }

    /// Resolve the event end with the specified gap and fold policy.
    pub fn end_with(&self, policy: Disambiguation) -> Option<ZonedDateTime> {
        if let Some(end) = self.event.get_end() {
            return resolve_date(end, self.calendar_tz, policy);
        }
        resolve_duration_end(
            self.event.get_start(),
            self.event.property_value("DURATION"),
            self.calendar_tz,
            policy,
        )
    }

    /// Calendar length between the resolved start and end, counting days in the start's time zone.
    ///
    /// Unlike [`Event::get_duration`], this also works with `DTEND` and may
    /// return a differently expressed span than the stored `DURATION`.
    pub fn length(&self) -> Option<Span> {
        self.length_with(Disambiguation::Compatible)
    }

    /// Calendar length with the specified gap and fold policy.
    ///
    /// See [`length`](Self::length) for the difference from [`Event::get_duration`].
    pub fn length_with(&self, policy: Disambiguation) -> Option<Span> {
        calendar_length(self.start_with(policy)?, self.end_with(policy)?)
    }
}

impl<'a> Deref for CalendarEvent<'a> {
    type Target = Event;
    fn deref(&self) -> &Event {
        self.event
    }
}

/// Borrowed view of a [`Todo`] paired with its calendar's timezone.
///
/// Obtained from [`Calendar::calendar_todos`]. The timezone is available to
/// resolve floating calendar values.
///
/// ## Serialisation
///
/// Doesn't implement `Serialize`/`Deserialize` - it's a view, not owned data.
/// Serialise the inner todo via [`.todo()`](CalendarTodo::todo).
#[derive(Debug, Clone, Copy)]
pub struct CalendarTodo<'a> {
    todo: &'a Todo,
    calendar_tz: Option<&'a str>,
}

impl<'a> CalendarTodo<'a> {
    /// The underlying todo.
    pub fn todo(&self) -> &'a Todo {
        self.todo
    }

    /// The calendar's timezone, if one was set.
    pub fn calendar_tz(&self) -> Option<&str> {
        self.calendar_tz
    }

    /// Resolve `DTSTART` using the calendar timezone for floating and date-only values.
    pub fn start(&self) -> Option<ZonedDateTime> {
        self.start_with(Disambiguation::Compatible)
    }

    /// Resolve `DTSTART` with the specified gap and fold policy.
    pub fn start_with(&self, policy: Disambiguation) -> Option<ZonedDateTime> {
        resolve_date(self.todo.get_start()?, self.calendar_tz, policy)
    }

    /// Resolve the todo's `DUE` or `DTSTART` plus `DURATION`, using the calendar timezone.
    ///
    /// For the stored `DURATION` alone, see [`Todo::get_duration`].
    pub fn due(&self) -> Option<ZonedDateTime> {
        self.due_with(Disambiguation::Compatible)
    }

    /// Resolve the todo due date with the specified gap and fold policy.
    pub fn due_with(&self, policy: Disambiguation) -> Option<ZonedDateTime> {
        if let Some(due) = self.todo.get_due() {
            return resolve_date(due, self.calendar_tz, policy);
        }
        resolve_duration_end(
            self.todo.get_start(),
            self.todo.property_value("DURATION"),
            self.calendar_tz,
            policy,
        )
    }

    /// Calendar length between the resolved start and due date, counting days in the start's time zone.
    ///
    /// Unlike [`Todo::get_duration`], this also works with `DUE` and may
    /// return a differently expressed span than the stored `DURATION`.
    pub fn length(&self) -> Option<Span> {
        self.length_with(Disambiguation::Compatible)
    }

    /// Calendar length with the specified gap and fold policy.
    ///
    /// See [`length`](Self::length) for the difference from [`Todo::get_duration`].
    pub fn length_with(&self, policy: Disambiguation) -> Option<Span> {
        calendar_length(self.start_with(policy)?, self.due_with(policy)?)
    }
}

impl<'a> Deref for CalendarTodo<'a> {
    type Target = Todo;
    fn deref(&self) -> &Todo {
        self.todo
    }
}

impl fmt::Display for Calendar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fmt_write(f)
    }
}

impl TryInto<String> for &Calendar {
    type Error = fmt::Error;
    fn try_into(self) -> Result<String, Self::Error> {
        let mut out_string = String::new();
        self.fmt_write(&mut out_string)?;
        Ok(out_string)
    }
}

impl Deref for Calendar {
    type Target = [CalendarComponent];

    fn deref(&self) -> &[CalendarComponent] {
        self.components.deref()
    }
}

impl AsRef<[CalendarComponent]> for Calendar {
    fn as_ref(&self) -> &[CalendarComponent] {
        self.components.deref()
    }
}

impl<T: Into<CalendarComponent>, const N: usize> From<[T; N]> for Calendar {
    fn from(elements: [T; N]) -> Self {
        elements.into_iter().collect()
    }
}

impl<C: Into<CalendarComponent>> From<C> for Calendar {
    fn from(element: C) -> Self {
        Calendar {
            components: vec![element.into()],
            ..Default::default()
        }
    }
}

impl<C: Into<CalendarComponent>> FromIterator<C> for Calendar {
    fn from_iter<T: IntoIterator<Item = C>>(iter: T) -> Self {
        Calendar {
            components: iter.into_iter().map(Into::into).collect(),
            ..Default::default()
        }
    }
}
#[test]
fn from_adds_default_properties() {
    let todo = Todo::default();
    let cal = Calendar::from([todo]);
    assert!(cal.property_value("VERSION").is_some());
    assert!(cal.property_value("CALSCALE").is_some());
    assert!(cal.property_value("PRODID").is_some());

    assert!(
        cal.property_value("VERSION")
            .and(cal.property_value("PRODID"))
            .and(cal.property_value("CALSCALE"))
            .is_some()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::{SignedDuration, ToSpan as _};

    #[test]
    fn ttl_rejects_invalid_durations_without_changing_properties() {
        let mut calendar = Calendar::new();
        calendar.ttl(1.day()).unwrap();
        let properties = calendar.properties.clone();
        for duration in [1.month(), 1.millisecond(), -1.hour(), 0.seconds()] {
            assert!(calendar.ttl(duration).is_err(), "{duration}");
            assert_eq!(calendar.properties, properties);
        }
    }

    #[test]
    fn ttl_uses_strict_icalendar_durations() {
        let mut calendar = Calendar::new();
        calendar.ttl(1.day()).unwrap();
        assert_eq!(calendar.get_ttl().unwrap().fieldwise(), 1.day().fieldwise());
        assert_eq!(calendar.property_value("REFRESH-INTERVAL"), Some("P1D"));
        let mut signed = Calendar::new();
        signed.ttl(SignedDuration::from_hours(24)).unwrap();
        assert_eq!(signed.property_value("REFRESH-INTERVAL"), Some("PT86400S"));
        assert!(signed.ttl(1.month()).is_err());
        assert!(signed.ttl(-1.hour()).is_err());
        assert!(signed.ttl(0.seconds()).is_err());
        assert_eq!(signed.property_value("REFRESH-INTERVAL"), Some("PT86400S"));
        let mut invalid = Calendar::new();
        invalid.append_property(Property::new("REFRESH-INTERVAL", "P1W2D"));
        assert!(invalid.get_ttl().is_none());
    }

    #[test]
    fn calendar_extend_components() {
        let mut calendar = Calendar::new();
        let components = vec![
            CalendarComponent::Event(Event::new()),
            CalendarComponent::Event(Event::new()),
        ];
        calendar.extend(components);
        assert_eq!(calendar.components.len(), 2);
    }

    #[test]
    fn calendar_extend_events() {
        let mut calendar = Calendar::new();
        let events = vec![Event::new(), Event::new()];
        calendar.extend(events);
        assert_eq!(calendar.components.len(), 2);
    }

    #[test]
    fn get_properties_unset() {
        let calendar = Calendar::new();
        assert_eq!(calendar.get_name(), None);
        assert_eq!(calendar.get_description(), None);
        assert_eq!(calendar.get_timezone(), None);
    }

    #[test]
    fn get_properties_set() {
        let calendar = Calendar::new()
            .name("name")
            .description("description")
            .done();
        assert_eq!(calendar.get_name(), Some("name"));
        assert_eq!(calendar.get_description(), Some("description"));
        assert_eq!(calendar.get_timezone(), None);
    }

    #[test]
    fn timezone_accepts_str() {
        let calendar = Calendar::new().timezone("Europe/Berlin").unwrap().done();
        assert_eq!(calendar.get_timezone(), Some("Europe/Berlin"));
    }

    #[test]
    fn timezone_accepts_jiff_zone() {
        let zone = TimeZone::get("Europe/Berlin").unwrap();
        let calendar = Calendar::new().timezone(&zone).unwrap().done();
        assert_eq!(calendar.get_timezone(), Some("Europe/Berlin"));
        assert_eq!(calendar.get_timezone_resolved(), Some(zone));
        assert!(
            calendar
                .to_string()
                .contains("X-WR-TIMEZONE:Europe/Berlin\r\n")
        );
        assert_eq!(
            calendar
                .properties
                .iter()
                .filter(|p| p.key() == "X-WR-TIMEZONE")
                .count(),
            1
        );
    }

    #[test]
    fn timezone_rejects_unnamed_zones_without_mutation() {
        let mut calendar = Calendar::new().timezone("Europe/Berlin").unwrap().done();
        let original = calendar.clone();
        for zone in [
            TimeZone::fixed(jiff::tz::offset(1)),
            TimeZone::posix("EST5").unwrap(),
        ] {
            assert!(calendar.timezone(&zone).is_err());
            assert_eq!(calendar, original);
        }
    }

    #[test]
    fn timezone_preserves_custom_tzids() {
        let calendar = Calendar::new()
            .timezone(String::from("Custom/Zone"))
            .unwrap()
            .done();
        assert_eq!(calendar.get_timezone(), Some("Custom/Zone"));
        assert!(calendar.get_timezone_resolved().is_none());
        assert!(
            calendar
                .to_string()
                .contains("X-WR-TIMEZONE:Custom/Zone\r\n")
        );
        assert!(Calendar::new().get_timezone_resolved().is_none());
    }

    #[test]
    fn timezone_writes_only_xwr_timezone() {
        let calendar = Calendar::new().timezone("Europe/Berlin").unwrap().done();
        let has_timezone_id = calendar.properties.iter().any(|p| p.key() == "TIMEZONE-ID");
        let xwr_count = calendar
            .properties
            .iter()
            .filter(|p| p.key() == "X-WR-TIMEZONE")
            .count();
        assert!(!has_timezone_id, "TIMEZONE-ID must not be written");
        assert_eq!(xwr_count, 1, "exactly one X-WR-TIMEZONE property expected");
        assert_eq!(calendar.get_timezone(), Some("Europe/Berlin"));
    }

    #[test]
    fn get_timezone_ignores_timezone_id() {
        // Simulate a calendar serialised by an older version of this crate that
        // wrote TIMEZONE-ID but not X-WR-TIMEZONE.
        let calendar = Calendar::new()
            .append_property(Property::new("TIMEZONE-ID", "Europe/Berlin"))
            .done();
        assert_eq!(
            calendar.get_timezone(),
            None,
            "get_timezone() must not read TIMEZONE-ID"
        );
        assert!(calendar.get_timezone_resolved().is_none());
    }

    #[test]
    fn get_properties_alternate() {
        let calendar = Calendar::new()
            .append_property(Property::new("X-WR-CALNAME", "name"))
            .append_property(Property::new("X-WR-CALDESC", "description"))
            .append_property(Property::new("X-WR-TIMEZONE", "timezone"))
            .done();
        assert_eq!(calendar.get_name(), Some("name"));
        assert_eq!(calendar.get_description(), Some("description"));
        assert_eq!(calendar.get_timezone(), Some("timezone"));
    }

    #[test]
    #[cfg(feature = "parser")]
    fn emit_parse_icalendar() {
        use std::str::FromStr;

        let mut original = Calendar::new();
        original.append_property(Property::new("FOOBAR", "foobar"));

        let emitted = original.to_string();
        let parsed = Calendar::from_str(&emitted).unwrap();

        pretty_assertions::assert_eq!(parsed.property_value("FOOBAR"), Some("foobar"));

        // this would not pass because icalendar adds certain properties like CALSCALE or PRODID
        // pretty_assertions::assert_eq!(parsed, original)
    }
}
