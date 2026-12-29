//! Tables: a header that stays, columns that can be made wider, and rows as in a list, so of any number.
//!
//! ```ignore
//! let cols = [column("Name", 200.0, ColumnHow::DEFAULT.grow(1.0)), column("Size", 80.0, ColumnHow::DEFAULT.align(Align::End))];
//! ui.table("files", &cols, app.files.len(), 26.0, Rows::DEFAULT, |ui, i| {
//!     ui.pick(&mut app.picked, i, Pick::DEFAULT.many(true));
//!     ui.cell(style(), |ui| { ui.checkbox(&app.files[i].name, &mut app.files[i].on, style()); });
//!     ui.cell_text(&format!("{} KB", app.files[i].size), style());
//! });
//! if ui.sorted("files", &mut app.sort) { sort_files(&mut app) }
//! ```
//!
//! Everything asked by key works as for lists: [`Ui::reordered`], [`Ui::activated`] and [`Ui::show_row`]. The table doesn't
//! know what's in the cells, so sorting is up to the app.

use crate::*;

/// Column widths are in points. Once the user has made one wider or narrower, that counts instead.
#[derive(Clone, Debug)]
pub struct Column {
    pub name: String,
    pub w: f32,
    /// The share it gets of the width the columns leave
    pub grow: f32,
    pub min_w: f32,
    /// Where the text is, in the header and the cells
    pub align: Align,
    /// Pressing its header doesn't sort
    pub no_sort: bool,
}

impl Column {
    pub fn new(name: String) -> Self {
        Self { name, w: 120.0, grow: 0.0, min_w: 32.0, align: Align::Start, no_sort: false }
    }
}

options! {
    /// The labels of [`column`].
    #[derive(Clone, Copy, Debug)]
    pub struct ColumnHow {
        pub grow: f32 = 0.0,
        pub min_w: f32 = 32.0,
        pub align: Align = Align::Start,
        pub no_sort: bool = false,
    }
}

pub fn column(name: &str, w: f32, how: ColumnHow) -> Column {
    Column { name: name.into(), w, grow: how.grow, min_w: how.min_w, align: how.align, no_sort: how.no_sort }
}

defaults! {
    /// By which column the app has sorted its rows, [`NIL`] for none.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Sort {
        pub col: u32 = NIL,
        pub down: bool = false,
    }
}

/// The sort of a table as the app last told it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TableSort {
    pub(crate) table: u64,
    pub(crate) sort: Sort,
    pub(crate) frame: u64,
}

defaults! {
    /// A table while its rows are declared.
    #[derive(Clone, Debug)]
    pub(crate) struct OpenTable {
        /// Where every column starts, and where the last one ends
        pub(crate) lefts: Vec<f32> = Vec::new(),
        pub(crate) aligns: Vec<Align> = Vec::new(),
        /// Columns that can be seen
        pub(crate) from: usize = 0,
        pub(crate) to: usize = 0,
        /// The one [`Ui::cell`] is for
        pub(crate) next: usize = 0,
    }
}

defaults! {
    /// What a table remembers: widths the user chose, [`UNSET`] for the others.
    #[derive(Clone, Debug)]
    pub(crate) struct TableWidths {
        pub(crate) all: Vec<f32> = Vec::new(),
    }
}

pub(crate) const TABLE_ROWS: &str = "rows";

impl Ui {
    /// `count` rows of `h` points. Without a `pad_x` in their style, cells have the theme's gap at both sides.
    pub fn table(
        &mut self,
        key: &str,
        columns: &[Column],
        count: usize,
        h: f32,
        how: Rows,
        mut body: impl FnMut(&mut Ui, usize),
    ) {
        self.table_of(key, columns, count, h, how, &mut body);
    }

    fn table_of(
        &mut self,
        key: &str,
        columns: &[Column],
        count: usize,
        h: f32,
        how: Rows,
        body: &mut dyn FnMut(&mut Ui, usize),
    ) {
        let rows = start_table(self, key, columns, how);
        let kind = ListKind { told: self.id(), role: Role::Table, row_role: Role::Row };
        self.rows_of(TABLE_ROWS, count, h, kind, rows, &mut |ui, i| {
            if let Some(table) = ui.rolls.tables.last_mut() {
                table.next = 0;
            }
            body(ui, i);
        });
        self.rolls.tables.pop();
        self.shut();
    }
}

