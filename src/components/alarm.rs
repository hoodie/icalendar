use crate::components::duration::{format_duration, parse_duration};
#[cfg(test)]
use jiff::ToSpan as _;
use jiff::{Span, Timestamp};
use std::{fmt, str::FromStr};

pub use self::properties::{Related, Trigger};

use self::properties::*;
use super::*;

/// VALARM [(RFC 5545, Section 3.6.6 )](https://tools.ietf.org/html/rfc5545#section-3.6.6)
///
/// Alarms can be added to [`Event`]s and [`Todo`]s.
/// An alarm always has a **Trigger** and an **Action**.
/// The Trigger describes when the alarm should happen
/// and the Action describes what should happen.
///
/// ## Triggers
///
/// Choose a relative time with [`AlarmBuilder::before_start`],
/// [`AlarmBuilder::after_start`], [`AlarmBuilder::before_end`], or
/// [`AlarmBuilder::after_end`], or an absolute [`Timestamp`] with [`AlarmBuilder::at`].
/// Selecting a trigger finishes the builder and produces an attachable alarm.
/// Reusable configurations can be built with [`Trigger`] and passed to
/// [`AlarmBuilder::trigger`].
///
/// ## Action
///
/// When it is time for the Alarm to occur we have to define what is actually supposed to happen.
/// The RFC5545 know three different actions, two of which are currently implemented.
///
/// 1. Display
/// 2. Audio
/// 3. Email (not yet implemented)
///
/// ```rust
///  # use jiff::{Timestamp, ToSpan as _};
///  # use icalendar::*;
///
///  // alarm will occur one minute from now
///  let event_with_absolute_audio_alarm = Event::new()
///      .alarm(
///          Alarm::audio().at(Timestamp::now() + 1.minute())
///          .repeat(4, 1.minute())
///      )
///      .done();
///
///  // alarm will occur one minute before the start
///  let event_with_relative_display_alarm = Event::new()
///      .alarm(
///          Alarm::display("ALARM! ALARM!").before_start(1.minute())
///          .repeat(4, 1.minute())
///      )
///      .done();
///
///  // alarm will occur one minute before the end
///  let event_with_relative_display_alarm_end = Event::new()
///      .alarm(
///          Alarm::display("ALARM! ALARM!").before_end(1.minute())
///          .repeat(4, 1.minute())
///      )
///      .done();
/// ```
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Alarm {
    pub(crate) inner: InnerComponent,
}

impl Alarm {
    /// You are not supposed to create an empty Alarm by yourself since
    /// this would allow leaving out certain fields that are required,
    /// hench creating incompliant Alarms.
    pub(self) fn default() -> Self {
        Self {
            inner: Default::default(),
        }
    }

    /// Creates a new Audio-
    /// [Alarm Component](https://datatracker.ietf.org/doc/html/rfc5545#section-3.6.6)
    ///
    /// ## Definition
    /// 'action' and 'trigger' are both REQUIRED,
    ///  but MUST NOT occur more than once.
    ///
    /// `action / trigger /`
    ///
    ///  'duration' and 'repeat' are both OPTIONAL,
    ///  and MUST NOT occur more than once each;
    ///  but if one occurs, so MUST the other.
    ///
    /// `duration / repeat /`
    ///
    ///  The following is OPTIONAL,
    ///  but MUST NOT occur more than once.
    ///
    /// `attach /`
    ///
    ///  The following is OPTIONAL,
    ///  and MAY occur more than once.
    ///
    /// `x-prop / iana-prop`
    ///
    /// Select a trigger on the returned [`AlarmBuilder`] before attaching it.
    pub fn audio() -> AlarmBuilder {
        AlarmBuilder {
            alarm: Alarm::default().append_property(Action::Audio).done(),
        }
    }

