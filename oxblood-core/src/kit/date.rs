//! Choosing a day: `ui.calendar("Due", mut app.due)` with the month in view, or the same behind a button with
//! `ui.date_field`.

use crate::*;

/// A day of the calendar everybody uses, also for the time before it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Day {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

/// `day(2026, 12, 23)`
pub fn day(year: i64, month: i64, day: i64) -> Day {
    todo!()
}

impl Day {
    /// Days since 1970-01-01. Months and days that are too many go on into the next year or month.
    pub fn number(self) -> i64 {
        todo!()
    }
}

pub fn day_of(number: i64) -> Day {
    todo!()
}

impl Day {
    /// 0 for Monday to 6 for Sunday.
    pub fn weekday(self) -> i64 {
        todo!()
    }

    /// The same day some months later, or the last one when that month is shorter.
    pub fn plus_months(self, months: i64) -> Day {
        todo!()
    }
}

pub fn month_days(year: i64, month: i64) -> i64 {
    todo!()
}

impl Day {
    /// `2026-12-23`
    pub fn text(self) -> String {
        todo!()
    }
}

options! {
    /// How a calendar works, after its label and day.
    #[derive(Clone, Debug)]
    pub struct Calendar {
        /// Gets a ring
        pub today: Option<Day> = None,
        /// Days before and after these can't be chosen
        pub from: Option<Day> = None,
        pub to: Option<Day> = None,
        /// Weeks start with it, 0 for Monday to 6 for Sunday
        pub week_from: i64 = 0,
        pub words: DateWords = DateWords::DEFAULT,
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    /// For other languages.
    #[derive(Clone, Debug)]
    pub struct DateWords {
        pub months: [Str; 12] = [Str::from_static("January"), Str::from_static("February"), Str::from_static("March"), Str::from_static("April"), Str::from_static("May"), Str::from_static("June"), Str::from_static("July"), Str::from_static("August"), Str::from_static("September"), Str::from_static("October"), Str::from_static("November"), Str::from_static("December"),],
        /// From Monday
        pub days: [Str; 7] = [Str::from_static("Mo"), Str::from_static("Tu"), Str::from_static("We"), Str::from_static("Th"), Str::from_static("Fr"), Str::from_static("Sa"), Str::from_static("Su")],
        pub before: Str = Str::from_static("Previous month"),
        pub after: Str = Str::from_static("Next month"),
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct CalendarPlace {
        pub(crate) known: bool = false,
        /// The day the month was last brought into view for
        pub(crate) shown: i64 = 0,
        /// The day the keyboard is on, whose month is seen
        pub(crate) cursor: i64 = 0,
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct DateOpen {
        pub(crate) open: bool = false,
    }
}

impl Ui {
    /// A month with its days. True when the user chose another one. Arrow keys go through the days, Page Up and Down
    /// through the months, Home and End to the ends of the week, and Enter chooses.
    pub fn calendar(&mut self, label: &str, chosen: &mut Day, how: Calendar) -> bool {
        todo!()
    }

    /// A button with the day on it that opens a [`Ui::calendar`], which closes once a day is chosen.
    pub fn date_field(&mut self, label: &str, chosen: &mut Day, how: Calendar) -> bool {
        todo!()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct OneDay {
    pub(crate) d: Day,
    pub(crate) cell: f32,
    pub(crate) on: bool,
    pub(crate) inside: bool,
    pub(crate) off: bool,
    pub(crate) cursor: bool,
    pub(crate) today: bool,
}
