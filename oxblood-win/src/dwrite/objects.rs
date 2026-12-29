//! The two COM objects DirectWrite calls back: `IDWriteTextAnalysisSource`, which gives it the text, and
//! `IDWriteTextAnalysisSink`, which takes the scripts and bidi levels. DirectWrite only has them during a call that gets
//! them, so counting references does nothing.

use std::{ffi::c_void, marker::PhantomData, ptr};

use crate::com::Guid;

use super::api::Script;

const UNKNOWN: Guid = Guid::new(0x00000000_0000_0000_c000_000000000046);
const SOURCE: Guid = Guid::new(0x688e1a58_5094_47c8_adc8_fbcea60ae92b);
const SINK: Guid = Guid::new(0x5810cd44_0ca0_4701_b3fa_bec5182ae4f6);

const S_OK: i32 = 0;
const E_NOINTERFACE: i32 = 0x80004002_u32 as i32;

/// What DirectWrite says about one unit of text. Units with the same can be in one run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Props {
    pub script: u16,
    /// Whether the script is visible, `DWRITE_SCRIPT_SHAPES`
    pub shapes: u8,
    /// The bidi level
    pub level: u8,
}

/// `IDWriteTextAnalysisSource`
#[repr(C)]
pub struct Source<'a> {
    methods: &'static SourceMethods,
    text: *const u16,
    length: u32,
    /// `DWRITE_READING_DIRECTION`: 1 is right to left
    direction: u32,
    locale: *const u16,
    borrows: PhantomData<&'a [u16]>,
}

/// `IDWriteTextAnalysisSink`
#[repr(C)]
pub struct Sink<'a> {
    methods: &'static SinkMethods,
    /// One for every unit of text
    props: &'a mut [Props],
}

type Query = unsafe extern "system" fn(*mut c_void, &Guid, *mut *mut c_void) -> i32;
type Count = extern "system" fn(*mut c_void) -> u32;
type Ignore = extern "system" fn(*mut c_void, u32, u32, *const c_void) -> i32;

#[repr(C)]
struct SourceMethods {
    query: Query,
    add_ref: Count,
    release: Count,
    text_at: unsafe extern "system" fn(&Source, u32, *mut *const u16, *mut u32) -> i32,
    text_before: unsafe extern "system" fn(&Source, u32, *mut *const u16, *mut u32) -> i32,
    direction: extern "system" fn(&Source) -> u32,
    locale: unsafe extern "system" fn(&Source, u32, *mut u32, *mut *const u16) -> i32,
    digits: unsafe extern "system" fn(&Source, u32, *mut u32, *mut *mut c_void) -> i32,
}

#[repr(C)]
struct SinkMethods {
    query: Query,
    add_ref: Count,
    release: Count,
    set_script: extern "system" fn(&mut Sink, u32, u32, &Script) -> i32,
    set_breaks: Ignore,
    set_level: extern "system" fn(&mut Sink, u32, u32, u8, u8) -> i32,
    set_digits: Ignore,
}

static SOURCE_METHODS: SourceMethods = SourceMethods {
    query: query_source,
    add_ref: count,
    release: count,
    text_at,
    text_before,
    direction,
    locale,
    digits,
};

static SINK_METHODS: SinkMethods = SinkMethods {
    query: query_sink,
    add_ref: count,
    release: count,
    set_script,
    set_breaks: ignore,
    set_level,
    set_digits: ignore,
};

impl<'a> Source<'a> {
    /// The locale ends with a zero.
    pub fn new(text: &'a [u16], locale: &'a [u16], rtl: bool) -> Self {
        assert!(locale.contains(&0));
        Self {
            methods: &SOURCE_METHODS,
            text: text.as_ptr(),
            length: text.len() as u32,
            direction: rtl.into(),
            locale: locale.as_ptr(),
            borrows: PhantomData,
        }
    }

    /// How much text there is from `at` on.
    fn rest(&self, at: u32) -> u32 {
        self.length.saturating_sub(at)
    }
}

impl<'a> Sink<'a> {
    pub fn new(props: &'a mut [Props]) -> Self {
        Self { methods: &SINK_METHODS, props }
    }

    fn range(&mut self, at: u32, length: u32) -> &mut [Props] {
        &mut self.props[at as usize..(at + length) as usize]
    }
}

/// Both objects have one interface, and `own` is its id.
///
/// # Safety
///
/// `out` has room for a pointer.
unsafe fn query(this: *mut c_void, own: Guid, asked: &Guid, out: *mut *mut c_void) -> i32 {
    let known = *asked == own || *asked == UNKNOWN;
    // SAFETY: what the caller promises
    unsafe { *out = if known { this } else { ptr::null_mut() } };
    if known { S_OK } else { E_NOINTERFACE }
}

unsafe extern "system" fn query_source(this: *mut c_void, asked: &Guid, out: *mut *mut c_void) -> i32 {
    // SAFETY: COM has room for the answer
    unsafe { query(this, SOURCE, asked, out) }
}

unsafe extern "system" fn query_sink(this: *mut c_void, asked: &Guid, out: *mut *mut c_void) -> i32 {
    // SAFETY: COM has room for the answer
    unsafe { query(this, SINK, asked, out) }
}

extern "system" fn count(_this: *mut c_void) -> u32 {
    1
}

unsafe extern "system" fn text_at(this: &Source, at: u32, out: *mut *const u16, length: *mut u32) -> i32 {
    let inside = at < this.length;
    // SAFETY: DirectWrite has room for both answers, and `at` is inside of the text where it's added
    unsafe {
        *out = if inside { this.text.add(at as usize) } else { ptr::null() };
        *length = this.rest(at);
    }
    S_OK
}

unsafe extern "system" fn text_before(this: &Source, at: u32, out: *mut *const u16, length: *mut u32) -> i32 {
    let inside = at > 0 && at <= this.length;
    // SAFETY: DirectWrite has room for both answers
    unsafe {
        *out = if inside { this.text } else { ptr::null() };
        *length = if inside { at } else { 0 };
    }
    S_OK
}

extern "system" fn direction(this: &Source) -> u32 {
    this.direction
}

unsafe extern "system" fn locale(this: &Source, at: u32, length: *mut u32, out: *mut *const u16) -> i32 {
    // SAFETY: DirectWrite has room for both answers
    unsafe {
        *out = this.locale;
        *length = this.rest(at);
    }
    S_OK
}

/// Digits stay as they are written.
unsafe extern "system" fn digits(this: &Source, at: u32, length: *mut u32, out: *mut *mut c_void) -> i32 {
    // SAFETY: DirectWrite has room for both answers
    unsafe {
        *out = ptr::null_mut();
        *length = this.rest(at);
    }
    S_OK
}

extern "system" fn set_script(this: &mut Sink, at: u32, length: u32, script: &Script) -> i32 {
    for p in this.range(at, length) {
        p.script = script.id;
        p.shapes = script.shapes as u8;
    }
    S_OK
}

extern "system" fn set_level(this: &mut Sink, at: u32, length: u32, _explicit: u8, level: u8) -> i32 {
    for p in this.range(at, length) {
        p.level = level;
    }
    S_OK
}

/// Line breaks and number substitution, which nobody asks for.
extern "system" fn ignore(_this: *mut c_void, _at: u32, _length: u32, _what: *const c_void) -> i32 {
    S_OK
}
