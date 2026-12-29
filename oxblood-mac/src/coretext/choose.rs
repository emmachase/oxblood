//! Finding the font for a [`TextSpec`]: families by name, weights, slants, features and axes.

use std::{ptr::null, slice};

use oxblood_core::{MONO, SERIF, TextSpec, eq_fold};

use super::{
    FontsError,
    api::{
        CFDictionaryGetValue, CTFontCopyFontDescriptor, CTFontCopyVariation, CTFontCopyVariationAxes,
        CTFontCreateCopyWithAttributes, CTFontCreateUIFontForLanguage, CTFontCreateWithFontDescriptor,
        CTFontDescriptorCopyAttribute, CTFontDescriptorCreateCopyWithAttributes,
        CTFontDescriptorCreateMatchingFontDescriptors, CTFontDescriptorCreateWithAttributes, CTFontGetSymbolicTraits,
        CTParagraphStyleCreate, Matrix, ParagraphSetting, Ref, entries, items, kCTFontAttributeName,
        kCTFontFamilyNameAttribute, kCTFontFeatureSettingsAttribute, kCTFontOpenTypeFeatureTag,
        kCTFontOpenTypeFeatureValue, kCTFontSlantTrait, kCTFontSymbolicTrait, kCTFontTraitsAttribute,
        kCTFontVariationAttribute, kCTFontVariationAxisIdentifierKey, kCTFontVariationAxisMaximumValueKey,
        kCTFontVariationAxisMinimumValueKey, kCTFontWeightTrait, kCTFontWidthTrait, kCTParagraphStyleAttributeName,
        make_array, make_dictionary, make_dictionary_of, make_real, make_set, make_string, make_whole, read_real,
        ref_of, refs,
    },
    engine::{Choice, Engine},
    settings::{Setting, WEIGHT_AXIS, parse_settings, tag_text},
    style::{FontStyle, nearest_style, trait_of_weight, weight_of_trait},
};
use crate::objc::Cf;

/// `kCTFontTraitItalic`
const ITALIC: u32 = 1;

/// `kCTFontUIFontSystem`
const SYSTEM_FONT: u32 = 2;
/// The slant of the system font's italics, as WebKit asks for it
const SYSTEM_SLANT: f64 = 0.07;
/// A font without italics leans about 14 degrees
const LEAN: Matrix = Matrix { a: 1.0, b: 0.0, c: 0.25, d: 1.0, x: 0.0, y: 0.0 };

/// `kCTParagraphStyleSpecifierBaseWritingDirection`, which is one byte
const WRITING_DIRECTION: u32 = 13;

/// Making small objects only fails without memory.
const NO_MEMORY: &str = "Core Text has memory";

pub struct Axis {
    pub tag: u32,
    pub low: f64,
    pub high: f64,
}

/// The families to try before the system's font.
fn families<'a>(font: &'a &'a str) -> &'a [&'a str] {
    match *font {
        "" => &[],
        MONO => &["SF Mono", "Menlo", "Monaco", "Courier New"],
        SERIF => &["Georgia", "Times New Roman"],
        _ => slice::from_ref(font),
    }
}

/// Core Text takes a size of 0 for its usual one.
pub fn real_size(size: f32) -> f64 {
    f64::from(size).max(0.01)
}

impl Engine {
    /// The place in `choices` for everything in `spec`.
    pub fn choose(&mut self, spec: &TextSpec) -> Result<usize, FontsError> {
        let same = |c: &Choice| {
            c.size == spec.size
                && c.weight == spec.weight
                && c.italic == spec.italic
                && c.family == spec.font
                && c.features == spec.features
        };
        if let Some(at) = self.choices.iter().position(same) {
            return Ok(at);
        }
        self.forget_old_choices();
        let (font, missing) = self.make_font(spec)?;
        Ok(self.keep_choice(Choice {
            family: spec.font.clone(),
            weight: spec.weight,
            italic: spec.italic,
            features: spec.features.clone(),
            size: spec.size,
            missing,
            plain: line_attributes(&font, false),
            rtl: line_attributes(&font, true),
            font,
        }))
    }

