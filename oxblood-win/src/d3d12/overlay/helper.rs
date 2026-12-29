//! A thread that does what takes long before a drag. It begins when the pointer comes into the window: makes the shadow's
//! tile and wakes Direct2D and Windows' capturing, and keeps them. While the pointer rests on a border it captures the
//! window as Windows shows it, frame and all.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError, channel, sync_channel};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use super::super::api::{BGRA8, Box3};
use super::api::{self as dx, Library};
use super::shadow::{Blurs, Shadow, TileKey};
use super::title::Texts;
use crate::com::{Com, Guid, Interface};
use crate::win32::Hwnd;

/// How often pictures are taken out of the pool while a window is captured
const LOOK_AGAIN: Duration = Duration::from_millis(8);
/// How long the app waits for an answer, which is only over when something is wrong
const PATIENCE: Duration = Duration::from_secs(2);

/// The window as something to capture. Windows opens a connection for each of these that stays open until the program
/// ends, so there's one for a window and all its drags. It's empty until the first helper has made it.
pub(super) type SharedItem = Arc<OnceLock<Item>>;

pub(super) struct Item(Com<dx::CaptureItem>);

// SAFETY: capture items are agile, so any number of threads may use one
unsafe impl Send for Item {}
// SAFETY: as above
unsafe impl Sync for Item {}

/// What picture of the window is wanted: of this size and newer than `after`.
#[derive(Clone, Copy)]
pub(super) struct Wish {
    pub(super) w: i32,
    pub(super) h: i32,
    /// The rows at the top and at the bottom that are wanted. One from the middle comes after them.
    pub(super) top: i32,
    pub(super) bottom: i32,
    pub(super) after: u32,
    pub(super) until: Instant,
}

/// The rows of the picture, BGRA, as wide as the window without gaps, and its number.
pub(super) struct Picture {
    pub(super) pixels: Vec<u32>,
    pub(super) number: u32,
}

/// What the helper has when it's ready.
struct Ready {
    shadow: Shadow,
    texts: Option<Texts>,
}

enum Message {
    /// The window is to be captured from now on, or not any more
    Capture(bool),
    Picture(Wish, SyncSender<Option<Picture>>),
    Shadow(TileKey, SyncSender<Shadow>),
}

/// The app's side of it. The thread ends once this is dropped, and nobody waits for that.
pub(super) struct Helper {
    messages: Sender<Message>,
    ready: Receiver<Ready>,
    /// Windows can't be captured here
    broken: Arc<AtomicBool>,
    /// The last tile it made, `None` until it's ready
    pub(super) shadow: Option<Shadow>,
    /// The factories for text, which only the app's thread uses
    pub(super) texts: Option<Texts>,
}

impl Helper {
    /// Starts one for a window. `None` when that fails.
    pub(super) fn start(window: Hwnd, item: SharedItem, key: TileKey) -> Option<Self> {
        let (messages, wishes) = channel();
        let (done, ready) = sync_channel(1);
        let broken = Arc::new(AtomicBool::new(false));
        let work = {
            let broken = Arc::clone(&broken);
            move || {
                // Everything has to go before the thread leaves the runtime
                let _runtime = Runtime::enter();
                Worker::open(window, item, broken, key, &done).run(&wishes);
            }
        };
        std::thread::Builder::new().name("window drag".into()).spawn(work).ok()?;
        Some(Self { messages, ready, broken, shadow: None, texts: None })
    }

    /// Waits until it has done what it does once. False when that takes too long.
    pub(super) fn wait_ready(&mut self, patience: Duration) -> bool {
        if self.shadow.is_none()
            && let Ok(Ready { shadow, texts }) = self.ready.recv_timeout(patience)
        {
            self.shadow = Some(shadow);
            self.texts = texts;
        }
        self.shadow.is_some()
    }

    pub(super) fn is_broken(&self) -> bool {
        self.broken.load(Ordering::Acquire)
    }

    pub(super) fn capture(&self, on: bool) {
        // It's only gone when it panicked, and then answers don't come either
        let _ = self.messages.send(Message::Capture(on));
    }

    pub(super) fn picture(&self, wish: Wish) -> Option<Picture> {
        let (to, answer) = sync_channel(1);
        self.messages.send(Message::Picture(wish, to)).ok()?;
        answer.recv_timeout(PATIENCE).ok()?
    }

    /// Changes [`Helper::shadow`] to another one.
    pub(super) fn change_shadow(&mut self, key: TileKey) {
        let (to, answer) = sync_channel(1);
        if self.messages.send(Message::Shadow(key, to)).is_ok()
            && let Ok(shadow) = answer.recv_timeout(PATIENCE)
        {
            self.shadow = Some(shadow);
        }
    }
}

