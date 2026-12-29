//! The frames of a resize drag, in an overlay: a transparent window as large as the desktop, which shows the app's window
//! with everything Windows draws around it. The app's window is cloaked for as long, so every present is one whole
//! picture and nothing can be out of step. The window's thread says when, and has the overlay's window.
//!
//! [`Gpu::warm_drag`] when the pointer comes into the window, [`Gpu::expect_drag`] while it rests on a border,
//! [`Gpu::prepare_drag`] and [`Gpu::show_drag`] when that's pressed, so that all of it is over when the pointer moves,
//! [`Gpu::place_drag`] and [`Gpu::render`] for every frame, [`Gpu::end_drag`] when the user lets go,
//! [`Gpu::forget_drag`] when nothing came of it. When one of them fails the window is as it always was.
//!
//! Taking over and handing back are two steps a frame apart, so that the window is never missing and never there twice:
//! first the overlay shows the same picture above the window without its shadow, then it takes the shadow as the window
//! is cloaked. At the end the window has the last frame before it comes back, and the overlay goes a little later.

mod api;
mod decor;
mod helper;
mod shadow;
#[cfg(test)]
mod tests;
mod title;

use std::sync::Arc;
use std::time::{Duration, Instant};

use oxblood_core::{CLEAR, Color};

use super::api::{self as d3d, State};
use super::device::Device;
use super::gpu::{Garbage, Texture};
use super::image::{MOST_PIXELS, rows_in};
use super::memory::{PITCH, Upload};
use super::render::Constants;
use super::shaders::{BLUR_VS, FRAME_PS};
use super::swap::Chain;
use super::{Failed, Gpu};
use crate::com::{Com, check};
use crate::win32::{Box32, Hwnd, TitleBar};
use api::{self as dx, Library};
use decor::{BarPlace, Decor, Patch, WindowPicture, corner_side};
use helper::{Helper, Picture, SharedItem, Wish};
use shadow::{Tile, TileKey};
use title::{Room, Texts};

/// Where the window is, in pixels of the desktop.
#[derive(Clone, Copy, Debug)]
pub struct DragPlace {
    pub overlay: Hwnd,
    /// All monitors together
    pub desktop: Box32,
    /// The inside of the window
    pub inside: Box32,
    /// From the frame Windows draws to the inside
    pub insets: Box32,
    pub dpi: u32,
    pub dark: bool,
    /// The right or the bottom edge stays where it is, instead of the left or the top one
    pub from_right: bool,
    pub from_bottom: bool,
}

const NO_AREA: Box32 = Box32 { l: 0, t: 0, r: 0, b: 0 };

impl Default for DragPlace {
    fn default() -> Self {
        Self {
            overlay: Hwnd::NONE,
            desktop: NO_AREA,
            inside: NO_AREA,
            insets: NO_AREA,
            dpi: 96,
            dark: false,
            from_right: false,
            from_bottom: false,
        }
    }
}

/// The overlay's window as DirectComposition shows it. Released from the top.
struct Stage {
    window: Hwnd,
    _visual: Com<dx::CompositionVisual>,
    _target: Com<dx::CompositionTarget>,
    _composition: Com<dx::CompositionDevice>,
    chain: Chain,
}

/// What belongs to the window while the overlay has its place.
struct Kept {
    chain: Option<Chain>,
    presented: bool,
    targets: Vec<Texture>,
    w: u32,
    h: u32,
}

/// Which rooms the title fits that was drawn last.
#[derive(Clone, Copy)]
enum Fit {
    /// Every one that has this width
    Whole(i32),
    /// Only this one, because it's cut
    Cut(i32),
}

#[derive(Default)]
pub(super) struct Overlay {
    helper: Option<Helper>,
    /// It captures the window
    expected: bool,
    item: SharedItem,
    /// It can't work here
    never: bool,
    /// See [`Gpu::is_blank`]
    pub(super) blank: bool,

