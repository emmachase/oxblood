//! The parts of DirectWrite in use.

use std::ffi::c_void;

use crate::com::{Com, Failed, Guid, interface};

use super::objects::{Sink, Source};

/// `RECT`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// `DWRITE_GLYPH_RUN`. Every pointer is only read during the call it's for.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct GlyphRun {
    pub face: *const FontFace,
    pub size: f32,
    pub count: u32,
    pub ids: *const u16,
    pub advances: *const f32,
    pub offsets: *const Offset,
    pub sideways: i32,
    pub level: u32,
}

/// `DWRITE_GLYPH_OFFSET`, from the pen on and up
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Offset {
    pub along: f32,
    pub up: f32,
}

/// `DWRITE_COLOR_GLYPH_RUN`
#[repr(C)]
pub struct ColorRun {
    pub run: GlyphRun,
    pub description: *const c_void,
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
    pub palette: u16,
}

/// `DWRITE_FONT_METRICS`
#[derive(Default)]
#[repr(C)]
pub struct Metrics {
    pub em: u16,
    pub ascent: u16,
    pub descent: u16,
    pub line_gap: i16,
    pub cap: u16,
    pub x: u16,
    pub underline_at: i16,
    pub underline: u16,
    pub strike_at: i16,
    pub strike: u16,
}

/// `DWRITE_FONT_AXIS_VALUE`
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct AxisValue {
    pub tag: u32,
    pub value: f32,
}

/// `DWRITE_FONT_AXIS_RANGE`
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct AxisRange {
    pub tag: u32,
    pub low: f32,
    pub high: f32,
}

/// `DWRITE_GLYPH_METRICS`, in the font's own units
#[derive(Default)]
#[repr(C)]
pub struct GlyphBox {
    pub left: i32,
    pub advance: u32,
    pub right: i32,
    pub top: i32,
    pub height: u32,
    pub bottom: i32,
    pub origin: i32,
}

/// `DWRITE_FONT_FEATURE`
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Feature {
    pub tag: u32,
    pub value: u32,
}

/// `DWRITE_TYPOGRAPHIC_FEATURES`
#[repr(C)]
pub struct FeatureList {
    pub features: *const Feature,
    pub count: u32,
}

/// `DWRITE_SCRIPT_ANALYSIS`
#[repr(C)]
pub struct Script {
    pub id: u16,
    pub shapes: u32,
}

/// `DWRITE_FONT_PROPERTY`
#[repr(C)]
pub struct Property {
    pub id: u32,
    pub value: *const u16,
    pub locale: *const u16,
}

#[cfg(target_pointer_width = "64")]
const _: () = {
    assert!(size_of::<GlyphRun>() == 48);
    assert!(size_of::<ColorRun>() == 88);
    assert!(size_of::<Metrics>() == 20);
    assert!(size_of::<GlyphBox>() == 28);
    assert!(size_of::<FeatureList>() == 16);
    assert!(size_of::<Script>() == 8);
    assert!(size_of::<Property>() == 24);
};

interface! {
    /// `IDWriteFactory5`
    pub Factory(0x958db99a_be2a_4f09_af7d_65189803d1d3) {
        3 safe fn system_collection(out: &mut Option<Com<Collection>>, update: i32) -> i32;
        /// The time may be null.
        7 unsafe fn file_reference(path: *const u16, time: *const u64, out: &mut Option<Com<FontFile>>) -> i32;
        10 safe fn rendering_params(out: &mut Option<Com<Params>>) -> i32;
        13 safe fn register_loader(loader: &MemoryLoader) -> i32;
        14 safe fn unregister_loader(loader: &MemoryLoader) -> i32;
        21 safe fn text_analyzer(out: &mut Option<Com<Analyzer>>) -> i32;
        26 safe fn system_fallback(out: &mut Option<Com<Fallback>>) -> i32;
        /// The description and the transform may be null.
        28 unsafe fn color_layers(
            x: f32, y: f32, run: &GlyphRun, description: *const c_void, measuring: u32, transform: *const c_void,
            palette: u32, out: &mut Option<Com<ColorLayers>>,
        ) -> i32;
        /// The transform may be null.
        30 unsafe fn analyze_glyph(
            run: &GlyphRun, transform: *const c_void, mode: u32, measuring: u32, fit: u32, antialias: u32, x: f32, y: f32,
            out: &mut Option<Com<GlyphAnalysis>>,
        ) -> i32;
        37 safe fn collection_of(set: &FontSet, out: &mut Option<Com<Collection>>) -> i32;
        43 safe fn set_builder(out: &mut Option<Com<SetBuilder>>) -> i32;
        44 safe fn memory_loader(out: &mut Option<Com<MemoryLoader>>) -> i32;
    }

