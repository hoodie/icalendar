use super::*;

/// VTODO  [(RFC 5545, Section 3.6.2 )](https://tools.ietf.org/html/rfc5545#section-3.6.2)
#[derive(Debug, Default, PartialEq, Eq, Clone)]
pub struct Todo {
    pub(super) inner: InnerComponent,
}

impl Todo {
    /// Creates a new Todo.
    pub fn new() -> Self {
        Default::default()
    }

    /// Creates a new Todo with a UID.
    pub fn with_uid(uid: &str) -> Self {
        Self::new().uid(uid).done()
    }

    /// End of builder pattern.
    /// moves all fields out of `self` and into the returned value
    pub fn done(&mut self) -> Self {
        Todo {
            inner: self.inner.done(),
        }
    }

    /// Set the [`PERCENT-COMPLETE`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.1.8) property
    ///
    /// Ranges between 0 - 100
    pub fn percent_complete(&mut self, percent: u8) -> &mut Self {
        self.add_property("PERCENT-COMPLETE", percent.to_string())
    }

    /// Removes the [`PERCENT-COMPLETE`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.1.8) property.
    pub fn remove_percent_complete(&mut self) -> &mut Self {
        self.remove_property("PERCENT-COMPLETE")
    }

    /// Gets the [`PERCENT-COMPLETE`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.1.8) property.
    ///
    /// Ranges between 0 - 100.
    pub fn get_percent_complete(&self) -> Option<u8> {
        self.property_value("PERCENT-COMPLETE")?.parse().ok()
    }

    /// Set the [`DUE`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.2.3) property
    ///
    /// See [`CalendarDateTime`](`crate::CalendarDateTime`) for the supported date-time forms.
    /// Use [`lasts`](Self::lasts) for a stored `DURATION` instead, or
    /// [`CalendarTodo::length`](crate::CalendarTodo::length) to measure
    /// the resolved start and due date.
    ///
    /// # Side effects
    /// Setting `DUE` will remove `DURATION`.
    pub fn due<T: Into<DatePerhapsTime>>(&mut self, dt: T) -> &mut Self {
        let calendar_dt: DatePerhapsTime = dt.into();
        self.remove_property("DURATION")
            .append_property(calendar_dt.to_property("DUE"))
    }

    /// Removes the [`DUE`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.2.3) property
    pub fn remove_due(&mut self) -> &mut Self {
        self.remove_property("DUE")
    }

    /// Gets the [`DUE`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.2.3) property
    pub fn get_due(&self) -> Option<DatePerhapsTime> {
        DatePerhapsTime::from_property(self.properties().get("DUE")?)
    }

    /// Set the [`COMPLETED`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.2.1) property
    ///
    /// Per [RFC 5545, Section 3.8.2.1](https://tools.ietf.org/html/rfc5545#section-3.8.2.1), this
    /// must be a date-time in UTC format.
    pub fn completed(&mut self, dt: Timestamp) -> &mut Self {
        self.add_property("COMPLETED", format_utc_date_time(dt))
    }

    /// Removes the [`COMPLETED`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.2.1) property
    pub fn remove_completed(&mut self) -> &mut Self {
        self.remove_property("COMPLETED")
    }

    /// Gets the [`COMPLETED`](https://datatracker.ietf.org/doc/html/rfc5545#section-3.8.2.1) property
    ///
    /// Per [RFC 5545, Section 3.8.2.1](https://tools.ietf.org/html/rfc5545#section-3.8.2.1), this
    /// must be a date-time in UTC format.
    pub fn get_completed(&self) -> Option<Timestamp> {
        let completed = self.property_value("COMPLETED")?;
        parse_utc_date_time(completed)
    }

    /// Defines the overall status or confirmation
    pub fn status(&mut self, status: TodoStatus) -> &mut Self {
        self.append_property(status)
    }

    /// Removes the overall status
    pub fn remove_status(&mut self) -> &mut Self {
        self.remove_property("STATUS")
    }

    /// Gets the overall status.
    pub fn get_status(&self) -> Option<TodoStatus> {
        self.property_value("STATUS")?.parse().ok()
    }

    //pub fn repeats<R:Repeater+?Sized>(&mut self, repeat: R) -> &mut Self {
    //    unimplemented!()
    //}