    stage: Option<Stage>,
    w: u32,
    h: u32,
    buffers: Vec<Texture>,
    /// What each buffer has in it, or `None` when that isn't known. Only this part is cleared and only what changes is
    /// presented, so an overlay as large as the desktop costs no more than the window.
    painted: [Option<Box32>; 2],
    turn: usize,
    /// The wait for the last present is over already, so the next one doesn't have to
    pub(super) waited: bool,

    pipeline: Option<Com<d3d::PipelineState>>,
    /// For shaders/frame.hlsl
    numbers: Option<Upload>,
    tile: Option<Texture>,
    tile_has: Tile,
    bar: Option<Texture>,
    /// `None` when [`Overlay::bar`] is of another window's title
    bar_fits: Option<Fit>,
    bar_text: i32,
    decor: Decor,
    title: Option<TitleBar>,
    texts: Option<Texts>,
    /// The app's frame, before it's drawn into its place. While the overlay is on [`Gpu::targets`] has it.
    content: Option<Texture>,
    place: DragPlace,

    shown: bool,
    /// The window is cloaked and frames go here
    kept: Option<Kept>,
}

/// How wide and high the overlay's buffers are while no drag is near
const IDLE: u32 = 8;
/// How long the app waits for the helper to be ready, and then for a picture of the window. It draws nothing meanwhile.
const PICTURE_TIME: Duration = Duration::from_millis(120);
/// How long a present may wait for the one before it
const TURN_MS: u32 = 50;

/// Waits until Windows has put its next frame together.
fn flush_screen() {
    dx::DwmFlush();
}

impl Overlay {
    pub(super) fn chain(&self) -> Option<&Chain> {
        self.stage.as_ref().map(|s| &s.chain)
    }
}

/// While the overlay exists it has a stage.
fn no_stage() -> Failed {
    Failed { code: 0x80004005, what: "the overlay" }
}

impl Gpu {
    /// Frames go to the overlay at the moment.
    pub fn is_dragged(&self) -> bool {
        self.overlay.kept.is_some()
    }

    /// Starts what takes long and only has to be done once. Doesn't wait for it.
    pub fn warm_drag(&mut self, dpi: u32, dark: bool) {
        let o = &mut self.overlay;
        if !o.never && o.helper.is_none() && self.device.is_some() && !self.window.is_none() {
            o.helper = Helper::start(self.window, Arc::clone(&o.item), TileKey { dpi, round: true, dark });
        }
    }

    /// Gets ready for a drag that's likely to follow.
    pub fn expect_drag(&mut self, place: DragPlace) {
        self.warm_drag(place.dpi, place.dark);
        if self.is_dragged() || self.overlay.expected {
            return;
        }
        let Some(helper) = &self.overlay.helper else { return };
        helper.capture(true);
        self.overlay.expected = true;
        if self.span_overlay(&place).is_err() {
            self.overlay.never = true;
            self.drop_overlay();
        }
    }

    /// Nothing came of it, or it's over: lets go of what it takes.
    pub fn forget_drag(&mut self) {
        if self.is_dragged() {
            self.end_drag();
        }
        self.drop_copy();
        if !self.overlay.expected && self.overlay.w <= IDLE {
            return;
        }
        self.overlay.expected = false;
        if let Some(helper) = &self.overlay.helper {
            helper.capture(false);
        }
        if self.overlay.stage.is_some() && self.size_overlay(IDLE, IDLE).is_err() {
            self.drop_overlay();
        }
    }

    /// Makes all that's needed to show the window as it is now. False when it can't be, then this drag goes on without.
    pub fn prepare_drag(&mut self, place: DragPlace, title: Option<TitleBar>) -> bool {
        self.expect_drag(place);
        if self.targets.is_empty() || !self.has_size(place.inside) {
            return false;
        }
        let Some(mut helper) = self.overlay.helper.take() else { return false };
        if !helper.wait_ready(PICTURE_TIME) {
            self.overlay.helper = Some(helper);
            return false;
        }
        self.overlay.title = title;
        self.overlay.place = place;
        let ok = matches!(self.make_ready(&mut helper, &place), Ok(true));
        // The window is about to be cloaked, and pictures of that are no use
        helper.capture(false);
        if helper.is_broken() {
            self.overlay.never = true;
        } else {
            self.overlay.helper = Some(helper);
        }
        if self.recording {
            // What failed says enough
            let _ = self.submit();
        }
        if !ok {
            self.drop_copy();
        }
        ok
    }

