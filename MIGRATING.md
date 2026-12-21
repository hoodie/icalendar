# Migrating from 0.17 to 0.18

0.18 replaces `chrono` (and `time`) with [`jiff`](https://docs.rs/jiff), reworks
several builders, and removes the `recurrence` feature. This guide lists what
changed and how to adapt.

If you cannot migrate yet, stay on `icalendar = "0.17"`.

## Contents

- [Cargo features](#cargo-features)
- [Date and time types](#date-and-time-types)
- [Timezones](#timezones)
- [Durations](#durations)
- [`EventLike` is gone](#eventlike-is-gone)
- [All-day events and `lasts`](#all-day-events-and-lasts)
- [Alarms](#alarms)
- [Recurrence](#recurrence)
- [Quick reference](#quick-reference)

## Cargo features

| 0.17 | 0.18 |
| --- | --- |
| `chrono-tz` feature | Removed. Jiff handles timezones itself. |
| `time` feature | Removed. Convert to Jiff at your application boundary. |
| `recurrence` feature | Removed. See [Recurrence](#recurrence). |

```toml
# before
icalendar = { version = "0.17", features = ["chrono-tz", "recurrence"] }
# after
icalendar = "0.18"
```

`jiff` is re-exported as `icalendar::jiff`, together with `Span`, `Timestamp`,
`ToSpan`, `ZonedDateTime`, `Date`, `DateTime`, `Time` and `date`. Because it is
public API, icalendar 0.18 is tied to jiff 1.x. Depend on `jiff = "1"` directly
if you want to name its types yourself. The two will unify.

## Date and time types

All chrono (and time) inputs are replaced by Jiff types.

| 0.17 | 0.18 |
| --- | --- |
| `chrono::NaiveDate` | `jiff::civil::Date` |
| `chrono::NaiveDateTime` (floating) | `jiff::civil::DateTime` |
| `chrono::DateTime<Utc>` | `jiff::Timestamp` |
| `chrono::DateTime<Tz>` with a named zone | `jiff::ZonedDateTime` (keeps its `TZID`) |
| `DatePerhapsTime::date_naive()` | `DatePerhapsTime::date()` |

`DatePerhapsTime` and `CalendarDateTime` are still public enums, but their
payloads are now Jiff types:

```rust
// DatePerhapsTime::Date(civil::Date)
// DatePerhapsTime::DateTime(CalendarDateTime)
// CalendarDateTime::{Floating(civil::DateTime), Utc(Timestamp), WithTimezone { .. }}
```

Builders still take `impl Into<DatePerhapsTime>`, so you can pass any of these
directly:

```rust
use icalendar::*;

let mut event = Event::new();
event
    .starts(date(2026, 12, 24).at(18, 0, 0, 0))   // floating civil::DateTime
    .ends(Timestamp::now());                       // UTC
```

### Notes for converting existing chrono values

Convert at the edge of your code. Go through Unix timestamps or components, for
example:

```rust
// chrono::DateTime<Utc> -> jiff::Timestamp
let timestamp = jiff::Timestamp::from_second(chrono_utc.timestamp())?;

// chrono::NaiveDate -> jiff::civil::Date
let date = jiff::civil::date(
    naive.year() as i16,
    naive.month() as i8,
    naive.day() as i8,
);
```

The `jiff-chrono` family of conversion crates may also help. icalendar does not
depend on them.

### Behavior to be aware of

- `ZonedDateTime` values whose zone has **no IANA name** (fixed offsets, POSIX
  zones) are written as UTC, since a `TZID` cannot be produced.
- A `ZonedDateTime` is written with its `TZID`. Gaps and folds are resolved with
  Jiff's `Disambiguation::Compatible` when reading values back, via
  `CalendarDateTime::try_into_utc()`. This can differ from what chrono's
  `LocalResult` handling gave you for ambiguous local times.
- `try_into_utc()` returns `None` for floating times and for zones Jiff does
  not know. This includes Windows-style TZIDs such as
  `W. Europe Standard Time`. The raw `TZID` remains available on the value.

## Timezones

`ymd_hm_tzid` and the chrono-tz conversions are gone. Build a Jiff
`ZonedDateTime` instead:

```rust
// before
let start = CalendarDateTime::from_ymd_hm_tzid(2026, 12, 24, 18, 0, chrono_tz::Europe::Berlin);

// after
let start = date(2026, 12, 24)
    .at(18, 0, 0, 0)
    .in_tz("Europe/Berlin")?;   // ZonedDateTime, serialized with TZID=Europe/Berlin
event.starts(start);
```

`Calendar::timezone()` (the `X-WR-TIMEZONE` property) accepts a `&str`, a
`String`, or a `&TimeZone`. A `TimeZone` must have an IANA name, otherwise the
call returns an `Err`:

```rust
use icalendar::{Calendar, jiff::tz::TimeZone};

let mut calendar = Calendar::new();
calendar.timezone("Europe/Berlin")?;
calendar.timezone(&TimeZone::get("Europe/Berlin")?)?;
```

Strings are stored as-is, so custom TZIDs still work here. `get_timezone()`
returns the raw string. Elsewhere, strings are no longer accepted directly as
timezones. Go through `ZonedDateTime`.

## Durations

`chrono::Duration` is replaced by `jiff::Span` everywhere (TTLs, alarm
triggers, event and todo lengths):

```rust
use icalendar::*;

calendar.ttl(1.hour())?;           // ToSpan
calendar.ttl(SignedDuration::from_hours(1))?; // fallible conversion into Span
```

`Calendar::ttl()` returns an error for spans that cannot be expressed as a
valid duration (calendar units like months, sub-second units, negative or zero
values). Use hours, minutes, seconds, days or weeks.

New helpers: `CalendarEvent::length()` and `CalendarTodo::length()` return the
event or todo length as a `Span`.

## `EventLike` is gone

The `EventLike` trait is removed. The shared builder methods (`starts`,
`summary`, `description`, `location`, `uid`, `status` and so on) are now
inherent methods on both `Event` and `Todo`. Nothing changes at call sites,
but:

- Remove `use icalendar::EventLike;`.
- Replace generic bounds such as `fn f<E: EventLike>(e: &mut E)` with two
  functions, a macro, or a small trait in your own crate.
- `ends()`, `remove_ends()` and `all_day()` exist only on `Event`. Todos use
  `due()`.

## All-day events and `lasts`

`Event::all_day(date)` now writes an **exclusive next-day `DTEND`**, as RFC 5545
specifies for `VALUE=DATE`. Previously it wrote a same-day, zero-length
`DTEND`. Calendars you generate will change on the wire. Compare your output
if you diff or snapshot it.

`lasts(span)` writes `DURATION` and removes any existing `DTEND` (or `DUE` for
todos), since the two are mutually exclusive.

```rust
event.all_day(date(2026, 12, 24));        // DTSTART;VALUE=DATE:20261224
                                          // DTEND;VALUE=DATE:20261225
event.starts(date(2026, 12, 24).at(9, 0, 0, 0)).lasts(90.minutes());
```

## Alarms

Constructors no longer take a trigger. They return an `AlarmBuilder`, and you
pick the timing with one more call, which produces the final `Alarm`.

```rust
// before
let alarm = Alarm::display("Wake up", chrono::Duration::minutes(-15));
let alarm = Alarm::audio(some_trigger);

// after
let alarm = Alarm::display("Wake up").before_start(15.minutes());
let alarm = Alarm::audio().at(Timestamp::now());
```

| Builder method | Meaning |
| --- | --- |
| `before_start(span)` / `after_start(span)` | Relative to `DTSTART` |
| `before_end(span)` / `after_end(span)` | Relative to `DTEND` / `DUE` |
| `at(timestamp)` | Absolute UTC instant |
| `trigger(Trigger)` | Use a prebuilt `Trigger` |

Things to know:

- Pass **nonnegative** spans. The direction is in the method name. A negative
  span reverses the direction, and no validation happens. Zero fires at the
  reference time.
- Relative constructors are infallible and write `RELATED` explicitly. Triggers
  that come from the parser preserve an omitted `RELATED`.
- An unfinished `AlarmBuilder` cannot be attached or serialized. The compiler
  enforces this.
- `Trigger` is now opaque. The public `Trigger::Duration` and
  `Trigger::DateTime` variants are gone, as are the implicit conversions from
  spans, tuples and timestamps. Use `Trigger::before_start`, `after_start`,
  `before_end`, `after_end` and `Trigger::at`. Inspectors and property
  parsing are still available.

## Recurrence

The `recurrence` feature is removed, along with the typed `rrule` integration:
`recurrence()`, `get_recurrence()`, `RecurrenceError`, `UnvalidatedRRule`, the
re-exported `rrule` types, and expansion of recurring events.

`RRULE`, `RDATE`, `EXDATE` and `RECURRENCE-ID` remain available as properties:

```rust
event.add_property("RRULE", "FREQ=WEEKLY;BYDAY=MO,WE");
event.rdate(...);
event.exdate(...);
event.recurrence_id(...);
```

To expand occurrences, read the raw `RRULE` string and hand it to an external
engine such as the [`rrule`](https://docs.rs/rrule) crate. If you rely on
integrated expansion and cannot do this, stay on the 0.17.x series for now.

Keeping `features = ["recurrence"]` in your `Cargo.toml` on 0.18 fails with an
error about an unknown feature, so remove it when you upgrade.

## Quick reference

| 0.17 | 0.18 |
| --- | --- |
| `NaiveDate`, `NaiveDateTime`, `DateTime<Utc>` | `civil::Date`, `civil::DateTime`, `Timestamp` |
| Named `DateTime<Tz>` | `ZonedDateTime` (`.in_tz("Zone/Name")?`) |
| `DatePerhapsTime::date_naive()` | `DatePerhapsTime::date()` |
| `chrono::Duration` | `jiff::Span` |
| `ymd_hm_tzid`, chrono-tz conversions | `ZonedDateTime` with `.in_tz(...)` |
| `time` / `chrono-tz` / `recurrence` features | Removed |
| `EventLike` trait | Inherent methods on `Event` and `Todo` |
| `Event::all_day(date)` same-day `DTEND` | Exclusive next-day `DTEND` |
| `Alarm::audio(trigger)` | `Alarm::audio().<timing>(...)` |
| `Alarm::display(text, trigger)` | `Alarm::display(text).<timing>(...)` |
| `Trigger::Duration` / `Trigger::DateTime` | `Trigger::before_start` etc., `Trigger::at` |
| `recurrence()` / `get_recurrence()` | Raw `RRULE` property plus an external engine |
