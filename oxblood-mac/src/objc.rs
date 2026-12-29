//! Sending messages to Objective-C objects, and who owns them.
//!
//! What a method returns whose name begins with `alloc`, `new`, `copy` or `mutableCopy` belongs to the caller: ask for
//! it as `Option<Id>`. Everything else is an [`Obj`], which lives at least until the [`Pool`] is dropped, and
//! [`Id::keep`] keeps it longer. The same goes for functions of Core Foundation with `Create` or `Copy` in their name
//! and [`Cf`].

use std::ffi::{CStr, c_char, c_void};
use std::marker::PhantomData;
use std::ops::Deref;
use std::ptr::{NonNull, null_mut};
use std::sync::atomic::{AtomicPtr, Ordering};

#[cfg_attr(target_os = "macos", link(name = "objc"))]
unsafe extern "C" {
    /// Only the address counts, see [`msg!`].
    pub(crate) fn objc_msgSend();
    fn objc_getClass(name: *const c_char) -> Obj;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

#[cfg_attr(target_os = "macos", link(name = "CoreFoundation", kind = "framework"))]
unsafe extern "C" {
    fn CFRetain(object: *const c_void) -> *const c_void;
    fn CFRelease(object: *const c_void);
}

// Strings and pools are Foundation's, whoever else is linked
#[cfg_attr(target_os = "macos", link(name = "Foundation", kind = "framework"))]
unsafe extern "C" {}

/// An object or a class, or nil. It doesn't keep the object. A message to nil does nothing and answers 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub(crate) struct Obj(pub(crate) *mut c_void);

impl Obj {
    pub(crate) const NIL: Self = Self(null_mut());

    pub(crate) fn is_nil(self) -> bool {
        self.0.is_null()
    }
}

/// An object that is kept, and released when this is dropped. `Option<Id>` is laid out as the pointer, with `None` as
/// nil, so methods and functions can return and take it.
#[derive(Debug, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub(crate) struct Id(NonNull<c_void>);

impl Id {
    /// Keeps an object that belongs to someone else. `None` for nil.
    ///
    /// # Safety
    ///
    /// It has to be nil or an object that still exists.
    pub(crate) unsafe fn keep(object: Obj) -> Option<Self> {
        // SAFETY: it exists, so it can be retained, and `retain` returns the object itself
        unsafe { msg!(object, c"retain", fn() -> Option<Id>) }
    }
}

impl Clone for Id {
    fn clone(&self) -> Self {
        // SAFETY: this one keeps it
        unsafe { msg!(self, c"retain", fn() -> Option<Id>) }.expect("retain returns the object")
    }
}

impl Drop for Id {
    fn drop(&mut self) {
        // SAFETY: this one's count is given back, and nobody uses it afterwards
        unsafe { msg!(&*self, c"release", fn()) }
    }
}

/// What a message can be sent to.
pub(crate) trait Receiver {
    fn obj(&self) -> Obj;
}

impl Receiver for Obj {
    fn obj(&self) -> Obj {
        *self
    }
}

impl Receiver for Id {
    fn obj(&self) -> Obj {
        Obj(self.0.as_ptr())
    }
}

impl<T: Receiver> Receiver for Option<T> {
    fn obj(&self) -> Obj {
        self.as_ref().map_or(Obj::NIL, T::obj)
    }
}

impl<T: Receiver> Receiver for &T {
    fn obj(&self) -> Obj {
        (**self).obj()
    }
}

/// The name of a method, unique as an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub(crate) struct Sel(*mut c_void);

pub(crate) fn sel(name: &CStr) -> Sel {
    // SAFETY: the name ends with a zero, and the runtime copies it
    unsafe { sel_registerName(name.as_ptr()) }
}

/// A selector that is looked up at its first use.
pub(crate) struct LazySel {
    name: &'static CStr,
    found: AtomicPtr<c_void>,
}

impl LazySel {
    pub(crate) const fn new(name: &'static CStr) -> Self {
        Self { name, found: AtomicPtr::new(null_mut()) }
    }

    pub(crate) fn get(&self) -> Sel {
        // Whoever comes at the same time finds the same address, and nothing is behind it that has to be seen
        let found = self.found.load(Ordering::Relaxed);
        if !found.is_null() {
            return Sel(found);
        }
        let new = sel(self.name);
        self.found.store(new.0, Ordering::Relaxed);
        new
    }
}

/// A class by its name, or nil. A class is an object too.
pub(crate) fn class(name: &CStr) -> Obj {
    // SAFETY: the name ends with a zero
    unsafe { objc_getClass(name.as_ptr()) }
}

/// The answer of a method that returns `BOOL`, which is a `signed char` on Intel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub(crate) struct Flag(u8);

impl Flag {
    pub(crate) fn is_yes(self) -> bool {
        self.0 != 0
    }
}

/// Calls a method: `msg!(object, c"name:and:", fn(A, B) -> R, a, b)`.
///
/// It's always called as a function with the method's own types and never as one with variable arguments, which arm64
/// passes differently. The types are therefore written at every call, those of the method in the system's headers: `u64`
/// for NSUInteger, `i64` for NSInteger, `f64` for CGFloat, `bool` for a BOOL that is passed and [`Flag`] for one that
/// is returned. A literal of another size doesn't compile.
///
/// Structs can be returned up to 16 bytes. Those above, like NSRect, need another function on Intel.
///
/// # Safety
///
/// The object has to be nil or exist, and have a method of this name and these types. `Option<Id>` as the result is only
/// for methods whose result belongs to the caller.
macro_rules! msg {
    ($to:expr, $name:literal, fn($($type:ty),*) $(-> $result:ty)? $(, $arg:expr)* $(,)?) => {{
        static SEL: $crate::objc::LazySel = $crate::objc::LazySel::new($name);
        type Method = unsafe extern "C" fn($crate::objc::Obj, $crate::objc::Sel $(, $type)*) $(-> $result)?;
        $(const { assert!(size_of::<$result>() <= 16, "too big to be returned by objc_msgSend on Intel") })?
        ::std::mem::transmute::<unsafe extern "C" fn(), Method>($crate::objc::objc_msgSend)(
            $crate::objc::Receiver::obj(&$to),
            SEL.get()
            $(, $arg)*
        )
    }};
}
pub(crate) use msg;

/// Everything the system makes on the way goes when this is dropped, unless something keeps it. Pools have to be dropped
/// in reverse order, as local variables are, and by the thread that opened them.
pub(crate) struct Pool {
    token: *mut c_void,
    /// It belongs to this thread
    here: PhantomData<*mut ()>,
}

impl Pool {
    pub(crate) fn open() -> Self {
        // SAFETY: always allowed
        Self { token: unsafe { objc_autoreleasePoolPush() }, here: PhantomData }
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // SAFETY: `open` got it from the push, and it's popped once
        unsafe { objc_autoreleasePoolPop(self.token) }
    }
}

/// An object of Core Foundation, Core Text or Core Graphics that is kept, and released when this is dropped.
/// `Option<Cf>` is laid out as the pointer, so functions with `Create` or `Copy` in their name can return it.
#[derive(Debug)]
#[repr(transparent)]
pub(crate) struct Cf(NonNull<c_void>);

impl Cf {
    /// Keeps an object that belongs to someone else. `None` for null.
    ///
    /// # Safety
    ///
    /// It has to be null or an object that still exists.
    #[cfg(target_os = "macos")]
    pub(crate) unsafe fn keep(object: *const c_void) -> Option<Self> {
        let object = NonNull::new(object.cast_mut())?;
        // SAFETY: it exists
        unsafe { CFRetain(object.as_ptr()) };
        Some(Self(object))
    }

    pub(crate) fn as_ptr(&self) -> *const c_void {
        self.0.as_ptr()
    }
}

impl Clone for Cf {
    fn clone(&self) -> Self {
        // SAFETY: this one keeps it
        unsafe { CFRetain(self.as_ptr()) };
        Self(self.0)
    }
}

impl Drop for Cf {
    fn drop(&mut self) {
        // SAFETY: this one's count is given back, and nobody uses it afterwards
        unsafe { CFRelease(self.as_ptr()) }
    }
}

/// NSUTF8StringEncoding
const UTF8: u64 = 4;

/// An NSString. The text can have zeros in it.
pub(crate) struct NsString(Id);

impl NsString {
    pub(crate) fn new(text: &str) -> Self {
        // SAFETY: the types are those of NSString. What `alloc` returns belongs to `init`, which copies the bytes.
        let made = unsafe {
            let empty = msg!(class(c"NSString"), c"alloc", fn() -> Obj);
            msg!(
                empty,
                c"initWithBytes:length:encoding:",
                fn(*const u8, u64, u64) -> Option<Id>,
                text.as_ptr(),
                text.len() as u64,
                UTF8,
            )
        };
        Self(made.expect("a str is valid UTF-8"))
    }
}

impl Deref for NsString {
    type Target = Id;

    fn deref(&self) -> &Id {
        &self.0
    }
}

impl Receiver for NsString {
    fn obj(&self) -> Obj {
        self.0.obj()
    }
}

/// What an NSString says, "" for nil.
///
/// # Safety
///
/// It has to be nil or an NSString that still exists.
pub(crate) unsafe fn text_of(string: Obj) -> String {
    // SAFETY: the types are those of NSString. The bytes live as long as the pool, and are copied at once.
    unsafe {
        let at = msg!(string, c"UTF8String", fn() -> *const u8);
        if at.is_null() {
            return String::new();
        }
        let count = msg!(string, c"lengthOfBytesUsingEncoding:", fn(u64) -> u64, UTF8);
        String::from_utf8_lossy(std::slice::from_raw_parts(at, count as usize)).into_owned()
    }
}
