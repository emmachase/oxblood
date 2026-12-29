//! What's selected in a list or table, as ranges, so that a million rows are no more than one.


/// `from` up to but not including `to`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowRange {
    pub from: usize,
    pub to: usize,
}

defaults! {
    /// The app owns it: `picked: Picked`. Rows are counted from 0. When rows are added, removed or moved, tell it
    /// with [`Picked::inserted`], [`Picked::removed`] and [`Picked::moved`].
    #[derive(Clone, Debug)]
    pub struct Picked {
        /// In order, without touching each other
        pub ranges: Vec<RowRange> = Vec::new(),
        /// Where Shift selects from
        pub anchor: usize = 0,
    }
}

impl Picked {
    pub fn has(&self, i: usize) -> bool {
        self.ranges.get(self.range_after(i)).is_some_and(|r| r.from <= i)
    }

    /// The first range that ends after `i`.
    fn range_after(&self, i: usize) -> usize {
        self.ranges.partition_point(|r| r.to <= i)
    }

    pub fn count(&self) -> usize {
        self.ranges.iter().map(|r| r.to - r.from).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    /// The first one.
    pub fn first(&self) -> Option<usize> {
        self.ranges.first().map(|r| r.from)
    }

    pub fn clear(&mut self) {
        self.ranges.clear();
    }

    pub fn only(&mut self, i: usize) {
        self.ranges.clear();
        self.ranges.push(RowRange { from: i, to: i + 1 });
        self.anchor = i;
    }

    pub fn all(&mut self, count: usize) {
        self.ranges.clear();
        if count > 0 {
            self.ranges.push(RowRange { from: 0, to: count });
        }
    }

    pub fn toggle(&mut self, i: usize) {
        if self.has(i) {
            self.cut(i, i + 1);
        } else {
            self.add(i, i + 1);
        }
        self.anchor = i;
    }

    /// From the anchor to `i`, and nothing else unless `keep`.
    pub fn extend(&mut self, i: usize, keep: bool) {
        if !keep {
            self.ranges.clear();
        }
        self.add(self.anchor.min(i), self.anchor.max(i) + 1);
    }

    pub fn add(&mut self, from: usize, to: usize) {
        if from >= to {
            return;
        }
        // All that overlap or touch it become one
        let first = self.ranges.partition_point(|r| r.to < from);
        let end = self.ranges.partition_point(|r| r.from <= to);
        let mut new = RowRange { from, to };
        if first < end {
            new.from = from.min(self.ranges[first].from);
            new.to = to.max(self.ranges[end - 1].to);
        }
        self.ranges.splice(first..end, [new]);
    }

    pub fn cut(&mut self, from: usize, to: usize) {
        if from >= to {
            return;
        }
        let first = self.range_after(from);
        let end = self.ranges.partition_point(|r| r.from < to);
        if first == end {
            return;
        }
        // What's left of the outermost ones
        let before = RowRange { from: self.ranges[first].from, to: from };
        let after = RowRange { from: to, to: self.ranges[end - 1].to };
        let left = [before, after].into_iter().filter(|r| r.from < r.to);
        self.ranges.splice(first..end, left);
    }

    /// `n` rows came in at `at`, they aren't selected.
    pub fn inserted(&mut self, at: usize, n: usize) {
        if n == 0 {
            return;
        }
        let mut next = self.range_after(at);
        if let Some(r) = self.ranges.get_mut(next)
            && r.from < at
        {
            let after = RowRange { from: at, to: r.to };
            r.to = at;
            next += 1;
            self.ranges.insert(next, after);
        }
        for r in &mut self.ranges[next..] {
            r.from += n;
            r.to += n;
        }
        if self.anchor >= at {
            self.anchor += n;
        }
    }

    /// `n` rows from `at` on are gone.
    pub fn removed(&mut self, at: usize, n: usize) {
        if n == 0 {
            return;
        }
        self.cut(at, at + n);
        let next = self.range_after(at);
        for r in &mut self.ranges[next..] {
            r.from -= n;
            r.to -= n;
        }
        // The two around the gap may touch now
        if next > 0 && next < self.ranges.len() && self.ranges[next - 1].to == self.ranges[next].from {
            self.ranges[next - 1].to = self.ranges[next].to;
            self.ranges.remove(next);
        }
        if self.anchor >= at + n {
            self.anchor -= n;
        } else if self.anchor > at {
            self.anchor = at;
        }
    }

    /// Row `from` went to `to`, as [`Moved`] says it.
    pub fn moved(&mut self, m: Moved) {
        let had = self.has(m.from);
        let was_anchor = self.anchor == m.from;
        self.removed(m.from, 1);
        self.inserted(m.to, 1);
        if had {
            self.add(m.to, m.to + 1);
        }
        if was_anchor {
            self.anchor = m.to;
        }
    }
}

/// Something was dragged from one place to another. Take it out at `from`, then put it in at `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    pub from: usize,
    pub to: usize,
}

impl Moved {
    /// Does it: `if let Some(m) = ui.reordered("files") { m.apply(&mut app.files); }`
    pub fn apply<T>(self, items: &mut [T]) {
        if self.from > self.to {
            items[self.to..=self.from].rotate_right(1);
            return;
        }
        let to = self.to.min(items.len().saturating_sub(1));
        if self.from < to {
            items[self.from..=to].rotate_left(1);
        }
    }
}
