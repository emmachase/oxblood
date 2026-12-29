//! Making classes while the program runs, and what AppKit needs besides messages.

use std::ffi::{CStr, CString, c_char, c_void};

use crate::geometry::{Bounds, Pair};
use crate::objc::{Flag, NsString, Obj, Receiver, Sel, class, msg, objc_msgSend, sel};

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getProtocol(name: *const c_char) -> Obj;
    fn objc_allocateClassPair(parent: Obj, name: *const c_char, extra: usize) -> Obj;
    fn objc_registerClassPair(class: Obj);
    fn class_addIvar(class: Obj, name: *const c_char, size: usize, align: u8, types: *const c_char) -> Flag;
    fn class_addMethod(class: Obj, name: Sel, code: Code, types: *const c_char) -> Flag;
    fn class_addProtocol(class: Obj, protocol: Obj) -> Flag;
    fn object_getInstanceVariable(object: Obj, name: *const c_char, out: *mut *mut c_void) -> *mut c_void;
    fn object_setInstanceVariable(object: Obj, name: *const c_char, value: *mut c_void) -> *mut c_void;
}

// Nothing of these is called as a function, but their classes have to be there
#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}
#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    pub safe static kCFRunLoopDefaultMode: Obj;
    /// Run loops recognize it by its address. Another string with the same letters is a mode of its own that never runs.
    pub safe static kCFRunLoopCommonModes: Obj;
}

/// NSRange
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Span {
    pub at: u64,
    pub count: u64,
}

const _: () = assert!(size_of::<Span>() == 16);

/// NSNotFound
pub const NOT_FOUND: u64 = i64::MAX as u64;

/// A type as methods can have it, and how the runtime writes it.
pub trait Encode {
    const TYPE: &'static str;
}

