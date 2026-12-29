//! Where the rows of a long list are. Works out what [`Ui::list`] declares, never looking at more rows than can be seen.
//!
//! Rows have a number that stays with them: [`Rows::first`] plus their index. One row, the reference, has a known place in
//! the scrolled content, and all others are counted from there with the heights they had in the last layout, or the
//! average for those that aren't declared. So whatever is added, dropped or turns out higher than thought, what's in
//! view stays where it is.
//!
//! Points are `f32`, which are too coarse for the last of a million rows. So the content is never longer than
//! [`CONTENT_MOST`]: far from the start it's a part of the list, moved along when an end comes near.

use crate::*;

/// Exact to 1/64 point up to here
pub(crate) const CONTENT_MOST: f32 = 262144.0;

/// Rows declared beyond what's seen, on both sides, for Tab and to know how high the next one is
pub(crate) const ROWS_BEYOND: i64 = 2;

/// How many rows are walked one by one before their place is estimated
pub(crate) const ROWS_WALKED: i64 = 300;

pub(crate) const NO_ROW: i64 = i64::MIN;

defaults! {
    /// What a list remembers.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct ListPlace {
        pub(crate) known: bool = false,
        /// The reference row and where its top is in the content
        pub(crate) row: i64 = 0,
        pub(crate) y: f32 = 0.0,
        /// Heights that have been seen, for the average, and the rows they're from
        pub(crate) sum: f64 = 0.0,
        pub(crate) seen: f64 = 0.0,
        pub(crate) low: i64 = 0,
        pub(crate) high: i64 = NO_ROW,
        /// The row to bring into view
        pub(crate) show: i64 = NO_ROW,
        /// On the way to the end, until it's known how high the last rows are
        pub(crate) ending: bool = false,
        /// The row the keyboard is on
        pub(crate) cursor: i64 = NO_ROW,
        /// Its rows can be selected
        pub(crate) picks: bool = false,
        /// One of several selected ones is held, and will be the only one unless it's dragged
        pub(crate) single: bool = false,
        /// The row that's dragged, where on it the pointer is, how high it is and where it would go
        pub(crate) drag: i64 = NO_ROW,
        pub(crate) grab: Vec2 = Vec2::DEFAULT,
        pub(crate) lift: Vec2 = Vec2::DEFAULT,
        pub(crate) to: i64 = 0,
        /// Rows that seem to come from somewhere else after moving, how far from, and the step in time it happens in
        pub(crate) landing: i64 = NO_ROW,
        pub(crate) landing_from: Vec2 = Vec2::DEFAULT,
        pub(crate) passing: i64 = NO_ROW,
        pub(crate) passing_from: Vec2 = Vec2::DEFAULT,
        pub(crate) landed: u64 = 0,
    }
}

/// The list as it's declared now.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ListShape {
    pub(crate) area: u64,
    pub(crate) inner: u64,
    pub(crate) first: i64,
    pub(crate) count: i64,
    pub(crate) h: f32,
    pub(crate) gap: f32,
    pub(crate) above: f32,
    pub(crate) below: f32,
    pub(crate) vary: bool,
    pub(crate) stick: bool,
    pub(crate) scope: u64,
}

defaults! {
    /// What to declare, all in the coordinates of the content.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct ListView {
        /// Rows from here up to but not including there
        pub(crate) from: i64 = 0,
        pub(crate) to: i64 = 0,
        /// The top of the first one
        pub(crate) y: f32 = 0.0,
        /// The first one that's seen
        pub(crate) top: i64 = 0,
        pub(crate) top_y: f32 = 0.0,
        /// The content's height
        pub(crate) all: f32 = 0.0,
        pub(crate) at: f32 = 0.0,
        pub(crate) room: f32 = 0.0,
        /// How many rows are above what's seen, and are seen, with fractions
        pub(crate) passed: f64 = 0.0,
        pub(crate) shown: f64 = 0.0,
        /// The rows are too low to ever fill the room
        pub(crate) flat: bool = false,
    }
}

/// A row and its top.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowAt {
    pub(crate) n: i64,
    pub(crate) y: f32,
}

pub(crate) fn row_id_of(inner: u64, scope: u64, n: i64) -> u64 {
    id_of(inner ^ id_nth(scope, 0x11, row_bits(n)), b"row")
}

pub(crate) fn clamp_row(n: i64, low: i64, high: i64) -> i64 {
    n.min(high).max(low)
}

