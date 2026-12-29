//! The pointer's picture: by name where the compositor draws it, otherwise from the user's cursor theme.

use std::env;
use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
use std::os::unix::ffi::OsStringExt;
use std::ptr;

use oxblood_core::Cursor;

use super::wire::{Argument, Id, NULL, Object};
use super::{Failed, Window, function};
use crate::sys::Library;

pub(super) struct CursorState {
    /// wp_cursor_shape_manager_v1, none when themes have to do
    pub(super) manager: Object,
    device: Object,
    /// What the tree wants
    want: Cursor,
    /// What the compositor was told since the pointer came in, with the edge for resizing
    pub(super) shown: Option<(Cursor, u32)>,
    themes: Option<Themes>,
    /// Shows the theme's picture
    surface: Object,
}

impl Default for CursorState {
    fn default() -> Self {
        Self {
            manager: Object::NONE,
            device: Object::NONE,
            want: Cursor::Default,
            shown: None,
            themes: None,
            surface: Object::NONE,
        }
    }
}

impl CursorState {
    /// While there's still a connection, which a theme needs to go.
    pub(super) fn unload(&mut self) {
        self.themes = None;
    }
}

impl Window {
    pub(super) fn start_cursor(&mut self) -> Result<(), Failed> {
        if self.cursor.manager.is_some() {
            let args = args![NULL, &self.mouse.at];
            self.cursor.device = self.wire.make(&self.cursor.manager, 1, "wp_cursor_shape_device_v1", 1, args)?;
        }
        Ok(())
    }

    pub(super) fn cursor_gone(&mut self) {
        self.wire.end(&mut self.cursor.device, 0);
    }

    pub(super) fn set_cursor(&mut self, want: Cursor) -> Result<(), Failed> {
        self.cursor.want = want;
        self.show_cursor()
    }

    /// Tells the compositor when it's not what's shown.
    pub(super) fn show_cursor(&mut self) -> Result<(), Failed> {
        if self.mouse.at.is_none() || self.mouse.enter_serial == 0 {
            return Ok(());
        }
        let (want, edge) = (self.cursor.want, self.mouse.edge);
        if self.cursor.shown == Some((want, edge)) {
            return Ok(());
        }
        self.cursor.shown = Some((want, edge));
        let serial = self.mouse.enter_serial;
        if want == Cursor::Hidden && edge == 0 {
            self.wire.send(&self.mouse.at, 0, args![serial, NULL, 0, 0]);
        } else if self.cursor.device.is_some() {
            self.wire.send(&self.cursor.device, 1, args![serial, shape_of(want, edge)]);
        } else {
            self.show_theme_cursor(serial, theme_names(want, edge))?;
        }
        Ok(())
    }

    fn show_theme_cursor(&mut self, serial: u32, names: [&CStr; 2]) -> Result<(), Failed> {
        if self.shm.is_none() {
            return Ok(());
        }
        let themes = match &mut self.cursor.themes {
            Some(themes) => themes,
            none => match Themes::load()? {
                Some(themes) => none.insert(themes),
                // Without it the pointer keeps the picture it had, which is no reason to stop
                None => return Ok(()),
            },
        };
        let scale = self.scale.ceil() as u32;
        // SAFETY: that's the connection's `wl_shm`, and `unload` comes before the connection ends
        unsafe { themes.set_scale(scale, self.shm.id()) };
        let Some(picture) = names.into_iter().find_map(|name| themes.picture(name)) else { return Ok(()) };
        if self.cursor.surface.is_none() {
            let version = self.wire.version_of(&self.compositor);
            self.cursor.surface = self.wire.make(&self.compositor, 0, "wl_surface", version, args![NULL])?;
        }
        let surface = &self.cursor.surface;
        // SAFETY: the theme keeps the buffer
        let buffer = unsafe { Argument::foreign(picture.buffer) };
        self.wire.send(surface, 8, args![scale]);
        self.wire.send(surface, 1, args![buffer, 0, 0]);
        self.wire.send(surface, 9, args![0, 0, picture.width, picture.height]);
        self.wire.send(surface, 6, &mut []);
        let args = args![serial, surface, picture.hot_x / scale, picture.hot_y / scale];
        self.wire.send(&self.mouse.at, 0, args);
        Ok(())
    }
}

/// The number in `wp_cursor_shape_device_v1`.
pub(super) fn shape_of(c: Cursor, edge: u32) -> u32 {
    match edge {
        1 | 2 => return 27,
        4 | 8 => return 26,
        5 | 10 => return 29,
        6 | 9 => return 28,
        _ => {}
    }
    match c {
        Cursor::Default | Cursor::Hidden => 1,
        Cursor::Pointer => 4,
        Cursor::Crosshair => 8,
        Cursor::Text => 9,
        Cursor::Move => 13,
        Cursor::NotAllowed => 15,
        Cursor::Grab => 16,
        Cursor::Grabbing => 17,
        Cursor::ResizeX => 26,
        Cursor::ResizeY => 27,
        Cursor::ResizeNesw => 28,
        Cursor::ResizeNwse => 29,
    }
}