macro_rules! encode {
    ($($type:ty = $text:literal,)*) => { $(impl Encode for $type { const TYPE: &'static str = $text; })* };
}

encode! {
    () = "v",
    bool = "B",
    u64 = "Q",
    Obj = "@",
    Sel = ":",
    Span = "{_NSRange=QQ}",
    *mut Span = "^{_NSRange=QQ}",
    Pair = "{CGPoint=dd}",
    Bounds = "{CGRect={CGPoint=dd}{CGSize=dd}}",
}

type Code = unsafe extern "C" fn();

/// A function that can be a method: its first arguments are the object and the selector.
pub trait Method: Copy {
    fn code(self) -> Code;
    /// The types of its result and its arguments
    fn types() -> CString;
}

macro_rules! method {
    ($($arg:ident)*) => {
        impl<R: Encode, $($arg: Encode),*> Method for extern "C" fn(Obj, Sel, $($arg),*) -> R {
            fn code(self) -> Code {
                // SAFETY: only the runtime calls it, with the types that `types` tells it
                unsafe { std::mem::transmute(self) }
            }

            fn types() -> CString {
                let types = [R::TYPE, Obj::TYPE, Sel::TYPE, $($arg::TYPE),*].concat();
                CString::new(types).expect("types have no zeros")
            }
        }
    };
}

method! {}
method! { A }
method! { A B }
method! { A B C }

/// A class that isn't finished yet.
pub struct NewClass(Obj);

impl NewClass {
    /// `None` when there's one of this name already.
    pub fn new(name: &CStr, parent: &CStr) -> Option<Self> {
        // SAFETY: the names end with a zero, and the runtime copies the new one
        let new = unsafe { objc_allocateClassPair(class(parent), name.as_ptr(), 0) };
        (!new.is_nil()).then_some(Self(new))
    }

    /// Room for a pointer in every object, null at first.
    pub fn pointer(&self, name: &CStr) {
        // The alignment is a power of 2
        // SAFETY: the class isn't registered yet, and the runtime copies the texts
        unsafe { class_addIvar(self.0, name.as_ptr(), 8, 3, c"^v".as_ptr()) };
    }

    /// # Safety
    ///
    /// Whoever calls the method has to mean what `code` takes and returns: for names the system knows, these are the types
    /// in its headers.
    pub unsafe fn method<F: Method>(&self, name: &CStr, code: F) {
        // SAFETY: as the caller says. The types are the function's own, and the runtime copies them.
        unsafe { class_addMethod(self.0, sel(name), code.code(), F::types().as_ptr()) };
    }

    pub fn protocol(&self, name: &CStr) {
        // SAFETY: the class isn't registered yet, and the name ends with a zero
        unsafe {
            let protocol = objc_getProtocol(name.as_ptr());
            if !protocol.is_nil() {
                class_addProtocol(self.0, protocol);
            }
        }
    }

    pub fn register(self) -> Obj {
        // SAFETY: `new` allocated it, and it's registered once
        unsafe { objc_registerClassPair(self.0) };
        self.0
    }
}

/// What an object has in a variable that [`NewClass::pointer`] made.
///
/// # Safety
///
/// The object has to exist and have it.
pub unsafe fn pointer_in(object: Obj, name: &CStr) -> *mut c_void {
    let mut out = std::ptr::null_mut();
    // SAFETY: as the caller says
    unsafe { object_getInstanceVariable(object, name.as_ptr(), &mut out) };
    out
}

/// # Safety
///
/// As for [`pointer_in`].
pub unsafe fn set_pointer_in(object: Obj, name: &CStr, value: *mut c_void) {
    // SAFETY: as the caller says
    unsafe { object_setInstanceVariable(object, name.as_ptr(), value) };
}

/// Whether an object has a method. Nil has none.
pub fn has(object: Obj, name: &CStr) -> bool {
    // SAFETY: every object has this method
    unsafe { msg!(object, c"respondsToSelector:", fn(Sel) -> Flag, sel(name)) }.is_yes()
}

/// Asks for an object by a name that's only known now.
///
/// # Safety
///
/// The object has to be nil or have a method of this name, which takes nothing and returns an object that isn't the
/// caller's.
pub unsafe fn get_by_name(object: Obj, name: &CStr) -> Obj {
    type Get = unsafe extern "C" fn(Obj, Sel) -> Obj;
    // SAFETY: as the caller says
    unsafe { std::mem::transmute::<unsafe extern "C" fn(), Get>(objc_msgSend)(object, sel(name)) }
}

/// An NSRect of an object, by the property's name. As an object, because Intel needs another function for methods that
/// return one.
///
/// # Safety
///
/// The object has to be nil or have such a property.
pub unsafe fn bounds_of(object: Obj, name: &str) -> Bounds {
    let mut out = Bounds::default();
    // SAFETY: the property is an NSRect, for which there's an NSValue, and `out` is as large
    unsafe {
        let value = msg!(object, c"valueForKey:", fn(Obj) -> Obj, NsString::new(name).obj());
        msg!(value, c"getValue:size:", fn(*mut Bounds, u64), &mut out, size_of::<Bounds>() as u64);
    }
    out
}

/// An NSArray of one, which mustn't be nil
pub fn array_of(object: Obj) -> Obj {
    // SAFETY: the type is NSArray's, which keeps the object
    unsafe { msg!(class(c"NSArray"), c"arrayWithObject:", fn(Obj) -> Obj, object) }
}

/// What's in an NSArray, nothing for nil.
///
/// # Safety
///
/// It has to be nil or an NSArray that exists and doesn't change for as long as this is used.
pub unsafe fn items(array: Obj) -> impl Iterator<Item = Obj> {
    // SAFETY: the type is NSArray's
    let count = unsafe { msg!(array, c"count", fn() -> u64) };
    // SAFETY: the type is NSArray's, and every place is below the count
    (0..count).map(move |i| unsafe { msg!(array, c"objectAtIndex:", fn(u64) -> Obj, i) })
}

pub fn app() -> Obj {
    // SAFETY: a class method of NSApplication with this type
    unsafe { msg!(class(c"NSApplication"), c"sharedApplication", fn() -> Obj) }
}

pub fn workspace() -> Obj {
    // SAFETY: a class method of NSWorkspace with this type
    unsafe { msg!(class(c"NSWorkspace"), c"sharedWorkspace", fn() -> Obj) }
}

/// The user's settings
pub fn defaults() -> Obj {
    // SAFETY: a class method of NSUserDefaults with this type
    unsafe { msg!(class(c"NSUserDefaults"), c"standardUserDefaults", fn() -> Obj) }
}