/// The Windows Runtime on this thread. Any thread may use what this one makes.
struct Runtime {
    leave: Option<dx::RoUninitialize>,
}

impl Runtime {
    fn enter() -> Self {
        /// `RO_INIT_MULTITHREADED`
        const MULTITHREADED: u32 = 1;
        let combase = Library::open("combase.dll");
        // SAFETY: these are the types of the functions in roapi.h
        let (enter, leave) = unsafe {
            let enter = combase.and_then(|l| l.function::<dx::RoInitialize>(c"RoInitialize"));
            (enter, combase.and_then(|l| l.function(c"RoUninitialize")))
        };
        // SAFETY: the thread is new, so nothing else was chosen for it
        let inside = enter.is_some_and(|enter| unsafe { enter(MULTITHREADED) } >= 0);
        Self { leave: leave.filter(|_| inside) }
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        if let Some(leave) = self.leave {
            // SAFETY: this thread entered it, and everything it made was dropped before
            unsafe { leave() };
        }
    }
}

/// COM ends with the last thread that uses it, and what Windows still does for a capture at that time would crash. So it
/// stays, from the first helper on.
fn keep_com() {
    // SAFETY: this is the type of the function in combaseapi.h
    let keep: Option<dx::CoIncrementMTAUsage> =
        unsafe { Library::open("combase.dll").and_then(|l| l.function(c"CoIncrementMTAUsage")) };
    if let Some(keep) = keep {
        // SAFETY: it writes a number that nobody needs, because it's never taken back
        unsafe { keep(&mut 0) };
    }
}

/// The factory of a class of the Windows Runtime.
fn factory_of<T: Interface>(name: &str) -> Option<Com<T>> {
    let combase = Library::open("combase.dll")?;
    let name: Vec<u16> = name.encode_utf16().collect();
    // SAFETY: these are the types of the functions in winstring.h and roapi.h. The name is as long as it says, and it's
    // freed once. The factory is of the interface that's asked for.
    unsafe {
        let make_string: dx::WindowsCreateString = combase.function(c"WindowsCreateString")?;
        let drop_string: dx::WindowsDeleteString = combase.function(c"WindowsDeleteString")?;
        let get: dx::RoGetActivationFactory = combase.function(c"RoGetActivationFactory")?;
        let mut text = std::ptr::null_mut();
        if make_string(name.as_ptr(), name.len() as u32, &mut text) < 0 {
            return None;
        }
        let factory = Com::make("RoGetActivationFactory", |iid: &Guid, out| get(text, iid, out)).ok();
        drop_string(text);
        factory
    }
}

/// `None` when the window can't be captured.
fn capture_item(window: Hwnd) -> Option<Item> {
    let items: Com<dx::CaptureItemInterop> = factory_of("Windows.Graphics.Capture.GraphicsCaptureItem")?;
    // SAFETY: it writes an item of the interface it's asked for
    let item = unsafe { Com::make("CreateForWindow", |iid, out| items.create_for_window(window, iid, out)) };
    item.ok().map(Item)
}

/// The helper's side of it.
struct Worker {
    grab: Grab,
    item: SharedItem,
    broken: Arc<AtomicBool>,
    blurs: Blurs,
}

impl Worker {
    fn open(window: Hwnd, item: SharedItem, broken: Arc<AtomicBool>, key: TileKey, ready: &SyncSender<Ready>) -> Self {
        if item.get().is_none() {
            keep_com();
            if let Some(made) = capture_item(window) {
                // No other helper of this window has made one meanwhile, because there's one at a time
                let _ = item.set(made);
            }
        }
        broken.store(item.get().is_none(), Ordering::Release);
        let mut blurs = Blurs::new(key);
        let shadow = blurs.shadow(key);
        let texts = Texts::open();
        // Failing here doesn't matter, it's tried again when it's needed
        let grab = Grab { devices: Devices::open(), capture: None };
        // Only fails when nobody needs it anymore
        let _ = ready.send(Ready { shadow, texts });
        Self { grab, item, broken, blurs }
    }

    fn run(mut self, messages: &Receiver<Message>) {
        let mut wanted = false;
        loop {
            // Only the last word on capturing counts, so all that's there is read before anything is done
            let message = match messages.try_recv() {
                Ok(message) => message,
                Err(TryRecvError::Disconnected) => return,
                Err(TryRecvError::Empty) => {
                    self.follow(wanted);
                    let next = match &mut self.grab.capture {
                        // Pictures wait in the pool, and it has room for two, so they're taken out all the time
                        Some(capture) => match messages.recv_timeout(LOOK_AGAIN) {
                            Err(RecvTimeoutError::Timeout) => {
                                capture.take_newest();
                                continue;
                            }
                            next => next.ok(),
                        },
                        // With nothing to capture it sleeps until there's something to do
                        None => messages.recv().ok(),
                    };
                    match next {
                        Some(message) => message,
                        None => return,
                    }
                }
            };
            // Nobody waits for an answer that comes too late
            match message {
                Message::Capture(on) => wanted = on,
                Message::Picture(wish, to) => {
                    self.follow(wanted);
                    let picture = self.item.get().and_then(|item| self.grab.picture(&item.0, wish));
                    let _ = to.send(picture);
                }
                Message::Shadow(key, to) => {
                    let _ = to.send(self.blurs.shadow(key));
                }
            }
        }
    }

