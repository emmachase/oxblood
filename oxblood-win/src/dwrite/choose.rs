//! Which face draws what: families by name, fallback, weights of variable fonts and the app's own fonts.

use std::{collections::HashMap, ptr, slice};

use oxblood_core::{MONO, SERIF, TextSpec};

use crate::com::{Com, Failed, check};

use super::{
    api::{
        AxisRange, AxisValue, Collection, Collection1, Factory, Feature, Font, FontFace, FontFace2, FontFace5,
        FontFile, FontSet, Metrics, Property,
    },
    engine::{Choice, Engine, Face, KnownFace, Loader, Look, Part},
    settings::parse_settings,
};

/// The names to look for before the system's font, best first. In the list of families Segoe UI Variable is three, for small,
/// usual and large text, but each has the `opsz` axis and so all of them.
fn families(font: &str) -> Vec<String> {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    if font.is_empty() {
        Vec::new()
    } else if font == MONO {
        names(&["Cascadia Mono", "Consolas", "Courier New"])
    } else if font == SERIF {
        names(&["Georgia", "Times New Roman"])
    } else {
        vec![font.to_owned(), format!("{font} Text")]
    }
}

/// The system's own. Segoe UI Variable came with Windows 11.
const INTERFACE: [&str; 2] = ["Segoe UI Variable Text", "Segoe UI"];

/// Optical sizes are points and come in quarters, so that whole pixels are exact and there aren't too many faces.
const OPTICAL_STEPS: f32 = 4.0;
const POINTS: f32 = 0.75;
const ANY_SIZE: u32 = u32::MAX;

pub fn optical_steps(size: f32) -> u32 {
    (size.max(0.0) * POINTS * OPTICAL_STEPS + 0.5) as u32
}

pub const WEIGHT_AXIS: u32 = u32::from_le_bytes(*b"wght");
const OPTICAL_AXIS: u32 = u32::from_le_bytes(*b"opsz");
const NORMAL_STRETCH: u32 = 5;
const SIMULATE_BOLD: u32 = 1;
/// More than any font has at once
const MOST_FEATURES: usize = 64;

// `DWRITE_FONT_PROPERTY_ID`
const TYPOGRAPHIC_FAMILY: u32 = 2;
const WINDOWS_FAMILY: u32 = 5;

const ASCII: &str =
    r##" !"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\]^_`abcdefghijklmnopqrstuvwxyz{|}~"##;

fn style_number(italic: bool) -> u32 {
    if italic { 2 } else { 0 }
}

/// UTF-16 with a zero at the end.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

impl Choice {
    fn is_for(&self, spec: &TextSpec, steps: u32) -> bool {
        self.weight == spec.weight
            && self.italic == spec.italic
            && steps >= self.low
            && steps <= self.high
            && spec.font == self.family.as_str()
            && spec.features == self.features.as_str()
    }
}

/// A family in a collection, by its name there.
struct Found {
    collection: Com<Collection>,
    index: u32,
    name: Vec<u16>,
}

impl Engine {
    /// The place in `choices` for everything in `spec`. They are the engine's, see [`Engine::shape`].
    pub fn choose(&mut self, choices: &mut Vec<Choice>, spec: &TextSpec) -> Result<usize, Failed> {
        let steps = optical_steps(spec.size);
        if choices.get(self.last).is_some_and(|c| c.is_for(spec, steps)) {
            return Ok(self.last);
        }
        if let Some(at) = choices.iter().position(|c| c.is_for(spec, steps)) {
            self.last = at;
            return Ok(at);
        }
        let asked = families(&spec.font);
        for (i, name) in asked.iter().map(String::as_str).chain(INTERFACE).enumerate() {
            let Some(found) = self.find_family(name)? else { continue };
            let mut choice = self.make_choice(found, spec, steps)?;
            choice.missing = i >= asked.len() && !asked.is_empty();
            choices.push(choice);
            self.last = choices.len() - 1;
            return Ok(self.last);
        }
        // `ERROR_FILE_NOT_FOUND`
        Err(Failed { code: 0x80070002, what: "no interface font" })
    }

    /// The app's own come before the others.
    fn find_family(&self, name: &str) -> Result<Option<Found>, Failed> {
        let units = wide(name);
        if let Some(own) = &self.own {
            if let Some(index) = family_index(own, &units)? {
                return Ok(Some(Found { collection: own.clone(), index, name: units }));
            }
            if let Some(part) = self.parts.iter().find(|p| p.name == name) {
                return Ok(Some(Found { collection: part.collection.clone(), index: 0, name: wide(&part.family) }));
            }
        }
        let index = family_index(&self.system, &units)?;
        Ok(index.map(|index| Found { collection: self.system.clone(), index, name: units }))
    }

