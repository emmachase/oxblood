//! A grid of tiles of the same size, as many beside each other as fit: photos, files, cards. Works like [`Ui::list`].
//!
//! Every tile has its own place in the content, so when the width changes or one is dragged they move to where they
//! belong now.

use crate::*;

impl Ui {
    /// `count` tiles at least `tile.x` wide, which get wider to fill the row, and `tile.y` high, with the `gap` of the style
    /// between them. [`Rows::vary`] and [`Rows::first`] don't count here. Selecting, dragging and [`Ui::show_row`] are as in a list.
    pub fn tiles(&mut self, key: &str, count: usize, tile: Vec2, how: Rows, mut body: impl FnMut(&mut Ui, usize)) {
        self.tiles_of(key, count, tile, how, &mut body);
    }

    fn tiles_of(&mut self, key: &str, count: usize, tile: Vec2, mut how: Rows, body: &mut dyn FnMut(&mut Ui, usize)) {
        let mut style = std::mem::take(&mut how.style);
        if style.key.is_empty() {
            style.key = key.into();
        }
        let stick = how.stick_end || style.stick_end;
        let pad = style.padding();
        let gap = style.gap;
        style.scroll_y = true;
        let mut area = take_area_style(&mut style);
        area.stick_end = stick;
        clear_padding(&mut area);
        let base = Style { role: Role::List, max_h: self.size.y, ..Style::DEFAULT };
        let w = self.start(self.dress(base, style));
        let told = self.id();
        let mut place = *self.state(ListPlace::DEFAULT);
        let st = &mut place;
        let area_id = self.area_id();
        let g = tile_grid(self, area_id, count, tile, gap, pad);
        let l = ListShape {
            area: area_id,
            inner: id_nth(area_id ^ self.scope, Role::None.hash(), 0),
            first: 0,
            count: g.rows,
            h: tile.y,
            gap,
            above: pad.t,
            below: pad.b,
            vary: false,
            stick,
            scope: self.scope,
        };
        if let Some(note) = self.take_note(told, RowNoteKind::Show) {
            st.show = note.a as i64 / g.cols;
        }
        let mut open = OpenList::new(w, 0, count, st.cursor, st.picks, st.single);
        let items = Items { first: 0, count: g.count, cols: g.cols };
        list_keys(self, st, &l, items, told, how.reorder, &mut open);
        open.texts = list_texts(self, TextList { node: w, told, first: 0, count: g.count, picks: st.picks });
        settle_drag(self, st, &l, told);
        let mut v = list_window(self, st, &l);
        if list_bars(self, st, &l, &v, false) {
            v = list_window(self, st, &l);
        }
        let held = held_at(self, st, &l);
        if st.drag != NO_ROW {
            st.to = g.under(&v, held.add(st.lift.scale(0.5)));
        }

        self.start(area);
        self.start(Style { h: Len::Px(v.all), layout_motion: Motion::None, ..Style::DEFAULT });
        let c = TilesNow { g, v, base: tile_base(self, &g, st).under(how.row), held, told, reorder: how.reorder };
        self.rolls.lists.push(open);
        // One more on both sides, they may have moved over for what's dragged
        for n in (v.from * g.cols - 1).max(0)..(v.to * g.cols + 1).min(g.count) {
            if n != st.drag {
                tile_at(self, st, &c, n, body);
            }
        }
        if st.drag != NO_ROW {
            let from = st.drag;
            if tile_at(self, st, &c, from, body) {
                st.drag = NO_ROW;
                if st.to != from {
                    let off = held.sub(g.place(&v, st.to));
                    let_land(self, st, told, 0, from, off);
                }
            }
        }
        self.shut();
        self.shut();
        end_items(self, st, l.inner, l.scope, count, how.reorder);
        self.scroll_of(l.area);
        *self.state(ListPlace::DEFAULT) = place;
        self.shut();
    }
}

/// Where tiles are.
#[derive(Clone, Copy, Debug)]
struct TileGrid {
    count: i64,
    cols: i64,
    rows: i64,
    w: f32,
    h: f32,
    gap: f32,
    left: f32,
}

fn tile_grid(ui: &Ui, area: u64, count: usize, tile: Vec2, gap: f32, pad: Edges) -> TileGrid {
    let room = ui.scroll_now(area).size.x - pad.width();
    let cols = (((room + gap) / (tile.x + gap).max(1.0)).floor() as i64).max(1);
    let w = if room > 0.0 { (room - gap * (cols - 1) as f32) / cols as f32 } else { tile.x };
    let n = count as i64;
    TileGrid { count: n, cols, rows: (n + cols - 1) / cols, w, h: tile.y, gap, left: pad.l }
}

impl TileGrid {
    /// The top left of place `n` in the content.
    fn place(&self, v: &ListView, n: i64) -> Vec2 {
        let y = v.y + (n / self.cols - v.from) as f32 * (self.h + self.gap);
        vec2(self.left + (n % self.cols) as f32 * (self.w + self.gap), y)
    }

    /// The place that has the point in it, or the nearest.
    fn under(&self, v: &ListView, p: Vec2) -> i64 {
        let col = ((p.x - self.left + self.gap * 0.5) / (self.w + self.gap)).floor() as i64;
        let row = v.from + ((p.y - v.y + self.gap * 0.5) / (self.h + self.gap)).floor() as i64;
        let first = clamp_row(row, 0, self.rows - 1) * self.cols;
        clamp_row(first + clamp_row(col, 0, self.cols - 1), 0, self.count - 1)
    }
}

/// The same for all tiles in this frame.
struct TilesNow {
    g: TileGrid,
    v: ListView,
    base: Style,
    held: Vec2,
    told: u64,
    reorder: bool,
}

fn tile_base(ui: &Ui, g: &TileGrid, st: &ListPlace) -> Style {
    let t = &ui.theme;
    let mut s = Style {
        key: Str::from_static("row"),
        role: Role::ListItem,
        place: Place::Absolute,
        w: Len::Px(g.w),
        h: Len::Px(g.h),
        radius: t.radius,
        layout_motion: t.layout_motion,
        ..Style::DEFAULT
    };
    if st.picks {
        s.hover = look().bg(t.text.alpha(0.06));
    }
    s
}

/// Declares tile `n`. True when it was let go after dragging.
fn tile_at(ui: &mut Ui, st: &mut ListPlace, c: &TilesNow, n: i64, body: &mut dyn FnMut(&mut Ui, usize)) -> bool {
    let mut style = c.base.clone();
    let p = if n == st.drag {
        lift_up(ui, &mut style);
        c.held
    } else {
        // The others make room
        let at = if st.drag == NO_ROW {
            n
        } else if n > st.drag && n <= st.to {
            n - 1
        } else if n < st.drag && n >= st.to {
            n + 1
        } else {
            n
        };
        c.g.place(&c.v, at)
    };
    style.left = p.x;
    style.top = p.y;
    let now = ItemNow { n, i: n as usize, count: c.g.count as usize, told: c.told, reorder: c.reorder };
    list_item(ui, st, now, style, body).1
}

#[cfg(test)]
mod tests;
