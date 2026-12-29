//! Core Foundation, Core Text and Core Graphics as they are called here. What a function with `Create` or `Copy` in its
//! name returns belongs to the caller and is an `Option<Cf>`, everything else is a [`Ref`] that belongs to whoever gave it.

use std::ffi::c_void;
use std::ptr::null;

use crate::geometry::{Bounds, Pair};
use crate::objc::Cf;

/// An object that something else keeps, or null.
pub type Ref = *const c_void;

/// CFRange
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct Span {
    pub at: isize,
    pub count: isize,
}

/// To a CTRun this means all of its glyphs.
pub const ALL: Span = Span { at: 0, count: 0 };

/// CGAffineTransform
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Matrix {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub x: f64,
    pub y: f64,
}

/// CTParagraphStyleSetting
#[repr(C)]
pub struct ParagraphSetting {
    pub what: u32,
    pub size: usize,
    pub value: *const c_void,
}

const _: () = assert!(size_of::<Span>() == 16 && size_of::<Matrix>() == 48 && size_of::<ParagraphSetting>() == 24);

/// Tables of functions that collections keep their objects with. Only their addresses count.
#[repr(C)]
pub struct Callbacks {
    _private: [u8; 0],
}

// CFNumberType
const AS_I64: isize = 4;
const AS_F64: isize = 6;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    safe static kCFTypeArrayCallBacks: Callbacks;
    safe static kCFTypeSetCallBacks: Callbacks;
    safe static kCFTypeDictionaryKeyCallBacks: Callbacks;
    safe static kCFTypeDictionaryValueCallBacks: Callbacks;

    fn CFEqual(a: Ref, b: Ref) -> u8;
    fn CFStringCreateWithCharacters(alloc: Ref, text: *const u16, count: isize) -> Option<Cf>;
    fn CFStringGetLength(string: Ref) -> isize;
    fn CFStringGetCharacters(string: Ref, range: Span, out: *mut u16);
    fn CFNumberCreate(alloc: Ref, kind: isize, value: *const c_void) -> Option<Cf>;
    fn CFNumberGetValue(number: Ref, kind: isize, out: *mut c_void) -> u8;
    fn CFDataCreate(alloc: Ref, bytes: *const u8, count: isize) -> Option<Cf>;
    fn CFArrayCreate(alloc: Ref, items: *const Ref, count: isize, calls: *const Callbacks) -> Option<Cf>;
    fn CFArrayGetCount(array: Ref) -> isize;
    fn CFArrayGetValueAtIndex(array: Ref, at: isize) -> Ref;
    fn CFSetCreate(alloc: Ref, items: *const Ref, count: isize, calls: *const Callbacks) -> Option<Cf>;
    fn CFDictionaryCreate(
        alloc: Ref,
        keys: *const Ref,
        values: *const Ref,
        count: isize,
        key_calls: *const Callbacks,
        value_calls: *const Callbacks,
    ) -> Option<Cf>;
    pub fn CFDictionaryGetValue(dictionary: Ref, key: Ref) -> Ref;
    fn CFDictionaryGetCount(dictionary: Ref) -> isize;
    fn CFDictionaryGetKeysAndValues(dictionary: Ref, keys: *mut Ref, values: *mut Ref);
    pub fn CFAttributedStringCreate(alloc: Ref, string: Ref, attributes: Ref) -> Option<Cf>;
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    pub safe static kCTFontAttributeName: Ref;
    pub safe static kCTParagraphStyleAttributeName: Ref;
    pub safe static kCTFontFamilyNameAttribute: Ref;
    pub safe static kCTFontTraitsAttribute: Ref;
    pub safe static kCTFontWeightTrait: Ref;
    pub safe static kCTFontWidthTrait: Ref;
    pub safe static kCTFontSlantTrait: Ref;
    pub safe static kCTFontSymbolicTrait: Ref;
    pub safe static kCTFontVariationAttribute: Ref;
    pub safe static kCTFontFeatureSettingsAttribute: Ref;
    pub safe static kCTFontOpenTypeFeatureTag: Ref;
    pub safe static kCTFontOpenTypeFeatureValue: Ref;
    pub safe static kCTFontVariationAxisIdentifierKey: Ref;
    pub safe static kCTFontVariationAxisMinimumValueKey: Ref;
    pub safe static kCTFontVariationAxisMaximumValueKey: Ref;

    pub fn CTFontCreateUIFontForLanguage(kind: u32, size: f64, language: Ref) -> Option<Cf>;
    pub fn CTFontCreateWithFontDescriptor(desc: Ref, size: f64, matrix: *const Matrix) -> Option<Cf>;
    /// Null for a matrix or descriptor leaves it as it is.
    pub fn CTFontCreateCopyWithAttributes(font: Ref, size: f64, matrix: *const Matrix, desc: Ref) -> Option<Cf>;
    pub fn CTFontCopyFontDescriptor(font: Ref) -> Option<Cf>;
    pub fn CTFontCopyVariationAxes(font: Ref) -> Option<Cf>;
    pub fn CTFontCopyVariation(font: Ref) -> Option<Cf>;
    pub fn CTFontGetSymbolicTraits(font: Ref) -> u32;
    pub fn CTFontGetMatrix(font: Ref) -> Matrix;
    pub fn CTFontGetSize(font: Ref) -> f64;
    pub fn CTFontGetAscent(font: Ref) -> f64;
    pub fn CTFontGetDescent(font: Ref) -> f64;
    pub fn CTFontGetLeading(font: Ref) -> f64;
    /// `each` may be null. What's returned is around all of the glyphs.
    pub fn CTFontGetBoundingRectsForGlyphs(
        font: Ref,
        orientation: u32,
        glyphs: *const u16,
        each: *mut Bounds,
        count: isize,
    ) -> Bounds;
    pub fn CTFontDrawGlyphs(font: Ref, glyphs: *const u16, places: *const Pair, count: usize, context: Ref);

    pub fn CTFontDescriptorCreateWithAttributes(attributes: Ref) -> Option<Cf>;
    pub fn CTFontDescriptorCreateCopyWithAttributes(desc: Ref, attributes: Ref) -> Option<Cf>;
    pub fn CTFontDescriptorCreateMatchingFontDescriptors(desc: Ref, mandatory: Ref) -> Option<Cf>;
    pub fn CTFontDescriptorCopyAttribute(desc: Ref, name: Ref) -> Option<Cf>;
    pub fn CTFontManagerCreateFontDescriptorsFromData(data: Ref) -> Option<Cf>;

    pub fn CTParagraphStyleCreate(settings: *const ParagraphSetting, count: usize) -> Option<Cf>;
    pub fn CTLineCreateWithAttributedString(string: Ref) -> Option<Cf>;
    pub fn CTLineGetGlyphRuns(line: Ref) -> Ref;
    pub fn CTRunGetGlyphCount(run: Ref) -> isize;
    pub fn CTRunGetStatus(run: Ref) -> u32;
    pub fn CTRunGetAttributes(run: Ref) -> Ref;
    pub fn CTRunGetStringRange(run: Ref) -> Span;
    pub fn CTRunGetGlyphs(run: Ref, range: Span, out: *mut u16);
    pub fn CTRunGetPositions(run: Ref, range: Span, out: *mut Pair);
    pub fn CTRunGetAdvances(run: Ref, range: Span, out: *mut Pair);
    pub fn CTRunGetStringIndices(run: Ref, range: Span, out: *mut isize);
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    pub safe static kCGColorSpaceSRGB: Ref;

    pub fn CGColorSpaceCreateWithName(name: Ref) -> Option<Cf>;
    pub fn CGBitmapContextCreate(
        data: *mut c_void,
        w: usize,
        h: usize,
        bits: usize,
        row: usize,
        space: Ref,
        info: u32,
    ) -> Option<Cf>;
    pub fn CGBitmapContextGetData(context: Ref) -> *mut c_void;
    pub fn CGBitmapContextGetBytesPerRow(context: Ref) -> usize;
    pub fn CGContextClearRect(context: Ref, area: Bounds);
    pub fn CGContextTranslateCTM(context: Ref, x: f64, y: f64);
    pub fn CGContextScaleCTM(context: Ref, x: f64, y: f64);
    pub fn CGContextSetShouldAntialias(context: Ref, on: bool);
    pub fn CGContextSetAllowsFontSmoothing(context: Ref, on: bool);
    pub fn CGContextSetShouldSmoothFonts(context: Ref, on: bool);
    pub fn CGContextSetAllowsFontSubpixelPositioning(context: Ref, on: bool);
    pub fn CGContextSetShouldSubpixelPositionFonts(context: Ref, on: bool);
    pub fn CGContextSetAllowsFontSubpixelQuantization(context: Ref, on: bool);
    pub fn CGContextSetShouldSubpixelQuantizeFonts(context: Ref, on: bool);
}

