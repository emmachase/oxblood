//! The Win32 functions, structs and numbers in use.
//!
//! Handles are numbers that Windows looks up, so a wrong one is an error and never touches memory. Functions that take
//! nothing worse are `safe`.

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::ptr;

macro_rules! handles {
    ($($(#[$doc:meta])* $name:ident)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        #[repr(transparent)]
        pub struct $name(pub isize);
    )*};
}

handles! {
    /// A window: `HWND`.
    Hwnd
    /// A desktop: `HDESK`.
    Desktop
    /// `HMONITOR`
    Monitor
    /// `HDC`
    Dc
    /// `HMENU`
    Menu
    /// `HICON`, and `HCURSOR`, which is the same thing
    HIcon
    /// `HIMC`
    Imc
    /// `HMODULE`
    Module
}

impl Hwnd {
    pub const NONE: Self = Self(0);

    pub fn is_none(self) -> bool {
        self == Self::NONE
    }
}

impl Menu {
    pub const NONE: Self = Self(0);
}

impl HIcon {
    pub const NONE: Self = Self(0);
}

impl Imc {
    pub const NONE: Self = Self(0);
}

impl Module {
    pub const NONE: Self = Self(0);
}

pub(super) const HWND_TOPMOST: Hwnd = Hwnd(-1);
pub(super) const HWND_NOTOPMOST: Hwnd = Hwnd(-2);

pub(super) type WindowProc = unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize;

// SAFETY: names and types are those of the headers. What's `safe` only takes numbers, and references that it's done with
// when it returns. It may call `thread::window_proc`, which is made for that.
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    pub safe fn GetLastError() -> u32;
    pub fn GetModuleHandleW(name: *const u16) -> Module;
    pub safe fn GetCurrentThreadId() -> u32;
    pub safe fn GetCurrentProcessId() -> u32;

    fn CreateEventW(security: *const c_void, manual: i32, set: i32, name: *const u16) -> RawHandle;
    fn SetEvent(event: RawHandle) -> i32;
    pub fn CreateMutexW(security: *const c_void, own: i32, name: *const u16) -> RawHandle;
    pub fn WaitForSingleObject(handle: RawHandle, ms: u32) -> u32;
    pub fn WaitForMultipleObjects(count: u32, handles: *const RawHandle, all: i32, ms: u32) -> u32;
    pub fn CreateWaitableTimerExW(security: *const c_void, name: *const u16, flags: u32, access: u32) -> RawHandle;
    pub fn SetWaitableTimer(
        timer: RawHandle,
        due: &i64,
        period: i32,
        routine: *const c_void,
        arg: *const c_void,
        resume: i32,
    ) -> i32;
    pub safe fn QueryPerformanceCounter(count: &mut i64) -> i32;
    pub safe fn QueryPerformanceFrequency(per_second: &mut i64) -> i32;

    pub safe fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
    pub fn GlobalLock(memory: *mut c_void) -> *mut c_void;
    pub fn GlobalUnlock(memory: *mut c_void) -> i32;
    pub fn GlobalSize(memory: *mut c_void) -> usize;
    pub fn GlobalFree(memory: *mut c_void) -> *mut c_void;
    pub fn LocalFree(memory: *mut c_void) -> *mut c_void;

    pub safe fn GetCommandLineW() -> *const u16;
    pub safe fn GetStdHandle(which: u32) -> RawHandle;
    pub fn WriteFile(file: RawHandle, bytes: *const u8, len: u32, wrote: &mut u32, overlapped: *mut c_void) -> i32;
}