    /// `IDWriteInMemoryFontFileLoader`
    pub MemoryLoader(0xdc102f47_a12d_4b1c_822d_9e117e33043f) {
        /// Copies the data if the owner is null.
        4 unsafe fn memory_reference(
            factory: &Factory, data: *const u8, size: u32, owner: *const c_void, out: &mut Option<Com<FontFile>>,
        ) -> i32;
    }

    /// `IDWriteFontFile`
    pub FontFile(0x739d886a_cef5_47dc_8769_1a8b41bebbb0) {}

    /// `IDWriteFontCollection`
    pub Collection(0xa84cee02_3eea_4eee_a827_87c1a02a0fcc) {
        4 safe fn family(index: u32, out: &mut Option<Com<Family>>) -> i32;
        5 unsafe fn find_family(name: *const u16, index: &mut u32, exists: &mut i32) -> i32;
    }

    /// `IDWriteFontCollection1`
    pub Collection1(0x53585141_d9f8_4095_8321_d73cf6bd116c) {
        7 safe fn font_set(out: &mut Option<Com<FontSet>>) -> i32;
    }

    /// `IDWriteFontSet`
    pub FontSet(0x53585141_d9f8_4095_8321_d73cf6bd116b) {
        3 safe fn count() -> u32;
        12 unsafe fn matching(properties: *const Property, count: u32, out: &mut Option<Com<FontSet>>) -> i32;
    }

    /// `IDWriteFontSetBuilder1`
    pub SetBuilder(0x3ff7715f_3cdc_4dc6_9b72_ec5621dccafd) {
        5 safe fn add_set(set: &FontSet) -> i32;
        6 safe fn build(out: &mut Option<Com<FontSet>>) -> i32;
        7 safe fn add_file(file: &FontFile) -> i32;
    }

    /// `IDWriteFontFamily`
    pub Family(0xda20d8ef_812a_4c43_9802_62ec4abd7add) {
        6 safe fn names(out: &mut Option<Com<Names>>) -> i32;
        7 safe fn first_font(weight: u32, stretch: u32, style: u32, out: &mut Option<Com<Font>>) -> i32;
    }

    /// `IDWriteLocalizedStrings`
    pub Names(0x08256209_099a_4b34_b86d_c22b110e7771) {
        7 safe fn length(index: u32, length: &mut u32) -> i32;
        8 unsafe fn text(index: u32, text: *mut u16, room: u32) -> i32;
    }

    /// `IDWriteFont`
    pub Font(0xacd16696_8c14_4f5d_877e_fe3fc1d32737) {
        13 safe fn face(out: &mut Option<Com<FontFace>>) -> i32;
    }

    /// `IDWriteFontFace`
    pub FontFace(0x5f49804d_7024_4d43_bfa9_d25984f53849) {
        8 safe fn metrics(out: &mut Metrics) -> ();
        10 unsafe fn glyph_boxes(ids: *const u16, count: u32, out: *mut GlyphBox, sideways: i32) -> i32;
    }

    /// `IDWriteFontFace2`
    pub FontFace2(0xd8b768ff_64bc_4e66_982b_ec8e87f693f7) {
        30 safe fn is_color() -> i32;
    }

    /// `IDWriteFontFace5`
    pub FontFace5(0x98eff3a5_b667_479a_b145_e2fa5b9fdc29) {
        6 safe fn simulations() -> u32;
        53 safe fn axis_count() -> u32;
        54 unsafe fn axis_values(out: *mut AxisValue, count: u32) -> i32;
        55 safe fn is_variable() -> i32;
        56 safe fn resource(out: &mut Option<Com<Resource>>) -> i32;
    }