/// Making small objects only fails without memory.
const NO_MEMORY: &str = "Core Foundation has memory";

/// Null for `None`.
pub fn ref_of(object: &Option<Cf>) -> Ref {
    object.as_ref().map_or(null(), Cf::as_ptr)
}

/// The same objects as plain pointers.
pub fn refs(objects: &[Cf]) -> &[Ref] {
    // SAFETY: a `Cf` is laid out as its pointer
    unsafe { std::slice::from_raw_parts(objects.as_ptr().cast(), objects.len()) }
}

pub fn make_string_of_units(units: &[u16]) -> Cf {
    // SAFETY: it copies as many units as there are
    unsafe { CFStringCreateWithCharacters(null(), units.as_ptr(), units.len() as isize) }.expect(NO_MEMORY)
}

pub fn make_string(text: &str) -> Cf {
    make_string_of_units(&text.encode_utf16().collect::<Vec<u16>>())
}

/// "" for null.
///
/// # Safety
///
/// It has to be null or a CFString.
pub unsafe fn read_string(string: Ref) -> String {
    if string.is_null() {
        return String::new();
    }
    // SAFETY: it's a string, and there's room for all of its units
    unsafe {
        let count = CFStringGetLength(string);
        let mut units = vec![0; count as usize];
        CFStringGetCharacters(string, Span { at: 0, count }, units.as_mut_ptr());
        String::from_utf16_lossy(&units)
    }
}