/// Opens the table with its header, and says how its rows are.
fn start_table(ui: &mut Ui, key: &str, columns: &[Column], mut how: Rows) -> Rows {
    let mut style = std::mem::take(&mut how.style);
    if style.key.is_empty() {
        style.key = key.into();
    }
    let inner = Style {
        w: Len::Fill,
        h: Len::Fill,
        scroll_x: true,
        gap: style.gap,
        stick_end: style.stick_end,
        label: if style.label.is_empty() { key.into() } else { style.label.clone() },
        ..Style::DEFAULT
    };
    style.gap = 0.0;
    style.stick_end = false;
    ui.start(ui.dress(Style { role: Role::Group, ..Style::DEFAULT }, style));
    let told = ui.id();
    let body_id = ui.id_inside(TABLE_ROWS);
    let area = id_of(body_id ^ ui.scope, AREA_KEY.as_bytes());
    let mut widths = std::mem::take(&mut ui.state(TableWidths::DEFAULT).all);
    let known = widths.len();
    if known < columns.len() {
        widths.resize(columns.len(), UNSET);
    }
    let at = ui.scroll_now(area);

    let mut open = OpenTable {
        lefts: column_lefts(columns, &widths, at.size.x),
        aligns: columns.iter().map(|c| c.align).collect(),
        ..OpenTable::DEFAULT
    };
    if table_header(ui, columns, &mut widths, &open.lefts, told, area, at.at.x) {
        open.lefts = column_lefts(columns, &widths, at.size.x);
        ui.snap();
    } else {
        // Nothing is remembered before the user has changed one
        widths.truncate(known);
    }
    ui.state(TableWidths::DEFAULT).all = widths;
    seen_columns(&mut open, at);
    how.row = row_of_cells(ui, &open, how.row);
    how.style = inner;
    ui.rolls.tables.push(open);
    how
}

/// Rows are as wide as all columns, and leave out those at the left that can't be seen.
fn row_of_cells(ui: &Ui, open: &OpenTable, row: Style) -> Style {
    Style {
        flow: Flow::Row,
        min_w: open.lefts[open.lefts.len() - 1],
        pad_l: open.lefts[open.from],
        borders: Some(Edges { b: 1.0, ..Edges::DEFAULT }),
        border_color: ui.theme.line.alpha(0.5),
        ..Style::DEFAULT
    }
    .under(row)
}

/// Where columns start: their own width or the user's, and what's left for those that grow.
fn column_lefts(columns: &[Column], widths: &[f32], room: f32) -> Vec<f32> {
    let mut used = 0.0;
    let mut shares = 0.0;
    for (c, &width) in columns.iter().zip(widths) {
        used += or_else(width, c.w);
        if !is_set(width) {
            shares += c.grow;
        }
    }
    let left = (room - used).max(0.0);
    let mut lefts = Vec::with_capacity(columns.len() + 1);
    lefts.push(0.0);
    let mut x: f32 = 0.0;
    for (c, &width) in columns.iter().zip(widths) {
        let mut w = or_else(width, c.w);
        if !is_set(width) && shares > 0.0 {
            w += left * c.grow / shares;
        }
        // Whole points, so lines are sharp and all rows agree
        x = (x + w).floor();
        lefts.push(x);
    }
    lefts
}

/// Finds the columns that can be seen, all of them before there's a size.
fn seen_columns(open: &mut OpenTable, at: Scrolled) {
    let count = open.lefts.len() - 1;
    open.to = count;
    if at.size.x <= 0.0 {
        return;
    }
    while open.from + 1 < count && open.lefts[open.from + 1] <= at.at.x {
        open.from += 1;
    }
    while open.to > open.from + 1 && open.lefts[open.to - 1] >= at.at.x + at.size.x {
        open.to -= 1;
    }
}

impl Ui {
    /// The next cell of the row, with anything in it. The body isn't called when its column can't be seen.
    pub fn cell(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        let Some(scope) = self.start_cell(style) else { return };
        body(self);
        self.shut();
        self.scope = scope;
    }

    /// Opens the next cell and says the scope to go back to, unless it can't be seen.
    fn start_cell(&mut self, style: Style) -> Option<u64> {
        let c = next_cell(self)?;
        let scope = self.scope;
        self.scope = id_nth(scope, 0x12, c.col as u64);
        let base = Style {
            key: Str::from_static("cell"),
            role: Role::Cell,
            w: Len::Px(c.w),
            h: Len::Fill,
            pad_x: self.theme.gap,
            clip: true,
            justify: Justify::Center,
            align: c.align,
            ..Style::DEFAULT
        };
        self.start(base.under(style));
        Some(scope)
    }

    /// The next cell with only a line of text, which costs half as much as [`Ui::cell`].
    pub fn cell_text(&mut self, text: &str, mut style: Style) {
        let Some(c) = next_cell(self) else { return };
        let scope = self.scope;
        self.scope = id_nth(scope, 0x12, c.col as u64);
        style.key = Str::from_static("cell");
        style.role = Role::Cell;
        style.w = Len::Px(c.w);
        if !is_set(style.pad_x) {
            style.pad_x = self.theme.gap;
        }
        if style.text_align == Align::Start {
            style.text_align = c.align;
        }
        if style.lines == 0 {
            style.lines = 1;
        }
        self.text(text, style);
        self.scope = scope;
    }
}