/// For ids, also when it's less than 0
pub(crate) fn row_bits(n: i64) -> u64 {
    n as u64
}

impl ListShape {
    pub(crate) fn last(&self) -> i64 {
        self.first + self.count - 1
    }

    /// From one row's top to the next on average.
    pub(crate) fn step(&self, st: &ListPlace) -> f32 {
        if !self.vary {
            return self.h + self.gap;
        }
        ((f64::from(self.h) * 4.0 + st.sum) / (4.0 + st.seen)) as f32 + self.gap
    }
}

/// How high a row was in the last layout, or [`UNSET`].
pub(crate) fn known_height(ui: &Ui, l: &ListShape, n: i64) -> f32 {
    if !l.vary {
        return l.h;
    }
    let Some(&k) = ui.index.get(&row_id_of(l.inner, l.scope, n)) else { return UNSET };
    // It's as wide as the list, so without a width it hasn't been laid out
    let laid = ui.kept[k as usize].laid;
    if laid.w > 0.0 { laid.h } else { UNSET }
}

/// From row `n` to the next, as far as it's known.
pub(crate) fn row_step(ui: &Ui, l: &ListShape, st: &ListPlace, n: i64) -> f32 {
    if !l.vary {
        return l.h + l.gap;
    }
    let h = known_height(ui, l, n);
    if is_set(h) { h + l.gap } else { l.step(st) }
}

/// Goes from `p` to row `n`.
pub(crate) fn walk_to_row(ui: &Ui, l: &ListShape, st: &ListPlace, p: RowAt, n: i64) -> RowAt {
    let by = n - p.n;
    if !l.vary || by.abs() > ROWS_WALKED {
        return RowAt { n, y: p.y + (by as f64 * f64::from(l.step(st))) as f32 };
    }
    let mut at = p;
    while at.n < n {
        at.y += row_step(ui, l, st, at.n);
        at.n += 1;
    }
    while at.n > n {
        at.n -= 1;
        at.y -= row_step(ui, l, st, at.n);
    }
    at
}

/// Goes from `p` to the row that has `y` in it, or the nearest one.
fn walk_to_point(ui: &Ui, l: &ListShape, st: &ListPlace, p: RowAt, y: f32) -> RowAt {
    let step = l.step(st);
    let way = if step > 0.0 { ((y - p.y) / step).floor() as i64 } else { 0 };
    let n = clamp_row(p.n + way, l.first, l.last());
    if !l.vary || way.abs() > ROWS_WALKED {
        return walk_to_row(ui, l, st, p, n);
    }
    let mut at = p;
    while at.y > y && at.n > l.first {
        at.n -= 1;
        at.y -= row_step(ui, l, st, at.n);
    }
    while at.n < l.last() {
        let next = at.y + row_step(ui, l, st, at.n);
        if next > y {
            break;
        }
        at.n += 1;
        at.y = next;
    }
    at
}