pub fn make_real(x: f64) -> Cf {
    // SAFETY: `x` is what the kind says, and it's copied
    unsafe { CFNumberCreate(null(), AS_F64, (&raw const x).cast()) }.expect(NO_MEMORY)
}

pub fn make_whole(x: i64) -> Cf {
    // SAFETY: `x` is what the kind says, and it's copied
    unsafe { CFNumberCreate(null(), AS_I64, (&raw const x).cast()) }.expect(NO_MEMORY)
}

/// 0 for null.
///
/// # Safety
///
/// It has to be null or a CFNumber.
pub unsafe fn read_real(number: Ref) -> f64 {
    let mut out = 0.0;
    if !number.is_null() {
        // SAFETY: it's a number, and `out` is what the kind says
        unsafe { CFNumberGetValue(number, AS_F64, (&raw mut out).cast()) };
    }
    out
}

pub fn make_data(bytes: &[u8]) -> Cf {
    // SAFETY: it copies as many bytes as there are
    unsafe { CFDataCreate(null(), bytes.as_ptr(), bytes.len() as isize) }.expect(NO_MEMORY)
}

/// The array keeps the objects by itself.
pub fn make_array(objects: &[Cf]) -> Cf {
    // SAFETY: these are objects, which the callbacks are for
    unsafe { CFArrayCreate(null(), refs(objects).as_ptr(), objects.len() as isize, &raw const kCFTypeArrayCallBacks) }
        .expect(NO_MEMORY)
}

/// A set of one.
///
/// # Safety
///
/// It has to be an object that exists.
pub unsafe fn make_set(object: Ref) -> Cf {
    // SAFETY: as the caller says, and the callbacks are for objects
    unsafe { CFSetCreate(null(), &object, 1, &raw const kCFTypeSetCallBacks) }.expect(NO_MEMORY)
}

/// The dictionary keeps keys and values by itself.
///
/// # Safety
///
/// The keys have to be objects that exist.
pub unsafe fn make_dictionary<const N: usize>(keys: [Ref; N], values: [Cf; N]) -> Cf {
    // SAFETY: as the caller says
    unsafe { make_dictionary_of(&keys, &values) }
}

/// [`make_dictionary`] when it isn't clear how many there are.
///
/// # Safety
///
/// The keys have to be objects that exist, one for each value.
pub unsafe fn make_dictionary_of(keys: &[Ref], values: &[Cf]) -> Cf {
    assert_eq!(keys.len(), values.len());
    // SAFETY: there are as many keys as values, and all are objects, which the callbacks are for
    unsafe {
        CFDictionaryCreate(
            null(),
            keys.as_ptr(),
            refs(values).as_ptr(),
            keys.len() as isize,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        )
    }
    .expect(NO_MEMORY)
}

/// What's in a dictionary, in no order. It belongs to the dictionary.
///
/// # Safety
///
/// It has to be a CFDictionary.
pub unsafe fn entries(dictionary: Ref) -> Vec<(Ref, Ref)> {
    // SAFETY: it's a dictionary, and there's room for as many as it has
    unsafe {
        let count = CFDictionaryGetCount(dictionary) as usize;
        let mut keys = vec![null(); count];
        let mut values = vec![null(); count];
        CFDictionaryGetKeysAndValues(dictionary, keys.as_mut_ptr(), values.as_mut_ptr());
        keys.into_iter().zip(values).collect()
    }
}

/// What's in an array, which it belongs to.
///
/// # Safety
///
/// It has to be a CFArray that exists for as long as this is used, and nothing may change it.
pub unsafe fn items(array: Ref) -> impl ExactSizeIterator<Item = Ref> {
    // SAFETY: it's an array
    let count = unsafe { CFArrayGetCount(array) };
    // SAFETY: still, and `i` is below its length
    (0..count as usize).map(move |i| unsafe { CFArrayGetValueAtIndex(array, i as isize) })
}

/// Whether both are the same font, for example.
pub fn equal(a: &Cf, b: &Cf) -> bool {
    // SAFETY: both exist
    unsafe { CFEqual(a.as_ptr(), b.as_ptr()) != 0 }
}
