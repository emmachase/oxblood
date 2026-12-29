//! Dialogs for files and folders. Each runs on a thread of its own, so neither the app nor its window waits.

use std::ffi::c_void;
use std::marker::PhantomData;
use std::ptr;
use std::sync::Arc;
use std::thread;

use oxblood_core::{Answer, FileKind, Question};

use super::Window;
use super::shared::{Guest, Shared};
use super::sys::*;
use super::translate::{narrow, wide};
use crate::com::{Com, Failed, Guid, check, interface};

const CLASS_OPEN: Guid = Guid::new(0xdc1c5a9c_e88a_4dde_a5a1_60f82a20aef7);
const CLASS_SAVE: Guid = Guid::new(0xc0b4e2f3_ba21_4773_8dba_335ec946eb8b);

/// A kind of files in a dialog: `COMDLG_FILTERSPEC`.
#[repr(C)]
struct KindSpec {
    name: *const u16,
    pattern: *const u16,
}

// Both dialogs start with the methods of `IFileDialog`, which has the id of neither.
macro_rules! file_dialog {
    ($(#[$doc:meta])* $name:ident($iid:expr) $($more:tt)*) => {
        interface! {
            $(#[$doc])*
            $name($iid) {
                3 safe fn show(owner: Hwnd) -> i32;
                4 unsafe fn set_kinds(count: u32, kinds: *const KindSpec) -> i32;
                9 safe fn set_options(flags: u32) -> i32;
                12 safe fn set_folder(folder: &Item) -> i32;
                15 unsafe fn set_name(name: *const u16) -> i32;
                17 unsafe fn set_title(title: *const u16) -> i32;
                22 unsafe fn set_ending(ending: *const u16) -> i32;
                $($more)*
            }
        }
    };
}

file_dialog! {
    /// `IFileOpenDialog`
    OpenDialog(0xd57c7288_d4ad_4768_be02_9d969532d960)
    27 safe fn results(out: &mut Option<Com<Items>>) -> i32;
}

file_dialog! {
    /// `IFileSaveDialog`
    SaveDialog(0x84bccd23_5fde_4cdb_aea4_af64b83d78ab)
    20 safe fn result(out: &mut Option<Com<Item>>) -> i32;
}

interface! {
    /// `IShellItem`
    Item(0x43826d1e_e718_42ee_bc55_a1e261c37bfe) {
        5 safe fn name(form: u32, out: &mut *mut u16) -> i32;
    }

    /// `IShellItemArray`
    Items(0xb63ea76d_1f85_456f_a19c_48159efa858b) {
        7 safe fn count(out: &mut u32) -> i32;
        8 safe fn at(n: u32, out: &mut Option<Com<Item>>) -> i32;
    }
}

// `FOS_` bits
const OVERWRITE_PROMPT: u32 = 2;
const PICK_FOLDERS: u32 = 0x20;
const FORCE_FILE_SYSTEM: u32 = 0x40;
const ALLOW_MANY: u32 = 0x200;
const FILE_MUST_EXIST: u32 = 0x1000;

/// What to ask, as the dialog's thread gets it.
struct DialogAsk {
    title: Option<Vec<u16>>,
    folder: Option<Vec<u16>>,
    name: Option<Vec<u16>>,
    /// The ending to add when the user types none
    ending: Option<Vec<u16>>,
    /// Names and patterns
    kinds: Vec<(Vec<u16>, Vec<u16>)>,
    flags: u32,
    save: bool,
}

/// Empty texts are left out, so that the system has its own.
fn some_text(text: &str) -> Option<Vec<u16>> {
    (!text.is_empty()).then(|| wide(text))
}

/// `*.png;*.jpg`
fn pattern_of(kind: &FileKind) -> String {
    if kind.endings.is_empty() {
        return "*.*".into();
    }
    kind.endings.iter().map(|ending| format!("*.{ending}")).collect::<Vec<_>>().join(";")
}

impl DialogAsk {
    fn new(title: &str, folder: &str, name: &str, kinds: &[FileKind], flags: u32, save: bool) -> Self {
        let ending = kinds.first().and_then(|kind| kind.endings.first());
        Self {
            title: some_text(title),
            // Slashes would make it a web address
            folder: some_text(&folder.replace('/', "\\")),
            name: some_text(name),
            ending: ending.and_then(|ending| some_text(ending)),
            kinds: kinds.iter().map(|kind| (wide(&kind.name), wide(&pattern_of(kind)))).collect(),
            flags,
            save,
        }
    }
}

impl Window {
    /// Answers later with an [`Event::Answer`](oxblood_core::Event::Answer) with this key. A window has one dialog at a
    /// time, a second is cancelled at once. Menus are for [`Window::ask_menu`].
    pub fn ask_file(&self, key: &str, question: &Question) {
        let ask = match question {
            Question::OpenFile { title, kinds, many, folder } => {
                let flags = FILE_MUST_EXIST | FORCE_FILE_SYSTEM | if *many { ALLOW_MANY } else { 0 };
                DialogAsk::new(title, folder, "", kinds, flags, false)
            }
            Question::SaveFile { title, kinds, name, folder } => {
                DialogAsk::new(title, folder, name, kinds, OVERWRITE_PROMPT | FORCE_FILE_SYSTEM, true)
            }
            Question::PickFolder { title, folder } => {
                DialogAsk::new(title, folder, "", &[], PICK_FOLDERS | FORCE_FILE_SYSTEM, false)
            }
            Question::Menu { .. } => return,
        };
        let free = {
            let mut state = self.shared.lock();
            let free = state.guest == Guest::None;
            if free {
                state.guest = Guest::Coming;
                state.guests += 1;
            }
            free
        };
        if !free {
            self.shared.answer(key.into(), Answer::Cancelled);
            return;
        }
        let shared = Arc::clone(&self.shared);
        let own_key = key.to_owned();
        let thread = thread::Builder::new().spawn(move || {
            ask_user(&shared, own_key, &ask);
            // The window may be gone right after this
            shared.lock().guests -= 1;
        });
        if thread.is_err() {
            {
                let mut state = self.shared.lock();
                state.guest = Guest::None;
                state.guests -= 1;
            }
            self.shared.answer(key.into(), Answer::Cancelled);
        }
    }
}

/// The dialog's thread.
fn ask_user(shared: &Shared, key: String, ask: &DialogAsk) {
    shared.lock().guest = Guest::There(GetCurrentThreadId());
    if let Some(desktop) = shared.desktop {
        SetThreadDesktop(desktop);
    }
    SetThreadDpiAwarenessContext(PER_MONITOR_AWARE_V2);
    let _apartment = Apartment::enter();
    let answer = match run_dialog(shared, ask) {
        Ok(Some(paths)) => Answer::Paths(paths),
        Ok(None) | Err(_) => Answer::Cancelled,
    };
    // Before the answer, so the app can ask the next thing as soon as it has it
    shared.lock().guest = Guest::None;
    shared.answer(key, answer);
}

/// COM on this thread, for as long as it lives.
struct Apartment {
    ready: bool,
    /// It belongs to this thread.
    here: PhantomData<*const ()>,
}

impl Apartment {
    /// One of its own, as dialogs want it.
    fn enter() -> Self {
        // COINIT_APARTMENTTHREADED and COINIT_DISABLE_OLE1DDE
        // SAFETY: the thread is new, and the drop takes it back on the same one
        let ready = unsafe { CoInitializeEx(ptr::null(), 6) } >= 0;
        Self { ready, here: PhantomData }
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.ready {
            // SAFETY: for the one `enter` that went well. All objects are gone, since `run_dialog` came back.
            unsafe { CoUninitialize() };
        }
    }
}

/// `None` when there's nothing chosen.
fn run_dialog(shared: &Shared, ask: &DialogAsk) -> Result<Option<Vec<String>>, Failed> {
    let owner = {
        let state = shared.lock();
        // Over the window, which can't be used meanwhile
        if state.visible { state.window } else { Hwnd::NONE }
    };
    // The two have the same methods, but no type in common
    macro_rules! set_up {
        ($type:ty, $class:expr) => {{
            // SAFETY: a class of the system's, which makes an object of the interface it's asked for. In this process:
            // CLSCTX_INPROC_SERVER
            let dialog = unsafe {
                Com::<$type>::make("CoCreateInstance", |iid, out| {
                    CoCreateInstance(&$class, ptr::null_mut(), 1, iid, out)
                })?
            };
            // A dialog without one of these is still good
            dialog.set_options(ask.flags);
            let kinds: Vec<KindSpec> = ask
                .kinds
                .iter()
                .map(|(name, pattern)| KindSpec { name: name.as_ptr(), pattern: pattern.as_ptr() })
                .collect();
            // SAFETY: there are that many kinds, all texts end in a 0, and the dialog copies what it keeps
            unsafe {
                if !kinds.is_empty() {
                    dialog.set_kinds(kinds.len() as u32, kinds.as_ptr());
                }
                if let Some(title) = &ask.title {
                    dialog.set_title(title.as_ptr());
                }
                if let Some(name) = &ask.name {
                    dialog.set_name(name.as_ptr());
                }
                if let Some(ending) = &ask.ending {
                    dialog.set_ending(ending.as_ptr());
                }
            }
            if let Some(folder) = ask.folder.as_deref().and_then(item_at) {
                dialog.set_folder(&folder);
            }
            check(dialog.show(owner), "IFileDialog::Show")?;
            dialog
        }};
    }
    if ask.save {
        let dialog = set_up!(SaveDialog, CLASS_SAVE);
        let item = Com::get("IFileDialog::GetResult", |out| dialog.result(out))?;
        return Ok(Some(path_of(&item).into_iter().collect()));
    }
    let dialog = set_up!(OpenDialog, CLASS_OPEN);
    let items = Com::get("IFileOpenDialog::GetResults", |out| dialog.results(out))?;
    let mut count = 1;
    items.count(&mut count);
    let item = |n| Com::get("IShellItemArray::GetItemAt", |out| items.at(n, out)).ok();
    let paths = (0..count).filter_map(|n| path_of(&*item(n)?)).collect();
    Ok((count > 0).then_some(paths))
}

/// A folder that exists, by its path with a 0.
fn item_at(path: &[u16]) -> Option<Com<Item>> {
    // SAFETY: the path ends in a 0, and it makes an object of the interface it's asked for
    let item = unsafe {
        Com::make("SHCreateItemFromParsingName", |iid, out| {
            SHCreateItemFromParsingName(path.as_ptr(), ptr::null_mut(), iid, out)
        })
    };
    item.ok()
}

fn path_of(item: &Item) -> Option<String> {
    const SIGDN_FILESYSPATH: u32 = 0x8005_8000;
    let mut path = ptr::null_mut();
    if item.name(SIGDN_FILESYSPATH, &mut path) < 0 || path.is_null() {
        return None;
    }
    // SAFETY: it's a text that ends in a 0, and ours to free
    let text = unsafe {
        let text = narrow(&units_at(path));
        CoTaskMemFree(path.cast::<c_void>());
        text
    };
    (!text.is_empty()).then_some(text)
}

/// Closes the dialog on this thread.
pub(super) fn end_dialog(thread: u32) {
    // SAFETY: `end_one` is what it calls, and takes any number
    unsafe { EnumThreadWindows(thread, end_one, 0) };
}

/// The one that can be used, which may be a question on top of the dialog.
unsafe extern "system" fn end_one(window: Hwnd, _data: isize) -> i32 {
    if IsWindowVisible(window) != 0 && IsWindowEnabled(window) != 0 {
        post(window, WM_CLOSE);
    }
    1
}

#[cfg(test)]
mod tests;
