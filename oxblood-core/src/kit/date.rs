//! Choosing a day: `ui.calendar("Due", &mut app.due, Calendar::DEFAULT)` with the month in view, or the same behind a
//! button with `ui.date_field`.

use crate::*;

/// A day of the calendar everybody uses, also for the time before it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

/// `day(2026, 12, 23)`
pub fn day(year: i64, month: i64, day: i64) -> Day {
    Day { year, month, day }
}

impl Day {
    /// Days since 1970-01-01. Months and days that are too many go on into the next year or month.
    pub fn number(self) -> i64 {
        // Years from March, so the day that's only sometimes there comes last, in eras of 400 years, which all have 146097 days
        let months = self.year * 12 + self.month - 3;
        let year = months.div_euclid(12);
        let era = year.div_euclid(400);
        let of_era = year - era * 400;
        let of_year = ((months - year * 12) * 153 + 2) / 5 + self.day - 1;
        era * 146097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719468
    }

    /// 0 for Monday to 6 for Sunday.
    pub fn weekday(self) -> i64 {
        (self.number() + 3).rem_euclid(7)
    }

    /// The same day some months later, or the last one when that month is shorter.
    pub fn plus_months(self, months: i64) -> Day {
        let all = self.year * 12 + self.month - 1 + months;
        let year = all.div_euclid(12);
        let month = all.rem_euclid(12) + 1;
        Day { year, month, day: self.day.min(month_days(year, month)) }
    }