// SAFETY: as for the first ones
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    pub safe fn SetProcessDpiAwarenessContext(context: isize) -> i32;
    pub safe fn SetThreadDpiAwarenessContext(context: isize) -> isize;
    pub safe fn GetDpiForWindow(window: Hwnd) -> u32;
    pub safe fn GetSystemMetrics(n: i32) -> i32;
    pub safe fn GetSystemMetricsForDpi(n: i32, dpi: u32) -> i32;
    pub safe fn AdjustWindowRectExForDpi(r: &mut Box32, style: u32, menu: i32, ex: u32, dpi: u32) -> i32;
    fn SystemParametersInfoW(what: u32, n: u32, out: *mut c_void, flags: u32) -> i32;
    pub fn SystemParametersInfoForDpi(what: u32, n: u32, out: *mut c_void, flags: u32, dpi: u32) -> i32;
    pub safe fn GetThreadDesktop(thread: u32) -> Desktop;
    pub safe fn SetThreadDesktop(desktop: Desktop) -> i32;

    pub fn RegisterClassExW(class: &WindowClass) -> u16;
    pub fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Hwnd,
        menu: Menu,
        module: Module,
        arg: *const c_void,
    ) -> Hwnd;
    pub safe fn DestroyWindow(window: Hwnd) -> i32;
    pub fn DefWindowProcW(window: Hwnd, msg: u32, a: usize, b: isize) -> isize;
    pub safe fn GetWindowLongPtrW(window: Hwnd, n: i32) -> isize;
    pub fn SetWindowLongPtrW(window: Hwnd, n: i32, value: isize) -> isize;
    pub safe fn GetMessageW(message: &mut Message, window: Hwnd, from: u32, to: u32) -> i32;
    pub safe fn PeekMessageW(message: &mut Message, window: Hwnd, from: u32, to: u32, flags: u32) -> i32;
    pub safe fn TranslateMessage(message: &Message) -> i32;
    pub fn DispatchMessageW(message: &Message) -> isize;
    pub fn PostMessageW(window: Hwnd, msg: u32, a: usize, b: isize) -> i32;
    pub fn SendMessageTimeoutW(
        window: Hwnd,
        msg: u32,
        a: usize,
        b: isize,
        flags: u32,
        ms: u32,
        out: &mut usize,
    ) -> isize;
    pub safe fn PostQuitMessage(code: i32);
    pub safe fn GetMessageTime() -> i32;
    pub fn MsgWaitForMultipleObjectsEx(count: u32, handles: *const RawHandle, ms: u32, wake: u32, flags: u32) -> u32;
    pub fn RegisterWindowMessageW(name: *const u16) -> u32;

    pub safe fn ShowWindow(window: Hwnd, how: i32) -> i32;
    pub safe fn IsWindowVisible(window: Hwnd) -> i32;
    pub safe fn IsWindowEnabled(window: Hwnd) -> i32;
    pub safe fn IsZoomed(window: Hwnd) -> i32;
    pub safe fn IsIconic(window: Hwnd) -> i32;
    pub safe fn SetWindowPos(window: Hwnd, after: Hwnd, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    pub safe fn GetWindowRect(window: Hwnd, r: &mut Box32) -> i32;
    pub safe fn GetClientRect(window: Hwnd, r: &mut Box32) -> i32;
    pub safe fn ClientToScreen(window: Hwnd, p: &mut Point32) -> i32;
    pub safe fn ScreenToClient(window: Hwnd, p: &mut Point32) -> i32;
    pub safe fn GetWindow(window: Hwnd, which: u32) -> Hwnd;
    pub fn FindWindowExW(parent: Hwnd, after: Hwnd, class: *const u16, title: *const u16) -> Hwnd;
    pub fn EnumThreadWindows(thread: u32, each: unsafe extern "system" fn(Hwnd, isize) -> i32, data: isize) -> i32;
    pub safe fn GetWindowThreadProcessId(window: Hwnd, process: &mut u32) -> u32;
    pub fn GetWindowTextW(window: Hwnd, out: *mut u16, len: i32) -> i32;
    pub fn SetWindowTextW(window: Hwnd, text: *const u16) -> i32;
    pub fn SetPropW(window: Hwnd, name: *const u16, value: isize) -> i32;
    pub fn GetPropW(window: Hwnd, name: *const u16) -> isize;
    pub fn RemovePropW(window: Hwnd, name: *const u16) -> isize;
    pub fn SetTimer(window: Hwnd, id: usize, ms: u32, call: *const c_void) -> usize;
    pub safe fn KillTimer(window: Hwnd, id: usize) -> i32;
    pub safe fn GetWindowPlacement(window: Hwnd, placed: &mut Placed) -> i32;
    pub safe fn SetForegroundWindow(window: Hwnd) -> i32;
    pub safe fn AllowSetForegroundWindow(process: u32) -> i32;
    pub fn ValidateRect(window: Hwnd, r: *const Box32) -> i32;
    pub safe fn MonitorFromRect(r: &Box32, flags: u32) -> Monitor;
    pub safe fn MonitorFromWindow(window: Hwnd, flags: u32) -> Monitor;
    pub safe fn GetMonitorInfoW(monitor: Monitor, info: &mut MonitorInfo) -> i32;
    pub safe fn GetDC(window: Hwnd) -> Dc;
    pub safe fn ReleaseDC(window: Hwnd, dc: Dc) -> i32;
    pub fn MessageBoxW(window: Hwnd, text: *const u16, title: *const u16, flags: u32) -> i32;

    pub safe fn SetCapture(window: Hwnd) -> Hwnd;
    pub safe fn ReleaseCapture() -> i32;
    pub safe fn TrackMouseEvent(track: &mut TrackMouse) -> i32;
    pub safe fn GetCursorPos(p: &mut Point32) -> i32;
    fn LoadCursorW(module: Module, name: *const u16) -> HIcon;
    pub safe fn SetCursor(cursor: HIcon) -> HIcon;
    pub safe fn GetKeyState(key: i32) -> i16;
    pub safe fn GetDoubleClickTime() -> u32;

    fn LoadIconW(module: Module, name: *const u16) -> HIcon;
    pub fn CreateIcon(
        module: Module,
        w: i32,
        h: i32,
        planes: u8,
        bits: u8,
        mask: *const u8,
        pixels: *const u8,
    ) -> HIcon;
    pub safe fn DestroyIcon(icon: HIcon) -> i32;

    pub safe fn CreatePopupMenu() -> Menu;
    pub safe fn DestroyMenu(menu: Menu) -> i32;
    pub fn AppendMenuW(menu: Menu, flags: u32, id: usize, text: *const u16) -> i32;
    pub fn TrackPopupMenuEx(menu: Menu, flags: u32, x: i32, y: i32, window: Hwnd, params: *const c_void) -> i32;

    pub safe fn OpenClipboard(window: Hwnd) -> i32;
    pub safe fn CloseClipboard() -> i32;
    pub safe fn EmptyClipboard() -> i32;
    pub safe fn GetClipboardData(format: u32) -> *mut c_void;
    pub fn SetClipboardData(format: u32, memory: *mut c_void) -> *mut c_void;
}

