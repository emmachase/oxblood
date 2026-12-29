//! Talking to the compositor through libwayland. Every event of every object goes through one callback, which only
//! writes it down. The window reads them afterwards as plain values, so nothing here is called back into.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::marker::PhantomData;
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd, RawFd};
use std::ptr;
use std::rc::Rc;
use std::sync::LazyLock;

use super::protocols::{Message, Protocol, protocols};
use super::{Failed, function, library};
use crate::sys::Library;

/// Tells objects apart. Never followed.
pub(super) type Id = *mut c_void;

/// An object of the connection, or none. It can't be copied, and [`Wire::end`] and [`Wire::forget`] leave none in its place,
/// so one that's there is alive.
#[derive(Debug)]
pub(super) struct Object(Id);

impl Object {
    pub(super) const NONE: Self = Self(ptr::null_mut());

    pub(super) fn is_none(&self) -> bool {
        self.0.is_null()
    }

    pub(super) fn is_some(&self) -> bool {
        !self.is_none()
    }

    pub(super) fn id(&self) -> Id {
        self.0
    }
}

/// `wl_argument`: a number, an object, a text or a file.
#[derive(Clone, Copy)]
#[repr(C)]
pub(super) union Argument<'a> {
    int: i32,
    uint: u32,
    pointer: *const c_void,
    lives: PhantomData<&'a c_void>,
}

/// No object, or the place of the one that the request makes.
pub(super) const NULL: Argument<'static> = Argument { pointer: ptr::null() };

impl Argument<'_> {
    /// # Safety
    ///
    /// It has to be an object of the connection that's alive until the request is sent.
    pub(super) unsafe fn foreign(object: Id) -> Self {
        Self { pointer: object }
    }
}

impl From<i32> for Argument<'_> {
    fn from(int: i32) -> Self {
        Self { int }
    }
}

impl From<u32> for Argument<'_> {
    fn from(uint: u32) -> Self {
        Self { uint }
    }
}

impl<'a> From<&'a Object> for Argument<'a> {
    fn from(object: &'a Object) -> Self {
        Self { pointer: object.0 }
    }
}

impl<'a> From<&'a CStr> for Argument<'a> {
    fn from(text: &'a CStr) -> Self {
        Self { pointer: text.as_ptr().cast() }
    }
}

impl<'a> From<BorrowedFd<'a>> for Argument<'a> {
    fn from(file: BorrowedFd<'a>) -> Self {
        Self { int: file.as_raw_fd() }
    }
}

/// For C, whose texts end at the first zero. What a user can put into a title can have some, so they're left out.
pub(super) fn c_text(text: &str) -> CString {
    CString::new(text.replace('\0', "")).expect("all zeros were taken out")
}

/// An event as it came.
pub(super) struct Incoming {
    pub(super) from: Id,
    pub(super) op: u32,
    /// Numbers and objects as they are, fixed-point ones not converted. Null for what's in the fields below.
    args: [Id; 8],
    /// Its file, which is closed if nobody takes it
    pub(super) file: Option<OwnedFd>,
    /// What its string or array says. No event we use has two.
    pub(super) data: Vec<u8>,
}

impl Incoming {
    pub(super) fn int(&self, i: usize) -> i32 {
        self.uint(i) as i32
    }

    pub(super) fn uint(&self, i: usize) -> u32 {
        self.args[i].addr() as u32
    }

    pub(super) fn fixed(&self, i: usize) -> f32 {
        self.int(i) as f32 / 256.0
    }

    pub(super) fn id(&self, i: usize) -> Id {
        self.args[i]
    }

    pub(super) fn text(&self) -> String {
        // Strings come with their zero
        let end = self.data.len().saturating_sub(1);
        String::from_utf8_lossy(&self.data[..end]).into_owned()
    }

    /// The object that the event made. Only the first call has it.
    pub(super) fn made(&mut self, i: usize) -> Object {
        Object(std::mem::replace(&mut self.args[i], ptr::null_mut()))
    }
}

/// `wl_interface`
#[repr(C)]
pub(super) struct Interface {
    name: *const c_char,
    version: c_int,
    request_count: c_int,
    requests: *const RawMessage,
    event_count: c_int,
    events: *const RawMessage,
}

// SAFETY: it and what it points to are never changed or freed, both in our tables and in libwayland's
unsafe impl Sync for Interface {}
// SAFETY: the same
unsafe impl Send for Interface {}

/// `wl_message`
#[repr(C)]
pub(super) struct RawMessage {
    name: *const c_char,
    signature: *const c_char,
    types: &'static [Option<&'static Interface>; 16],
}

