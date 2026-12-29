//! Loading system libraries, and what's shared of libc. `std` links it already, so there's no crate for it.

use std::ffi::{CStr, c_char, c_int, c_void};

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