    /// Mark a todo as uncompleted by removing completion-related properties.
    ///
    /// This removes the following properties:
    /// - COMPLETED: The timestamp when the task was completed
    /// - PERCENT-COMPLETE: The percentage of the task that has been completed
    /// - STATUS: The task status, if it was set to "COMPLETED"
    ///
    /// # Example
    /// ```
    /// use icalendar::{Todo, Component, TodoStatus};
    /// use jiff::Timestamp;
    ///
    /// let mut todo = Todo::new()
    ///     .completed(Timestamp::now())
    ///     .percent_complete(100)
    ///     .status(TodoStatus::Completed)
    ///     .done();
    ///
    /// // Later, when marking the task as uncompleted:
    /// todo.mark_uncompleted();
    /// ```
    pub fn mark_uncompleted(&mut self) -> &mut Self {
        self.remove_property("COMPLETED")
            .remove_property("PERCENT-COMPLETE");

        // Only remove STATUS if it's set to COMPLETED
        if let Some(TodoStatus::Completed) = self.get_status() {
            self.remove_property("STATUS");
        }

        self
    }
}

#[cfg(test)]
mod tests {
    use jiff::{civil::date, tz::TimeZone};

    use super::*;

    #[test]
    fn get_properties_unset() {
        let todo = Todo::new();
        assert_eq!(todo.get_percent_complete(), None);
        assert_eq!(todo.get_status(), None);
        assert_eq!(todo.get_completed(), None);
        assert_eq!(todo.get_due(), None);
    }

    #[test]
    fn get_properties_set() {
        let completed = date(2001, 3, 13)
            .at(14, 15, 16, 0)
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap()
            .timestamp();
        let todo = Todo::new()
            .percent_complete(42)
            .status(TodoStatus::NeedsAction)
            .completed(completed)
            .done();
        assert_eq!(todo.get_percent_complete(), Some(42));
        assert_eq!(todo.get_status(), Some(TodoStatus::NeedsAction));
        assert_eq!(todo.get_completed(), Some(completed))
    }

    #[test]
    fn get_properties_remove() {
        let completed = date(2001, 3, 13)
            .at(14, 15, 16, 0)
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap()
            .timestamp();
        let mut todo = Todo::new()
            .percent_complete(42)
            .status(TodoStatus::NeedsAction)
            .completed(completed)
            .done();
        assert_eq!(todo.get_percent_complete(), Some(42));
        assert_eq!(todo.get_status(), Some(TodoStatus::NeedsAction));
        assert_eq!(todo.get_completed(), Some(completed));

        todo.remove_percent_complete()
            .remove_status()
            .remove_completed();
        assert_eq!(todo.get_percent_complete(), None);
        assert_eq!(todo.get_status(), None);
        assert_eq!(todo.get_completed(), None);
    }

    #[test]
    fn get_date_times_naive() {
        let naive_date_time = date(2001, 3, 13).at(14, 15, 16, 0);
        let todo = Todo::new().due(naive_date_time).done();
        assert_eq!(todo.get_due(), Some(naive_date_time.into()));
    }

    #[test]
    fn get_date_times_utc() {
        let utc_date_time = date(2001, 3, 13)
            .at(14, 15, 16, 0)
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap()
            .timestamp();
        let todo = Todo::new()
            .due(utc_date_time)
            .completed(utc_date_time)
            .done();
        assert_eq!(todo.get_due(), Some(utc_date_time.into()));
        assert_eq!(todo.get_completed(), Some(utc_date_time));
    }

    #[test]
    fn get_dates_naive() {
        let naive_date = date(2001, 3, 13);
        let todo = Todo::new().due(naive_date).done();
        assert_eq!(todo.get_due(), Some(naive_date.into()));
    }

    #[test]
    fn test_mark_uncompleted() {
        let completed = date(2001, 3, 13)
            .at(14, 15, 16, 0)
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap()
            .timestamp();

        // Create a completed todo
        let mut todo = Todo::new()
            .percent_complete(100)
            .status(TodoStatus::Completed)
            .completed(completed)
            .done();

        // Verify completed state
        assert_eq!(todo.get_percent_complete(), Some(100));
        assert_eq!(todo.get_status(), Some(TodoStatus::Completed));
        assert_eq!(todo.get_completed(), Some(completed));

        // Mark as uncompleted
        todo.mark_uncompleted();

        // Verify uncompleted state
        assert_eq!(todo.get_percent_complete(), None);
        assert_eq!(todo.get_status(), None);
        assert_eq!(todo.get_completed(), None);
    }
}
