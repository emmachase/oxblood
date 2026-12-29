//! Dialogs for files and folders, and menus.

use std::ffi::c_void;
use std::rc::Rc;

use oxblood_core::{Answer, Event, FileKind, Question};

use super::Window;
use super::api::{has, items};
use super::endings::endings_of;
use super::pump::pointer;
use super::queue::chosen;
use super::state::{Asked, Shared, shared_of};
use crate::geometry::Pair;
use crate::objc::{Flag, Id, NsString, Obj, Pool, Receiver, Sel, class, msg, sel, text_of};

/// `NSModalResponseOK`
const CHOSEN: i64 = 1;

impl Window {
    /// Answers later with an [`Event::Answer`] with this key. A window has one dialog at a time, a second is cancelled at
    /// once. The app stands still while a menu is open.
    pub fn ask(&self, key: &str, question: &Question) {
        let _pool = Pool::open();
        if let Question::Menu { items } = question {
            self.ask_menu(key, items);
            return;
        }
        if self.shared.asked.borrow().is_some() {
            self.shared.send(chosen(key.to_owned(), Vec::new()));
            return;
        }
        if let Some(panel) = panel_for(question) {
            open_panel(&self.shared, panel, key);
        }
    }

    /// A menu at the pointer. Empty items are lines.
    fn ask_menu(&self, key: &str, items: &[String]) {
        self.shared.menu_key.replace(key.to_owned());
        // SAFETY: the types are those of NSMenu and NSMenuItem. The view has the method, and lives longer than the menu,
        // which only keeps a weak reference to it.
        let has_chosen = unsafe {
            let menu = msg!(class(c"NSMenu"), c"new", fn() -> Option<Id>);
            for (i, item) in items.iter().enumerate() {
                if item.is_empty() {
                    let line = msg!(class(c"NSMenuItem"), c"separatorItem", fn() -> Obj);
                    msg!(menu, c"addItem:", fn(Obj), line);
                    continue;
                }
                // Only Windows marks letters
                let title = NsString::new(&item.replace('&', ""));
                let item = add_item(menu.obj(), &title, sel(c"oxbloodPick:"), "");
                msg!(item, c"setTarget:", fn(Obj), self.shared.state().view);
                msg!(item, c"setTag:", fn(i64), i as i64);
            }
            // The desktop's place, as there's no view. `picked` answers if something was chosen.
            msg!(
                menu,
                c"popUpMenuPositioningItem:atLocation:inView:",
                fn(Obj, Pair, Obj) -> Flag,
                Obj::NIL,
                pointer(),
                Obj::NIL
            )
        };
        if !has_chosen.is_yes() {
            self.shared.send(chosen(key.to_owned(), Vec::new()));
        }
    }
}

/// Adds an item to the end of a menu and returns it.
///
/// # Safety
///
/// It has to be an NSMenu, and `action` a method that takes an object and returns nothing.
pub unsafe fn add_item(menu: Obj, title: &NsString, action: Sel, key: &str) -> Obj {
    // SAFETY: the types are those of NSMenu, which copies the strings
    unsafe {
        msg!(
            menu,
            c"addItemWithTitle:action:keyEquivalent:",
            fn(Obj, Sel, Obj) -> Obj,
            title.obj(),
            action,
            NsString::new(key).obj()
        )
    }
}

fn panel_for(question: &Question) -> Option<Id> {
    // SAFETY: the types are those of NSSavePanel and NSOpenPanel, which is one too. Both exist as long as the pool, and
    // longer when they're kept.
    unsafe {
        let open_panel = || msg!(class(c"NSOpenPanel"), c"openPanel", fn() -> Obj);
        let panel = match question {
            Question::OpenFile { title, kinds, many, folder } => {
                let panel = open_panel();
                msg!(panel, c"setAllowsMultipleSelection:", fn(bool), *many);
                ask_for(panel, title, folder, kinds);
                panel
            }
            Question::SaveFile { title, kinds, name, folder } => {
                let panel = msg!(class(c"NSSavePanel"), c"savePanel", fn() -> Obj);
                if !name.is_empty() {
                    msg!(panel, c"setNameFieldStringValue:", fn(Obj), NsString::new(name).obj());
                }
                ask_for(panel, title, folder, kinds);
                panel
            }
            Question::PickFolder { title, folder } => {
                let panel = open_panel();
                msg!(panel, c"setCanChooseFiles:", fn(bool), false);
                msg!(panel, c"setCanChooseDirectories:", fn(bool), true);
                msg!(panel, c"setCanCreateDirectories:", fn(bool), true);
                ask_for(panel, title, folder, &[]);
                panel
            }
            Question::Menu { .. } => return None,
        };
        Id::keep(panel)
    }
}