    /// Begins or ends to capture, as it's wanted.
    fn follow(&mut self, wanted: bool) {
        if !wanted {
            self.grab.capture = None;
        } else if self.grab.capture.is_none()
            && !self.broken.load(Ordering::Relaxed)
            && let Some(item) = self.item.get()
            && !self.grab.start(&item.0, None)
        {
            self.broken.store(true, Ordering::Release);
        }
    }
}

/// The device Windows puts pictures into the pool with. Making it takes most of a start, so it stays.
struct Devices {
    for_windows: Com<dx::RtDevice>,
    context: Com<dx::Context11>,
    device: Com<dx::Device11>,
}

impl Devices {
    fn open() -> Option<Self> {
        /// `D3D_DRIVER_TYPE_HARDWARE`
        const HARDWARE: u32 = 1;
        /// `D3D11_CREATE_DEVICE_BGRA_SUPPORT`
        const BGRA: u32 = 0x20;
        const SDK: u32 = 7;
        let d3d11 = Library::open("d3d11.dll")?;
        // SAFETY: these are the types of the functions in d3d11.h and windows.graphics.directx.direct3d11.interop.h
        let (create, wrap): (dx::D3D11CreateDevice, dx::CreateDirect3D11DeviceFromDXGIDevice) = unsafe {
            (d3d11.function(c"D3D11CreateDevice")?, d3d11.function(c"CreateDirect3D11DeviceFromDXGIDevice")?)
        };
        let (none, mut context) = (std::ptr::null_mut(), None);
        let device = Com::get("D3D11CreateDevice", |out| {
            // SAFETY: null is any adapter, no module, the usual levels and no interest in the one that's chosen
            unsafe {
                create(none, HARDWARE, none, BGRA, std::ptr::null(), 0, SDK, out, std::ptr::null_mut(), &mut context)
            }
        });
        let device = device.ok()?;
        // Windows uses it on another thread
        device.query::<dx::Multithread>("ID3D11Multithread").ok()?.set_multithread_protected(1);
        let dxgi = device.query::<dx::DxgiDevice>("IDXGIDevice").ok()?;
        // SAFETY: both are fine
        let wrapped = Com::get("CreateDirect3D11DeviceFromDXGIDevice", |out| unsafe { wrap(&dxgi, out) });
        Some(Self { for_windows: wrapped.ok()?.query("IDirect3DDevice").ok()?, context: context?, device })
    }
}

/// A window that is being captured.
struct Capture {
    /// The newest picture and its size
    frame: Option<(Com<dx::CaptureFrame>, dx::Size)>,
    /// The number of the newest picture
    number: u32,
    /// The size its pictures can have
    room: dx::Size,
    session: Com<dx::CaptureSession>,
    pool: Com<dx::FramePool>,
}

impl Capture {
    /// Begins to capture. Pictures can be as large as `room`, or as the window was when nothing is known yet. Fails where
    /// Windows would draw a yellow border around the window for it, before Windows 11.
    fn open(devices: &Devices, item: &dx::CaptureItem, room: Option<dx::Size>) -> Option<Self> {
        let room = match room {
            Some(room) => room,
            None => {
                let mut size = dx::Size::DEFAULT;
                (item.get_size(&mut size) >= 0).then_some(size)?
            }
        };
        let pools: Com<dx::FramePoolStatics> = factory_of("Windows.Graphics.Capture.Direct3D11CaptureFramePool")?;
        let pool =
            Com::get("CreateFreeThreaded", |out| pools.create_free_threaded(&devices.for_windows, BGRA8, 2, room, out));
        let pool = pool.ok()?;
        let session = match Com::get("CreateCaptureSession", |out| pool.create_capture_session(item, out)) {
            Ok(session) => session,
            Err(_) => {
                close(&pool);
                return None;
            }
        };
        // From here on it's closed when it's dropped
        let capture = Self { frame: None, number: 0, room, session, pool };
        let border = capture.session.query::<dx::CaptureSession3>("IGraphicsCaptureSession3").ok()?;
        if border.put_is_border_required(0) < 0 {
            return None;
        }
        if let Ok(cursor) = capture.session.query::<dx::CaptureSession2>("IGraphicsCaptureSession2") {
            cursor.put_is_cursor_capture_enabled(0);
        }
        (capture.session.start_capture() >= 0).then_some(capture)
    }