/// Works out what's in view, and scrolls the area as far as rows, sizes and `st.show` ask for it.
pub(crate) fn list_window(ui: &mut Ui, st: &mut ListPlace, l: &ListShape) -> ListView {
    let s = ui.scroll_now(l.area);
    if l.count <= 0 {
        st.known = false;
        return ListView { room: s.size.y, ..ListView::DEFAULT };
    }
    let mut m = Mover::new(s.at.y, s.to.y, s.max.y, s.size.y);
    // Before there's a size, as many rows as could be in the window, to learn how high they are
    let sight = if m.room > 0.0 {
        m.room
    } else if l.vary {
        ui.size.y
    } else {
        0.0
    };
    let first_time = !st.known;
    if first_time {
        st.known = true;
        st.row = l.first;
        st.y = l.above;
    }
    // What was in view was dropped from the start
    let gone = st.row < l.first;
    st.row = clamp_row(st.row, l.first, l.last());
    let mut p = RowAt { n: st.row, y: st.y };
    if m.to >= SCROLL_END * 0.5 {
        st.ending = true;
    }
    let at_end = st.ending || (l.stick && (first_time || m.to >= m.max - 0.5));
    if m.to <= -SCROLL_END * 0.5 || (gone && !at_end) {
        p = RowAt { n: l.first, y: l.above };
        m.go(0.0);
    } else if at_end {
        // From the end up
        p = walk_to_row(ui, l, st, p, l.last());
        if p.y > CONTENT_MOST {
            p.y = CONTENT_MOST * 0.5;
        }
        m.go(p.y + row_step(ui, l, st, p.n) - l.gap + l.below - sight);
    } else if st.show != NO_ROW && m.room > 0.0 {
        p = show_row_at(ui, st, l, p, &mut m);
    }
    let mut v = ListView::DEFAULT;
    // Once more when an end was passed
    for _ in 0..2 {
        p = walk_to_point(ui, l, st, p, m.at);
        let shift = content_start(ui, l, st, p) - p.y;
        p.y += shift;
        m.shift(shift);
        v = rows_from(ui, l, st, p, m.at, sight);
        // Without a size the way there is, or it wouldn't be at the end when it is and not stay there
        m.max = (v.all - if m.room > 0.0 { m.room } else { sight }).max(0.0);
        m.to = m.to.clamp(0.0, m.max);
        let inside = m.at.clamp(0.0, m.max);
        if inside == m.at || m.room <= 0.0 {
            break;
        }
        m.at = inside;
        m.jumped = true;
    }
    if st.ending && m.room > 0.0 && is_set(known_height(ui, l, v.from)) && is_set(known_height(ui, l, l.last())) {
        st.ending = false;
    }
    v.at = m.at;
    v.room = m.room;
    remember_heights(ui, st, l, &v);
    refer_to(ui, st, l, &v);
    if let Some(&k) = ui.index.get(&l.area) {
        let kept = &mut ui.kept[k as usize];
        kept.scroll.y = m.at;
        kept.scroll_to.y = m.to;
        kept.scroll_max.y = m.max;
        // Everything moved, but nothing is seen to
        if m.jumped {
            kept.snap = true;
        }
    }
    v
}

/// Scrolling while it's worked out.
#[derive(Clone, Copy, Debug)]
struct Mover {
    at: f32,
    to: f32,
    max: f32,
    room: f32,
    jumped: bool,
}

impl Mover {
    fn new(at: f32, to: f32, max: f32, room: f32) -> Self {
        Self { at, to, max, room, jumped: false }
    }

    fn go(&mut self, to: f32) {
        self.at = to;
        self.to = to;
        self.jumped = true;
    }

    fn shift(&mut self, by: f32) {
        if by == 0.0 {
            return;
        }
        self.at += by;
        self.to += by;
        self.jumped = true;
    }
}

/// Scrolls so that row `st.show` can be seen: smoothly when it's near, otherwise it's in the middle at once.
fn show_row_at(ui: &Ui, st: &mut ListPlace, l: &ListShape, p: RowAt, m: &mut Mover) -> RowAt {
    let n = clamp_row(st.show, l.first, l.last());
    let r = walk_to_row(ui, l, st, p, n);
    let h = known_height(ui, l, n);
    let sure = is_set(h);
    let room = m.room;
    let high = or_else(h, l.h);
    if (r.y - m.at).abs() > room * 3.0 {
        // Its place may be far too large to be exact, so it gets another one
        let y = if r.y.abs() > CONTENT_MOST { CONTENT_MOST * 0.5 } else { r.y };
        m.go(y - (room - high) * 0.5);
        st.show = NO_ROW;
        return RowAt { n, y };
    }
    let above = if n == l.first { l.above } else { l.gap };
    let below = if n == l.last() { l.below } else { l.gap };
    if m.to > r.y - above || high + above + below > room {
        m.to = r.y - above;
    } else {
        m.to = m.to.max(r.y + high + below - room);
    }
    if sure {
        st.show = NO_ROW;
    }
    p
}

/// Where the top of row `p` should be in the content.
fn content_start(ui: &Ui, l: &ListShape, st: &ListPlace, p: RowAt) -> f32 {
    let before = p.n - l.first;
    let mut start = f64::from(l.above) + before as f64 * f64::from(l.step(st));
    if !l.vary || before <= ROWS_BEYOND {
        if l.vary {
            start = f64::from(l.above);
            for n in l.first..p.n {
                start += f64::from(row_step(ui, l, st, n));
            }
        }
        if start <= f64::from(CONTENT_MOST) {
            return start as f32;
        }
    }
    let guess = start.min(f64::from(CONTENT_MOST) * 0.5) as f32;
    // Only when an end is near: what's above is a guess that changes all the time
    if p.y < (guess * 0.5).min(CONTENT_MOST * 0.25) || p.y > CONTENT_MOST * 0.75 { guess } else { p.y }
}

