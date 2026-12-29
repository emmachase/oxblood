//! The buffers of a window, and waiting for them.

use std::os::windows::io::{AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};
use std::ptr::null;

use super::api as dx;
use super::device::Device;
use super::{Failed, Gpu};
use crate::com::{Com, check};
use crate::win32::Hwnd;

/// Three keep the rate while two are held elsewhere.
pub(super) const BUFFERS: u32 = 3;

/// One that's signaled for one wait at a time.
pub(super) fn new_event() -> Result<OwnedHandle, Failed> {
    // SAFETY: neither rights nor a name
    let event = unsafe { dx::create_event(null(), 0, 0, null()) };
    if event.is_null() {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        return Err(Failed { code, what: "CreateEventW" });
    }
    // SAFETY: it was just made, and nobody else has it
    Ok(unsafe { OwnedHandle::from_raw_handle(event) })
}

/// Whether it was signaled within `ms`.
pub(super) fn wait(handle: &OwnedHandle, ms: u32) -> bool {
    // SAFETY: the handle is open
    unsafe { dx::wait_for_single_object(handle.as_raw_handle(), ms) == 0 }
}

/// A swapchain.
pub(super) struct Chain {
    /// Signaled when the display is ready for the next frame
    waitable: Option<OwnedHandle>,
    pub(super) object: Com<dx::SwapChain>,
}

impl Chain {
    fn new(first: Com<dx::SwapChain1>) -> Result<Self, Failed> {
        let object: Com<dx::SwapChain> = first.query("IDXGISwapChain3")?;
        check(object.set_maximum_frame_latency(1), "SetMaximumFrameLatency")?;
        let waitable = object.get_frame_latency_waitable_object();
        // SAFETY: the swapchain hands out a new handle that has to be closed
        let waitable = (!waitable.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(waitable) });
        Ok(Self { waitable, object })
    }

    pub(super) fn for_window(device: &Device, window: Hwnd, w: u32, h: u32) -> Result<Self, Failed> {
        // Sequential allows panels to refresh themselves. The buffers are read too, by backdrop blur.
        let desc = dx::SwapChainDesc {
            w,
            h,
            usage: 0x30,
            buffers: BUFFERS,
            scaling: 1,
            // Ignored
            alpha: 3,
            ..dx::SwapChainDesc::DEFAULT
        };
        let first = Com::get("CreateSwapChainForHwnd", |out| {
            // SAFETY: `desc` lives until the call returns, and null is neither full screen nor a certain output
            unsafe {
                let factory = &device.factory;
                factory.create_swap_chain_for_hwnd(&device.queue, window, &desc, null(), null(), out)
            }
        })?;
        // Alt+Enter stays an ordinary key
        device.factory.make_window_association(window, dx::NO_ALT_ENTER);
        Self::new(first)
    }

    /// One for a window with transparent pixels, which DirectComposition shows. It has two buffers.
    pub(super) fn for_composition(device: &Device, w: u32, h: u32) -> Result<Self, Failed> {
        let desc = dx::SwapChainDesc { w, h, usage: 0x20, buffers: 2, alpha: 1, ..dx::SwapChainDesc::DEFAULT };
        let first = Com::get("CreateSwapChainForComposition", |out| {
            // SAFETY: `desc` lives until the call returns, and null is no certain output
            unsafe { device.factory.create_swap_chain_for_composition(&device.queue, &desc, null(), out) }
        })?;
        Self::new(first)
    }

    pub(super) fn buffer(&self, i: u32) -> Result<Com<dx::Resource>, Failed> {
        // SAFETY: it writes a resource of the interface it's asked for
        unsafe { Com::make("GetBuffer", |iid, out| self.object.get_buffer(i, iid, out)) }
    }

    /// Nobody may hold its buffers.
    pub(super) fn resize(&self, buffers: u32, w: u32, h: u32) -> Result<(), Failed> {
        check(self.object.resize_buffers(buffers, w, h, dx::BGRA8, dx::WAITABLE), "ResizeBuffers")
    }

    /// Which buffer is painted next
    pub(super) fn current(&self) -> usize {
        self.object.get_current_back_buffer_index() as usize
    }

    /// Shows the current buffer. False when nobody can see the window.
    pub(super) fn present(&self) -> Result<bool, Failed> {
        let shown = self.object.present(1, 0);
        check(shown, "Present")?;
        Ok(shown != dx::OCCLUDED)
    }

    /// Waits until the display is ready for the next frame. False if the time ran out.
    pub(super) fn wait(&self, ms: u32) -> bool {
        self.waitable.as_ref().is_none_or(|w| wait(w, ms))
    }
}

impl Gpu {
    /// The swapchain that frames go to at the moment
    fn shown_chain(&self) -> Option<&Chain> {
        if self.is_dragged() { self.overlay.chain() } else { self.chain.as_ref() }
    }

    /// Waits until the display is ready for the next frame, at most `ms`. Call it before reading input, so what's drawn
    /// is as new as possible. Waits once for each frame presented and returns at once otherwise. False if the time ran
    /// out.
    pub fn wait_for_frame(&mut self, ms: u32) -> bool {
        if !self.presented {
            return true;
        }
        if self.shown_chain().is_some_and(|c| !c.wait(ms)) {
            return false;
        }
        self.presented = false;
        true
    }

    /// Whether nobody can see the window, without drawing. Ask now and then after a frame that was
    /// [`hidden`](super::Drawn::hidden).
    pub fn is_hidden(&self) -> bool {
        self.chain.as_ref().is_some_and(|c| c.object.present(0, dx::PRESENT_TEST) == dx::OCCLUDED)
    }

    /// The handle behind [`Gpu::wait_for_frame`] to wait for together with others, `None` when there's nothing to wait
    /// for. After a wait for it that succeeded call [`Gpu::frame_waited`].
    pub fn frame_handle(&self) -> Option<BorrowedHandle<'_>> {
        use std::os::windows::io::AsHandle;
        if !self.presented {
            return None;
        }
        self.shown_chain()?.waitable.as_ref().map(AsHandle::as_handle)
    }

    pub fn frame_waited(&mut self) {
        self.presented = false;
    }
}
