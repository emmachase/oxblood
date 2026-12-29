//! The user's keyboard layout and dead keys, with libxkbcommon.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::os::unix::ffi::OsStringExt;
use std::{env, ptr};

use oxblood_core::Mods;

use super::{Failed, function, library};

type Pointer = *mut c_void;

/// All pointers are null for what's missing.
pub(super) struct Xkb {
    context: Pointer,
    keymap: Pointer,
    state: Pointer,
    compose: Pointer,

    keymap_from_text: unsafe extern "C" fn(Pointer, *const c_char, c_int, c_int) -> Pointer,
    keymap_unref: unsafe extern "C" fn(Pointer),
    state_new: unsafe extern "C" fn(Pointer) -> Pointer,
    state_unref: unsafe extern "C" fn(Pointer),
    context_unref: unsafe extern "C" fn(Pointer),
    update_mask: unsafe extern "C" fn(Pointer, u32, u32, u32, u32, u32, u32) -> c_int,
    one_sym: unsafe extern "C" fn(Pointer, u32) -> u32,
    text: unsafe extern "C" fn(Pointer, u32, *mut c_char, usize) -> c_int,
    layout: unsafe extern "C" fn(Pointer, u32) -> u32,
    syms_by_level: unsafe extern "C" fn(Pointer, u32, u32, u32, *mut *const u32) -> c_int,
    repeats: unsafe extern "C" fn(Pointer, u32) -> c_int,
    mod_is_active: unsafe extern "C" fn(Pointer, *const c_char, c_int) -> c_int,
    compose_feed: unsafe extern "C" fn(Pointer, u32) -> c_int,
    compose_status: unsafe extern "C" fn(Pointer) -> c_int,
    compose_text: unsafe extern "C" fn(Pointer, *mut c_char, usize) -> c_int,
    compose_reset: unsafe extern "C" fn(Pointer),
    compose_unref: unsafe extern "C" fn(Pointer),
}

/// The language that says which dead keys there are.
fn locale() -> CString {
    let set = ["LC_ALL", "LC_CTYPE", "LANG"].into_iter().filter_map(env::var_os).find(|l| !l.is_empty());
    set.and_then(|l| CString::new(l.into_vec()).ok()).unwrap_or_else(|| c"C".into())
}

impl Xkb {
    /// Loads libxkbcommon and the user's dead keys.
    pub(super) fn load() -> Result<Self, Failed> {
        let lib = library(c"libxkbcommon.so.0")?;
        type New = unsafe extern "C" fn(c_int) -> Pointer;
        type FromLocale = unsafe extern "C" fn(Pointer, *const c_char, c_int) -> Pointer;
        type FromTable = unsafe extern "C" fn(Pointer, c_int) -> Pointer;
        type Unref = unsafe extern "C" fn(Pointer);
        // SAFETY: the types are those in xkbcommon.h and xkbcommon-compose.h
        let (mut xkb, context_new, table_new, compose_new, table_unref): (Self, New, FromLocale, FromTable, Unref) = unsafe {
            let xkb = Self {
                context: ptr::null_mut(),
                keymap: ptr::null_mut(),
                state: ptr::null_mut(),
                compose: ptr::null_mut(),
                keymap_from_text: function(lib, c"xkb_keymap_new_from_string")?,
                keymap_unref: function(lib, c"xkb_keymap_unref")?,
                state_new: function(lib, c"xkb_state_new")?,
                state_unref: function(lib, c"xkb_state_unref")?,
                context_unref: function(lib, c"xkb_context_unref")?,
                update_mask: function(lib, c"xkb_state_update_mask")?,
                one_sym: function(lib, c"xkb_state_key_get_one_sym")?,
                text: function(lib, c"xkb_state_key_get_utf8")?,
                layout: function(lib, c"xkb_state_key_get_layout")?,
                syms_by_level: function(lib, c"xkb_keymap_key_get_syms_by_level")?,
                repeats: function(lib, c"xkb_keymap_key_repeats")?,
                mod_is_active: function(lib, c"xkb_state_mod_name_is_active")?,
                compose_feed: function(lib, c"xkb_compose_state_feed")?,
                compose_status: function(lib, c"xkb_compose_state_get_status")?,
                compose_text: function(lib, c"xkb_compose_state_get_utf8")?,
                compose_reset: function(lib, c"xkb_compose_state_reset")?,
                compose_unref: function(lib, c"xkb_compose_state_unref")?,
            };
            (
                xkb,
                function(lib, c"xkb_context_new")?,
                function(lib, c"xkb_compose_table_new_from_locale")?,
                function(lib, c"xkb_compose_state_new")?,
                function(lib, c"xkb_compose_table_unref")?,
            )
        };
        // SAFETY: it only takes flags
        xkb.context = unsafe { context_new(0) };
        if xkb.context.is_null() {
            return Err(Failed { why: "libxkbcommon doesn't start".into() });
        }
        // SAFETY: the context was just made. The state keeps the table alive by itself.
        unsafe {
            let table = table_new(xkb.context, locale().as_ptr(), 0);
            // Without one, dead keys type nothing
            if !table.is_null() {
                xkb.compose = compose_new(table, 0);
                table_unref(table);
            }
        }
        Ok(xkb)
    }