/// The types of objects only matter for events that make some, and none of ours do, so all messages share this.
static NO_TYPES: [Option<&Interface>; 16] = [None; 16];

/// libwayland's tables for `list`, with the name of each. They stay in memory, since proxies point to them.
pub(super) fn interfaces(list: &[Protocol]) -> Vec<(&'static str, Interface)> {
    list.iter()
        .map(|p| {
            let interface = Interface {
                name: leaked(p.name),
                version: p.version as c_int,
                request_count: p.requests.len() as c_int,
                requests: raw_messages(&p.requests),
                event_count: p.events.len() as c_int,
                events: raw_messages(&p.events),
            };
            (p.name, interface)
        })
        .collect()
}

fn raw_messages(list: &[Message]) -> *const RawMessage {
    let raw =
        list.iter().map(|m| RawMessage { name: leaked(m.name), signature: leaked(m.signature), types: &NO_TYPES });
    raw.collect::<Vec<_>>().leak().as_ptr()
}

fn leaked(text: &str) -> *const c_char {
    CString::new(text).expect("names in protocols have no zeros").into_raw()
}

/// Built for the first connection, and the same for all.
static OURS: LazyLock<Vec<(&'static str, Interface)>> = LazyLock::new(|| interfaces(&protocols()));

/// `wl_array`
#[repr(C)]
struct Array {
    size: usize,
    room: usize,
    data: *const u8,
}

pub(super) type Dispatcher =
    unsafe extern "C" fn(*const c_void, Id, u32, *const RawMessage, *const Argument<'static>) -> c_int;
pub(super) type AddDispatcher = unsafe extern "C" fn(Id, Dispatcher, *const c_void, *mut c_void) -> c_int;
pub(super) type Marshal = unsafe extern "C" fn(Id, u32, *const Interface, u32, u32, *mut Argument<'_>) -> Id;

/// The functions of libwayland-client.
pub(super) struct Client {
    pub(super) library: Library,
    pub(super) marshal: Marshal,
    pub(super) destroy: unsafe extern "C" fn(Id),
    pub(super) version: unsafe extern "C" fn(Id) -> u32,
    pub(super) add_dispatcher: AddDispatcher,
    pub(super) dispatch_pending: unsafe extern "C" fn(Id) -> c_int,
    pub(super) prepare_read: unsafe extern "C" fn(Id) -> c_int,
    pub(super) read_events: unsafe extern "C" fn(Id) -> c_int,
    pub(super) cancel_read: unsafe extern "C" fn(Id),
    pub(super) flush: unsafe extern "C" fn(Id) -> c_int,
    pub(super) roundtrip: unsafe extern "C" fn(Id) -> c_int,
    pub(super) disconnect: unsafe extern "C" fn(Id),
}

impl Client {
    fn load(library: Library) -> Result<Self, Failed> {
        // SAFETY: the types are those in wayland-client-core.h
        unsafe {
            Ok(Self {
                library,
                marshal: function(library, c"wl_proxy_marshal_array_flags")?,
                destroy: function(library, c"wl_proxy_destroy")?,
                version: function(library, c"wl_proxy_get_version")?,
                add_dispatcher: function(library, c"wl_proxy_add_dispatcher")?,
                dispatch_pending: function(library, c"wl_display_dispatch_pending")?,
                prepare_read: function(library, c"wl_display_prepare_read")?,
                read_events: function(library, c"wl_display_read_events")?,
                cancel_read: function(library, c"wl_display_cancel_read")?,
                flush: function(library, c"wl_display_flush")?,
                roundtrip: function(library, c"wl_display_roundtrip")?,
                disconnect: function(library, c"wl_display_disconnect")?,
            })
        }
    }
}

/// What the callback writes to. libwayland has its address, so it lives in an `Rc` that the connection keeps, and is only
/// ever borrowed shared.
struct Log {
    events: RefCell<VecDeque<Incoming>>,
    add_dispatcher: AddDispatcher,
}

/// The connection.
pub(super) struct Wire {
    client: Client,
    display: Object,
    pub(super) registry: Object,
    pub(super) fd: RawFd,
    log: Rc<Log>,
}

const LOST: &str = "The connection to the compositor broke";

fn lost() -> Failed {
    Failed { why: LOST.into() }
}

/// Opens the connection and asks for the registry, whose answers are among the first events.
pub(super) fn connect() -> Result<Wire, Failed> {
    let client = Client::load(library(c"libwayland-client.so.0")?)?;
    type Connect = unsafe extern "C" fn(*const c_char) -> Id;
    type GetFd = unsafe extern "C" fn(Id) -> c_int;
    // SAFETY: the types are those in wayland-client-core.h
    let (connect, get_fd): (Connect, GetFd) =
        unsafe { (function(client.library, c"wl_display_connect")?, function(client.library, c"wl_display_get_fd")?) };
    // SAFETY: without a name it takes the one in the environment
    let display = unsafe { connect(ptr::null()) };
    if display.is_null() {
        return Err(Failed { why: "There's no Wayland compositor to connect to".into() });
    }
    // SAFETY: the display was just connected
    let fd = unsafe { get_fd(display) };
    let mut wire = Wire::new(client, display, fd);
    // wl_display.get_registry
    wire.registry = wire.make(&wire.display, 1, "wl_registry", 1, args![NULL])?;
    Ok(wire)
}

impl Wire {
    pub(super) fn new(client: Client, display: Id, fd: RawFd) -> Self {
        let log = Rc::new(Log { events: RefCell::default(), add_dispatcher: client.add_dispatcher });
        Self { client, display: Object(display), registry: Object::NONE, fd, log }
    }

    pub(super) fn display(&self) -> Id {
        self.display.0
    }

    /// The table of an interface, ours or one of libwayland's.
    fn interface(&self, name: &str) -> Result<&'static Interface, Failed> {
        if let Some((_, interface)) = OURS.iter().find(|(n, _)| *n == name) {
            return Ok(interface);
        }
        let symbol = CString::new(format!("{name}_interface")).expect("names of interfaces have no zeros");
        let table = self.client.library.address(&symbol).ok_or_else(|| super::too_old(&symbol))?;
        // SAFETY: what libwayland exports under such a name is a `wl_interface` that never changes
        Ok(unsafe { &*table.cast::<Interface>() })
    }

    /// Sends a request. Does nothing for no object, like the parts of a window that's hidden.
    pub(super) fn send(&self, to: &Object, op: u32, args: &mut [Argument<'_>]) {
        if to.is_some() {
            // SAFETY: the object is alive, and the arguments are what the protocol has for this request
            unsafe { (self.client.marshal)(to.0, op, ptr::null(), 0, 0, args.as_mut_ptr()) };
        }
    }

    /// Sends a request with a text as its last argument.
    pub(super) fn say(&self, to: &Object, op: u32, first: &[Argument<'_>], text: &str) {
        let text = c_text(text);
        let mut args = first.to_vec();
        args.push(text.as_c_str().into());
        self.send(to, op, &mut args);
    }

    /// Sends a request that makes an object, [`NULL`] in its place among the arguments, and listens to it.
    pub(super) fn make(
        &self,
        to: &Object,
        op: u32,
        interface: &str,
        version: u32,
        args: &mut [Argument<'_>],
    ) -> Result<Object, Failed> {
        self.make_from(to, op, self.interface(interface)?, version, args)
    }

    fn make_from(
        &self,
        to: &Object,
        op: u32,
        interface: &'static Interface,
        version: u32,
        args: &mut [Argument<'_>],
    ) -> Result<Object, Failed> {
        // Nothing that makes objects is ever sent to a missing one
        debug_assert!(to.is_some());
        // SAFETY: as in `send`. It writes the new object into the arguments, which nobody reads afterwards.
        let made = unsafe { (self.client.marshal)(to.0, op, interface, version, 0, args.as_mut_ptr()) };
        if made.is_null() {
            return Err(lost());
        }
        // SAFETY: the object was just made
        unsafe { listen(&self.log, made) };
        Ok(Object(made))
    }

    /// Sends an object's destroying request, `op`, and forgets it here. Does nothing for none.
    pub(super) fn end(&self, object: &mut Object, op: u32) {
        const DESTROY: u32 = 1;
        if object.is_some() {
            // SAFETY: the object is alive, and after this nobody has it. The request has no arguments.
            unsafe { (self.client.marshal)(object.0, op, ptr::null(), 0, DESTROY, args![NULL].as_mut_ptr()) };
        }
        *object = Object::NONE;
    }

    /// Forgets an object that the compositor already destroyed or that has no request for it.
    pub(super) fn forget(&self, object: &mut Object) {
        if object.is_some() {
            // SAFETY: the object is alive, and after this nobody has it
            unsafe { (self.client.destroy)(object.0) };
        }
        *object = Object::NONE;
    }

    /// The version an object was made with, which what it makes has too.
    pub(super) fn version_of(&self, object: &Object) -> u32 {
        if object.is_none() {
            return 0;
        }
        // SAFETY: the object is alive
        unsafe { (self.client.version)(object.0) }
    }

    /// Takes a global the registry offered, at most in version `most`.
    pub(super) fn bind(&self, name: u32, interface: &str, offered: u32, most: u32) -> Result<Object, Failed> {
        let table = self.interface(interface)?;
        let version = offered.min(most).min(table.version as u32);
        // SAFETY: names in tables end with a zero and are never freed
        let c_name = unsafe { CStr::from_ptr(table.name) };
        self.make_from(&self.registry, 0, table, version, args![name, c_name, version, NULL])
    }

    /// Sends what's waiting. False when the socket is full, then it has to be tried again once it can be written to.
    pub(super) fn flush(&self) -> bool {
        // SAFETY: the display is connected until `drop`
        unsafe { (self.client.flush)(self.display.0) >= 0 }
    }

    /// Waits until everything sent so far was answered.
    pub(super) fn roundtrip(&self) -> Result<(), Failed> {
        // SAFETY: the display is connected until `drop`
        if unsafe { (self.client.roundtrip)(self.display.0) } < 0 { Err(lost()) } else { Ok(()) }
    }

    /// Gets ready to sleep. False when there are events already, which [`Wire::take_in`] is for.
    /// After true comes [`Wire::finish_read`].
    pub(super) fn prepare_read(&self) -> bool {
        // SAFETY: the display is connected until `drop`
        unsafe { (self.client.prepare_read)(self.display.0) == 0 }
    }

    pub(super) fn finish_read(&self, readable: bool) -> Result<(), Failed> {
        if !readable {
            // SAFETY: the display is connected, and `prepare_read` came before
            unsafe { (self.client.cancel_read)(self.display.0) };
            return Ok(());
        }
        // SAFETY: the same
        if unsafe { (self.client.read_events)(self.display.0) } < 0 { Err(lost()) } else { Ok(()) }
    }

    /// Writes down everything that came in for [`Wire::next`], without waiting.
    pub(super) fn take_in(&self) -> Result<(), Failed> {
        // SAFETY: the display is connected until `drop`
        if unsafe { (self.client.dispatch_pending)(self.display.0) } < 0 { Err(lost()) } else { Ok(()) }
    }

    /// The oldest event that nobody has seen yet.
    pub(super) fn next(&self) -> Option<Incoming> {
        self.log.events.borrow_mut().pop_front()
    }
}

impl Drop for Wire {
    fn drop(&mut self) {
        // SAFETY: nobody uses the connection anymore. The log goes after this, when nothing can call back.
        unsafe { (self.client.disconnect)(self.display.0) };
    }
}

/// # Safety
///
/// The object has to be alive and of the connection that keeps the log.
unsafe fn listen(log: &Rc<Log>, object: Id) {
    // SAFETY: the callback has the type libwayland wants, and the log outlives the connection
    unsafe { (log.add_dispatcher)(object, write_down, Rc::as_ptr(log).cast(), ptr::null_mut()) };
}

/// Called by libwayland for every event, with what [`listen`] gave it as `log`.
unsafe extern "C" fn write_down(
    log: *const c_void,
    from: Id,
    op: u32,
    message: *const RawMessage,
    given: *const Argument<'static>,
) -> c_int {
    // SAFETY: the log lives as long as the connection and is only borrowed shared. The message is in one of the tables.
    let (own, signature) = unsafe { (&*log.cast::<Log>(), CStr::from_ptr((*message).signature)) };
    let mut event = Incoming { from, op, args: [ptr::null_mut(); 8], file: None, data: Vec::new() };
    // A `?` or the version since when it's there is no argument
    let kinds = signature.to_bytes().iter().filter(|c| **c != b'?' && !c.is_ascii_digit());
    for (i, kind) in kinds.enumerate() {
        // SAFETY: there's an argument for every letter of the signature, which says what it is
        let word = unsafe {
            let value = *given.add(i);
            match kind {
                b's' => {
                    if !value.pointer.is_null() {
                        event.data = CStr::from_ptr(value.pointer.cast()).to_bytes_with_nul().to_vec();
                    }
                    ptr::null_mut()
                }
                b'a' => {
                    let array = &*value.pointer.cast::<Array>();
                    if array.size > 0 {
                        event.data = std::slice::from_raw_parts(array.data, array.size).to_vec();
                    }
                    ptr::null_mut()
                }
                b'h' => {
                    event.file = Some(OwnedFd::from_raw_fd(value.int));
                    ptr::null_mut()
                }
                b'n' => {
                    // Its first events come right after this one, before anyone reads the log
                    let made = value.pointer.cast_mut();
                    (own.add_dispatcher)(made, write_down, log, ptr::null_mut());
                    made
                }
                b'o' => value.pointer.cast_mut(),
                _ => ptr::without_provenance_mut(value.uint as usize),
            }
        };
        if let Some(slot) = event.args.get_mut(i) {
            *slot = word;
        }
    }
    own.events.borrow_mut().push_back(event);
    0
}
