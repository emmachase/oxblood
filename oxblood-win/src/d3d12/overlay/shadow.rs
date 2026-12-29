//! The shadow Windows draws around a window, made the way it makes it. Windows doesn't blur every window: it draws a small
//! black square into a tile, blurs its alpha twice, wide and close, and stretches the tile around each window like a
//! frame of nine pieces. The numbers are those of an active window, a dark one's shadow is stronger.
//!
//! The tile is `2 * reach + inner` wide with the square in its middle. The window's place in it is the square moved up by
//! half the reach.

/// How far the wide shadow reaches at 96 dpi, three times its sigma, and the same of the close one
const WIDE_REACH: f32 = 64.0;
const CLOSE_REACH: f32 = 42.666668;
/// The radius of a window's corners at 96 dpi
pub(super) const CORNER_RADIUS: f32 = 8.0;

/// What a tile depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TileKey {
    pub(super) dpi: u32,
    pub(super) round: bool,
    pub(super) dark: bool,
}

/// The numbers of a tile.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::d3d12) struct Tile {
    pub(super) side: i32,
    pub(super) inner: i32,
    /// How far into the window the corner pieces reach
    pub(super) corner: i32,
    /// The reach past the window
    pub(super) l: i32,
    pub(super) t: i32,
    pub(super) r: i32,
    pub(super) b: i32,
}

impl TileKey {
    fn scale(self) -> f32 {
        self.dpi as f32 / 96.0
    }

    pub(super) fn tile(self) -> Tile {
        let scale = self.scale();
        let a = WIDE_REACH * scale;
        let inner = ((scale + 2.0) * 2.0).max(a);
        let radius = if self.round { CORNER_RADIUS } else { 0.0 };
        let side = (a + 0.5) as i32;
        Tile {
            side: (2.0 * a + inner).round() as i32,
            inner: inner.round() as i32,
            corner: (self.dpi as i32 + 48) / 96 + 2 + (radius * scale).round() as i32,
            l: side,
            t: (a * 0.5 + 0.5) as i32,
            r: side,
            b: (a * 1.5 + 0.5) as i32,
        }
    }
}

impl Tile {
    /// Where a point `p` pixels from the window's near edge is along the tile. The shader does the same.
    fn along(&self, p: i32, len: i32, margin: i32) -> f32 {
        let k = self.corner.min((len / 2).min(self.inner / 2));
        if p < k {
            return (p + margin) as f32;
        }
        if p >= len - k {
            return (margin + self.inner + p - len) as f32;
        }
        (margin + k) as f32 + ((p - k) as f32 + 0.5) * (self.inner - 2 * k) as f32 / (len - 2 * k) as f32 - 0.5
    }
}

/// The two blurred squares, which take long. They're the same for dark and light.
pub(super) struct Blurs {
    key: TileKey,
    wide: Vec<f32>,
    close: Vec<f32>,
}

impl Blurs {
    pub(super) fn new(key: TileKey) -> Self {
        let n = key.tile().side as usize;
        let scale = key.scale();
        let a = WIDE_REACH * scale;
        let b = CLOSE_REACH * scale;
        let inner = ((scale + 2.0) * 2.0).max(a);
        let r = ((if key.round { CORNER_RADIUS } else { 0.0 }) * scale).min(inner / 2.0);
        let places = (0..n).flat_map(|y| (0..n).map(move |x| (x, y)));
        let shape: Vec<f32> = places.map(|(x, y)| square_part(x, y, a, a + inner, r)).collect();
        let from = a.floor() as usize;
        Self { key, wide: blur_square(&shape, n, a / 3.0, from), close: blur_square(&shape, n, b / 3.0, from) }
    }

    /// The tile for `key`. This only blurs again for another scale or shape. Dark or light is asked for while a drag
    /// waits, and a window that's just becoming active has a shadow between those of [`TileKey`], so both are.
    pub(super) fn shadow(&mut self, key: TileKey) -> Shadow {
        if self.key != (TileKey { dark: self.key.dark, ..key }) {
            *self = Self::new(key);
        }
        self.mix(key)
    }

    fn mix(&self, key: TileKey) -> Shadow {
        let tile = key.tile();
        let n = tile.side as usize;
        let scale = key.scale();
        let a = WIDE_REACH * scale;
        let (wide_part, close_part) = if key.dark { (0.56, 0.55) } else { (0.28, 0.22) };
        // The close one is drawn this much higher than the wide one
        let rise = a / 2.0 - 2.0 * scale;
        let whole = rise.floor() as usize;
        let part = rise - rise.floor();
        let close = |x: usize, y: usize| if y < n { self.close[y * n + x] } else { 0.0 };
        let mut alphas = Vec::with_capacity(n * n);
        for y in 0..n {
            for x in 0..n {
                let (v0, v1) = (close(x, y + whole), close(x, y + whole + 1));
                let c = close_part * (v0 * (1.0 - part) + v1 * part);
                alphas.push(c + wide_part * self.wide[y * n + x] * (1.0 - c));
            }
        }
        Shadow { key, tile, alphas }
    }
}