// SAFETY: as for the first ones
#[link(name = "gdi32", kind = "raw-dylib")]
unsafe extern "system" {
    pub safe fn GetDeviceCaps(dc: Dc, n: i32) -> i32;
}

// SAFETY: as for the first ones
#[link(name = "dwmapi", kind = "raw-dylib")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(window: Hwnd, n: u32, value: *const c_void, size: u32) -> i32;
    fn DwmGetWindowAttribute(window: Hwnd, n: u32, out: *mut c_void, size: u32) -> i32;
    /// The margins are left, right, top and bottom, in this order.
    pub safe fn DwmExtendFrameIntoClientArea(window: Hwnd, margins: &[i32; 4]) -> i32;
}

// SAFETY: as for the first ones
#[link(name = "imm32", kind = "raw-dylib")]
unsafe extern "system" {
    pub safe fn ImmGetContext(window: Hwnd) -> Imc;
    pub safe fn ImmReleaseContext(window: Hwnd, imc: Imc) -> i32;
    pub safe fn ImmAssociateContextEx(window: Hwnd, imc: Imc, flags: u32) -> i32;
    pub fn ImmGetCompositionStringW(imc: Imc, what: u32, out: *mut c_void, bytes: u32) -> i32;
    pub safe fn ImmNotifyIME(imc: Imc, action: u32, index: u32, value: u32) -> i32;
    pub safe fn ImmSetCandidateWindow(imc: Imc, form: &CandidateForm) -> i32;
    pub safe fn ImmSetCompositionWindow(imc: Imc, form: &CompositionForm) -> i32;
}