    /// And whether nobody has its family.
    fn make_font(&self, spec: &TextSpec) -> Result<(Cf, bool), FontsError> {
        let settings = parse_settings(&spec.features);
        let asked = settings.iter().rfind(|s| s.tag == WEIGHT_AXIS && (1.0..=1000.0).contains(&s.value));
        let weight = asked.map_or(spec.weight as f32, |s| s.value);
        let size = real_size(spec.size);
        let named = families(&spec.font.as_str())
            .iter()
            .find_map(|family| self.font_of_family(family, size, weight, spec.italic));
        let system = named.is_none();
        let font =
            named.or_else(|| system_font(size, weight, spec.italic)).ok_or_else(|| FontsError::new("no font"))?;
        let mut font = adjust(font, size, &settings, (!system).then_some(weight));
        // SAFETY: it's a font, the matrix is only read during the call, and the copy is ours
        unsafe {
            if spec.italic
                && CTFontGetSymbolicTraits(font.as_ptr()) & ITALIC == 0
                && let Some(leaning) = CTFontCreateCopyWithAttributes(font.as_ptr(), size, &LEAN, null())
            {
                font = leaning;
            }
        }
        Ok((font, system && !spec.font.is_empty()))
    }

    /// `None` if there is no such family. The app's own come first, the newest before the others.
    fn font_of_family(&self, family: &str, size: f64, weight: f32, italic: bool) -> Option<Cf> {
        let own = self.added.iter().rev().filter(|a| a.names.iter().any(|name| eq_fold(name, family)));
        let own: Vec<Ref> = own.map(|a| a.desc.as_ptr()).collect();
        if !own.is_empty() {
            // SAFETY: these are descriptors, which `added` keeps
            return unsafe { best_font(&own, size, weight, italic) };
        }
        // SAFETY: the names are strings that always exist, and the types are those the functions want. The descriptors
        // live as long as `found`.
        unsafe {
            let wanted = make_dictionary([kCTFontFamilyNameAttribute], [make_string(family)]);
            let desc = CTFontDescriptorCreateWithAttributes(wanted.as_ptr()).expect(NO_MEMORY);
            let must = make_set(kCTFontFamilyNameAttribute);
            let found = CTFontDescriptorCreateMatchingFontDescriptors(desc.as_ptr(), must.as_ptr())?;
            let all: Vec<Ref> = items(found.as_ptr()).collect();
            best_font(&all, size, weight, italic)
        }
    }
}

fn line_attributes(font: &Cf, rtl: bool) -> Cf {
    // `kCTWritingDirectionLeftToRight` or `kCTWritingDirectionRightToLeft`
    let direction = i8::from(rtl);
    let setting = ParagraphSetting { what: WRITING_DIRECTION, size: 1, value: (&raw const direction).cast() };
    // SAFETY: the setting and its byte are copied, and the names are strings that always exist
    unsafe {
        let style = CTParagraphStyleCreate(&setting, 1).expect(NO_MEMORY);
        make_dictionary([kCTFontAttributeName, kCTParagraphStyleAttributeName], [font.clone(), style])
    }
}

fn system_font(size: f64, weight: f32, italic: bool) -> Option<Cf> {
    // SAFETY: without a language it's the user's
    let usual = unsafe { CTFontCreateUIFontForLanguage(SYSTEM_FONT, size, null()) }?;
    if weight == 400.0 && !italic {
        return Some(usual);
    }
    let weight = make_real(trait_of_weight(weight).into());
    let slant = make_real(if italic { SYSTEM_SLANT } else { 0.0 });
    // SAFETY: the names are strings that always exist, and the types are those the functions want
    let other = unsafe {
        let traits = make_dictionary([kCTFontWeightTrait, kCTFontSlantTrait], [weight, slant]);
        let attributes = make_dictionary([kCTFontTraitsAttribute], [traits]);
        let old = CTFontCopyFontDescriptor(usual.as_ptr()).expect(NO_MEMORY);
        CTFontDescriptorCreateCopyWithAttributes(old.as_ptr(), attributes.as_ptr())
            .and_then(|new| CTFontCreateWithFontDescriptor(new.as_ptr(), size, null()))
    };
    other.or(Some(usual))
}

/// # Safety
///
/// These have to be font descriptors.
unsafe fn best_font(all: &[Ref], size: f64, weight: f32, italic: bool) -> Option<Cf> {
    // SAFETY: as the caller says
    let styles = all.iter().map(|desc| unsafe { style_of(*desc) });
    let best = *all.get(nearest_style(styles, weight, italic))?;
    // SAFETY: it's a descriptor, and the font is ours
    unsafe { CTFontCreateWithFontDescriptor(best, size, null()) }
}

