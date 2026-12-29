//! Pictures in memory as a window's contents, without a graphics device. For tests and for when there's no Vulkan.

use std::fs::File;
use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;
use std::rc::Rc;

use super::wire::{NULL, Object, Wire};
use super::{Failed, Window};
use crate::sys;

struct Page {
    /// The buffer is this connection's
    wire: Rc<Wire>,
    buffer: Object,
    memory: File,
    w: u32,
    h: u32,
    free: bool,
}

impl Drop for Page {
    fn drop(&mut self) {
        self.wire.end(&mut self.buffer, 0);
    }
}

/// Two pages that take turns.
#[derive(Default)]
pub struct Canvas {
    pages: [Option<Page>; 2],
}

fn no_memory(_: std::io::Error) -> Failed {
    Failed { why: "There's no memory for the window's picture".into() }
}

impl Canvas {
    /// Shows `pixels`, premultiplied BGRA and `px_w` x `px_h` big. False when the compositor still reads both pages, then
    /// it has to be tried again after the next [`Window::wait`]. Call [`Window::begin_frame`] before.
    pub fn show(&mut self, window: &mut Window, pixels: &[u8]) -> Result<bool, Failed> {
        assert_eq!(pixels.len(), window.px_w as usize * window.px_h as usize * 4);
        if window.shm.is_none() {
            return Err(Failed { why: "The compositor takes no pictures from memory (wl_shm)".into() });
        }
        for gone in window.released.drain(..) {
            if let Some(page) = self.pages.iter_mut().flatten().find(|p| p.buffer.id() == gone) {
                page.free = true;
            }
        }
        let Some(slot) = self.pages.iter_mut().find(|p| p.as_ref().is_none_or(|p| p.free)) else { return Ok(false) };
        let fits = |p: &Page| p.w == window.px_w && p.h == window.px_h && Rc::ptr_eq(&p.wire, &window.wire);
        if !slot.as_ref().is_some_and(fits) {
            *slot = None;
        }
        let page = match slot {
            Some(page) => page,
            none => none.insert(make_page(window)?),
        };
        page.memory.write_all_at(pixels, 0).map_err(no_memory)?;
        page.free = false;
        window.wire.send(&window.surface, 1, args![&page.buffer, 0, 0]);
        // Everything, in versions that count in points too
        window.wire.send(&window.surface, 2, args![0, 0, i32::MAX, i32::MAX]);
        window.wire.send(&window.surface, 6, &mut []);
        window.wire.flush();
        Ok(true)
    }
}

fn make_page(window: &Window) -> Result<Page, Failed> {
    let (w, h) = (window.px_w, window.px_h);
    let stride = w * 4;
    let size = stride * h;
    let memory = File::from(sys::memory_file(c"oxblood").map_err(no_memory)?);
    memory.set_len(size.into()).map_err(no_memory)?;
    let wire = &window.wire;
    let mut pool = wire.make(&window.shm, 0, "wl_shm_pool", 1, args![NULL, memory.as_fd(), size])?;
    // ARGB8888 or XRGB8888, named after the numbers they are, so the bytes are BGRA
    let format = if window.options.see_through { 0 } else { 1 };
    let buffer = wire.make(&pool, 0, "wl_buffer", 1, args![NULL, 0, w, h, stride, format]);
    wire.end(&mut pool, 1);
    Ok(Page { wire: wire.clone(), buffer: buffer?, memory, w, h, free: true })
}