    /// The user's layout, as text. One that isn't understood changes nothing.
    pub(super) fn set_keymap(&mut self, text: &CStr) {
        const TEXT_V1: c_int = 1;
        // SAFETY: the context lives as long as `self`, and the text ends with a zero
        let keymap = unsafe { (self.keymap_from_text)(self.context, text.as_ptr(), TEXT_V1, 0) };
        if keymap.is_null() {
            return;
        }
        self.drop_keymap();
        self.keymap = keymap;
        // SAFETY: the keymap was just made
        self.state = unsafe { (self.state_new)(keymap) };
    }

    fn drop_keymap(&mut self) {
        // SAFETY: both are null, which is allowed, or ours, and replaced after this
        unsafe {
            (self.state_unref)(self.state);
            (self.keymap_unref)(self.keymap);
        }
        self.state = ptr::null_mut();
        self.keymap = ptr::null_mut();
    }

    /// Nothing else here may be asked before there's a layout.
    pub(super) fn has_layout(&self) -> bool {
        !self.state.is_null()
    }

    /// Takes over what the compositor says about modifiers.
    pub(super) fn set_mods(&mut self, depressed: u32, latched: u32, locked: u32, group: u32) -> Mods {
        debug_assert!(self.has_layout());
        // SAFETY: there's a layout
        unsafe { (self.update_mask)(self.state, depressed, latched, locked, 0, 0, group) };
        Mods {
            shift: self.has_mod(c"Shift"),
            ctrl: self.has_mod(c"Control"),
            alt: self.has_mod(c"Mod1"),
            super_key: self.has_mod(c"Mod4"),
        }
    }

    fn has_mod(&self, name: &CStr) -> bool {
        const EFFECTIVE: c_int = 8;
        // SAFETY: there's a layout, and the name ends with a zero
        unsafe { (self.mod_is_active)(self.state, name.as_ptr(), EFFECTIVE) == 1 }
    }

    /// The symbol a key has in the layout that's on, without modifiers.
    pub(super) fn plain(&self, key: u32) -> u32 {
        debug_assert!(self.has_layout());
        let mut list = ptr::null();
        // SAFETY: there's a layout. The list has as many symbols as it returns and belongs to the keymap.
        unsafe {
            let layout = (self.layout)(self.state, key);
            if (self.syms_by_level)(self.keymap, key, layout, 0, &mut list) < 1 { 0 } else { *list }
        }
    }

    /// The symbol a key has with the modifiers that are held.
    pub(super) fn symbol(&self, key: u32) -> u32 {
        debug_assert!(self.has_layout());
        // SAFETY: there's a layout
        unsafe { (self.one_sym)(self.state, key) }
    }

    pub(super) fn repeats(&self, key: u32) -> bool {
        debug_assert!(self.has_layout());
        // SAFETY: there's a layout
        unsafe { (self.repeats)(self.keymap, key) == 1 }
    }

    /// What a press of the key types, through the user's dead keys.
    pub(super) fn typed(&mut self, key: u32, symbol: u32) -> Option<String> {
        debug_assert!(self.has_layout());
        const ACCEPTED: c_int = 1;
        const COMPOSING: c_int = 1;
        const COMPOSED: c_int = 2;
        const CANCELLED: c_int = 3;
        let mut room = [0u8; 64];
        let into = room.as_mut_ptr().cast();
        let mut n = 0;
        // SAFETY: there's a layout, the composing state is checked, and no more is written than there's room for
        unsafe {
            if !self.compose.is_null() && (self.compose_feed)(self.compose, symbol) == ACCEPTED {
                match (self.compose_status)(self.compose) {
                    COMPOSING | CANCELLED => return None,
                    COMPOSED => {
                        n = (self.compose_text)(self.compose, into, room.len());
                        (self.compose_reset)(self.compose);
                    }
                    _ => {}
                }
            }
            if n == 0 {
                n = (self.text)(self.state, key, into, room.len());
            }
        }
        // It returns how long the text is, also when it didn't fit with its zero
        let text = room[..room.len() - 1].get(..usize::try_from(n).ok()?)?;
        Some(String::from_utf8_lossy(text).into_owned())
    }
}

impl Drop for Xkb {
    fn drop(&mut self) {
        self.drop_keymap();
        // SAFETY: both are null, which is allowed, or ours, and nobody uses them after this
        unsafe {
            (self.compose_unref)(self.compose);
            (self.context_unref)(self.context);
        }
    }
}