    /// Creates a new Display-
    /// [Alarm Component](https://datatracker.ietf.org/doc/html/rfc5545#section-3.6.6)
    ///
    /// ## Definition
    ///  The following are REQUIRED,
    ///  but MUST NOT occur more than once.
    ///
    /// `action / description / trigger /`
    ///
    ///  'duration' and 'repeat' are both OPTIONAL,
    ///  and MUST NOT occur more than once each;
    ///  but if one occurs, so MUST the other.
    ///
    /// `duration / repeat /`
    ///
    ///  The following is OPTIONAL,
    ///  and MAY occur more than once.
    ///
    /// `x-prop / iana-prop`
    /// Select a trigger on the returned [`AlarmBuilder`] before attaching it.
    pub fn display(description: &str) -> AlarmBuilder {
        AlarmBuilder {
            alarm: Alarm::default()
                .append_property(Action::Display)
                .add_property("DESCRIPTION", description)
                .done(),
        }
    }

    /// Creates a new Email-
    ///
    /// [Alarm Component](https://datatracker.ietf.org/doc/html/rfc5545#section-3.6.6)
    ///
    /// TODO: this requires [Attendee support](https://www.rfc-editor.org/rfc/rfc5545#section-3.8.4.1)
    ///
    /// ## Definition
    ///
    ///  The following are all REQUIRED,
    ///  but MUST NOT occur more than once.
    ///
    /// `action / description / trigger / summary /`
    ///
    ///  The following is REQUIRED,
    ///  and MAY occur more than once.
    ///
    /// `attendee /`
    ///
    ///  'duration' and 'repeat' are both OPTIONAL,
    ///  and MUST NOT occur more than once each;
    ///  but if one occurs, so MUST the other.
    ///
    /// `duration / repeat /`
    ///
    ///  The following are OPTIONAL,
    ///  and MAY occur more than once.
    ///
    /// `attach / x-prop / iana-prop`
    #[allow(dead_code)]
    fn email(description: &str, trigger: Trigger, summary: &str) -> Self {
        Alarm::default()
            .append_property(Action::Email)
            .append_property(trigger)
            .add_property("DESCRIPTION", description)
            .add_property("SUMMARY", summary)
            .done()
    }

    /// Repeat the alarm `count` additional times, separated by `interval`.
    ///
    /// Sets both [`REPEAT`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.6.2)
    /// and [`DURATION`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.2.5).
    /// This infallible builder does not validate either value;
    /// use [`Alarm::try_repeat`] for checked input.
    pub fn repeat<R: Into<Repeat>>(mut self, count: R, interval: Span) -> Self {
        self.append_property(interval);
        self.append_property(count.into());
        self
    }

    /// Set `REPEAT` and `DURATION` if both values are valid.
    ///
    /// The count and interval must be positive. The interval must be an RFC 5545
    /// duration, without years, months, or fractional seconds.
    pub fn try_repeat<R: Into<Repeat>, D: TryInto<Span>>(
        mut self,
        count: R,
        interval: D,
    ) -> Result<Self, String>
    where
        D::Error: fmt::Display,
    {
        let interval = interval.try_into().map_err(|error| error.to_string())?;
        format_duration(interval)?;
        if !interval.is_positive() {
            return Err("alarm repeat duration must be positive".into());
        }
        let repeat: Repeat = count.into();
        if repeat.is_zero() {
            return Err("alarm repeat count must be positive".into());
        }
        self.append_property(interval);
        self.append_property(repeat);
        Ok(self)
    }

    /// Returns the get action of this [`Alarm`].
    #[cfg(test)]
    pub(self) fn get_action(&self) -> Option<Action> {
        self.property_value("ACTION")
            .and_then(|p| Action::from_str(p).ok())
    }

    /// Returns the trigger of this [`Alarm`].
    #[cfg(test)]
    pub(self) fn get_trigger(&self) -> Option<Trigger> {
        self.inner
            .properties
            .get("TRIGGER")
            .and_then(|prop| Trigger::try_from(prop).ok())
    }

    /// Returns the description of this [`Alarm`].
    #[cfg(test)]
    pub(self) fn get_description(&self) -> Option<&str> {
        self.inner.property_value("DESCRIPTION")
    }