    /// `IDWriteFontResource`
    pub Resource(0x1f803a76_6871_48e8_987f_b975551c50f2) {
        5 safe fn axis_count() -> u32;
        7 unsafe fn axis_ranges(out: *mut AxisRange, count: u32) -> i32;
        13 unsafe fn face(simulations: u32, axes: *const AxisValue, count: u32, out: &mut Option<Com<FontFace5>>) -> i32;
    }

    /// `IDWriteTextAnalyzer`
    pub Analyzer(0xb7e6163e_7f46_43b4_84b3_e4e6249c365d) {
        3 unsafe fn scripts(source: &Source, start: u32, length: u32, sink: *mut Sink) -> i32;
        4 unsafe fn levels(source: &Source, start: u32, length: u32, sink: *mut Sink) -> i32;
        7 unsafe fn glyphs(
            text: *const u16, length: u32, face: &FontFace, sideways: i32, rtl: i32, script: &Script, locale: *const u16,
            digits: *const c_void, features: *const *const FeatureList, feature_lengths: *const u32, feature_ranges: u32,
            room: u32, clusters: *mut u16, text_props: *mut u16, ids: *mut u16, glyph_props: *mut u16, count: &mut u32,
        ) -> i32;
        8 unsafe fn placements(
            text: *const u16, clusters: *const u16, text_props: *mut u16, length: u32, ids: *const u16,
            glyph_props: *const u16, count: u32, face: &FontFace, size: f32, sideways: i32, rtl: i32, script: &Script,
            locale: *const u16, features: *const *const FeatureList, feature_lengths: *const u32, feature_ranges: u32,
            advances: *mut f32, offsets: *mut Offset,
        ) -> i32;
    }

    /// `IDWriteFontFallback`
    pub Fallback(0xefa008f9_f7a1_48bf_b05c_f224713cc0ff) {
        3 unsafe fn map(
            source: &Source, start: u32, length: u32, collection: &Collection, family: *const u16, weight: u32,
            style: u32, stretch: u32, mapped: &mut u32, font: &mut Option<Com<Font>>, scale: &mut f32,
        ) -> i32;
    }

    /// `IDWriteGlyphRunAnalysis`
    pub GlyphAnalysis(0x7d97dbf7_e085_42d4_81e3_6a883bded118) {
        3 safe fn bounds(kind: u32, out: &mut Rect) -> i32;
        4 unsafe fn texture(kind: u32, bounds: &Rect, out: *mut u8, size: u32) -> i32;
    }

    /// `IDWriteColorGlyphRunEnumerator`
    pub ColorLayers(0xd31fbe17_f157_41a2_8d24_cb779e0560e8) {
        3 safe fn next(more: &mut i32) -> i32;
        /// What it writes is good until the next call of `next`.
        4 safe fn current(out: &mut *const ColorRun) -> i32;
    }

    /// `IDWriteRenderingParams`
    pub Params(0x2f0da53a_2add_47cd_82ee_d9ec34688e75) {}

    /// `IDWriteRenderingParams1`
    pub Params1(0x94413cf4_a6fc_4248_8b50_6674348fcad3) {
        3 safe fn gamma() -> f32;
        8 safe fn grayscale_contrast() -> f32;
    }
}

#[link(name = "dwrite", kind = "raw-dylib")]
unsafe extern "system" {
    fn DWriteCreateFactory(kind: u32, iid: &Guid, out: *mut *mut c_void) -> i32;
}

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetUserDefaultLocaleName(name: *mut u16, room: i32) -> i32;
}

/// `DWRITE_FACTORY_TYPE_SHARED`
const SHARED: u32 = 0;

pub fn open_factory() -> Result<Com<Factory>, Failed> {
    // SAFETY: it writes an object of the interface it's asked for
    unsafe { Com::make("DWriteCreateFactory", |iid, out| DWriteCreateFactory(SHARED, iid, out)) }
}

/// `LOCALE_NAME_MAX_LENGTH`
pub const LOCALE_UNITS: usize = 85;

/// The user's language, ending with a zero.
pub fn user_locale() -> [u16; LOCALE_UNITS] {
    let mut name = [0; LOCALE_UNITS];
    // SAFETY: there is room for as many units as it's told
    unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), LOCALE_UNITS as i32) };
    name
}