#[derive(Clone, Copy, Debug)]
struct CellAt {
    col: usize,
    w: f32,
    align: Align,
}

fn next_cell(ui: &mut Ui) -> Option<CellAt> {
    let table = ui.rolls.tables.last_mut()?;
    let col = table.next;
    table.next = col + 1;
    if col < table.from || col >= table.to {
        return None;
    }
    Some(CellAt { col, w: table.lefts[col + 1] - table.lefts[col], align: table.aligns[col] })
}

/// The names of the columns, which scroll sideways with the rows but not up. True when a width changed.
fn table_header(
    ui: &mut Ui,
    columns: &[Column],
    widths: &mut [f32],
    lefts: &[f32],
    told: u64,
    area: u64,
    x: f32,
) -> bool {
    let h = ui.theme.height(ui.text_size(UNSET));
    let mut resized = false;
    let sort = sort_of(ui, told);
    ui.start(Style {
        h: Len::Px(h),
        clip: true,
        borders: Some(Edges { b: 1.0, ..Edges::DEFAULT }),
        border_color: ui.theme.line,
        ..Style::DEFAULT
    });
    ui.start(Style {
        place: Place::Absolute,
        left: -x,
        top: 0.0,
        w: Len::Px(lefts[lefts.len() - 1]),
        h: Len::Px(h),
        flow: Flow::Row,
        layout_motion: Motion::None,
        arrows: Arrows::X,
        role: Role::Row,
        ..Style::DEFAULT
    });
    let scope = ui.scope;
    for (i, c) in columns.iter().enumerate() {
        ui.scope = id_nth(scope, 0x12, i as u64);
        let sorts = sort.is_some() && !c.no_sort;
        let by = sort.filter(|s| s.col as usize == i);
        if header_cell(ui, c, lefts[i + 1] - lefts[i], sorts, by) {
            ui.note(told, RowNoteKind::Sorted, i, 0);
        }
    }
    for (i, c) in columns.iter().enumerate() {
        ui.scope = id_nth(scope, 0x13, i as u64);
        if resize_column(ui, c, &mut widths[i], lefts[i], lefts[i + 1], area) {
            resized = true;
        }
    }
    ui.scope = scope;
    ui.shut();
    ui.shut();
    resized
}

/// The name of a column. True when it was pressed to sort by it.
fn header_cell(ui: &mut Ui, c: &Column, w: f32, sorts: bool, by: Option<Sort>) -> bool {
    let t = &ui.theme;
    let mut s = Style {
        key: Str::from_static("name"),
        label: c.name.as_str().into(),
        role: if sorts { Role::Button } else { Role::Cell },
        flow: Flow::Row,
        align: Align::Center,
        gap: t.gap * 0.5,
        justify: c.align.as_justify(),
        w: Len::Px(w),
        h: Len::Fill,
        pad_x: t.gap,
        clip: true,
        fg: t.muted,
        weight: Weight::Medium,
        ..Style::DEFAULT
    };
    if sorts {
        s.pressable = true;
        s.focusable = true;
        s.hover = look().bg(t.text.alpha(0.06)).fg(t.text);
        s.press = look().bg(t.text.alpha(0.12));
        // Inside, the header cuts off what's outside
        s.focus = look().border(2.0).border_color(t.ring);
    }
    if by.is_some() {
        s.fg = t.text;
    }
    ui.start(s);
    if let Some(sort) = by {
        let value = Str::from_static(if sort.down { "descending" } else { "ascending" });
        ui.describe(Meaning { value, ..Meaning::DEFAULT });
    }
    // At the right the arrow is before the name, so the names stand above their cells
    if c.align == Align::End {
        sort_arrow(ui, by);
    }
    ui.text(&c.name, style().lines(1u32));
    if c.align != Align::End {
        sort_arrow(ui, by);
    }
    let hit = sorts && ui.clicked();
    ui.shut();
    hit
}

fn sort_arrow(ui: &mut Ui, by: Option<Sort>) {
    let Some(s) = by else { return };
    ui.chevron(if s.down { 0.0 } else { 0.5 }, ui.theme.text, CHEVRON);
}

impl Align {
    pub(crate) fn as_justify(self) -> Justify {
        match self {
            Align::Center => Justify::Center,
            Align::End => Justify::End,
            _ => Justify::Start,
        }
    }
}