    /// Finds the fonts for a name DirectWrite doesn't know as a family.
    fn add_part(&mut self, own: &Com<Collection>, name: &str) -> Result<(), Failed> {
        if family_index(own, &wide(name))?.is_some() {
            return Ok(());
        }
        let own: Com<Collection1> = own.query("IDWriteFontCollection1")?;
        let set = Com::get("GetFontSet", |out| own.font_set(out))?;
        // By the typographic name and the one for Windows. The regular weight often has only the second, the others both.
        let builder = Com::get("CreateFontSetBuilder", |out| self.factory.set_builder(out))?;
        let mut any = false;
        for property in [TYPOGRAPHIC_FAMILY, WINDOWS_FAMILY] {
            let some = fonts_named(&set, property, name)?;
            if some.count() == 0 {
                continue;
            }
            check(builder.add_set(&some), "AddFontSet")?;
            any = true;
        }
        if !any {
            return Ok(());
        }
        let both = Com::get("CreateFontSet", |out| builder.build(out))?;
        let collection = collection_of(&self.factory, &both)?;
        let family = first_family(&collection)?;
        self.parts.push(Part { name: name.to_owned(), collection, family });
        Ok(())
    }

    fn make_choice(&mut self, found: Found, spec: &TextSpec, steps: u32) -> Result<Choice, Failed> {
        let Found { collection, index, name } = found;
        let settings = parse_settings(&spec.features);
        let own_weight = settings.iter().find(|s| s.tag == WEIGHT_AXIS && s.value >= 1.0 && s.value <= 999.0);
        let weight = own_weight.map_or(spec.weight, |s| s.value as u32);
        let font = family_font(&collection, index, weight, spec.italic)?;
        let ranges = font_ranges(&font)?;
        let given = settings
            .iter()
            .filter(|s| ranges.iter().all(|r| r.tag != s.tag))
            .take(MOST_FEATURES)
            .map(|s| Feature { tag: s.tag, value: s.value.max(0.0) as u32 })
            .collect();
        // All sizes outside of the axis look like its end.
        let (mut low, mut high, mut optical) = (0, ANY_SIZE, 0.0);
        if let Some(axis) = ranges.iter().find(|r| r.tag == OPTICAL_AXIS) {
            let first = (axis.low * OPTICAL_STEPS).ceil() as u32;
            let last = (axis.high * OPTICAL_STEPS).floor() as u32;
            let own = steps.max(first).min(last);
            low = if own == first { 0 } else { own };
            high = if own == last { ANY_SIZE } else { own };
            optical = own as f32 / OPTICAL_STEPS;
        }
        self.looks += 1;
        let look = Look { weight, italic: spec.italic, optical, settings, id: self.looks };
        let base = self.face_number(&font, &look, 1.0)?;
        let mut choice = Choice {
            family: spec.font.as_str().to_owned(),
            weight: spec.weight,
            italic: spec.italic,
            features: spec.features.as_str().to_owned(),
            low,
            high,
            look,
            name,
            collection,
            base,
            ascii: false,
            given,
            missing: false,
            fallback: HashMap::new(),
        };
        choice.ascii = self.has_ascii(&choice)?;
        Ok(choice)
    }

    /// Whether every printable character of ASCII comes from the family itself.
    fn has_ascii(&mut self, choice: &Choice) -> Result<bool, Failed> {
        // This runs before the text to shape is loaded.
        self.text.load(ASCII);
        Ok(self.map_font(0, choice)? == (self.text.units.len(), choice.base))
    }

    /// How many units from `start` on have the same font, and which.
    pub fn map_font(&mut self, start: usize, choice: &Choice) -> Result<(usize, u32), Failed> {
        let (mut length, mut font, mut scale) = (0, None, 1.0);
        let look = &choice.look;
        // SAFETY: the source has the text and outlives the call, and the name ends with a zero
        let code = unsafe {
            self.fallback.map(
                &self.source(),
                start as u32,
                (self.text.units.len() - start) as u32,
                &choice.collection,
                choice.name.as_ptr(),
                look.weight,
                style_number(look.italic),
                NORMAL_STRETCH,
                &mut length,
                &mut font,
                &mut scale,
            )
        };
        check(code, "MapCharacters")?;
        let count = length.max(1) as usize;
        match font {
            Some(font) => Ok((count, self.face_number(&font, look, scale)?)),
            // No font has it: the family's own box for missing characters
            None => Ok((count, choice.base)),
        }
    }