    /// `2026-12-23`
    pub fn text(self) -> String {
        format!("{}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// The day with this [`Day::number`].
pub fn day_of(number: i64) -> Day {
    let z = number + 719468;
    let era = z.div_euclid(146097);
    let of_era = z - era * 146097;
    let years = (of_era - of_era / 1460 + of_era / 36524 - of_era / 146096) / 365;
    let of_year = of_era - (365 * years + years / 4 - years / 100);
    let m = (5 * of_year + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    Day { year: years + era * 400 + i64::from(month <= 2), month, day: of_year - (153 * m + 2) / 5 + 1 }
}

pub fn month_days(year: i64, month: i64) -> i64 {
    day(year, month + 1, 1).number() - day(year, month, 1).number()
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
    struct CalendarPlace {
        known: bool = false,
        /// The day the month was last brought into view for
        shown: i64 = 0,
        /// The day the keyboard is on, whose month is seen
        cursor: i64 = 0,
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    struct DateOpen {
        open: bool = false,
    }
}

impl Ui {
    /// A month with its days. True when the user chose another one. Arrow keys go through the days, Page Up and Down
    /// through the months, Home and End to the ends of the week, and Enter chooses.
    pub fn calendar(&mut self, label: &str, chosen: &mut Day, how: Calendar) -> bool {
        let was = chosen.number();
        self.pick_day(label, chosen, how);
        chosen.number() != was
    }

    /// True when a day was chosen, also the one that was already.
    fn pick_day(&mut self, label: &str, chosen: &mut Day, mut how: Calendar) -> bool {
        let t = self.theme;
        let mut style = std::mem::take(&mut how.style);
        if style.key.is_empty() {
            style.key = label.into();
        }
        let cell = (t.height(self.text_size(style.size)) * 1.05).round();
        let base = Style {
            label: label.into(),
            role: Role::Group,
            w: Len::Px(cell * 7.0),
            gap: t.gap * 0.5,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        self.start(s);
        let mut c = *self.state(CalendarPlace::DEFAULT);
        if !c.known || c.shown != chosen.number() {
            c = CalendarPlace { known: true, shown: chosen.number(), cursor: chosen.number() };
        }
        self.calendar_head(&how, &mut c, cell);

        self.start(Style {
            key: Str::from_static("days"),
            role: Role::Table,
            flow: Flow::Grid,
            cols: 7,
            ..Style::DEFAULT
        });
        let scope = self.scope;
        day_keys(self, scope, &mut c, &how);
        c.cursor = within_days(c.cursor, &how);
        let month = day_of(c.cursor);
        let first = day(month.year, month.month, 1);
        let start = first.number() - (first.weekday() - how.week_from + 7) % 7;
        let mut hit = None;
        // Always six weeks, so it doesn't change its height
        for n in start..start + 42 {
            self.scope = day_scope(scope, month, n);
            let d = day_of(n);
            let one = OneDay {
                d,
                cell,
                on: n == c.shown,
                inside: d.month == month.month,
                off: within_days(n, &how) != n,
                cursor: n == c.cursor,
                today: how.today == Some(d),
            };
            if one_day(self, one) {
                hit = Some(n);
            }
        }
        self.scope = scope;
        // One of the month before or after is another node once that month is shown
        if let Some(n) = hit
            && day_of(n).month != month.month
        {
            self.set_focus(day_id(self, scope, n));
        }
        self.shut();
        if let Some(n) = hit {
            c.shown = n;
            c.cursor = n;
            *chosen = day_of(n);
            self.declare_again();
        }
        *self.state(CalendarPlace::DEFAULT) = c;
        self.shut();
        hit.is_some()
    }

    /// The name of the month with a button at each side, and those of the weekdays.
    fn calendar_head(&mut self, how: &Calendar, c: &mut CalendarPlace, cell: f32) {
        let t = self.theme;
        let seen = day_of(c.cursor);
        self.start(Style { flow: Flow::Row, align: Align::Center, ..Style::DEFAULT });
        let title = Style { w: Len::Fill, weight: Weight::Semibold, pad_l: t.gap, lines: 1, ..Style::DEFAULT };
        self.text(&format!("{} {}", month_name(&how.words, seen), seen.year), title);
        if month_button(self, &how.words.before, 0.25, cell) {
            c.cursor = seen.plus_months(-1).number();
        }
        if month_button(self, &how.words.after, -0.25, cell) {
            c.cursor = seen.plus_months(1).number();
        }
        self.shut();
        self.start(Style { flow: Flow::Row, ..Style::DEFAULT });
        for i in 0..7 {
            let name = &how.words.days[((how.week_from + i) % 7) as usize];
            let style = Style {
                w: Len::Px(cell),
                text_align: Align::Center,
                fg: t.muted,
                size: t.size * 0.85,
                ..Style::DEFAULT
            };
            self.text(name, style);
        }
        self.shut();
    }

    /// A button with the day on it that opens a [`Ui::calendar`], which closes once a day is chosen.
    pub fn date_field(&mut self, label: &str, chosen: &mut Day, mut how: Calendar) -> bool {
        let mut style = std::mem::take(&mut how.style);
        let key = if style.key.is_empty() { label } else { &*style.key };
        self.start(Style { key: format!("date {key}").into(), flow: Flow::Row, align: Align::Start, ..Style::DEFAULT });
        let was = self.state(DateOpen::DEFAULT).open;
        let mut open = was;
        if style.label.is_empty() {
            style.label = label.into();
        }
        // The 32nd or a month 0 is some other day, as in the calendar
        let real = day_of(chosen.number());
        self.start_button("", false, false, style);
        self.describe(Meaning {
            value: real.text().into(),
            expanded: if open { Expanded::Open } else { Expanded::Closed },
            ..Meaning::DEFAULT
        });
        let text = format!("{} {} {}", real.day, month_name(&how.words, real), real.year);
        self.text(&text, Style { lines: 1, ..Style::DEFAULT });
        self.chevron(0.0, self.theme.muted, CHEVRON);
        if self.end_button() {
            open = !open;
        }
        let mut changed = false;
        let place = Popover { anchor: self.last_id(), ..Popover::DEFAULT };
        let closed = self.popover(open, place, |ui| {
            let before = chosen.number();
            if ui.pick_day(label, chosen, how) {
                changed = chosen.number() != before;
                ui.close();
            }
        });
        if closed.is_some() {
            open = false;
        }
        if open != was {
            self.state(DateOpen::DEFAULT).open = open;
        }
        self.shut();
        changed
    }
}

/// How large the arrows on the buttons are
const CHEVRON: f32 = 6.0;

fn month_name(words: &DateWords, d: Day) -> &str {
    &words.months[(d.month - 1) as usize]
}

fn within_days(n: i64, how: &Calendar) -> i64 {
    let n = how.to.map_or(n, |d| n.min(d.number()));
    how.from.map_or(n, |d| n.max(d.number()))
}

fn month_button(ui: &mut Ui, label: &Str, turn: f32, side: f32) -> bool {
    let style = Style {
        label: label.clone(),
        tone: Tone::Quiet,
        w: Len::Px(side),
        pad: 0.01,
        justify: Justify::Center,
        ..Style::DEFAULT
    };
    ui.button_with(style, |ui| ui.chevron(turn, ui.theme.muted, CHEVRON))
}

/// The id of a day in the open grid.
fn day_id(ui: &Ui, scope: u64, n: i64) -> u64 {
    id_of(ui.id() ^ day_scope(scope, day_of(n), n), b"day")
}

/// Each month has its own days, also the ones it shares with the next, so they don't fly to other places when it changes.
fn day_scope(scope: u64, month: Day, n: i64) -> u64 {
    id_nth(id_nth(scope, 0x18, row_bits(month.year * 12 + month.month)), 0x18, row_bits(n))
}

fn day_keys(ui: &mut Ui, scope: u64, c: &mut CalendarPlace, how: &Calendar) {
    let got = ui.take_key_of(day_id(ui, scope, c.cursor), |key, mods| {
        !mods.ctrl
            && !mods.alt
            && !mods.super_key
            && matches!(
                key,
                Key::Left | Key::Right | Key::Up | Key::Down | Key::PageUp | Key::PageDown | Key::Home | Key::End
            )
    });
    let Some((key, mods)) = got else { return };
    let d = day_of(c.cursor);
    let in_week = (d.weekday() - how.week_from + 7) % 7;
    let months = if mods.shift { 12 } else { 1 };
    let to = match key {
        Key::Left => c.cursor - 1,
        Key::Right => c.cursor + 1,
        Key::Up => c.cursor - 7,
        Key::Down => c.cursor + 7,
        Key::PageUp => d.plus_months(-months).number(),
        Key::PageDown => d.plus_months(months).number(),
        Key::Home => c.cursor - in_week,
        _ => c.cursor + 6 - in_week,
    };
    c.cursor = within_days(to, how);
    ui.set_focus(day_id(ui, scope, c.cursor));
}

#[derive(Clone, Copy, Debug)]
struct OneDay {
    d: Day,
    cell: f32,
    on: bool,
    inside: bool,
    off: bool,
    cursor: bool,
    today: bool,
}

fn one_day(ui: &mut Ui, o: OneDay) -> bool {
    let t = ui.theme;
    let mut s = Style {
        key: Str::from_static("day"),
        label: o.d.text().into(),
        role: Role::Cell,
        flow: Flow::Stack,
        align: Align::Center,
        justify: Justify::Center,
        h: Len::Px(o.cell),
        radius: o.cell * 0.5,
        fg: if o.on {
            t.accent_text
        } else if o.inside {
            t.text
        } else {
            t.muted
        },
        bg: if o.on { t.accent } else { t.text.alpha(0.0) },
        pressable: true,
        focusable: o.cursor,
        disabled: o.off,
        cursor: Cursor::Pointer,
        focus: t.ring_gap(),
        ..Style::DEFAULT
    };
    if !o.on {
        s.hover.bg = t.text.alpha(0.08);
        s.press.bg = t.text.alpha(0.16);
        if o.today {
            s.border = 1.0;
            s.border_color = t.accent;
        }
    }
    let s = ui.dress(s, Style::DEFAULT);
    ui.start(s);
    ui.describe(Meaning { selected: o.on, ..Meaning::DEFAULT });
    ui.text(&o.d.day.to_string(), Style { features: Str::from_static("tnum"), ..Style::DEFAULT });
    let hit = ui.clicked();
    ui.press_at_once();
    ui.shut();
    hit
}

#[cfg(test)]
mod tests;
