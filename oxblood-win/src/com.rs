//! Calling COM objects.
//!
//! An interface is a type from [`interface!`], which stands for the object behind the pointer. [`Com`] owns one count of
//! it. Methods take other objects as `&T` or `Option<&T>`, and write new ones into an `Option<Com<T>>`.

use std::ffi::c_void;
use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;
use std::ptr::NonNull;

/// Written as one number with the digits as in the headers: `Guid::new(0x50c83a1c_e072_4c48_87b0_3630fa36a6d0)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Guid {
    a: u32,
    b: u16,
    c: u16,
    d: [u8; 8],
}

const _: () = assert!(size_of::<Guid>() == 16);

impl Guid {
    pub const fn new(digits: u128) -> Self {
        Self {
            a: (digits >> 96) as u32,
            b: (digits >> 80) as u16,
            c: (digits >> 64) as u16,
            d: (digits as u64).to_be_bytes(),
        }
    }
}

/// A call that failed, with its `HRESULT`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    pub code: u32,
    pub what: &'static str,
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} failed with {:#010x}", self.what, self.code)
    }
}

impl std::error::Error for Failed {}

pub fn check(code: i32, what: &'static str) -> Result<(), Failed> {
    if code < 0 { Err(Failed { code: code as u32, what }) } else { Ok(()) }
}

/// Stands for an object of one interface. Implement it with [`interface!`].
///
/// # Safety
///
/// `Self` is `repr(C)` and holds only the pointer to the methods, of which the first three are those of `IUnknown`, and
/// `IID` is the interface's.
pub unsafe trait Interface: Sized {
    const IID: Guid;
}

/// The address of method `n` of an object.
///
/// # Safety
///
/// The object's interface has more than `n` methods, and `F` is the type of that one: an `unsafe extern "system" fn` whose
/// first argument is the object.
#[inline]
pub unsafe fn slot<T: Interface, F: Copy>(object: &T, n: usize) -> F {
    const { assert!(size_of::<T>() == size_of::<usize>() && size_of::<F>() == size_of::<usize>()) }
    // SAFETY: an `Interface` starts with the pointer to its methods, and the caller answers for `n` and `F`
    unsafe {
        let methods = *(&raw const *object).cast::<*const F>();
        *methods.add(n)
    }
}