    fn take_newest(&mut self) {
        while let Ok(next) = Com::get("TryGetNextFrame", |out| self.pool.try_get_next_frame(out)) {
            // The old one goes first, because the pool has room for two
            self.frame = None;
            let mut size = dx::Size::DEFAULT;
            next.get_content_size(&mut size);
            self.number += 1;
            self.frame = Some((next, size));
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.frame = None;
        close(&self.session);
        close(&self.pool);
    }
}

/// Ends what a Windows Runtime object does, which releasing it alone doesn't.
fn close<T: Interface>(object: &Com<T>) {
    if let Ok(closable) = object.query::<dx::Closable>("IClosable") {
        closable.close();
    }
}

struct Grab {
    capture: Option<Capture>,
    devices: Option<Devices>,
}

impl Grab {
    fn start(&mut self, item: &dx::CaptureItem, room: Option<dx::Size>) -> bool {
        // A device from before may have been lost since the last time
        let tries = if self.devices.is_some() { 2 } else { 1 };
        for i in 0..tries {
            if i > 0 || self.devices.is_none() {
                self.devices = Devices::open();
            }
            self.capture = self.devices.as_ref().and_then(|d| Capture::open(d, item, room));
            if self.capture.is_some() {
                return true;
            }
        }
        self.devices = None;
        false
    }

    /// Waits for a picture as `wish` wants it and copies its rows.
    fn picture(&mut self, item: &dx::CaptureItem, wish: Wish) -> Option<Picture> {
        let fits = |size: dx::Size, room: dx::Size| size.w <= room.w && size.h <= room.h;
        loop {
            let capture = self.capture.as_mut()?;
            capture.take_newest();
            if let Some((frame, size)) = &capture.frame
                && capture.number > wish.after
            {
                let (size, number) = (*size, capture.number);
                if (size.w, size.h) == (wish.w, wish.h) && fits(size, capture.room) {
                    return Some(Picture { pixels: self.devices.as_ref()?.rows(frame, wish)?, number });
                }
                // It has another size than when this began, and Windows only makes pictures when something changes
                if !fits(size, capture.room) {
                    self.capture = None;
                    if !self.start(item, Some(size)) {
                        return None;
                    }
                    self.capture.as_mut()?.number = number;
                }
            }
            if Instant::now() >= wish.until {
                return None;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

impl Devices {
    fn rows(&self, frame: &dx::CaptureFrame, wish: Wish) -> Option<Vec<u32>> {
        /// `D3D11_MAP_READ`
        const READ: u32 = 1;
        let [w, h, top, bottom] = [wish.w, wish.h, wish.top, wish.bottom].map(|x| x as u32);
        let rows = top + bottom + 1;
        let surface = Com::get("get_Surface", |out| frame.get_surface(out)).ok()?;
        let access = surface.query::<dx::InterfaceAccess>("IDirect3DDxgiInterfaceAccess").ok()?;
        // SAFETY: it writes a texture of the interface it's asked for
        let from: Com<dx::Texture11> =
            unsafe { Com::make("GetInterface", |iid, out| access.get_interface(iid, out)) }.ok()?;
        let desc = dx::Texture2DDesc { w, h: rows, ..dx::Texture2DDesc::DEFAULT };
        let staging = Com::get("CreateTexture2D", |out| {
            // SAFETY: null is no first content
            unsafe { self.device.create_texture2d(&desc, std::ptr::null(), out) }
        });
        let staging = staging.ok()?;
        for (to, from_y, count) in [(0, 0, top), (top, h - bottom, bottom), (top + bottom, h / 2, 1)] {
            let part = Box3 { t: from_y, r: w, b: from_y + count, ..Box3::DEFAULT };
            self.context.copy_subresource_region(&staging, 0, 0, to, 0, &from, 0, &part);
        }
        let mut m = dx::MappedSubresource::DEFAULT;
        let mut pixels = Vec::with_capacity(w as usize * rows as usize);
        // SAFETY: a mapped staging texture has `rows` rows of `w` pixels, `pitch` bytes apart, until it's unmapped
        unsafe {
            if self.context.map(&staging, 0, READ, 0, &mut m) < 0 {
                return None;
            }
            for y in 0..rows as usize {
                let row = m.at.add(y * m.pitch as usize).cast::<u32>();
                pixels.extend_from_slice(std::slice::from_raw_parts(row, w as usize));
            }
            self.context.unmap(&staging, 0);
        }
        Some(pixels)
    }
}
