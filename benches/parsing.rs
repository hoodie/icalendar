use std::{fmt::Write, fs, path::PathBuf};

use criterion::{BenchmarkId, Criterion, Throughput, black_box, criterion_group, criterion_main};
use icalendar::{
    Calendar,
    parser::{read_calendar, unfold},
};

const FIXTURES: [(&str, &str); 5] = [
    ("empty", "empty.ics"),
    (
        "event-attendees-complex",
        "event_attendees_mixed_complexity.ics",
    ),
    ("recurrence", "icalendar-rb/recurrence.ics"),
    ("timezone", "icalendar-rb/timezone.ics"),
    ("custom-component", "icalendar-rb/custom_component.ics"),
];

struct Fixture {
    name: &'static str,
    source: String,
    unfolded: String,
    calendar: Calendar,
    serialized_len: usize,
}

fn fixtures() -> Vec<Fixture> {
    let fixture_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures");

    FIXTURES
        .iter()
        .map(|(name, path)| {
            let source = fs::read_to_string(fixture_dir.join(path))
                .unwrap_or_else(|error| panic!("failed to read fixture {path}: {error}"));
            let unfolded = unfold(&source);
            let calendar = source
                .parse::<Calendar>()
                .unwrap_or_else(|error| panic!("failed to parse fixture {path}: {error}"));
            let serialized_len = calendar.to_string().len();

            Fixture {
                name,
                source,
                unfolded,
                calendar,
                serialized_len,
            }
        })
        .collect()
}

fn bench_parsing(c: &mut Criterion) {
    let fixtures = fixtures();

    let mut unfold_group = c.benchmark_group("parse/unfold");
    for fixture in &fixtures {
        unfold_group.throughput(Throughput::Bytes(fixture.source.len() as u64));
        unfold_group.bench_with_input(
            BenchmarkId::from_parameter(fixture.name),
            fixture,
            |b, fixture| {
                b.iter(|| black_box(unfold(black_box(fixture.source.as_str()))));
            },
        );
    }
    unfold_group.finish();

    let mut parser_group = c.benchmark_group("parse/read-calendar");
    for fixture in &fixtures {
        parser_group.throughput(Throughput::Bytes(fixture.unfolded.len() as u64));
        parser_group.bench_with_input(
            BenchmarkId::from_parameter(fixture.name),
            fixture,
            |b, fixture| {
                b.iter(|| black_box(read_calendar(black_box(fixture.unfolded.as_str())).unwrap()));
            },
        );
    }
    parser_group.finish();

    let mut calendar_group = c.benchmark_group("parse/calendar-from-str");
    for fixture in &fixtures {
        calendar_group.throughput(Throughput::Bytes(fixture.source.len() as u64));
        calendar_group.bench_with_input(
            BenchmarkId::from_parameter(fixture.name),
            fixture,
            |b, fixture| {
                b.iter(|| {
                    black_box(
                        black_box(fixture.source.as_str())
                            .parse::<Calendar>()
                            .unwrap(),
                    )
                });
            },
        );
    }
    calendar_group.finish();
}

fn bench_serialization(c: &mut Criterion) {
    let fixtures = fixtures();

    let mut string_group = c.benchmark_group("serialize/to-string");
    for fixture in &fixtures {
        string_group.throughput(Throughput::Bytes(fixture.serialized_len as u64));
        string_group.bench_with_input(
            BenchmarkId::from_parameter(fixture.name),
            fixture,
            |b, fixture| {
                b.iter(|| black_box(fixture.calendar.to_string()));
            },
        );
    }
    string_group.finish();

    let mut display_group = c.benchmark_group("serialize/display-reused-buffer");
    for fixture in &fixtures {
        display_group.throughput(Throughput::Bytes(fixture.serialized_len as u64));
        display_group.bench_with_input(
            BenchmarkId::from_parameter(fixture.name),
            fixture,
            |b, fixture| {
                let mut buffer = String::with_capacity(fixture.serialized_len);
                b.iter(|| {
                    buffer.clear();
                    write!(&mut buffer, "{}", black_box(&fixture.calendar)).unwrap();
                    black_box(&buffer);
                });
            },
        );
    }
    display_group.finish();
}

criterion_group!(benches, bench_parsing, bench_serialization);
criterion_main!(benches);