/// Types for interfaces with the methods in use. The number is the method's place in the whole table, with those of
/// `IUnknown` and of all the interfaces it inherits from. Results that are `HRESULT`s are `i32`, for [`check`].
///
/// A method is `safe fn` when nothing that safe code passes to it can break memory, as in `extern` blocks.
///
/// ```ignore
/// interface! {
///     /// `ID3D12Fence`
///     pub Fence(0x0a753dcf_c4d8_4b91_adf6_be5a60d95a76) {
///         8 safe fn completed() -> u64;
///         9 unsafe fn event_at(value: u64, event: Handle) -> i32;
///     }
/// }
/// ```
macro_rules! interface {
    ($($(#[$about:meta])* $vis:vis $name:ident($iid:expr) {
        $($(#[$doc:meta])* $n:literal $safety:tt fn $method:ident($($arg:ident: $type:ty),* $(,)?) $(-> $out:ty)?;)*
    })*) => {
        $($(#[$about])*
        #[repr(C)]
        $vis struct $name {
            methods: *const std::ffi::c_void,
        }

        // SAFETY: laid out as the trait asks, and the id is from the system's headers
        unsafe impl $crate::com::Interface for $name {
            const IID: $crate::com::Guid = $crate::com::Guid::new($iid);
        }

        #[allow(clippy::too_many_arguments, reason = "the system's")]
        impl $name {
            $($crate::com::interface!(@method $safety $(#[$doc])* $n $method($($arg: $type),*) ($($out)?));)*
        })*
    };
    (@method safe $(#[$doc:meta])* $n:literal $method:ident($($arg:ident: $type:ty),*) ($($out:ty)?)) => {
        $(#[$doc])*
        #[inline]
        pub fn $method(&self $(, $arg: $type)*) $(-> $out)? {
            // SAFETY: this is the method's number and type, and it's fine with any arguments
            unsafe {
                $crate::com::slot::<_, unsafe extern "system" fn(&Self $(, $type)*) $(-> $out)?>(self, $n)(self $(, $arg)*)
            }
        }
    };
    (@method unsafe $(#[$doc:meta])* $n:literal $method:ident($($arg:ident: $type:ty),*) ($($out:ty)?)) => {
        $(#[$doc])*
        /// # Safety
        ///
        /// Pointers and handles have to be what the system's documentation asks for.
        #[inline]
        pub unsafe fn $method(&self $(, $arg: $type)*) $(-> $out)? {
            // SAFETY: this is the method's number and type, and the caller answers for the arguments
            unsafe {
                $crate::com::slot::<_, unsafe extern "system" fn(&Self $(, $type)*) $(-> $out)?>(self, $n)(self $(, $arg)*)
            }
        }
    };
}
pub(crate) use interface;

/// One count of an object, released with it. `Option<Com<T>>` is one nullable pointer, as C has it.
#[repr(transparent)]
pub struct Com<T: Interface> {
    object: NonNull<T>,
    owns: PhantomData<T>,
}

impl<T: Interface> Com<T> {
    /// Takes over the count that comes with a pointer. `None` for null.
    ///
    /// # Safety
    ///
    /// It's null or an object of this interface, and the caller has a count of it to give away.
    pub unsafe fn from_raw(object: *mut c_void) -> Option<Self> {
        NonNull::new(object.cast()).map(|object| Self { object, owns: PhantomData })
    }

    /// For calls that are told which interface to make: they get its id and where to write the object.
    ///
    /// # Safety
    ///
    /// If `make` returns no failure it has written an object of the interface with this id, or null.
    #[inline]
    pub unsafe fn make(
        what: &'static str,
        make: impl FnOnce(&'static Guid, *mut *mut c_void) -> i32,
    ) -> Result<Self, Failed> {
        Self::get(what, |out| make(const { &T::IID }, (&raw mut *out).cast()))
    }

    /// For calls that write an object of a fixed interface. No object in spite of success is a failure too: `E_POINTER`.
    #[inline]
    pub fn get(what: &'static str, get: impl FnOnce(&mut Option<Self>) -> i32) -> Result<Self, Failed> {
        let mut out = None;
        check(get(&mut out), what)?;
        out.ok_or(Failed { code: 0x80004003, what })
    }

    /// The same object as another interface.
    pub fn query<U: Interface>(&self, what: &'static str) -> Result<Com<U>, Failed> {
        type Query<T> = unsafe extern "system" fn(&T, &Guid, *mut *mut c_void) -> i32;
        // SAFETY: method 0 of every object, and it writes an object of the interface it's asked for
        unsafe { Com::make(what, |iid, out| slot::<T, Query<T>>(self, 0)(self, iid, out)) }
    }

    /// Lends the pointer, which is good for as long as something has a count.
    pub fn as_raw(&self) -> *mut c_void {
        self.object.as_ptr().cast()
    }

    /// Gives the count away.
    pub fn into_raw(self) -> *mut c_void {
        std::mem::ManuallyDrop::new(self).as_raw()
    }
}

impl<T: Interface> Deref for Com<T> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &T {
        // SAFETY: the object lives as long as our count of it, and nothing in Rust changes it
        unsafe { self.object.as_ref() }
    }
}

impl<T: Interface> Clone for Com<T> {
    fn clone(&self) -> Self {
        // SAFETY: method 1 of every object, `AddRef`. The new count is the clone's.
        unsafe { slot::<T, unsafe extern "system" fn(&T) -> u32>(self, 1)(self) };
        Self { ..*self }
    }
}

impl<T: Interface> Drop for Com<T> {
    fn drop(&mut self) {
        // SAFETY: method 2 of every object, `Release`, for the count that's ours. Nobody uses it through us anymore.
        unsafe { slot::<T, unsafe extern "system" fn(*mut T) -> u32>(self, 2)(self.object.as_ptr()) };
    }
}

impl<T: Interface> fmt::Debug for Com<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Com({:p})", self.object)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    interface! {
        Counted(0x00000000_0000_0000_c000_000000000046) {
            3 safe fn count() -> u32;
        }
    }

    #[repr(C)]
    struct Object {
        methods: *const [usize; 4],
        count: std::cell::Cell<u32>,
    }

    unsafe extern "system" fn query(this: &Object, iid: &Guid, out: *mut *mut c_void) -> i32 {
        let known = *iid == Counted::IID;
        // SAFETY: `Com::query` passes room for one pointer
        unsafe { *out = if known { (&raw const *this).cast_mut().cast() } else { std::ptr::null_mut() } };
        if !known {
            return 0x80004002u32 as i32;
        }
        this.count.set(this.count.get() + 1);
        0
    }

    unsafe extern "system" fn add_ref(this: &Object) -> u32 {
        this.count.set(this.count.get() + 1);
        this.count.get()
    }

    unsafe extern "system" fn release(this: &Object) -> u32 {
        this.count.set(this.count.get() - 1);
        this.count.get()
    }

    unsafe extern "system" fn count(this: &Object) -> u32 {
        this.count.get()
    }

    interface! {
        Other(0x00000000_0000_0000_c000_000000000047) {}
    }

    #[test]
    fn counts_and_asks() {
        let methods = [
            query as *const () as usize,
            add_ref as *const () as usize,
            release as *const () as usize,
            count as *const () as usize,
        ];
        let object = Object { methods: &methods, count: 1.into() };
        // SAFETY: it has the four methods of `Counted` and one count, and outlives the pointers
        let first = unsafe { Com::<Counted>::from_raw((&raw const object).cast_mut().cast()) }.unwrap();
        assert_eq!(first.count(), 1);
        let second = first.clone();
        assert_eq!(first.count(), 2);
        let third = first.query::<Counted>("again").unwrap();
        assert_eq!(third.count(), 3);
        assert_eq!(first.query::<Other>("other").unwrap_err(), Failed { code: 0x80004002, what: "other" });
        drop((second, third));
        assert_eq!(first.count(), 1);
        drop(first);
        assert_eq!(object.count.get(), 0);
    }

    #[test]
    fn reads_ids_as_the_headers_write_them() {
        let id = Guid::new(0x50c83a1c_e072_4c48_87b0_3630fa36a6d0);
        assert_eq!(
            (id.a, id.b, id.c, id.d),
            (0x50c83a1c, 0xe072, 0x4c48, [0x87, 0xb0, 0x36, 0x30, 0xfa, 0x36, 0xa6, 0xd0])
        );
    }
}