/// The rows from `top` on that can be seen when the content is scrolled to `at`.
fn rows_from(ui: &Ui, l: &ListShape, st: &ListPlace, top: RowAt, at: f32, room: f32) -> ListView {
    let from = walk_to_row(ui, l, st, top, (top.n - ROWS_BEYOND).max(l.first));
    let step = row_step(ui, l, st, top.n).max(0.001);
    let passed = (top.n - l.first) as f64 + f64::from(((at - top.y) / step).clamp(0.0, 1.0));
    let bottom = at + room;
    let mut e = top;
    let mut seen_to = l.count as f64;
    let mut found = false;
    // Rows without a height never fill the room. A point each is as low as they get here, or it would look at all of them.
    let most = top.n + room.clamp(0.0, CONTENT_MOST).ceil() as i64;
    let mut flat = false;
    while e.n <= l.last() {
        let s = row_step(ui, l, st, e.n);
        flat = e.n >= most;
        if e.y + s > bottom || flat {
            seen_to = (e.n - l.first) as f64 + f64::from(((bottom - e.y) / s.max(0.001)).clamp(0.0, 1.0));
            found = true;
            break;
        }
        e.y += s;
        e.n += 1;
    }
    if found {
        for _ in 0..=ROWS_BEYOND {
            if e.n > l.last() {
                break;
            }
            e.y += row_step(ui, l, st, e.n);
            e.n += 1;
        }
    }
    let rest = (l.last() + 1 - e.n) as f64 * f64::from(l.step(st));
    let all = e.y + rest.min(f64::from(CONTENT_MOST)) as f32 - l.gap + l.below;
    ListView {
        from: from.n,
        to: e.n,
        y: from.y,
        top: top.n,
        top_y: top.y,
        all,
        passed,
        shown: (seen_to - passed).max(0.0),
        flat,
        ..ListView::DEFAULT
    }
}

/// Adds heights to the average that weren't in it. A list that was looked at for long keeps its average, so the bar
/// stands still.
fn remember_heights(ui: &Ui, st: &mut ListPlace, l: &ListShape, v: &ListView) {
    if !l.vary || st.seen >= 1000.0 {
        return;
    }
    let ListPlace { low, high, .. } = *st;
    let apart = high == NO_ROW || v.to < low || v.from > high + 1;
    if apart {
        st.low = v.from;
        st.high = v.from - 1;
    }
    for n in v.from..v.to {
        if !apart && n >= low && n <= high {
            continue;
        }
        let h = known_height(ui, l, n);
        // The next ones would leave a hole
        if !is_set(h) {
            return;
        }
        st.sum += f64::from(h);
        st.seen += 1.0;
        st.low = st.low.min(n);
        st.high = st.high.max(n);
    }
}

/// Makes the first row that's seen and known the reference.
fn refer_to(ui: &Ui, st: &mut ListPlace, l: &ListShape, v: &ListView) {
    let mut at = RowAt { n: v.top, y: v.top_y };
    while at.n < v.to {
        if is_set(known_height(ui, l, at.n)) {
            st.row = at.n;
            st.y = at.y;
            return;
        }
        at.y += row_step(ui, l, st, at.n);
        at.n += 1;
    }
    st.row = v.top;
    st.y = v.top_y;
}

/// Goes to a part of the way, 0 for the start and 1 for the end, for the bar.
pub(crate) fn list_jump(ui: &mut Ui, st: &mut ListPlace, l: &ListShape, v: &ListView, part: f64) {
    let mut to = SCROLL_END;
    if part <= 0.0 {
        to = -SCROLL_END;
    } else if part < 1.0 {
        let whole = f64::from(l.above) + l.count as f64 * f64::from(l.step(st)) - f64::from(l.gap) + f64::from(l.below);
        if !l.vary && whole <= f64::from(CONTENT_MOST) {
            to = (whole - f64::from(v.room)) as f32 * part as f32;
        } else {
            let rows = part * (l.count as f64 - v.shown).max(0.0);
            st.row = l.first + rows.floor() as i64;
            st.y = content_start(ui, l, st, RowAt { n: st.row, y: CONTENT_MOST * 0.5 });
            to = st.y + (rows - rows.floor()) as f32 * row_step(ui, l, st, st.row);
        }
    }
    if let Some(&k) = ui.index.get(&l.area) {
        let kept = &mut ui.kept[k as usize];
        kept.scroll_to.y = to;
        if to.abs() < SCROLL_END {
            kept.scroll.y = to;
        }
    }
}