/// What themes call it, the new name and the old one of X11.
fn theme_names(c: Cursor, edge: u32) -> [&'static CStr; 2] {
    match shape_of(c, edge) {
        4 => [c"pointer", c"hand2"],
        8 => [c"crosshair", c"cross"],
        9 => [c"text", c"xterm"],
        13 => [c"move", c"fleur"],
        15 => [c"not-allowed", c"crossed_circle"],
        16 => [c"grab", c"openhand"],
        17 => [c"grabbing", c"closedhand"],
        26 => [c"ew-resize", c"sb_h_double_arrow"],
        27 => [c"ns-resize", c"sb_v_double_arrow"],
        28 => [c"nesw-resize", c"bottom_left_corner"],
        29 => [c"nwse-resize", c"bottom_right_corner"],
        _ => [c"default", c"left_ptr"],
    }
}

/// `wl_cursor`
#[repr(C)]
struct RawCursor {
    count: c_uint,
    images: *const *mut RawImage,
}

/// `wl_cursor_image`
#[repr(C)]
struct RawImage {
    width: u32,
    height: u32,
    hot_x: u32,
    hot_y: u32,
}

/// In pixels
struct Picture {
    /// `wl_buffer`, the theme's
    buffer: Id,
    width: u32,
    height: u32,
    hot_x: u32,
    hot_y: u32,
}

/// libwayland-cursor and the user's theme.
struct Themes {
    theme_load: unsafe extern "C" fn(*const c_char, c_int, Id) -> *mut c_void,
    theme_destroy: unsafe extern "C" fn(*mut c_void),
    get_cursor: unsafe extern "C" fn(*mut c_void, *const c_char) -> *const RawCursor,
    get_buffer: unsafe extern "C" fn(*mut RawImage) -> Id,
    /// Null for none
    theme: *mut c_void,
    /// Pixels per point it was loaded for
    scale: u32,
}

impl Themes {
    /// None when it isn't installed.
    fn load() -> Result<Option<Self>, Failed> {
        let Some(lib) = Library::open(c"libwayland-cursor.so.0") else { return Ok(None) };
        // SAFETY: the types are those in wayland-cursor.h
        unsafe {
            Ok(Some(Self {
                theme_load: function(lib, c"wl_cursor_theme_load")?,
                theme_destroy: function(lib, c"wl_cursor_theme_destroy")?,
                get_cursor: function(lib, c"wl_cursor_theme_get_cursor")?,
                get_buffer: function(lib, c"wl_cursor_image_get_buffer")?,
                theme: ptr::null_mut(),
                scale: 0,
            }))
        }
    }

    /// Loads the theme for so many pixels per point, unless it's loaded.
    ///
    /// # Safety
    ///
    /// `shm` has to be a `wl_shm` whose connection lasts longer than `self`.
    unsafe fn set_scale(&mut self, scale: u32, shm: Id) {
        if !self.theme.is_null() && self.scale == scale {
            return;
        }
        self.drop_theme();
        let size = env::var("XCURSOR_SIZE").ok().and_then(|s| s.parse().ok()).unwrap_or(24u32);
        let name = env::var_os("XCURSOR_THEME").and_then(|n| CString::new(n.into_vec()).ok());
        let name = name.as_ref().map_or(ptr::null(), |n| n.as_ptr());
        // SAFETY: the name is null, for the default, or ends with a zero, and the caller knows that `shm` is alive
        self.theme = unsafe { (self.theme_load)(name, size.wrapping_mul(scale) as c_int, shm) };
        self.scale = scale;
    }

    /// None when the theme doesn't have it.
    fn picture(&self, name: &CStr) -> Option<Picture> {
        if self.theme.is_null() {
            return None;
        }
        // SAFETY: the theme is loaded. Its cursors have at least one image, and live as long as the theme.
        unsafe {
            let cursor = (self.get_cursor)(self.theme, name.as_ptr()).as_ref()?;
            debug_assert!(cursor.count > 0);
            let image = *cursor.images;
            let buffer = (self.get_buffer)(image);
            let RawImage { width, height, hot_x, hot_y } = *image;
            (!buffer.is_null()).then_some(Picture { buffer, width, height, hot_x, hot_y })
        }
    }

    fn drop_theme(&mut self) {
        if !self.theme.is_null() {
            // SAFETY: the theme is loaded, and nobody has it after this
            unsafe { (self.theme_destroy)(self.theme) };
        }
        self.theme = ptr::null_mut();
    }
}

impl Drop for Themes {
    fn drop(&mut self) {
        self.drop_theme();
    }
}