// SAFETY: as for the first ones
#[link(name = "shell32", kind = "raw-dylib")]
unsafe extern "system" {
    pub fn DragQueryFileW(drop: *mut c_void, n: u32, out: *mut u16, len: u32) -> u32;
    pub fn DragQueryPoint(drop: *mut c_void, p: &mut Point32) -> i32;
    pub fn DragFinish(drop: *mut c_void);
    pub fn ShellExecuteW(
        window: Hwnd,
        verb: *const u16,
        file: *const u16,
        arguments: *const u16,
        folder: *const u16,
        show: i32,
    ) -> isize;
    pub fn ShellExecuteExW(info: &mut ShellRun) -> i32;
    pub safe fn Shell_NotifyIconW(what: u32, data: &NotifyIcon) -> i32;
    pub fn CommandLineToArgvW(line: *const u16, count: &mut i32) -> *mut *const u16;
    pub fn SHCreateItemFromParsingName(
        path: *const u16,
        context: *mut c_void,
        iid: &crate::com::Guid,
        out: *mut *mut c_void,
    ) -> i32;
}

// SAFETY: as for the first ones
#[link(name = "advapi32", kind = "raw-dylib")]
unsafe extern "system" {
    pub fn RegGetValueW(
        root: isize,
        key: *const u16,
        name: *const u16,
        flags: u32,
        kind: *mut u32,
        out: *mut c_void,
        size: *mut u32,
    ) -> i32;
    pub fn RegSetKeyValueW(
        root: isize,
        key: *const u16,
        name: *const u16,
        kind: u32,
        data: *const c_void,
        bytes: u32,
    ) -> i32;
    pub fn RegDeleteKeyValueW(root: isize, key: *const u16, name: *const u16) -> i32;
    pub fn OpenProcessToken(process: RawHandle, access: u32, token: &mut RawHandle) -> i32;
    pub fn GetTokenInformation(token: RawHandle, what: u32, out: *mut c_void, size: u32, needed: &mut u32) -> i32;
}

// SAFETY: as for the first ones
#[link(name = "ole32", kind = "raw-dylib")]
unsafe extern "system" {
    pub fn CoInitializeEx(reserved: *const c_void, how: u32) -> i32;
    pub fn CoUninitialize();
    pub fn CoCreateInstance(
        class: &crate::com::Guid,
        outer: *mut c_void,
        context: u32,
        iid: &crate::com::Guid,
        out: *mut *mut c_void,
    ) -> i32;
    pub fn CoTaskMemFree(memory: *mut c_void);
}

/// Something to wait for, which another thread sets. One wait takes it back.
#[derive(Debug)]
pub(super) struct Signal(pub OwnedHandle);