    /// Lets go of the copy of the last frame, which a drag that was over before it was shown leaves behind.
    fn drop_copy(&mut self) {
        if let Some(content) = self.overlay.content.take() {
            self.retire(Garbage::Texture(content));
        }
    }

    fn make_ready(&mut self, helper: &mut Helper, place: &DragPlace) -> Result<bool, Failed> {
        self.span_overlay(place)?;
        let i = place.insets;
        let (w, h) = (self.w as i32, self.h as i32);
        let (fw, fh) = (w + i.l + i.r, h + i.t + i.b);
        let corner = corner_side(fw, fh, i, place.dpi);
        let title = self.overlay.title.as_ref();
        let text_at = title.map_or(0, |t| t.text_at);
        let bar = title.map(|t| BarPlace { icon: t.icon, icon_end: t.icon_end, buttons: t.buttons });
        // Too narrow for its title bar, or a frame unlike any other
        let fits = match bar {
            Some(b) => i.t > i.l && fw >= b.icon_end + b.buttons + 2 * corner,
            None => i.t <= i.l,
        };
        if !fits || corner < 2 {
            return Ok(false);
        }
        let (low, high) = self.copy_last_frame(i, corner)?;

        let until = Instant::now() + PICTURE_TIME;
        let (top, bottom) = (i.t.max(corner), corner);
        let mut after = 0;
        while Instant::now() < until {
            let wish = Wish { w: fw, h: fh, top, bottom, after, until };
            let Some(Picture { pixels, number }) = helper.picture(wish) else { return Ok(false) };
            after = number;
            find_shadow(helper, &pixels, wish, place.dpi);
            let Some(shadow) = &helper.shadow else { return Ok(false) };
            let picture = WindowPicture { pixels: &pixels, w: fw, h: fh, top, bottom, shadow };
            // It may be of the frame before the last one
            let Some(decor) = Decor::new(&picture, i, corner, &low, &high, bar) else { continue };
            self.overlay.decor = decor;
            // They outlive the helper
            if self.overlay.texts.is_none() {
                self.overlay.texts = helper.texts.take();
            }
            self.begin_commands()?;
            self.set_tile(shadow.tile, &shadow.alphas)?;
            self.put_numbers(&self.overlay.decor.numbers(shadow.tile, bar.unwrap_or_default(), text_at))?;
            self.overlay.bar_fits = None;
            self.fit_title(fw)?;
            self.submit()?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Copies the last frame, which the window shows now, and returns its pixels at the lower and the upper left corner.
    fn copy_last_frame(&mut self, i: Box32, corner: i32) -> Result<(Patch, Patch), Failed> {
        let h = self.h as i32;
        let side = (corner - i.l).max(1);
        let low = Box32 { l: 0, t: (h - (corner - i.b)).max(0), r: side, b: h };
        let high = Box32 { l: 0, t: 0, r: side, b: (corner - i.t).max(1) };
        let content = self.make_texture(self.w, self.h, 1, d3d::BGRA8, true)?;
        self.drop_copy();
        self.begin_commands()?;
        let from = &self.targets[self.drawn];
        let d = self.device();
        d.barrier(&from.object, from.state, State::COPY_SOURCE);
        d.barrier(&content.object, State::TARGET, State::COPY_DEST);
        d.copy(&content.place(), [0, 0], &from.place(), &content.whole());
        d.barrier(&content.object, State::COPY_DEST, State::TARGET);
        let copies = [low, high].map(|part| self.ask_part(from, part));
        d.barrier(&from.object, State::COPY_SOURCE, from.state);
        self.overlay.content = Some(content);
        // The list is sent before anything of it can be dropped
        self.submit()?;
        self.wait_for(self.fence_value)?;
        let [low_copy, high_copy] = copies;
        let row = side as usize * 4;
        let low = Patch { part: low, pixels: low_copy?.rows(row)? };
        let high = Patch { part: high, pixels: high_copy?.rows(row)? };
        Ok((low, high))
    }

    /// Puts the overlay on the screen in the window's place. The first step of the drag waits for it. False when it
    /// failed.
    pub fn show_drag(&mut self) -> bool {
        if self.take_over().is_ok() {
            return true;
        }
        if self.recording {
            let _ = self.submit();
        }
        self.drop_overlay();
        false
    }

    fn take_over(&mut self) -> Result<(), Failed> {
        // Its first frame is there before it's shown. It leaves out what the window's own shadow shows through.
        self.begin_commands()?;
        self.draw_overlay(false)?;
        self.submit()?;
        self.present_overlay()?;
        flush_screen();
        dx::ShowWindow(self.overlay.place.overlay, dx::SHOW);
        self.overlay.shown = true;
        flush_screen();
        // The overlay's shadow comes as the window's goes, both at the beginning of one frame of the screen
        self.begin_commands()?;
        self.draw_overlay(true)?;
        self.submit()?;
        self.wait_for(self.fence_value)?;
        flush_screen();
        self.present_overlay()?;
        self.cloak(true);
        // Without a swapchain a frame is drawn into one texture
        self.overlay.kept = Some(Kept {
            chain: self.chain.take(),
            presented: self.presented,
            targets: std::mem::take(&mut self.targets),
            w: self.w,
            h: self.h,
        });
        self.presented = true;
        self.targets.extend(self.overlay.content.take());
        self.drawn = 0;
        Ok(())
    }

    /// Where the window is by now. The frames that follow keep to its edge that doesn't move, whatever size they have.
    pub fn place_drag(&mut self, place: DragPlace) {
        self.overlay.place = place;
    }

    /// The window lost its last frame and needs another one, although nothing changed.
    pub fn is_blank(&self) -> bool {
        self.overlay.blank
    }

    /// Whether the last frame has the size of a window's inside.
    pub fn has_size(&self, inside: Box32) -> bool {
        self.w as i32 == inside.r - inside.l && self.h as i32 == inside.b - inside.t
    }

    /// Gives the last frame back to the window and hides the overlay.
    pub fn end_drag(&mut self) {
        if !self.is_dragged() {
            return;
        }
        self.overlay.waited = !self.presented;
        if self.hand_back().is_ok() {
            return self.forget_drag();
        }
        if self.recording {
            let _ = self.submit();
        }
        self.drop_overlay();
    }

    fn hand_back(&mut self) -> Result<(), Failed> {
        let presented = self.return_window();
        let Some(content) = &self.overlay.content else { return Err(no_stage()) };
        let (w, h) = (content.w, content.h);
        if presented {
            self.wait_for_window();
        }
        self.resize(w, h)?;
        self.present_copy()?;
        // The shadow goes back first, as the window comes
        self.begin_commands()?;
        self.draw_overlay(false)?;
        self.submit()?;
        self.wait_for(self.fence_value)?;
        flush_screen();
        self.present_overlay()?;
        self.cloak(false);
        // Windows doesn't have to take frames of a window that nobody sees, so it gets this one again
        self.wait_for_window();
        self.present_copy()?;
        self.presented = true;
        for _ in 0..3 {
            flush_screen();
        }
        dx::ShowWindow(self.overlay.place.overlay, dx::HIDE);
        self.overlay.shown = false;
        self.drop_copy();
        // Or the next drag would begin with this one's last picture
        for _ in 0..2 {
            self.begin_commands()?;
            let i = self.overlay.turn;
            let b = &self.overlay.buffers[i];
            self.device().barrier(&b.object, State::PRESENT, State::TARGET);
            self.clear_overlay();
            self.device().barrier(&b.object, State::TARGET, State::PRESENT);
            self.submit()?;
            // What changed isn't known, so all of it is presented
            self.overlay.painted[i] = Some(NO_AREA);
            self.overlay.painted[1 - i] = None;
            self.present_overlay()?;
        }
        Ok(())
    }

    fn wait_for_window(&self) {
        if let Some(chain) = &self.chain {
            chain.wait(TURN_MS);
        }
    }

    /// The window's own swapchain is the renderer's again, and the texture the frames went to is the overlay's. Whether
    /// the window had presented something that nobody waited for.
    fn return_window(&mut self) -> bool {
        let Some(kept) = self.overlay.kept.take() else { return false };
        self.overlay.content = std::mem::replace(&mut self.targets, kept.targets).into_iter().next();
        self.chain = kept.chain;
        self.w = kept.w;
        self.h = kept.h;
        // What it was isn't known here. This draws it again.
        self.background = None;
        kept.presented
    }

    /// Lets go of everything at once, also after the device was lost. The window never stays cloaked without the overlay.
    pub(super) fn drop_overlay(&mut self) {
        let on = self.is_dragged();
        if on {
            self.return_window();
            self.presented = false;
            // The frame that follows has another size than these
            self.w = 1;
            self.h = 1;
        }
        if on || self.overlay.shown {
            self.cloak(false);
        }
        if self.overlay.shown {
            dx::ShowWindow(self.overlay.place.overlay, dx::HIDE);
        }
        if self.device.is_some() {
            // A device that's gone is done with everything
            let _ = self.wait_idle();
        }
        let old = std::mem::take(&mut self.overlay);
        self.overlay.never = old.never;
        self.overlay.item = old.item;
        self.overlay.blank = on;
        for t in old.buffers.into_iter().chain(old.tile).chain(old.bar).chain(old.content) {
            self.free_now(t);
        }
        if self.device.is_some() {
            self.collect();
        }
    }

    fn cloak(&self, on: bool) {
        let value = i32::from(on);
        // SAFETY: the value is as big as it says and lives until the call returns
        unsafe { dx::DwmSetWindowAttribute(self.window, dx::CLOAK, (&raw const value).cast(), 4) };
    }

    // ---- The overlay's buffers ----

    /// Makes them as large as the desktop.
    fn span_overlay(&mut self, place: &DragPlace) -> Result<(), Failed> {
        if self.overlay.stage.as_ref().is_none_or(|s| s.window != place.overlay) {
            self.make_overlay(place.overlay)?;
        }
        let side = |from: i32, to: i32| (to - from).clamp(1, MOST_PIXELS as i32) as u32;
        let desktop = place.desktop;
        self.size_overlay(side(desktop.l, desktop.r), side(desktop.t, desktop.b))
    }

    fn make_overlay(&mut self, window: Hwnd) -> Result<(), Failed> {
        self.drop_buffers()?;
        self.overlay.stage = Some(Stage::open(self.device(), window)?);
        self.overlay.w = IDLE;
        self.overlay.h = IDLE;
        self.take_buffers()?;
        self.make_frame_pipeline()
    }

    fn make_frame_pipeline(&mut self) -> Result<(), Failed> {
        self.pass_vs = BLUR_VS;
        let pipeline = self.device().make_pipeline(self.pass_vs, FRAME_PS, d3d::BGRA8, d3d::REPLACE)?;
        self.overlay.pipeline = Some(pipeline);
        Ok(())
    }

    fn drop_buffers(&mut self) -> Result<(), Failed> {
        self.wait_idle()?;
        for t in std::mem::take(&mut self.overlay.buffers) {
            self.free_now(t);
        }
        self.collect();
        Ok(())
    }

    fn size_overlay(&mut self, w: u32, h: u32) -> Result<(), Failed> {
        if self.overlay.w == w && self.overlay.h == h && self.overlay.buffers.len() == 2 {
            return Ok(());
        }
        self.drop_buffers()?;
        self.overlay.chain().ok_or_else(no_stage)?.resize(2, w, h)?;
        self.overlay.w = w;
        self.overlay.h = h;
        self.take_buffers()
    }

    fn take_buffers(&mut self) -> Result<(), Failed> {
        self.overlay.painted = [None; 2];
        for i in 0..2 {
            let chain = self.overlay.chain().ok_or_else(no_stage)?;
            let turn = chain.current();
            let object = chain.buffer(i)?;
            let t = self.view_buffer(object, self.overlay.w, self.overlay.h)?;
            self.overlay.turn = turn;
            self.overlay.buffers.push(t);
        }
        Ok(())
    }

    // ---- Drawing ----

    /// Clears what the next buffer has in it.
    fn clear_overlay(&self) {
        let o = &self.overlay;
        let all = Box32 { l: 0, t: 0, r: o.w as i32, b: o.h as i32 };
        let old = o.painted[o.turn].unwrap_or(all);
        if old.r > old.l {
            self.device().clear(o.buffers[o.turn].target(), CLEAR, old);
        }
    }

    /// Records the picture of the window with the frame in it. Call [`Gpu::present_overlay`] once that's sent.
    pub(super) fn draw_overlay(&mut self, shadow: bool) -> Result<(), Failed> {
        let content = if self.is_dragged() { self.targets.first() } else { self.overlay.content.as_ref() };
        let Some(content) = content else { return Err(no_stage()) };
        let place = self.overlay.place;
        let i = place.insets;
        let (w, h) = (content.w as i32, content.h as i32);
        let (fw, fh) = (w + i.l + i.r, h + i.t + i.b);
        let left = if place.from_right { place.inside.r - w } else { place.inside.l };
        let top = if place.from_bottom { place.inside.b - h } else { place.inside.t };
        let x = left - i.l - place.desktop.l;
        let y = top - i.t - place.desktop.t;
        self.fit_title(fw)?;

        let o = &self.overlay;
        let content = if self.is_dragged() { self.targets.first() } else { o.content.as_ref() };
        let (Some(content), Some(tile), Some(numbers)) = (content, &o.tile, &o.numbers) else { return Err(no_stage()) };
        let t = o.tile_has;
        let area = Box32 {
            l: (x - t.l).max(0),
            t: (y - t.t).max(0),
            r: (x + fw + t.r).min(o.w as i32),
            b: (y + fh + t.b).min(o.h as i32),
        };
        let seen = area.r > area.l && area.b > area.t;
        let buffer = &o.buffers[o.turn];
        let d = self.device();
        d.barrier(&buffer.object, State::PRESENT, State::TARGET);
        d.barrier(&content.object, State::TARGET, State::READ);
        self.clear_overlay();
        if seen {
            d.set_target(buffer.target(), o.w, o.h);
            d.set_scissor(area);
            d.set_pipeline(o.pipeline.as_ref());
            d.list.ia_set_primitive_topology(d3d::TRIANGLES);
            d.set_records(2, numbers.address());
            let bar = o.bar.as_ref().map_or(0, |t| t.slot);
            d.set_constants(&Constants {
                origin: [x as f32, y as f32],
                first: content.slot,
                numbers: tile.slot,
                px: if shadow { 1.0 } else { 0.0 },
                gamma: [fw as f32, fh as f32, bar as f32, o.bar_text as f32],
                ..Constants::DEFAULT
            });
            d.draw(3, 1);
        }
        d.barrier(&buffer.object, State::TARGET, State::PRESENT);
        d.barrier(&content.object, State::READ, State::TARGET);
        let turn = o.turn;
        self.overlay.painted[turn] = Some(if seen { area } else { NO_AREA });
        Ok(())
    }

    /// Shows what was drawn. Only the part that has changed since the frame before is presented.
    pub(super) fn present_overlay(&mut self) -> Result<(), Failed> {
        let o = &mut self.overlay;
        let chain = &o.stage.as_ref().ok_or_else(no_stage)?.chain;
        if !o.waited {
            chain.wait(TURN_MS);
        }
        o.waited = false;
        let changed = match (o.painted[o.turn], o.painted[1 - o.turn]) {
            (Some(a), Some(b)) => around(a, b),
            _ => NO_AREA,
        };
        if changed.r > changed.l {
            let what = d3d::PresentParameters { dirty_count: 1, dirty: &changed, ..d3d::PresentParameters::DEFAULT };
            // SAFETY: the rectangle lives until the call returns
            check(unsafe { chain.object.present1(1, 0, &what) }, "Present")?;
        } else {
            chain.present()?;
        }
        o.turn = 1 - o.turn;
        Ok(())
    }

    /// Draws the title for a frame of this width, unless the last one still fits.
    fn fit_title(&mut self, fw: i32) -> Result<(), Failed> {
        let o = &mut self.overlay;
        let Some(t) = &o.title else {
            o.bar_text = 0;
            return Ok(());
        };
        let room = (fw - t.buttons - t.text_at).max(0);
        let fits = o.bar_fits.is_some_and(|fit| match fit {
            Fit::Whole(w) => w <= room,
            Fit::Cut(w) => w == room,
        });
        if fits {
            return Ok(());
        }
        let bar = &o.decor.bar;
        let [r, g, b, _] = bar.middle();
        let texts = o.texts.as_ref().ok_or(Failed { code: 0x80004005, what: "the title" })?;
        let text = texts.draw(t, Room { w: room as f32, h: bar.rows as f32 }, bar.ink, Color { r, g, b, a: 1.0 })?;
        let (w, pixels) = bar.with_text(&text);
        let rows = bar.rows as u32;
        if let Some(old) = o.bar.take() {
            self.retire(Garbage::Texture(old));
        }
        let new = self.make_filled(w as u32, rows, d3d::RGBA8, &pixels)?;
        let o = &mut self.overlay;
        o.bar = Some(new);
        o.bar_text = text.w;
        // It's the same in every room it fits into, down to its own width
        o.bar_fits = Some(if text.whole { Fit::Whole(text.w.max(1)) } else { Fit::Cut(room) });
        Ok(())
    }

    /// A new texture of 4 bytes a pixel with these in it.
    fn make_filled<T: Copy>(&mut self, w: u32, h: u32, format: u32, pixels: &[T]) -> Result<Texture, Failed> {
        let row = w as usize * 4;
        let pitch = row.next_multiple_of(PITCH);
        let buffer = Upload::new(self.device(), pitch * h as usize)?;
        for (y, line) in pixels.chunks_exact(row / size_of::<T>()).take(h as usize).enumerate() {
            buffer.write(y * pitch, line);
        }
        let mut t = self.make_texture(w, h, 1, format, false)?;
        let d = self.device();
        d.copy(&t.place(), [0, 0], &rows_in(&buffer, 0, format, w, h), &t.whole());
        d.barrier(&t.object, State::COPY_DEST, State::READ);
        t.state = State::READ;
        self.retire(Garbage::Buffer { _object: buffer.object });
        Ok(t)
    }

    fn set_tile(&mut self, tile: Tile, alphas: &[f32]) -> Result<(), Failed> {
        if let Some(old) = self.overlay.tile.take() {
            self.retire(Garbage::Texture(old));
        }
        let side = tile.side as u32;
        self.overlay.tile = Some(self.make_filled(side, side, d3d::R32F, alphas)?);
        self.overlay.tile_has = tile;
        Ok(())
    }

    fn put_numbers(&mut self, numbers: &[[f32; 4]]) -> Result<(), Failed> {
        if let Some(old) = self.overlay.numbers.take() {
            self.retire(Garbage::Buffer { _object: old.object });
        }
        let new = Upload::new(self.device(), size_of_val(numbers))?;
        new.write(0, numbers);
        self.overlay.numbers = Some(new);
        Ok(())
    }

    /// Puts the overlay's copy of the frame into the window, which has its size.
    fn present_copy(&mut self) -> Result<(), Failed> {
        self.begin_commands()?;
        let (Some(chain), Some(from)) = (&self.chain, &self.overlay.content) else { return Err(no_stage()) };
        self.drawn = chain.current();
        let to = &self.targets[self.drawn];
        let d = self.device();
        d.barrier(&from.object, State::TARGET, State::COPY_SOURCE);
        d.barrier(&to.object, to.state, State::COPY_DEST);
        d.copy(&to.place(), [0, 0], &from.place(), &to.whole());
        d.barrier(&to.object, State::COPY_DEST, State::PRESENT);
        d.barrier(&from.object, State::COPY_SOURCE, State::TARGET);
        self.targets[self.drawn].state = State::PRESENT;
        self.submit()?;
        if let Some(chain) = &self.chain {
            chain.present()?;
        }
        Ok(())
    }
}

/// The smallest rectangle with both in it. Empty ones don't count.
fn around(a: Box32, b: Box32) -> Box32 {
    if b.r <= b.l {
        a
    } else if a.r <= a.l {
        b
    } else {
        Box32 { l: a.l.min(b.l), t: a.t.min(b.t), r: a.r.max(b.r), b: a.b.max(b.b) }
    }
}

/// Has the helper make the shadow that's in a picture of the window. A window at the edge of the screen has no round
/// corners, and which of the two shadows it has shows where a corner is cut off.
fn find_shadow(helper: &mut Helper, pixels: &[u32], wish: Wish, dpi: u32) {
    let Wish { w, h, top, bottom, .. } = wish;
    // The window has moved to a monitor with another scale
    if let Some(TileKey { round, dark, .. }) = helper.shadow.as_ref().map(|s| s.key).filter(|key| key.dpi != dpi) {
        helper.change_shadow(TileKey { dpi, round, dark });
    }
    let Some(shadow) = &helper.shadow else { return };
    let key = shadow.key;
    let corner = WindowPicture { pixels, w, h, top, bottom, shadow }.alpha(0, h - 1);
    if corner >= 0.98 {
        if key.round {
            helper.change_shadow(TileKey { round: false, ..key });
        }
        return;
    }
    let off = |helper: &Helper| helper.shadow.as_ref().map_or(1.0, |s| (s.at(0, h - 1, w, h) - corner).abs());
    let first = off(helper);
    if first <= 0.04 {
        return;
    }
    helper.change_shadow(TileKey { round: true, dark: !key.dark, ..key });
    if off(helper) >= first {
        helper.change_shadow(TileKey { round: true, ..key });
    }
}

impl Stage {
    fn open(device: &Device, window: Hwnd) -> Result<Self, Failed> {
        // SAFETY: this is the type of the function in dcomp.h
        let make: Option<dx::DCompositionCreateDevice> =
            unsafe { Library::open("dcomp.dll").and_then(|l| l.function(c"DCompositionCreateDevice")) };
        let Some(make) = make.filter(|_| !window.is_none()) else {
            return Err(Failed { code: 0x80004001, what: "DirectComposition" });
        };
        let chain = Chain::for_composition(device, IDLE, IDLE)?;
        // SAFETY: null is no device to draw with, and it writes a device of the interface it's asked for
        let composition: Com<dx::CompositionDevice> =
            unsafe { Com::make("DCompositionCreateDevice", |iid, out| make(std::ptr::null_mut(), iid, out)) }?;
        let target: Com<dx::CompositionTarget> =
            Com::get("CreateTargetForHwnd", |out| composition.create_target_for_hwnd(window, 1, out))?;
        let visual: Com<dx::CompositionVisual> = Com::get("CreateVisual", |out| composition.create_visual(out))?;
        check(visual.set_content(&chain.object), "SetContent")?;
        check(target.set_root(&visual), "SetRoot")?;
        check(composition.commit(), "Commit")?;
        Ok(Self { window, _visual: visual, _target: target, _composition: composition, chain })
    }
}
