//! The functions of fontconfig, HarfBuzz and FreeType that are used, looked up by name, and the structs they fill.

use std::{
    ffi::{CStr, CString, c_char, c_double, c_float, c_int, c_long, c_short, c_uchar, c_uint, c_ushort, c_void},
    ptr::NonNull,
};

use super::FontsError;
use crate::sys::Library;

/// Objects that only their library looks into.
macro_rules! opaque {
    ($($name:ident)*) => {
        $(#[repr(C)]
        pub struct $name {
            _private: [u8; 0],
        })*
    };
}

opaque! { FcConfig FcPattern FcCharSet HbBlob HbFace HbFont HbBuffer HbUnicode FtLibrary }

/// A table of functions, and `load` to fill it from the library.
macro_rules! library {
    ($name:ident from $file:literal { $($f:ident = $symbol:literal ($($arg:ty),*) $(-> $ret:ty)?,)* }) => {
        pub struct $name {
            $(pub $f: unsafe extern "C" fn($($arg),*) $(-> $ret)?),*
        }

        impl $name {
            pub fn load() -> Result<Self, FontsError> {
                let library = open($file)?;
                // SAFETY: these are the declarations in the library's headers
                Ok(Self { $($f: unsafe { function(library, $symbol) }?),* })
            }
        }
    };
}

fn open(name: &CStr) -> Result<Library, FontsError> {
    Library::open(name)
        .ok_or_else(|| FontsError::new(format!("{} isn't installed, and text needs it", name.to_string_lossy())))
}

/// # Safety
///
/// As for [`Library::function`].
unsafe fn function<F: Copy>(library: Library, name: &CStr) -> Result<F, FontsError> {
    // SAFETY: the caller says that `F` is right
    unsafe { library.function(name) }.ok_or_else(|| {
        FontsError::new(format!("The installed libraries are too old, {} is missing", name.to_string_lossy()))
    })
}

library! { Fontconfig from c"libfontconfig.so.1" {
    config_new = c"FcInitLoadConfigAndFonts"() -> *mut FcConfig,
    config_destroy = c"FcConfigDestroy"(*mut FcConfig),
    add_file = c"FcConfigAppFontAddFile"(*mut FcConfig, *const c_char) -> c_int,
    pattern_new = c"FcPatternCreate"() -> *mut FcPattern,
    pattern_destroy = c"FcPatternDestroy"(*mut FcPattern),
    add_text = c"FcPatternAddString"(*mut FcPattern, *const c_char, *const c_char) -> c_int,
    add_int = c"FcPatternAddInteger"(*mut FcPattern, *const c_char, c_int) -> c_int,
    add_real = c"FcPatternAddDouble"(*mut FcPattern, *const c_char, c_double) -> c_int,
    add_bool = c"FcPatternAddBool"(*mut FcPattern, *const c_char, c_int) -> c_int,
    substitute = c"FcConfigSubstitute"(*mut FcConfig, *mut FcPattern, c_int) -> c_int,
    defaults = c"FcDefaultSubstitute"(*mut FcPattern),
    sort = c"FcFontSort"(*mut FcConfig, *mut FcPattern, c_int, *mut *mut FcCharSet, *mut c_int) -> *mut FcFontSet,
    set_destroy = c"FcFontSetDestroy"(*mut FcFontSet),
    prepare = c"FcFontRenderPrepare"(*mut FcConfig, *mut FcPattern, *mut FcPattern) -> *mut FcPattern,
    get_text = c"FcPatternGetString"(*const FcPattern, *const c_char, c_int, *mut *mut c_char) -> c_int,
    get_int = c"FcPatternGetInteger"(*const FcPattern, *const c_char, c_int, *mut c_int) -> c_int,
    get_bool = c"FcPatternGetBool"(*const FcPattern, *const c_char, c_int, *mut c_int) -> c_int,
    get_coverage = c"FcPatternGetCharSet"(*const FcPattern, *const c_char, c_int, *mut *mut FcCharSet) -> c_int,
    get_matrix = c"FcPatternGetMatrix"(*const FcPattern, *const c_char, c_int, *mut *mut FcMatrix) -> c_int,
    covers = c"FcCharSetHasChar"(*const FcCharSet, u32) -> c_int,
    weight = c"FcWeightFromOpenTypeDouble"(c_double) -> c_double,
} }