impl Signal {
    pub fn new() -> io::Result<Self> {
        // SAFETY: an event without a name or rights of its own
        let event = unsafe { CreateEventW(ptr::null(), 0, 0, ptr::null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: it was just made, and nobody else has it
        Ok(Self(unsafe { OwnedHandle::from_raw_handle(event) }))
    }

    pub fn set(&self) {
        // SAFETY: the event is open for as long as `self`
        unsafe { SetEvent(self.0.as_raw_handle()) };
    }

    pub fn raw(&self) -> RawHandle {
        self.0.as_raw_handle()
    }
}

/// Posts a message that says all by its number.
pub(super) fn post(window: Hwnd, msg: u32) -> bool {
    // SAFETY: only for messages of ours and `WM_CLOSE`, which have no addresses in them
    unsafe { PostMessageW(window, msg, 0, 0) != 0 }
}

/// A number that `SystemParametersInfoW` tells, or `usual`.
pub(super) fn setting(what: u32, usual: u32) -> u32 {
    let mut out = usual;
    // SAFETY: only for settings that are 32 bits
    unsafe { SystemParametersInfoW(what, 0, (&raw mut out).cast(), 0) };
    out
}

pub(super) fn set_frame(window: Hwnd, attribute: u32, value: i32) {
    // SAFETY: it reads these 4 bytes, and says no to an attribute that has another size
    unsafe { DwmSetWindowAttribute(window, attribute, (&raw const value).cast(), 4) };
}

/// What can be seen of a window with its frame, always in pixels.
pub(super) fn seen_frame(window: Hwnd) -> Option<Box32> {
    let mut r = Box32::default();
    // SAFETY: DWMWA_EXTENDED_FRAME_BOUNDS writes a RECT, which has 16 bytes
    let code = unsafe { DwmGetWindowAttribute(window, 9, (&raw mut r).cast(), 16) };
    (code >= 0).then_some(r)
}

/// One of the system's cursors.
pub(super) fn system_cursor(id: u16) -> HIcon {
    // SAFETY: a name below 0x10000 is a number and never read as an address
    unsafe { LoadCursorW(Module::NONE, ptr::without_provenance(id.into())) }
}

/// An icon of the program, or of the system without a module.
pub(super) fn icon_in(module: Module, id: u16) -> HIcon {
    // SAFETY: a name below 0x10000 is a number and never read as an address
    unsafe { LoadIconW(module, ptr::without_provenance(id.into())) }
}

/// The program's file, as Windows has it in memory.
pub(super) fn this_module() -> Module {
    // SAFETY: null is allowed and means the program
    unsafe { GetModuleHandleW(ptr::null()) }
}

/// UTF-16 for names that are always the same. Only for ASCII, with the 0 at the end.
pub(super) const fn ascii<const N: usize>(text: &[u8; N]) -> [u16; N] {
    let mut out = [0; N];
    let mut i = 0;
    while i < N {
        out[i] = text[i] as u16;
        i += 1;
    }
    out
}

/// The text at an address, without its 0.
///
/// # Safety
///
/// A text that ends in a 0 starts there.
pub(super) unsafe fn units_at(at: *const u16) -> Vec<u16> {
    let mut len = 0;
    // SAFETY: the caller says that there's a 0, and nothing after it is read
    unsafe {
        while *at.add(len) != 0 {
            len += 1;
        }
        std::slice::from_raw_parts(at, len).to_vec()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub(super) struct Point32 {
    pub x: i32,
    pub y: i32,
}

/// A `RECT`: left, top, right and bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Box32 {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

/// `WNDCLASSEXW`
#[repr(C)]
pub(super) struct WindowClass {
    pub size: u32,
    pub style: u32,
    pub proc: WindowProc,
    pub class_extra: i32,
    pub window_extra: i32,
    pub module: Module,
    pub icon: HIcon,
    pub cursor: HIcon,
    pub background: isize,
    pub menu: *const u16,
    pub name: *const u16,
    pub small_icon: HIcon,
}

/// `MSG`
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub(super) struct Message {
    pub window: Hwnd,
    pub msg: u32,
    pub a: usize,
    pub b: isize,
    pub time: u32,
    pub at: Point32,
}

/// `MONITORINFO`
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(super) struct MonitorInfo {
    pub size: u32,
    pub all: Box32,
    /// Without the taskbar
    pub work: Box32,
    pub flags: u32,
}

impl MonitorInfo {
    pub fn of(monitor: Monitor) -> Option<Self> {
        let mut info = Self { size: 40, all: Box32::default(), work: Box32::default(), flags: 0 };
        (GetMonitorInfoW(monitor, &mut info) != 0).then_some(info)
    }
}

/// `WINDOWPLACEMENT`
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(super) struct Placed {
    pub size: u32,
    pub flags: u32,
    pub show: u32,
    pub min_at: Point32,
    pub max_at: Point32,
    pub usual: Box32,
}

/// `MINMAXINFO`
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(super) struct MinMax {
    pub reserved: Point32,
    pub max_size: Point32,
    pub max_at: Point32,
    pub min_track: Point32,
    pub max_track: Point32,
}

/// `TRACKMOUSEEVENT`
#[repr(C)]
pub(super) struct TrackMouse {
    pub size: u32,
    pub flags: u32,
    pub window: Hwnd,
    pub hover: u32,
}

/// `CANDIDATEFORM`
#[repr(C)]
pub(super) struct CandidateForm {
    pub index: u32,
    pub style: u32,
    pub at: Point32,
    pub area: Box32,
}

/// `COMPOSITIONFORM`
#[repr(C)]
pub(super) struct CompositionForm {
    pub style: u32,
    pub at: Point32,
    pub area: Box32,
}

/// `COPYDATASTRUCT`
#[derive(Clone, Copy)]
#[repr(C)]
pub(super) struct CopyData {
    pub kind: usize,
    pub bytes: u32,
    pub at: *const c_void,
}

/// `NOTIFYICONDATAW`
#[repr(C)]
pub(super) struct NotifyIcon {
    pub size: u32,
    pub window: Hwnd,
    pub id: u32,
    pub flags: u32,
    pub message: u32,
    pub icon: HIcon,
    pub tip: [u16; 128],
    pub state: u32,
    pub state_mask: u32,
    pub body: [u16; 256],
    pub version: u32,
    pub title: [u16; 64],
    pub body_flags: u32,
    pub guid: [u32; 4],
    pub body_icon: HIcon,
}

/// `SHELLEXECUTEINFOW`
#[repr(C)]
pub(super) struct ShellRun {
    pub size: u32,
    pub flags: u32,
    pub window: Hwnd,
    pub verb: *const u16,
    pub file: *const u16,
    pub arguments: *const u16,
    pub folder: *const u16,
    pub show: i32,
    pub module: isize,
    pub list: *mut c_void,
    pub class: *const u16,
    pub key: isize,
    pub hot_key: u32,
    pub monitor: isize,
    pub process: RawHandle,
}

/// `LOGFONTW`
#[derive(Clone, Copy)]
#[repr(C)]
pub(super) struct LogFont {
    pub height: i32,
    pub width: i32,
    pub escapement: i32,
    pub orientation: i32,
    pub weight: i32,
    pub looks: [u8; 8],
    pub face: [u16; 32],
}

/// `NONCLIENTMETRICSW`
#[derive(Clone, Copy)]
#[repr(C)]
pub(super) struct FrameMetrics {
    pub size: u32,
    pub widths: [i32; 5],
    /// Of title bars
    pub caption: LogFont,
    pub rest: [u32; 97],
}

const _: () = {
    assert!(size_of::<WindowClass>() == 80);
    assert!(size_of::<Message>() == 48);
    assert!(size_of::<MonitorInfo>() == 40);
    assert!(size_of::<Placed>() == 44);
    assert!(size_of::<MinMax>() == 40);
    assert!(size_of::<TrackMouse>() == 24);
    assert!(size_of::<CandidateForm>() == 32);
    assert!(size_of::<CompositionForm>() == 28);
    assert!(size_of::<CopyData>() == 24);
    assert!(size_of::<NotifyIcon>() == 976);
    assert!(size_of::<ShellRun>() == 112);
    assert!(size_of::<LogFont>() == 92);
    assert!(size_of::<FrameMetrics>() == 504);
};

pub(super) const WM_DESTROY: u32 = 0x02;
pub(super) const WM_SIZE: u32 = 0x05;
pub(super) const WM_SETFOCUS: u32 = 0x07;
pub(super) const WM_KILLFOCUS: u32 = 0x08;
pub(super) const WM_PAINT: u32 = 0x0f;
pub(super) const WM_CLOSE: u32 = 0x10;
pub(super) const WM_ERASEBKGND: u32 = 0x14;
pub(super) const WM_SETTINGCHANGE: u32 = 0x1a;
pub(super) const WM_SETCURSOR: u32 = 0x20;
pub(super) const WM_GETMINMAXINFO: u32 = 0x24;
pub(super) const WM_COPYDATA: u32 = 0x4a;
pub(super) const WM_GETICON: u32 = 0x7f;
pub(super) const WM_SETICON: u32 = 0x80;
pub(super) const WM_NCCREATE: u32 = 0x81;
pub(super) const WM_NCCALCSIZE: u32 = 0x83;
pub(super) const WM_NCHITTEST: u32 = 0x84;
pub(super) const WM_NCMOUSEMOVE: u32 = 0xa0;
pub(super) const WM_NCLBUTTONDOWN: u32 = 0xa1;
pub(super) const WM_NCLBUTTONUP: u32 = 0xa2;
pub(super) const WM_NCLBUTTONDBLCLK: u32 = 0xa3;
pub(super) const WM_KEYDOWN: u32 = 0x100;
pub(super) const WM_KEYUP: u32 = 0x101;
pub(super) const WM_CHAR: u32 = 0x102;
pub(super) const WM_SYSKEYDOWN: u32 = 0x104;
pub(super) const WM_SYSKEYUP: u32 = 0x105;
pub(super) const WM_SYSCHAR: u32 = 0x106;
pub(super) const WM_UNICHAR: u32 = 0x109;
pub(super) const WM_IME_STARTCOMPOSITION: u32 = 0x10d;
pub(super) const WM_IME_ENDCOMPOSITION: u32 = 0x10e;
pub(super) const WM_IME_COMPOSITION: u32 = 0x10f;
pub(super) const WM_SYSCOMMAND: u32 = 0x112;
pub(super) const WM_TIMER: u32 = 0x113;
pub(super) const WM_MOUSEMOVE: u32 = 0x200;
pub(super) const WM_LBUTTONDOWN: u32 = 0x201;
pub(super) const WM_LBUTTONUP: u32 = 0x202;
pub(super) const WM_LBUTTONDBLCLK: u32 = 0x203;
pub(super) const WM_RBUTTONDOWN: u32 = 0x204;
pub(super) const WM_RBUTTONUP: u32 = 0x205;
pub(super) const WM_RBUTTONDBLCLK: u32 = 0x206;
pub(super) const WM_MBUTTONDOWN: u32 = 0x207;
pub(super) const WM_MBUTTONUP: u32 = 0x208;
pub(super) const WM_MBUTTONDBLCLK: u32 = 0x209;
pub(super) const WM_MOUSEWHEEL: u32 = 0x20a;
pub(super) const WM_XBUTTONDOWN: u32 = 0x20b;
pub(super) const WM_XBUTTONUP: u32 = 0x20c;
pub(super) const WM_XBUTTONDBLCLK: u32 = 0x20d;
pub(super) const WM_MOUSEHWHEEL: u32 = 0x20e;
pub(super) const WM_SIZING: u32 = 0x214;
pub(super) const WM_CAPTURECHANGED: u32 = 0x215;
pub(super) const WM_EXITSIZEMOVE: u32 = 0x232;
pub(super) const WM_DROPFILES: u32 = 0x233;
pub(super) const WM_IME_SETCONTEXT: u32 = 0x281;
pub(super) const WM_NCMOUSELEAVE: u32 = 0x2a2;
pub(super) const WM_MOUSELEAVE: u32 = 0x2a3;
pub(super) const WM_DPICHANGED: u32 = 0x2e0;
/// Ours: there are commands
pub(super) const WM_COMMANDS: u32 = 0x8000;
/// Ours: something about the tray icon
pub(super) const WM_TRAY: u32 = 0x8001;

pub(super) const HTCLIENT: isize = 1;
pub(super) const HTCAPTION: isize = 2;
pub(super) const HTMINBUTTON: isize = 8;
pub(super) const HTMAXBUTTON: isize = 9;
pub(super) const HTLEFT: isize = 10;
pub(super) const HTTOP: isize = 12;
pub(super) const HTTOPLEFT: isize = 13;
pub(super) const HTTOPRIGHT: isize = 14;
pub(super) const HTBOTTOMRIGHT: isize = 17;
pub(super) const HTCLOSE: isize = 20;

pub(super) const WS_OVERLAPPEDWINDOW: u32 = 0x00cf_0000;
/// Without `WS_THICKFRAME` and `WS_MAXIMIZEBOX`
pub(super) const WS_FIXED: u32 = 0x00ca_0000;
pub(super) const WS_POPUP: u32 = 0x8000_0000;
pub(super) const WS_EX_ACCEPTFILES: u32 = 0x10;
pub(super) const WS_EX_TRANSPARENT: u32 = 0x20;
pub(super) const WS_EX_TOOLWINDOW: u32 = 0x80;
pub(super) const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
pub(super) const WS_EX_NOREDIRECTIONBITMAP: u32 = 0x0020_0000;

pub(super) const SWP_NOSIZE: u32 = 1;
pub(super) const SWP_NOMOVE: u32 = 2;
pub(super) const SWP_NOZORDER: u32 = 4;
pub(super) const SWP_NOACTIVATE: u32 = 16;
pub(super) const SWP_FRAMECHANGED: u32 = 32;

pub(super) const GWL_EXSTYLE: i32 = -20;
pub(super) const GWLP_USERDATA: i32 = -21;

pub(super) const PER_MONITOR_AWARE_V2: isize = -4;
pub(super) const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;
pub(super) const CF_UNICODETEXT: u32 = 13;
pub(super) const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