/// # Safety
///
/// It has to be a font descriptor.
unsafe fn style_of(desc: Ref) -> FontStyle {
    // SAFETY: the traits are a dictionary, and all that is read from it are numbers
    unsafe {
        let Some(traits) = CTFontDescriptorCopyAttribute(desc, kCTFontTraitsAttribute) else {
            return FontStyle::default();
        };
        let number = |name| read_real(CFDictionaryGetValue(traits.as_ptr(), name));
        FontStyle {
            weight: weight_of_trait(number(kCTFontWeightTrait) as f32),
            italic: number(kCTFontSymbolicTrait) as i64 & i64::from(ITALIC) != 0,
            width: number(kCTFontWidthTrait) as f32,
        }
    }
}

/// The axes of a font and how far they go, none if it isn't variable.
///
/// # Safety
///
/// It has to be a CTFont.
pub unsafe fn axes_of(font: Ref) -> Vec<Axis> {
    // SAFETY: the axes are an array of dictionaries, and all that is read from them are numbers
    unsafe {
        let Some(axes) = CTFontCopyVariationAxes(font) else { return Vec::new() };
        let axis = |axis| {
            let number = |name| read_real(CFDictionaryGetValue(axis, name));
            Axis {
                tag: number(kCTFontVariationAxisIdentifierKey) as u32,
                low: number(kCTFontVariationAxisMinimumValueKey),
                high: number(kCTFontVariationAxisMaximumValueKey),
            }
        };
        items(axes.as_ptr()).map(axis).collect()
    }
}

/// Sets axes and features. `weight` is for a family found by name. The system's font has its weight already, together with
/// spacing that would be lost.
fn adjust(font: Cf, size: f64, settings: &[Setting], weight: Option<f32>) -> Cf {
    // SAFETY: it's a font
    let axes = unsafe { axes_of(font.as_ptr()) };
    let has = |tag| axes.iter().any(|a| a.tag == tag);
    let mut changes: Vec<Setting> = Vec::new();
    let mut features: Vec<Cf> = Vec::new();
    if let Some(value) = weight
        && has(WEIGHT_AXIS)
    {
        changes.push(Setting { tag: WEIGHT_AXIS, value });
    }
    for s in settings {
        if has(s.tag) {
            changes.retain(|c| c.tag != s.tag);
            changes.push(*s);
        } else {
            let entry = [make_string(&tag_text(s.tag)), make_whole(s.value.max(0.0) as i64)];
            // SAFETY: the names are strings that always exist
            features.push(unsafe { make_dictionary([kCTFontOpenTypeFeatureTag, kCTFontOpenTypeFeatureValue], entry) });
        }
    }
    let (mut keys, mut values) = (Vec::new(), Vec::new());
    if !changes.is_empty() {
        keys.push(kCTFontVariationAttribute);
        values.push(varied(&font, &changes));
    }
    if !features.is_empty() {
        keys.push(kCTFontFeatureSettingsAttribute);
        values.push(make_array(&features));
    }
    if keys.is_empty() {
        return font;
    }
    // SAFETY: the names are strings that always exist, the types are those the functions want, and the copy is ours
    let new = unsafe {
        let attributes = make_dictionary_of(&keys, &values);
        let desc = CTFontDescriptorCreateWithAttributes(attributes.as_ptr());
        CTFontCreateCopyWithAttributes(font.as_ptr(), size, null(), ref_of(&desc))
    };
    new.unwrap_or(font)
}

/// The font's axes with some of them changed
fn varied(font: &Cf, changes: &[Setting]) -> Cf {
    // SAFETY: it's a font, and its variation is a dictionary from numbers to numbers
    let mut all: Vec<(i64, f64)> = unsafe {
        CTFontCopyVariation(font.as_ptr()).map_or(Vec::new(), |old| {
            entries(old.as_ptr()).into_iter().map(|(tag, value)| (read_real(tag) as i64, read_real(value))).collect()
        })
    };
    for c in changes {
        all.retain(|a| a.0 != i64::from(c.tag));
        all.push((c.tag.into(), c.value.into()));
    }
    let (keys, values): (Vec<Cf>, Vec<Cf>) = all.into_iter().map(|(tag, x)| (make_whole(tag), make_real(x))).unzip();
    // SAFETY: the keys are ours
    unsafe { make_dictionary_of(refs(&keys), &values) }
}