    /// Returns the repeat count of this [`Alarm`].
    #[cfg(test)]
    pub(self) fn get_repeat(&self) -> usize {
        self.inner
            .property_value("REPEAT")
            .and_then(|repeat| repeat.parse().ok())
            .unwrap_or(0)
    }

    /// End of builder pattern.
    /// copies over everything
    pub fn done(&mut self) -> Self {
        Alarm {
            inner: self.inner.done(),
        }
    }

    //pub fn repeats<R:Repeater+?Sized>(&mut self, repeat: R) -> &mut Self {
    //    unimplemented!()
    //}
}

/// An alarm waiting for its required trigger.
///
/// Created by [`Alarm::audio`] or [`Alarm::display`]. Selecting a trigger consumes
/// this builder and returns an [`Alarm`], ready for repetition or attachment.
///
/// ```
/// use icalendar::{Alarm, Event, ToSpan as _};
/// let event = Event::new()
///     .alarm(Alarm::display("Wrap up").before_end(1.minute()).repeat(4, 1.minute()))
///     .done();
/// ```
///
/// An unfinished builder cannot be attached or serialized:
///
/// ```compile_fail
/// use icalendar::{Alarm, Event};
/// Event::new().alarm(Alarm::audio());
/// ```
///
/// ```compile_fail
/// use icalendar::Alarm;
/// let wire = Alarm::display("Missing trigger").to_string();
/// ```
#[derive(Clone, Debug)]
#[must_use = "select a trigger to finish building the alarm"]
pub struct AlarmBuilder {
    alarm: Alarm,
}

impl AlarmBuilder {
    /// Trigger `interval` before the parent's start. See [`Trigger::before_start`].
    ///
    /// Pass a nonnegative span; zero triggers exactly at the start. Negative spans
    /// reverse the direction and make little kittens cry. No validation is performed.
    pub fn before_start(self, interval: Span) -> Alarm {
        self.trigger(Trigger::before_start(interval))
    }

    /// Trigger `interval` after the parent's start. See [`Trigger::after_start`].
    ///
    /// Pass a nonnegative span; zero triggers exactly at the start. Negative spans
    /// reverse the direction and make little kittens cry. No validation is performed.
    pub fn after_start(self, interval: Span) -> Alarm {
        self.trigger(Trigger::after_start(interval))
    }

    /// Trigger `interval` before the parent's end or due time. See [`Trigger::before_end`].
    ///
    /// Pass a nonnegative span; zero triggers exactly at the end. Negative spans
    /// reverse the direction and make little kittens cry. No validation is performed.
    pub fn before_end(self, interval: Span) -> Alarm {
        self.trigger(Trigger::before_end(interval))
    }

    /// Trigger `interval` after the parent's end or due time. See [`Trigger::after_end`].
    ///
    /// Pass a nonnegative span; zero triggers exactly at the end. Negative spans
    /// reverse the direction and make little kittens cry. No validation is performed.
    pub fn after_end(self, interval: Span) -> Alarm {
        self.trigger(Trigger::after_end(interval))
    }

    /// Trigger at an absolute instant, serialized as UTC.
    ///
    /// Pass `.timestamp()` explicitly for a zoned datetime.
    ///
    /// ```compile_fail
    /// use icalendar::{Alarm, ZonedDateTime};
    /// Alarm::audio().at(ZonedDateTime::now());
    /// ```
    pub fn at(self, timestamp: Timestamp) -> Alarm {
        self.trigger(Trigger::at(timestamp))
    }

    /// Finish the alarm with a reusable trigger configuration.
    ///
    /// ```
    /// use icalendar::{Alarm, Trigger, ToSpan as _};
    /// let reminder = Trigger::before_end(5.minutes());
    /// let audio = Alarm::audio().trigger(reminder);
    /// let display = Alarm::display("Wrap up").trigger(reminder);
    /// ```
    pub fn trigger(mut self, trigger: Trigger) -> Alarm {
        self.alarm.append_property(trigger);
        self.alarm
    }
}