/// `FcResultMatch`
pub const FC_FOUND: c_int = 0;
/// `FcMatchPattern`
pub const FC_FOR_PATTERN: c_int = 0;
/// `FC_SLANT_ITALIC`
pub const FC_ITALIC: c_int = 100;

#[repr(C)]
pub struct FcFontSet {
    pub count: c_int,
    pub room: c_int,
    pub fonts: *mut *mut FcPattern,
}

#[repr(C)]
pub struct FcMatrix {
    pub xx: c_double,
    pub xy: c_double,
    pub yx: c_double,
    pub yy: c_double,
}

library! { HarfBuzz from c"libharfbuzz.so.0" {
    blob_file = c"hb_blob_create_from_file"(*const c_char) -> *mut HbBlob,
    blob_destroy = c"hb_blob_destroy"(*mut HbBlob),
    face_new = c"hb_face_create"(*mut HbBlob, c_uint) -> *mut HbFace,
    face_destroy = c"hb_face_destroy"(*mut HbFace),
    upem = c"hb_face_get_upem"(*const HbFace) -> c_uint,
    font_new = c"hb_font_create"(*mut HbFace) -> *mut HbFont,
    font_destroy = c"hb_font_destroy"(*mut HbFont),
    set_scale = c"hb_font_set_scale"(*mut HbFont, c_int, c_int),
    set_axes = c"hb_font_set_var_coords_design"(*mut HbFont, *const c_float, c_uint),
    axes = c"hb_ot_var_get_axis_infos"(*mut HbFace, c_uint, *mut c_uint, *mut HbAxis) -> c_uint,
    find_axis = c"hb_ot_var_find_axis_info"(*mut HbFace, u32, *mut HbAxis) -> c_int,
    instance = c"hb_ot_var_named_instance_get_design_coords"(*mut HbFace, c_uint, *mut c_uint, *mut c_float) -> c_uint,
    extents = c"hb_font_get_h_extents"(*mut HbFont, *mut HbExtents) -> c_int,
    buffer_new = c"hb_buffer_create"() -> *mut HbBuffer,
    buffer_destroy = c"hb_buffer_destroy"(*mut HbBuffer),
    buffer_reset = c"hb_buffer_reset"(*mut HbBuffer),
    buffer_text = c"hb_buffer_add_utf8"(*mut HbBuffer, *const c_char, c_int, c_uint, c_int),
    buffer_guess = c"hb_buffer_guess_segment_properties"(*mut HbBuffer),
    buffer_direction = c"hb_buffer_set_direction"(*mut HbBuffer, c_uint),
    shape = c"hb_shape"(*mut HbFont, *mut HbBuffer, *const HbFeature, c_uint),
    infos = c"hb_buffer_get_glyph_infos"(*mut HbBuffer, *mut c_uint) -> *mut HbGlyphInfo,
    places = c"hb_buffer_get_glyph_positions"(*mut HbBuffer, *mut c_uint) -> *mut HbGlyphPlace,
    unicode = c"hb_unicode_funcs_get_default"() -> *mut HbUnicode,
    script = c"hb_unicode_script"(*mut HbUnicode, u32) -> u32,
    category = c"hb_unicode_general_category"(*mut HbUnicode, u32) -> c_uint,
    script_direction = c"hb_script_get_horizontal_direction"(u32) -> c_uint,
} }