    /// The number of a font with a look at a scale.
    fn face_number(&mut self, font: &Font, look: &Look, scale: f32) -> Result<u32, Failed> {
        // DirectWrite makes a font object for every answer, but gives the same face again while somebody holds it.
        let named = Com::get("CreateFontFace", |out| font.face(out))?;
        let key = KnownFace { face: named.as_raw().addr(), look: look.id, scale: scale.to_bits() };
        if let Some((_, number)) = self.known.get(&key) {
            return Ok(*number);
        }
        let face = with_axes(&named, look)?;
        // Another look may have led to the same.
        let same = self.faces.iter().position(|f| f.face.as_raw() == face.as_raw() && f.scale == scale);
        let number = match same {
            Some(at) => at,
            None => {
                self.faces.push(describe_face(face, scale)?);
                self.faces.len() - 1
            }
        } as u32;
        self.known.insert(key, (named, number));
        Ok(number)
    }

    /// Makes a font file known and returns the names of its families: `names`, or if there are none the first that
    /// DirectWrite has.
    pub fn add_fonts(&mut self, file: Com<FontFile>, names: Vec<String>) -> Result<Vec<String>, Failed> {
        // By itself first, so that one that can't be read changes nothing
        let alone = collect_files(&self.factory, slice::from_ref(&file))?;
        self.files.push(file);
        // One collection of all, as a family can come as a file for each weight
        let own = collect_files(&self.factory, &self.files)?;
        self.own = Some(own.clone());
        // Families that were missing until now may be in it.
        self.choices.clear();
        if names.is_empty() {
            return Ok(vec![first_family(&alone)?]);
        }
        let mut others: Vec<String> = self.parts.drain(..).map(|p| p.name).collect();
        for name in &names {
            if !others.contains(name) {
                others.push(name.clone());
            }
        }
        for name in &others {
            self.add_part(&own, name)?;
        }
        Ok(names)
    }

    pub fn open_file(&self, path: &str) -> Result<Com<FontFile>, Failed> {
        let name = wide(path);
        Com::get("CreateFontFileReference", |out| {
            // SAFETY: the path ends with a zero and is only read during the call, and there needn't be a time
            unsafe { self.factory.file_reference(name.as_ptr(), ptr::null(), out) }
        })
    }

    /// DirectWrite copies the bytes, because nothing is named that owns them.
    pub fn open_bytes(&mut self, bytes: &[u8]) -> Result<Com<FontFile>, Failed> {
        let loader = match &mut self.loader {
            Some(loader) => loader,
            none => none.insert(Loader::new(&self.factory)?),
        };
        Com::get("CreateInMemoryFontFileReference", |out| {
            let size = bytes.len() as u32;
            // SAFETY: there are `size` bytes, and without an owner they are copied
            unsafe { loader.loader.memory_reference(&self.factory, bytes.as_ptr(), size, ptr::null(), out) }
        })
    }
}

/// The place of a family in a collection. The name ends with a zero.
fn family_index(collection: &Collection, name: &[u16]) -> Result<Option<u32>, Failed> {
    assert!(name.contains(&0));
    let (mut index, mut exists) = (0, 0);
    // SAFETY: the name ends with a zero
    check(unsafe { collection.find_family(name.as_ptr(), &mut index, &mut exists) }, "FindFamilyName")?;
    Ok((exists != 0).then_some(index))
}

/// The fonts of a set with this name.
fn fonts_named(set: &FontSet, property: u32, name: &str) -> Result<Com<FontSet>, Failed> {
    let name = wide(name);
    let property = Property { id: property, value: name.as_ptr(), locale: ptr::null() };
    // SAFETY: it's one property, whose value ends with a zero, and both are only read during the call
    Com::get("GetMatchingFonts", |out| unsafe { set.matching(&property, 1, out) })
}

fn family_font(collection: &Collection, index: u32, weight: u32, italic: bool) -> Result<Com<Font>, Failed> {
    let family = Com::get("GetFontFamily", |out| collection.family(index, out))?;
    Com::get("GetFirstMatchingFont", |out| family.first_font(weight, NORMAL_STRETCH, style_number(italic), out))
}