#[test]
fn test_audio() {
    let alarm = Alarm::audio()
        .after_start(15.minutes())
        .repeat(3, 5.minutes())
        .done();
    assert_eq!(alarm.get_action(), Some(Action::Audio));
    assert_eq!(
        alarm.get_trigger(),
        Some(Trigger::after_start(15.minutes()))
    );
    assert_eq!(
        alarm
            .get_trigger()
            .unwrap()
            .as_duration()
            .map(|span| span.fieldwise()),
        Some(15.minutes().fieldwise())
    );
    assert_eq!(alarm.get_trigger().unwrap().related(), Some(Related::Start));
    assert_eq!(alarm.get_repeat(), 3);
    alarm.print().unwrap();
}

#[test]
fn test_display() {
    let now = CalendarDateTime::now().try_into_utc().unwrap();

    let alarm = Alarm::display("test alarm with display").at(now);
    assert_eq!(alarm.get_action(), Some(Action::Display));
    assert_eq!(alarm.get_trigger().unwrap().as_date_time().unwrap(), &now);
    assert_eq!(alarm.get_description(), Some("test alarm with display"));
}

#[test]
#[ignore]
fn test_email() {
    let now = CalendarDateTime::now().try_into_utc().unwrap();

    let alarm = Alarm::email("test alarm with email", Trigger::at(now), "important email");
    assert_eq!(alarm.get_action(), Some(Action::Email));
    assert_eq!(alarm.get_trigger().unwrap().as_date_time().unwrap(), &now);
    assert_eq!(alarm.get_description(), Some("test alarm with email"));
    assert_eq!(alarm.get_summary(), Some("important email"));
    todo!("add attendee handling");
    // assert_eq!(alarm.get_attendees(), Vec(todo!()));
}

pub mod properties {

    use super::*;
    #[cfg(test)]
    use jiff::civil::date;

    /// [rfc5545#section-3.8.6.1](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.6.1)
    #[derive(Debug, PartialEq, Eq)]
    pub(crate) enum Action {
        /// [rfc5545#section-3.8.6.1](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.6.1)
        Audio,
        /// [rfc5545#section-3.8.6.1](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.6.1)
        Email,
        /// [rfc5545#section-3.8.6.1](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.6.1)
        Display,
        // /// [rfc5545#section-3.8.6.1](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.6.1)
        // IanaToken(String),
        // /// [rfc5545#section-3.8.6.1](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.6.1)
        // XName{vendor: String, name: String},
        /// what ever else
        Other(String),
    }

    impl FromStr for Action {
        type Err = ();

        fn from_str(s: &str) -> Result<Self, Self::Err> {
            Ok(match s {
                "AUDIO" => Action::Audio,
                "EMAIL" => Action::Email,
                "DISPLAY" => Action::Display,
                other => Action::Other(other.into()),
            })
        }
    }