/// `HB_DIRECTION_LTR` and `HB_DIRECTION_RTL`
pub const HB_LEFT_TO_RIGHT: c_uint = 4;
pub const HB_RIGHT_TO_LEFT: c_uint = 5;

/// `hb_ot_var_axis_info_t`
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct HbAxis {
    pub index: c_uint,
    pub tag: u32,
    pub name: c_uint,
    pub flags: c_uint,
    pub least: c_float,
    pub usual: c_float,
    pub most: c_float,
    reserved: c_uint,
}

/// `hb_font_extents_t`
#[derive(Default)]
#[repr(C)]
pub struct HbExtents {
    pub ascent: i32,
    pub descent: i32,
    pub line_gap: i32,
    reserved: [i32; 9],
}

/// `hb_feature_t`
#[derive(Clone, Copy)]
#[repr(C)]
pub struct HbFeature {
    pub tag: u32,
    pub value: u32,
    pub start: c_uint,
    pub end: c_uint,
}

/// `hb_glyph_info_t`
#[repr(C)]
pub struct HbGlyphInfo {
    pub id: u32,
    pub mask: u32,
    pub cluster: u32,
    reserved: [u32; 2],
}

/// `hb_glyph_position_t`
#[repr(C)]
pub struct HbGlyphPlace {
    pub advance: i32,
    pub down: i32,
    pub dx: i32,
    pub dy: i32,
    reserved: u32,
}

library! { FreeType from c"libfreetype.so.6" {
    init = c"FT_Init_FreeType"(*mut *mut FtLibrary) -> c_int,
    done = c"FT_Done_FreeType"(*mut FtLibrary) -> c_int,
    face_new = c"FT_New_Face"(*mut FtLibrary, *const c_char, c_long, *mut *mut FtFace) -> c_int,
    face_done = c"FT_Done_Face"(*mut FtFace) -> c_int,
    set_size = c"FT_Set_Char_Size"(*mut FtFace, c_long, c_long, c_uint, c_uint) -> c_int,
    set_strike = c"FT_Select_Size"(*mut FtFace, c_int) -> c_int,
    set_axes = c"FT_Set_Var_Design_Coordinates"(*mut FtFace, c_uint, *mut c_long) -> c_int,
    set_transform = c"FT_Set_Transform"(*mut FtFace, *mut FtMatrix, *mut FtVector),
    load = c"FT_Load_Glyph"(*mut FtFace, c_uint, i32) -> c_int,
    render = c"FT_Render_Glyph"(*mut FtSlot, c_uint) -> c_int,
    embolden = c"FT_Outline_Embolden"(*mut FtOutline, c_long) -> c_int,
} }

/// `FT_FACE_FLAG_SCALABLE`
pub const FT_SCALABLE: c_long = 1;
pub const FT_LOAD_NO_HINTING: i32 = 0x2;
pub const FT_LOAD_NO_BITMAP: i32 = 0x8;
/// `FT_LOAD_TARGET_LIGHT`
pub const FT_LOAD_LIGHT: i32 = 0x10000;
pub const FT_LOAD_COLOR: i32 = 0x10_0000;
/// `FT_RENDER_MODE_NORMAL`
pub const FT_RENDER_NORMAL: c_uint = 0;
/// `FT_GLYPH_FORMAT_OUTLINE`
pub const FT_OUTLINE: c_uint = u32::from_be_bytes(*b"outl");

/// `FT_Matrix`, in 16.16
#[repr(C)]
pub struct FtMatrix {
    pub xx: c_long,
    pub xy: c_long,
    pub yx: c_long,
    pub yy: c_long,
}

/// `FT_Vector`, in 26.6
#[repr(C)]
pub struct FtVector {
    pub x: c_long,
    pub y: c_long,
}

/// `FT_Generic`
#[repr(C)]
pub struct FtGeneric {
    data: *mut c_void,
    finalizer: *mut c_void,
}