/// How much of a pixel the square with rounded corners covers, from 16 samples.
fn square_part(x: usize, y: usize, lo: f32, hi: f32, r: f32) -> f32 {
    let (px, py) = (x as f32, y as f32);
    if px + 1.0 <= lo || px >= hi || py + 1.0 <= lo || py >= hi {
        return 0.0;
    }
    let mut n = 0.0;
    for j in 0..4 {
        for i in 0..4 {
            let sx = px + (i as f32 + 0.5) / 4.0;
            let sy = py + (j as f32 + 0.5) / 4.0;
            if sx < lo || sx >= hi || sy < lo || sy >= hi {
                continue;
            }
            let dx = sx - sx.max(lo + r).min(hi - r);
            let dy = sy - sy.max(lo + r).min(hi - r);
            if dx * dx + dy * dy <= r * r {
                n += 1.0;
            }
        }
    }
    n / 16.0
}

/// Weights for the values up to `reach` to each side.
struct Kernel {
    weights: Vec<f32>,
    reach: usize,
    /// There's nothing before `first` and from `end` on
    first: usize,
    end: usize,
}

impl Kernel {
    /// The weighted sum of a line of values around `at`
    fn around(&self, at: usize, value: impl Fn(usize) -> f32) -> f32 {
        let from = at.saturating_sub(self.reach).max(self.first);
        let to = (at + self.reach + 1).min(self.end);
        let mut sum = 0.0;
        if from >= to {
            return sum;
        }
        for (p, w) in (from..to).zip(&self.weights[from + self.reach - at..]) {
            sum += w * value(p);
        }
        sum
    }
}

/// A Gaussian out to three sigmas of `n` by `n` values, first along the rows and then along the columns. All quarters are
/// the same mirrored, so one is worked out. There's nothing in `shape` outside of its middle, which begins at `first`.
fn blur_square(shape: &[f32], n: usize, sigma: f32, first: usize) -> Vec<f32> {
    let reach = (sigma * 3.0).ceil() as usize + 1;
    let weight = |i: usize| {
        let d = (i as i32 - reach as i32) as f32;
        (0.0 - d * d / (2.0 * sigma * sigma)).exp()
    };
    let weights: Vec<f32> = (0..2 * reach + 1).map(weight).collect();
    let sum: f32 = weights.iter().sum();
    let half = n.div_ceil(2);
    let kernel = Kernel { weights, reach, first, end: n - first };
    let mut between = vec![0.0; half * half];
    for y in first..half {
        let row = &shape[y * n..][..n];
        for x in 0..half {
            between[y * half + x] = kernel.around(x, |p| row[p]) / sum;
        }
    }
    let mut out = vec![0.0; n * n];
    for y in 0..half {
        for x in 0..half {
            // The lower half is the upper one mirrored
            let v = kernel.around(y, |p| between[p.min(n - 1 - p) * half + x]) / sum;
            for (x, y) in [(x, y), (n - 1 - x, y), (x, n - 1 - y), (n - 1 - x, n - 1 - y)] {
                out[y * n + x] = v;
            }
        }
    }
    out
}

/// A tile with its `side * side` alphas.
pub(super) struct Shadow {
    pub(super) key: TileKey,
    pub(super) tile: Tile,
    pub(super) alphas: Vec<f32>,
}

impl Shadow {
    /// How dark it is at a pixel of a frame of `w` by `h`.
    pub(super) fn at(&self, x: i32, y: i32, w: i32, h: i32) -> f32 {
        let t = &self.tile;
        let u = t.along(x, w, t.l);
        let v = t.along(y, h, t.t);
        let end = (t.side - 1) as f32;
        if u < 0.0 || v < 0.0 || u > end || v > end {
            return 0.0;
        }
        let n = t.side as usize;
        let (x0, y0) = (u.floor() as usize, v.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(n - 1), (y0 + 1).min(n - 1));
        let (fu, fv) = (u - u.floor(), v - v.floor());
        let at = |x: usize, y: usize| self.alphas[y * n + x];
        let top = at(x0, y0) * (1.0 - fu) + at(x1, y0) * fu;
        let low = at(x0, y1) * (1.0 - fu) + at(x1, y1) * fu;
        top * (1.0 - fv) + low * fv
    }
}