/// The axes of a font and how far they go, none if it isn't variable.
fn font_ranges(font: &Font) -> Result<Vec<AxisRange>, Failed> {
    let named = Com::get("CreateFontFace", |out| font.face(out))?;
    let face: Com<FontFace5> = named.query("IDWriteFontFace5")?;
    if face.is_variable() == 0 {
        return Ok(Vec::new());
    }
    let resource = Com::get("GetFontResource", |out| face.resource(out))?;
    let count = resource.axis_count();
    let mut out = vec![AxisRange::default(); count as usize];
    // SAFETY: there is room for `count`
    check(unsafe { resource.axis_ranges(out.as_mut_ptr(), count) }, "GetFontAxisRanges")?;
    // Some are listed with a single value.
    out.retain(|r| r.low < r.high);
    Ok(out)
}

fn describe_face(face: Com<FontFace>, scale: f32) -> Result<Face, Failed> {
    let mut m = Metrics::default();
    face.metrics(&mut m);
    let units = f32::from(m.em);
    let em = scale / units;
    let color = face.query::<FontFace2>("IDWriteFontFace2")?.is_color() != 0;
    Ok(Face {
        face,
        scale,
        color,
        ascent: f32::from(m.ascent) * em,
        descent: f32::from(m.descent) * em,
        line_gap: f32::from(m.line_gap) * em,
        em: units,
    })
}

/// A variable font with the axes set, the same face if there is nothing to set.
fn with_axes(face: &Com<FontFace>, look: &Look) -> Result<Com<FontFace>, Failed> {
    let old: Com<FontFace5> = face.query("IDWriteFontFace5")?;
    let count = old.axis_count();
    let mut axes = vec![AxisValue::default(); count as usize];
    if count > 0 && old.is_variable() != 0 {
        // SAFETY: there is room for `count`
        check(unsafe { old.axis_values(axes.as_mut_ptr(), count) }, "GetFontAxisValues")?;
    }
    let mut changed = false;
    let mut bold = 0;
    for axis in &mut axes {
        let mut value = axis.value;
        if axis.tag == WEIGHT_AXIS {
            value = look.weight as f32;
            bold = SIMULATE_BOLD;
        }
        if axis.tag == OPTICAL_AXIS && look.optical > 0.0 {
            value = look.optical;
        }
        if let Some(s) = look.settings.iter().find(|s| s.tag == axis.tag) {
            value = s.value;
        }
        changed |= value != axis.value;
        axis.value = value;
    }
    if !changed {
        return Ok(face.clone());
    }
    let resource = Com::get("GetFontResource", |out| old.resource(out))?;
    // No need to fake what the axis does
    let simulations = old.simulations() & !bold;
    let new = Com::get("CreateFontFace", |out| {
        // SAFETY: there are `count` axes, which are only read during the call
        unsafe { resource.face(simulations, axes.as_ptr(), count, out) }
    })?;
    // SAFETY: `IDWriteFontFace5` inherits from `IDWriteFontFace`, so the pointer is good for both, and the count goes along
    Ok(unsafe { Com::from_raw(new.into_raw()) }.expect("it was an object"))
}

/// A collection of what's in the files, the last first, because the first of two that are alike counts.
fn collect_files(factory: &Factory, files: &[Com<FontFile>]) -> Result<Com<Collection>, Failed> {
    let builder = Com::get("CreateFontSetBuilder", |out| factory.set_builder(out))?;
    for file in files.iter().rev() {
        check(builder.add_file(file), "AddFontFile")?;
    }
    let set = Com::get("CreateFontSet", |out| builder.build(out))?;
    collection_of(factory, &set)
}

fn collection_of(factory: &Factory, set: &FontSet) -> Result<Com<Collection>, Failed> {
    Com::get("CreateFontCollectionFromFontSet", |out| factory.collection_of(set, out))
}

fn first_family(collection: &Collection) -> Result<String, Failed> {
    let family = Com::get("GetFontFamily", |out| collection.family(0, out))?;
    let names = Com::get("GetFamilyNames", |out| family.names(out))?;
    let mut length = 0;
    check(names.length(0, &mut length), "GetStringLength")?;
    let mut name = vec![0; length as usize + 1];
    // SAFETY: there is room for the text and its zero
    check(unsafe { names.text(0, name.as_mut_ptr(), length + 1) }, "GetString")?;
    Ok(String::from_utf16_lossy(&name[..length as usize]))
}