/// The beginning of `FT_FaceRec`, only for reading what FreeType made.
#[repr(C)]
pub struct FtFace {
    pub count: c_long,
    pub index: c_long,
    pub flags: c_long,
    pub style: c_long,
    pub glyphs: c_long,
    pub family_name: *mut c_char,
    pub style_name: *mut c_char,
    pub strike_count: c_int,
    pub strikes: *mut FtStrike,
    pub charmap_count: c_int,
    pub charmaps: *mut c_void,
    pub generic: FtGeneric,
    pub bbox: [c_long; 4],
    pub units_per_em: c_ushort,
    pub ascender: c_short,
    pub descender: c_short,
    pub height: c_short,
    pub max_advance_width: c_short,
    pub max_advance_height: c_short,
    pub underline_position: c_short,
    pub underline_thickness: c_short,
    pub slot: *mut FtSlot,
}

/// `FT_Bitmap_Size`, the sizes in 26.6
#[repr(C)]
pub struct FtStrike {
    pub height: c_short,
    pub width: c_short,
    pub size: c_long,
    pub x_ppem: c_long,
    pub y_ppem: c_long,
}

/// The beginning of `FT_GlyphSlotRec`.
#[repr(C)]
pub struct FtSlot {
    pub library: *mut FtLibrary,
    pub face: *mut FtFace,
    pub next: *mut FtSlot,
    pub glyph_index: c_uint,
    pub generic: FtGeneric,
    pub metrics: [c_long; 8],
    pub linear_advance: [c_long; 2],
    pub advance: FtVector,
    pub format: c_uint,
    pub bitmap: FtBitmap,
    pub left: c_int,
    pub top: c_int,
    pub outline: FtOutline,
}

/// `FT_Bitmap`
#[repr(C)]
pub struct FtBitmap {
    pub rows: c_uint,
    pub width: c_uint,
    pub pitch: c_int,
    pub pixels: *mut c_uchar,
    pub grays: c_ushort,
    pub mode: c_uchar,
    pub palette_mode: c_uchar,
    pub palette: *mut c_void,
}

/// `FT_Outline`
#[repr(C)]
pub struct FtOutline {
    pub contour_count: c_ushort,
    pub point_count: c_ushort,
    pub points: *mut FtVector,
    pub tags: *mut c_uchar,
    pub contours: *mut c_ushort,
    pub flags: c_int,
}

/// An object of one of the libraries, which goes when this does. `R` is what the function that ends it returns.
pub struct Owned<T, R = ()> {
    at: NonNull<T>,
    free: unsafe extern "C" fn(*mut T) -> R,
}

impl<T, R> Owned<T, R> {
    /// `None` for null.
    ///
    /// # Safety
    ///
    /// The caller has to own the object at `at`, and `free` has to be the function that ends it.
    pub unsafe fn new(at: *mut T, free: unsafe extern "C" fn(*mut T) -> R) -> Option<Self> {
        Some(Self { at: NonNull::new(at)?, free })
    }

    /// Valid as long as `self` is.
    pub fn at(&self) -> *mut T {
        self.at.as_ptr()
    }
}

impl<T, R> Drop for Owned<T, R> {
    fn drop(&mut self) {
        // SAFETY: `new` was promised that the object is ours to end this way, and it's done only once
        unsafe { (self.free)(self.at()) };
    }
}

/// What a library has in memory as a pointer and a count. The pointer may be null when there's nothing.
///
/// # Safety
///
/// `count` items have to be at `at`, and stay there unchanged for `'a`.
pub unsafe fn list<'a, T>(at: *const T, count: usize) -> &'a [T] {
    if count == 0 {
        return &[];
    }
    // SAFETY: what the caller promises
    unsafe { std::slice::from_raw_parts(at, count) }
}

/// `text` until its first zero.
pub fn c_text(text: &str) -> CString {
    let end = text.find('\0').unwrap_or(text.len());
    CString::new(&text[..end]).expect("cut before the zero")
}