/// The edge between two columns: dragging it makes the one before wider, pressing it twice as wide as what's in it.
fn resize_column(ui: &mut Ui, c: &Column, width: &mut f32, left: f32, right: f32, area: u64) -> bool {
    let gap = ui.theme.gap;
    ui.start(Style {
        place: Place::Absolute,
        left: right - gap * 0.5,
        top: 0.0,
        bottom: 0.0,
        w: Len::Px(gap),
        z: 1,
        cursor: Cursor::ResizeX,
        keep_focus: true,
        flow: Flow::Row,
        justify: Justify::Center,
        layout_motion: Motion::None,
        ..Style::DEFAULT
    });
    let near = ui.signals().hovered || ui.signals().pressed;
    ui.block(style().w(1.0).h(Len::Fill).bg(if near { ui.theme.accent } else { ui.theme.line }));
    let mut changed = false;
    if ui.double_clicked() {
        let w = widest_cell(ui, area, left);
        if w > 0.0 {
            *width = w.ceil().max(c.min_w);
            changed = true;
        }
    }
    let begins = ui.drag_started();
    let by = ui.drag().x;
    let total = ui.drag_total().x;
    if begins || by != 0.0 {
        let h = ui.state(BarHold::DEFAULT);
        if begins {
            h.from = (right - left).into();
        }
        *width = (h.from as f32 + total).round().max(c.min_w);
        changed = true;
    }
    ui.shut();
    changed
}

/// How wide the widest cell of the column at `left` wants to be, among those that were declared last.
fn widest_cell(ui: &Ui, area: u64, left: f32) -> f32 {
    let mut widest: f32 = 0.0;
    if ui.old_nodes.len() != ui.texts.boxes.len() {
        return 0.0;
    }
    let old = |n: u32| ui.old_nodes.get(n as usize);
    for (node, boxed) in ui.old_nodes.iter().zip(&ui.texts.boxes) {
        if node.style.key != *"cell" || (node.rect.x - left).abs() > 0.5 {
            continue;
        }
        // Cell, row, content, area
        let around = old(node.parent).and_then(|row| old(row.parent)).and_then(|content| old(content.parent));
        if around.is_none_or(|a| a.id != area) {
            continue;
        }
        let pad = node.style.padding().width();
        let mut inside: f32 = 0.0;
        if boxed.para != NIL {
            inside = ui.texts.paras[boxed.para as usize].natural_w;
        }
        let mut at = node.first;
        while at != NIL {
            let w = ui.texts.boxes[at as usize].fit[0];
            inside = if node.style.flow == Flow::Row { inside + w + node.style.gap } else { inside.max(w) };
            at = ui.old_nodes[at as usize].next;
        }
        widest = widest.max(inside + pad);
    }
    widest
}

// Sorting

impl Ui {
    /// The header of a column was pressed: `sort` is by that column now, or the other way around if it was already. Sort the
    /// rows when this is true. Without this call headers can't be pressed.
    pub fn sorted(&mut self, key: &str, sort: &mut Sort) -> bool {
        let table = self.id_inside(key);
        let note = self.take_note(table, RowNoteKind::Sorted);
        if let Some(n) = note {
            let col = n.a as u32;
            *sort = Sort { col, down: sort.col == col && !sort.down };
        }
        let frame = self.frame;
        let known = sort_of(self, table);
        self.rolls.sorts.retain(|s| s.table != table && frame - s.frame <= 2);
        self.rolls.sorts.push(TableSort { table, sort: *sort, frame });
        // The header was declared before this
        if known != Some(*sort) {
            self.declare_again();
        }
        note.is_some()
    }
}

fn sort_of(ui: &Ui, table: u64) -> Option<Sort> {
    ui.rolls.sorts.iter().find(|s| s.table == table && ui.frame - s.frame <= 2).map(|s| s.sort)
}

/// How big [`Ui::chevron`] is where nothing else is said
pub(crate) const CHEVRON: f32 = 6.0;

impl Ui {
    /// The widths the user gave the columns of a table, [`UNSET`] for the others. To keep them, use them as the columns' own
    /// widths the next time.
    pub fn column_widths(&self, key: &str) -> Vec<f32> {
        let state = self.index.get(&self.id_inside(key)).and_then(|&k| self.kept[k as usize].state.as_ref());
        state.and_then(|s| s.downcast_ref::<TableWidths>()).map_or_else(Vec::new, |w| w.all.clone())
    }

    /// The corner of a box as an arrow that points down, turned by `turn`: 0.25 to the left, -0.25 to the right.
    pub(crate) fn chevron(&mut self, turn: f32, color: Color, side: f32) {
        self.block(Style {
            w: Len::Px(side),
            h: Len::Px(side),
            borders: Some(Edges { r: 1.5, b: 1.5, ..Edges::DEFAULT }),
            border_color: color,
            rotate: 0.125 + turn,
            ..Style::DEFAULT
        });
    }
}

#[cfg(test)]
mod tests;