/// # Safety
///
/// It has to be an NSSavePanel.
unsafe fn ask_for(panel: Obj, title: &str, folder: &str, kinds: &[FileKind]) {
    // SAFETY: the types are those of NSSavePanel, NSURL and NSMutableArray
    unsafe {
        // These dialogs have no title bar, and the message is where the title would be
        if !title.is_empty() {
            msg!(panel, c"setMessage:", fn(Obj), NsString::new(title).obj());
        }
        if !folder.is_empty() {
            msg!(panel, c"setDirectoryURL:", fn(Obj), file_url(folder));
        }
        // There's no list to choose a kind from: all of them are allowed at once
        let endings = endings_of(kinds);
        if endings.is_empty() {
            return;
        }
        let all = msg!(class(c"NSMutableArray"), c"array", fn() -> Obj);
        for ending in endings {
            msg!(all, c"addObject:", fn(Obj), NsString::new(ending).obj());
        }
        msg!(panel, c"setAllowedFileTypes:", fn(Obj), all);
    }
}

pub fn file_url(path: &str) -> Obj {
    // SAFETY: the type is NSURL's
    unsafe { msg!(class(c"NSURL"), c"fileURLWithPath:", fn(Obj) -> Obj, NsString::new(path).obj()) }
}

/// The paths of files.
///
/// # Safety
///
/// These have to be NSURLs.
pub unsafe fn paths_of(urls: impl Iterator<Item = Obj>) -> Vec<String> {
    // SAFETY: the types are those of NSURL
    let path = |url| unsafe {
        let is_file = msg!(url, c"isFileURL", fn() -> Flag).is_yes();
        is_file.then(|| text_of(msg!(url, c"path", fn() -> Obj)))
    };
    urls.filter_map(path).filter(|path| !path.is_empty()).collect()
}

/// A block, which is how Objective-C passes functions with data. `shared` is the data.
///
/// This one is on the stack. Whoever keeps it copies it, and the copy has a count of the [`Rc`] until it's released.
#[repr(C)]
struct Block {
    class: *const c_void,
    flags: i32,
    reserved: i32,
    code: extern "C" fn(*const Block, i64),
    description: &'static Description,
    shared: *const Shared,
}

#[repr(C)]
struct Description {
    reserved: usize,
    size: usize,
    copy: extern "C" fn(*mut Block, *const Block),
    dispose: extern "C" fn(*const Block),
}

/// `BLOCK_HAS_COPY_DISPOSE`
const HAS_COPY: i32 = 1 << 25;

static DESCRIPTION: Description =
    Description { reserved: 0, size: size_of::<Block>(), copy: block_copied, dispose: block_dropped };

unsafe extern "C" {
    /// Only the address counts.
    safe static _NSConcreteStackBlock: [*const c_void; 32];
}

/// The bytes are copied already.
extern "C" fn block_copied(_to: *mut Block, from: *const Block) {
    // SAFETY: a block that is copied exists, and has a pointer from an `Rc` that exists
    unsafe { Rc::increment_strong_count((*from).shared) }
}

extern "C" fn block_dropped(block: *const Block) {
    // SAFETY: only copies are dropped, and this is the count `block_copied` added for it
    unsafe { Rc::decrement_strong_count((*block).shared) }
}

fn open_panel(shared: &Rc<Shared>, panel: Id, key: &str) {
    let block = Block {
        class: (&raw const _NSConcreteStackBlock).cast(),
        flags: HAS_COPY,
        reserved: 0,
        code: answered,
        description: &DESCRIPTION,
        shared: Rc::as_ptr(shared),
    };
    let window = shared.state().window;
    shared.asked.replace(Some(Asked { panel: panel.clone(), key: key.to_owned() }));
    // SAFETY: the types are those of NSSavePanel, which copies the block to call it later
    unsafe {
        msg!(panel, c"beginSheetModalForWindow:completionHandler:", fn(Obj, *const Block), window, &block);
    }
}

extern "C" fn answered(block: *const Block, response: i64) {
    // SAFETY: the block exists while it's called, and has a count of the `Rc`
    let shared = unsafe { &*(*block).shared };
    // Before the answer, so the app can ask the next thing as soon as it has it
    let Some(Asked { panel, key }) = shared.asked.take() else { return };
    if shared.state().window.is_nil() {
        return;
    }
    // SAFETY: the types are those of NSOpenPanel and NSSavePanel
    let paths = unsafe {
        if response != CHOSEN {
            Vec::new()
        } else if has(panel.obj(), c"URLs") {
            paths_of(items(msg!(panel, c"URLs", fn() -> Obj)))
        } else {
            paths_of(std::iter::once(msg!(panel, c"URL", fn() -> Obj)))
        }
    };
    shared.send(chosen(key, paths));
}

/// An item of a menu was chosen.
pub extern "C" fn picked(view: Obj, _: Sel, item: Obj) {
    let Some(shared) = shared_of(view) else { return };
    // SAFETY: the type is NSMenuItem's
    let tag = unsafe { msg!(item, c"tag", fn() -> i64) };
    let key = shared.menu_key.borrow().clone();
    shared.send(Event::Answer { key, answer: Answer::Item(tag as u32) });
}
