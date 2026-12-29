//! What the validation layer says, with [`Options::debug`](super::Options::debug). It calls back, from any thread, so
//! the texts are kept until [`Gpu::messages`] takes them out.

use std::ffi::{CStr, c_void};
use std::sync::{Mutex, PoisonError};

use super::Gpu;
use super::api as vk;

/// In bytes. When nobody asks for the texts, what comes after them is dropped.
const MOST_LOGGED: usize = 65536;

#[derive(Default)]
pub(super) struct Log(Mutex<Texts>);

#[derive(Default)]
struct Texts {
    list: Vec<String>,
    bytes: usize,
}

impl Log {
    fn write(&self, text: String) {
        let mut texts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if !text.is_empty() && texts.bytes + text.len() < MOST_LOGGED {
            texts.bytes += text.len() + 1;
            texts.list.push(text);
        }
    }

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner)).list
    }
}

/// `log` is the [`Log`] that [`Instance`](super::device::Instance) was opened with.
///
/// # Safety
///
/// Only for Vulkan to call.
pub(super) unsafe extern "C" fn on_message(
    _severity: u32,
    _about: u32,
    data: *const vk::MessengerCallbackData,
    log: *mut c_void,
) -> u32 {
    // SAFETY: the log lives longer than the instance, and Vulkan hands over a message that lives during the call
    let (message, log) = unsafe { ((*data).message, &*log.cast_const().cast::<Log>()) };
    if !message.is_null() {
        // SAFETY: as above, and it ends with a zero
        log.write(unsafe { CStr::from_ptr(message) }.to_string_lossy().into_owned());
    }
    0
}

impl Gpu {
    /// What the validation layer has said since the last call, with [`Options::debug`](super::Options::debug). Nothing
    /// when it isn't installed, see [`Gpu::is_checked`].
    pub fn messages(&mut self) -> Vec<String> {
        self.log.take()
    }

    /// Whether the validation layer looks at what's done.
    pub fn is_checked(&self) -> bool {
        self.device.as_ref().is_some_and(|d| d.instance.is_checked())
    }
}
