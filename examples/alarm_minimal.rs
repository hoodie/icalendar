use icalendar::*;

fn main() {
    // alarm will occur one minute from now
    let event_with_absolute_audio_alarm = Event::new()
        .alarm(
            Alarm::audio()
                .at(Timestamp::now() + 1.minute())
                .repeat(4, 1.minute()),
        )
        .done();

    // alarm will occur one minute before the start
    let event_with_relative_display_alarm = Event::new()
        .alarm(
            Alarm::display("ALARM! ALARM!")
                .before_start(1.minute())
                .repeat(4, 1.minute()),
        )
        .done();
    // alarm will occur one minute before the end
    let event_with_relative_display_alarm_end = Event::new()
        .alarm(
            Alarm::display("ALARM! ALARM!")
                .before_end(1.minute())
                .repeat(4, 1.minute()),
        )
        .done();
    event_with_absolute_audio_alarm.print().unwrap();
    event_with_relative_display_alarm.print().unwrap();
    event_with_relative_display_alarm_end.print().unwrap();
}
