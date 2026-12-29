//! Loading system libraries, and what's shared of libc. `std` links it already, so there's no crate for it.

use std::ffi::{CStr, c_char, c_int, c_long, c_short, c_uint, c_ulong, c_void};
use std::io;
use std::os::fd::{FromRawFd, OwnedFd};

unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}

const RTLD_NOW: c_int = 2;

/// A library that stays loaded until the program ends, so what's looked up in it is `'static`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Library(*mut c_void);

impl Library {
    pub(crate) fn open(name: &CStr) -> Option<Self> {
        // SAFETY: a system library by its fixed name, whose initializers are made to run in any program
        let library = unsafe { dlopen(name.as_ptr(), RTLD_NOW) };
        (!library.is_null()).then_some(Self(library))
    }

    /// The address of a function or a variable.
    pub(crate) fn address(self, name: &CStr) -> Option<*mut c_void> {
        // SAFETY: `open` returned the library, and it's never closed
        let address = unsafe { dlsym(self.0, name.as_ptr()) };
        (!address.is_null()).then_some(address)
    }

    /// # Safety
    ///
    /// `F` has to be the type of the function with this name, an `unsafe extern "C" fn`.
    pub(crate) unsafe fn function<F: Copy>(self, name: &CStr) -> Option<F> {
        const { assert!(size_of::<F>() == size_of::<*mut c_void>()) }
        // SAFETY: both are one pointer, and the caller says that it's this type
        self.address(name).map(|address| unsafe { std::mem::transmute_copy(&address) })
    }
}

/// Later than any time that comes.
pub const FOREVER: f64 = 1e18;

/// What to sleep on: a file descriptor and `POLLIN` (1), `POLLOUT` (4) or both.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct PollFd {
    pub fd: c_int,
    pub events: c_short,
    pub revents: c_short,
}

#[repr(C)]
struct TimeSpec {
    secs: c_long,
    nanos: c_long,
}

const CLOCK_MONOTONIC: c_int = 1;

unsafe extern "C" {
    fn poll(fds: *mut PollFd, count: c_ulong, millis: c_int) -> c_int;
    fn clock_gettime(clock: c_int, now: *mut TimeSpec) -> c_int;
    pub(crate) safe fn getuid() -> c_uint;
}

/// Sleeps until one of them has something or `secs` are over.
pub fn sleep_on(fds: &mut [PollFd], secs: f64) {
    // Milliseconds, rounded up so it doesn't wake too early and look again. -1 sleeps until something happens.
    let ms = if secs > 1e6 { -1 } else { (secs.max(0.0) * 1000.0).ceil() as c_int };
    // SAFETY: `PollFd` is laid out as libc's `pollfd`, and the length is the slice's
    unsafe { poll(fds.as_mut_ptr(), fds.len() as c_ulong, ms) };
}

/// Seconds, only for differences.
pub fn seconds() -> f64 {
    let mut now = TimeSpec { secs: 0, nanos: 0 };
    // SAFETY: `TimeSpec` is laid out as libc's `timespec` on 64 bits, and only this function has it
    unsafe { clock_gettime(CLOCK_MONOTONIC, &mut now) };
    now.secs as f64 + now.nanos as f64 / 1e9
}

/// Closed in programs we start, and never waits: `O_CLOEXEC | O_NONBLOCK`, which are the same numbers for an eventfd.
const NO_WAIT: c_int = 0x80800;
const MFD_CLOEXEC: c_uint = 1;

unsafe extern "C" {
    safe fn eventfd(first: c_uint, flags: c_int) -> c_int;
    safe fn geteuid() -> c_uint;
    fn pipe2(ends: *mut c_int, flags: c_int) -> c_int;
    fn memfd_create(name: *const c_char, flags: c_uint) -> c_int;
}

/// What a call returned, a new file or -1.
fn new_file(fd: c_int) -> io::Result<OwnedFd> {
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: only for files that were just made, which nobody else knows
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// A counter to sleep on, which another thread adds to.
pub(crate) fn wake_counter() -> io::Result<OwnedFd> {
    new_file(eventfd(0, NO_WAIT))
}

/// The end to read from and the one to write to. Neither ever waits.
pub(crate) fn pipe() -> io::Result<(OwnedFd, OwnedFd)> {
    let mut ends = [-1; 2];
    // SAFETY: it writes two numbers, and there's room for both
    if unsafe { pipe2(ends.as_mut_ptr(), NO_WAIT) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((new_file(ends[0])?, new_file(ends[1])?))
}

/// Empty memory that can be handed to other programs as a file.
pub(crate) fn memory_file(name: &CStr) -> io::Result<OwnedFd> {
    // SAFETY: the name ends with a zero
    new_file(unsafe { memfd_create(name.as_ptr(), MFD_CLOEXEC) })
}

/// Whether this program may do everything.
pub fn is_root() -> bool {
    geteuid() == 0
}