    impl fmt::Display for Action {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Action::Audio => write!(f, "AUDIO"),
                Action::Email => write!(f, "EMAIL"),
                Action::Display => write!(f, "DISPLAY"),
                Action::Other(other) => write!(f, "{other}"),
            }
        }
    }

    impl From<Action> for Property {
        fn from(action: Action) -> Self {
            Property {
                key: String::from("ACTION"),
                val: action.to_string(),
                params: Default::default(),
            }
        }
    }

    /// [rfc5545#section-3.8.6.2](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.6.2)
    #[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
    pub struct Repeat(
        u32, // technically a signed integer according to spec
    );

    impl From<u32> for Repeat {
        fn from(count: u32) -> Self {
            Repeat(count)
        }
    }

    impl Repeat {
        pub(super) fn is_zero(self) -> bool {
            self.0 == 0
        }
    }

    impl From<Repeat> for Property {
        fn from(r: Repeat) -> Self {
            Property::new("REPEAT", r.0.to_string())
        }
    }

    impl FromStr for Repeat {
        type Err = ();

        fn from_str(_: &str) -> Result<Self, Self::Err> {
            todo!()
        }
    }

    /// Alarm Trigger Relationship [RFC 5545, Section 3.2.14](https://datatracker.ietf.org/doc/html/rfc5545#section-3.2.14)
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub enum Related {
        /// the parameter value START will set the alarm to trigger off the start of the calendar component
        Start,
        /// the parameter value END will set the alarm to trigger off the end of the calendar component
        End,
    }

    impl From<Related> for Parameter {
        fn from(related: Related) -> Self {
            match related {
                Related::Start => Parameter::new("RELATED", "START"),
                Related::End => Parameter::new("RELATED", "END"),
            }
        }
    }

    impl FromStr for Related {
        type Err = ();

        fn from_str(s: &str) -> Result<Self, Self::Err> {
            match s {
                "START" => Ok(Related::Start),
                "END" => Ok(Related::End),
                _ => Err(()),
            }
        }
    }

    #[test]
    fn test_repeat_default() {
        assert_eq!(
            Property::from(Repeat::default()).try_into(),
            Ok(String::from("REPEAT:0\r\n"))
        )
    }

    /// When an alarm fires: relative to its parent, or at an absolute instant.
    ///
    /// Use the named constructors rather than signed spans or `(span, Related)` tuples.
    /// Pass a nonnegative magnitude to the relative constructors; their names supply the direction. Zero means exactly at the reference time.
    /// Negative spans reverse the direction and make little kittens cry.
    ///
    /// Relative constructors do not validate spans. RFC 5545 durations cannot contain years, months, or fractional seconds.
    ///
    /// Start-relative triggers require `DTSTART` on the parent. End-relative triggers require an event's `DTEND` (or `DTSTART` plus `DURATION`),
    /// or a todo's `DUE`. These parent requirements are not checked by the builder.
    ///
    /// ```
    /// # use icalendar::{Alarm, Trigger, ToSpan as _};
    /// let trigger = Trigger::before_end(5.minutes());
    /// let alarm = Alarm::display("Wrap up").trigger(trigger);
    /// ```
    ///
    /// Signed spans and tuples are no longer implicitly converted:
    ///
    /// ```compile_fail
    /// # use icalendar::{Alarm, ToSpan as _};
    /// Alarm::audio().trigger(-1.minute());
    /// ```
    ///
    /// ```compile_fail
    /// # use icalendar::{Alarm, Related, ToSpan as _};
    /// Alarm::audio().trigger((-1.minute(), Related::End));
    /// ```
    ///
    /// See [RFC 5545, Section 3.8.6.3](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.6.3).
    #[derive(Clone, Copy, Debug)]
    pub struct Trigger(TriggerKind);

    #[derive(Clone, Copy, Debug)]
    enum TriggerKind {
        Duration(Span, Option<Related>),
        DateTime(Timestamp),
    }

    impl PartialEq for Trigger {
        fn eq(&self, other: &Self) -> bool {
            match (&self.0, &other.0) {
                (TriggerKind::Duration(left, lrel), TriggerKind::Duration(right, rrel)) => {
                    left.fieldwise() == right.fieldwise() && lrel == rrel
                }
                (TriggerKind::DateTime(left), TriggerKind::DateTime(right)) => left == right,
                _ => false,
            }
        }
    }

    impl Eq for Trigger {}

    impl Trigger {
        /// Trigger at an absolute instant, serialized with `VALUE=DATE-TIME` in UTC.
        pub fn at(timestamp: Timestamp) -> Self {
            Self(TriggerKind::DateTime(timestamp))
        }

        /// Trigger `interval` after the parent's `DTSTART`.
        ///
        /// Pass a nonnegative span; zero triggers exactly at the start. Negative
        /// spans reverse the direction and make little kittens cry. No validation
        /// is performed; see [`Trigger`] for duration and parent requirements.
        pub fn after_start(interval: Span) -> Self {
            Self(TriggerKind::Duration(interval, Some(Related::Start)))
        }

        /// Trigger `interval` after the event's end or the todo's due time.
        ///
        /// Pass a nonnegative span; zero triggers exactly at the end. Negative
        /// spans reverse the direction and make little kittens cry. No validation
        /// is performed; see [`Trigger`] for duration and parent requirements.
        pub fn after_end(interval: Span) -> Self {
            Self(TriggerKind::Duration(interval, Some(Related::End)))
        }

        /// Trigger `interval` before the parent's `DTSTART`.
        ///
        /// Pass a nonnegative span; zero triggers exactly at the start. Negative
        /// spans reverse the direction and make little kittens cry. No validation
        /// is performed; see [`Trigger`] for duration and parent requirements.
        pub fn before_start(interval: Span) -> Self {
            Self(TriggerKind::Duration(-interval, Some(Related::Start)))
        }

        /// Trigger `interval` before the event's end or the todo's due time.
        ///
        /// Pass a nonnegative span; zero triggers exactly at the end. Negative
        /// spans reverse the direction and make little kittens cry. No validation
        /// is performed; see [`Trigger`] for duration and parent requirements.
        pub fn before_end(interval: Span) -> Self {
            Self(TriggerKind::Duration(-interval, Some(Related::End)))
        }

        /// The relative reference point, or `None` for absolute triggers and
        /// parsed relative triggers that omitted `RELATED` (which defaults to start).
        pub fn related(&self) -> Option<Related> {
            match &self.0 {
                TriggerKind::Duration(_, related) => *related,
                TriggerKind::DateTime(_) => None,
            }
        }

        /// The signed offset: negative before the reference point, positive after.
        /// Returns `None` for absolute triggers.
        pub fn as_duration(&self) -> Option<&Span> {
            match &self.0 {
                TriggerKind::Duration(duration, _) => Some(duration),
                TriggerKind::DateTime(_) => None,
            }
        }

        /// The absolute instant, or `None` for relative triggers.
        pub fn as_date_time(&self) -> Option<&Timestamp> {
            match &self.0 {
                TriggerKind::Duration(..) => None,
                TriggerKind::DateTime(dt) => Some(dt),
            }
        }
    }

    impl TryFrom<&Property> for Trigger {
        type Error = ();
        fn try_from(prop: &Property) -> Result<Self, Self::Error> {
            match (prop.key(), prop.params().get("VALUE").map(Parameter::value)) {
                ("TRIGGER", Some("DATE-TIME")) => {
                    // date-time needs to be qualified "VALUE=DATE-TIME"
                    parse_utc_date_time(prop.value()).map(Trigger::at).ok_or(())
                }
                ("TRIGGER", Some("DURATION") | None) => {
                    // duration is the assumed default or "VALUE=DURATION"
                    let param_related = prop.get_param_as("RELATED", |s| Related::from_str(s).ok());

                    // TODO: improve error handling here
                    // TODO: yes I found icalendar-duration, let's find a way to integrate this if possible
                    let parsed_duration = prop.get_value_as(parse_duration);

                    if let Some(duration) = parsed_duration {
                        Ok(Trigger(TriggerKind::Duration(duration, param_related)))
                    } else {
                        Err(())
                    }
                }
                _ => Err(()),
            }
        }
    }

    impl From<Trigger> for Property {
        fn from(trigger: Trigger) -> Self {
            match trigger.0 {
                TriggerKind::Duration(duration, Some(related)) => Property::new(
                    "TRIGGER",
                    format_duration(duration).unwrap_or_else(|_| duration.to_string()),
                )
                .append_parameter(related)
                .done(),

                TriggerKind::Duration(duration, None) => Property::new(
                    "TRIGGER",
                    format_duration(duration).unwrap_or_else(|_| duration.to_string()),
                ),

                TriggerKind::DateTime(dt) => Property::new("TRIGGER", format_utc_date_time(dt))
                    .add_parameter("VALUE", "DATE-TIME")
                    .done(),
            }
        }
    }

    #[test]
    fn unchecked_alarm_durations_do_not_panic() {
        let alarm = Alarm::audio().after_start(1.month()).repeat(0, 1.month());
        assert_eq!(alarm.property_value("TRIGGER"), Some("P1M"));
        assert_eq!(alarm.property_value("DURATION"), Some("P1M"));
        assert_eq!(alarm.property_value("REPEAT"), Some("0"));
    }

    #[test]
    fn reject_invalid_repeats_and_triggers() {
        assert!(
            Alarm::audio()
                .before_start(1.minute())
                .try_repeat(1, 0.seconds())
                .is_err()
        );
        assert!(
            Alarm::audio()
                .before_start(1.minute())
                .try_repeat(1, 1.month())
                .is_err()
        );
        assert!(
            Alarm::audio()
                .before_start(1.minute())
                .try_repeat(0, 1.minute())
                .is_err()
        );
        assert!(Trigger::try_from(&Property::new("TRIGGER", "P1W2D")).is_err());
        assert!(Trigger::try_from(&Property::new("TRIGGER", "1 hour")).is_err());
        assert!(
            Trigger::try_from(
                &Property::new("TRIGGER", "20260315T184500")
                    .add_parameter("VALUE", "DATE-TIME")
                    .done()
            )
            .is_err()
        );
    }

    #[test]
    fn test_trigger() {
        let prop: Property = Trigger::after_start(14.weeks()).into();
        let mut out = String::new();
        prop.fmt_write(&mut out).unwrap();
    }

    /// adding triggers to Alarm component serializes them and so we need to re-parse to read them
    /// I know this sucks, but let's do the refactoring of the internal representation elsewhere
    #[test]
    fn test_trigger_abs_from_str() {
        let now: Timestamp = date(2022, 11, 17)
            .at(21, 32, 45, 0)
            .to_zoned_datetime(jiff::tz::TimeZone::UTC)
            .unwrap()
            .timestamp();

        let property: Property = Trigger::at(now).into();
        assert_eq!(property.value(), "20221117T213245Z");
        assert_eq!(
            property.params().get("VALUE").map(Parameter::value),
            Some("DATE-TIME")
        );

        let alarm_with_abs_trigger = Alarm::default().append_property(Trigger::at(now)).done();

        alarm_with_abs_trigger.print().unwrap();

        pretty_assertions::assert_eq!(alarm_with_abs_trigger.get_trigger(), Some(Trigger::at(now)));
    }

    #[test]
    fn test_trigger_abs_from_str_naive() {
        let now: Timestamp = date(2022, 11, 17)
            .at(21, 32, 45, 0)
            .to_zoned_datetime(jiff::tz::TimeZone::UTC)
            .unwrap()
            .timestamp();

        let alarm_with_abs_trigger = Alarm::default().append_property(Trigger::at(now)).done();

        alarm_with_abs_trigger.print().unwrap();

        pretty_assertions::assert_eq!(alarm_with_abs_trigger.get_trigger(), Some(Trigger::at(now)));
    }

    #[test]
    fn test_trigger_dur_from_str() {
        let dur = 15.minutes();

        let alarm_with_rel_trigger = Alarm::default()
            .append_property(Property::new("TRIGGER", "PT15M"))
            .done();
        alarm_with_rel_trigger.print().unwrap();

        pretty_assertions::assert_eq!(
            alarm_with_rel_trigger.get_trigger(),
            Some(Trigger(TriggerKind::Duration(dur, None)))
        );
    }

    #[test]
    fn test_trigger_dur_from_str_start() {
        let dur = 15.minutes();
        let alarm_with_rel_start_trigger = Alarm::default()
            .append_property(Trigger::after_start(dur))
            .done();

        alarm_with_rel_start_trigger.print().unwrap();
        pretty_assertions::assert_eq!(
            alarm_with_rel_start_trigger.get_trigger(),
            Some(Trigger::after_start(dur))
        );
    }
}
