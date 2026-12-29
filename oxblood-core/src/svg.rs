//! Turns SVG files into the text that [`Ui::icon`] and `icon` in options take. Only apps that call [`svg`] carry this.

use crate::*;

defaults! {
    /// What's inherited from the elements around.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct SvgLook {
        pub(crate) fill: SvgPaint = SvgPaint::Own,
        pub(crate) stroke: SvgPaint = SvgPaint::None,
        pub(crate) width: f32 = 1.0,
        pub(crate) round: bool = false,
        pub(crate) even_odd: bool = false,
        pub(crate) map: SvgMap = SvgMap::DEFAULT,
    }
}

/// `Own` is the text color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SvgPaint {
    None,
    Own,
    Color(u32),
}

defaults! {
    /// x' = a x + c y + e, y' = b x + d y + f
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct SvgMap {
        pub(crate) a: f32 = 1.0,
        pub(crate) b: f32 = 0.0,
        pub(crate) c: f32 = 0.0,
        pub(crate) d: f32 = 1.0,
        pub(crate) e: f32 = 0.0,
        pub(crate) f: f32 = 0.0,
    }
}

impl SvgMap {
    /// First `n`, then this one.
    fn after(self, n: SvgMap) -> SvgMap {
        SvgMap {
            a: self.a * n.a + self.c * n.b,
            b: self.b * n.a + self.d * n.b,
            c: self.a * n.c + self.c * n.d,
            d: self.b * n.c + self.d * n.d,
            e: self.a * n.e + self.c * n.f + self.e,
            f: self.b * n.e + self.d * n.f + self.f,
        }
    }

    fn at(self, p: Vec2) -> Vec2 {
        vec2(self.a * p.x + self.c * p.y + self.e, self.b * p.x + self.d * p.y + self.f)
    }
}

/// A shape before it's written, in the view of the icon.
#[derive(Clone, Debug)]
pub(crate) struct SvgShape {
    pub(crate) ops: Vec<PathOp>,
    pub(crate) paint: SvgPaint,
    pub(crate) width: f32,
    pub(crate) round: bool,
    pub(crate) even_odd: bool,
}

/// The text of an SVG file as an icon in a view of 24 x 24, whatever its own is. Keep what it gives, it reads the file
/// each time. Paths and the simple shapes are drawn, filled or as lines, with their transforms. A file in one color
/// takes the text color, one with several keeps them. Text, pictures, gradients, masks and CSS rules are left out.
pub fn svg(file: &str) -> String {
    let mut shapes: Vec<SvgShape> = Vec::new();
    let mut around = vec![SvgLook::DEFAULT];
    // Inside of something that isn't drawn, how deep
    let mut hidden = 0;
    let mut at = 0;
    while let Some(next) = file[at..].find('<') {
        at += next;
        if file[at..].starts_with("<!--") {
            at += 4;
            at += file[at..].find("-->").unwrap_or(file.len() - at);
            continue;
        }
        let end = tag_end(file.as_bytes(), at);
        let tag = &file[at + 1..end];
        at = file.len().min(end + 1);
        if tag.is_empty() || tag.starts_with(['!', '?']) {
            continue;
        }
        if tag.starts_with('/') {
            if hidden > 0 {
                hidden -= 1;
            } else if around.len() > 1 {
                around.pop();
            }
            continue;
        }
        let closed = tag.ends_with('/');
        let name = tag_name(tag);
        if hidden > 0
            || matches!(name, "defs" | "clipPath" | "mask" | "symbol" | "pattern")
            || svg_value(tag, "display") == "none"
        {
            if !closed {
                hidden += 1;
            }
            continue;
        }
        let mut look = around[around.len() - 1].inside(tag);
        if name == "svg" && around.len() == 1 {
            look.map = view_map(tag);
        }
        let mut ops = shape_ops(name, tag);
        if !ops.is_empty() {
            for op in &mut ops {
                op.a = look.map.at(op.a);
                op.b = look.map.at(op.b);
                op.c = look.map.at(op.c);
            }
            let grown = look.width * (look.map.a * look.map.d - look.map.b * look.map.c).abs().sqrt();
            let lines = look.stroke != SvgPaint::None && grown > 0.0;
            if look.fill != SvgPaint::None {
                let ops = if lines { ops.clone() } else { std::mem::take(&mut ops) };
                shapes.push(SvgShape { ops, paint: look.fill, width: 0.0, round: false, even_odd: look.even_odd });
            }
            if lines {
                shapes.push(SvgShape { ops, paint: look.stroke, width: grown, round: look.round, even_odd: false });
            }
        }
        if !closed {
            around.push(look);
        }
    }
    written(&shapes)
}

/// Where the tag that starts at `at` has its `>`, which may also be in quotes.
fn tag_end(b: &[u8], at: usize) -> usize {
    let mut quote = None;
    for (i, c) in b.iter().enumerate().skip(at + 1) {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
            }
            None if matches!(c, b'"' | b'\'') => quote = Some(c),
            None if *c == b'>' => return i,
            None => {}
        }
    }
    b.len()
}

/// Its name, without the part before a colon.
fn tag_name(tag: &str) -> &str {
    let to = tag.find(|c| c <= ' ' || c == '/').unwrap_or(tag.len());
    let name = &tag[..to];
    name.rsplit_once(':').map_or(name, |(_, name)| name)
}

/// The value of an attribute, or of the same thing in `style`, which counts more. Empty when there's none.
fn svg_value<'a>(tag: &'a str, name: &str) -> &'a str {
    let mut rules = attribute(tag, "style").split(';').filter_map(|rule| rule.split_once(':'));
    match rules.find(|(rule, _)| rule.trim() == name) {
        Some((_, value)) => value.trim(),
        None => attribute(tag, name),
    }
}

fn attribute<'a>(tag: &'a str, name: &str) -> &'a str {
    let b = tag.as_bytes();
    let skip = |at: usize, which: fn(u8) -> bool| at + b[at..].iter().take_while(|c| which(**c)).count();
    let mut at = 0;
    while at < b.len() {
        // To the next name, over the values
        at = skip(at, |c| c > 32 && c != b'=');
        at = skip(at, |c| c <= 32 || c == b'/');
        let from = at;
        at = skip(at, |c| c > 32 && c != b'=');
        let to = at;
        at = skip(at, |c| c <= 32);
        if b.get(at) != Some(&b'=') {
            continue;
        }
        at = skip(at + 1, |c| c <= 32);
        let Some(quote) = b.get(at) else { return "" };
        if !matches!(quote, b'"' | b'\'') {
            continue;
        }
        let first = at + 1;
        at = first + b[first..].iter().take_while(|c| *c != quote).count();
        if &tag[from..to] == name {
            return tag[first..at].trim();
        }
        at = b.len().min(at + 1);
    }
    ""
}

/// All numbers in it.
fn svg_numbers(text: &str) -> Vec<f32> {
    let mut r = SvgReader::DEFAULT;
    let mut out = Vec::new();
    loop {
        let n = svg_number(text.as_bytes(), &mut r);
        if !r.ok {
            return out;
        }
        out.push(n);
    }
}

fn svg_length(tag: &str, name: &str, fallback: f32) -> f32 {
    let mut r = SvgReader::DEFAULT;
    let n = svg_number(svg_value(tag, name).as_bytes(), &mut r);
    if r.ok { n } else { fallback }
}

impl SvgLook {
    fn inside(self, tag: &str) -> SvgLook {
        let mut out = SvgLook {
            fill: paint_of(svg_value(tag, "fill"), self.fill),
            stroke: paint_of(svg_value(tag, "stroke"), self.stroke),
            width: svg_length(tag, "stroke-width", self.width),
            map: self.map.after(transform_of(attribute(tag, "transform"))),
            ..self
        };
        let ends = svg_value(tag, "stroke-linecap");
        if !ends.is_empty() {
            out.round = ends != "butt";
        }
        let rule = svg_value(tag, "fill-rule");
        if !rule.is_empty() {
            out.even_odd = rule == "evenodd";
        }
        if svg_value(tag, "visibility") == "hidden" {
            out.fill = SvgPaint::None;
            out.stroke = SvgPaint::None;
        }
        out
    }
}

fn paint_of(text: &str, before: SvgPaint) -> SvgPaint {
    let color = match text {
        "" | "inherit" => return before,
        "none" | "transparent" => return SvgPaint::None,
        "white" => Some(WHITE),
        "black" => Some(BLACK),
        "red" => Some(rgb(0xff0000)),
        _ if text.starts_with('#') => parse_color(text),
        _ => text.strip_prefix("rgb(").and_then(|list| match svg_numbers(list)[..] {
            [r, g, b, ..] => Some(Color { r: r / 255.0, g: g / 255.0, b: b / 255.0, a: 1.0 }),
            _ => None,
        }),
    };
    match color {
        None => SvgPaint::Own,
        Some(color) if color.a <= 0.0 => SvgPaint::None,
        Some(color) => SvgPaint::Color(color.pack()),
    }
}

fn transform_of(text: &str) -> SvgMap {
    let mut out = SvgMap::DEFAULT;
    let mut rest = text;
    while let Some((name, after)) = rest.split_once('(') {
        let name = name.trim_start_matches(|c| c <= ' ' || c == ',').trim();
        let (numbers, after) = after.split_once(')').unwrap_or((after, ""));
        rest = after;
        let n = svg_numbers(numbers);
        let Some(&first) = n.first() else { continue };
        let second = n.get(1).copied();
        let turn = first / 360.0 * std::f32::consts::TAU;
        let step = match (name, &n[..]) {
            ("translate", _) => SvgMap { e: first, f: second.unwrap_or(0.0), ..SvgMap::DEFAULT },
            ("scale", _) => SvgMap { a: first, d: second.unwrap_or(first), ..SvgMap::DEFAULT },
            ("rotate", _) => {
                let (sin, cos) = turn.sin_cos();
                let c = if let [_, x, y, ..] = n[..] { vec2(x, y) } else { Vec2::DEFAULT };
                SvgMap {
                    a: cos,
                    b: sin,
                    c: 0.0 - sin,
                    d: cos,
                    e: c.x - cos * c.x + sin * c.y,
                    f: c.y - sin * c.x - cos * c.y,
                }
            }
            ("skewX", _) => SvgMap { c: turn.tan(), ..SvgMap::DEFAULT },
            ("skewY", _) => SvgMap { b: turn.tan(), ..SvgMap::DEFAULT },
            ("matrix", &[a, b, c, d, e, f, ..]) => SvgMap { a, b, c, d, e, f },
            _ => SvgMap::DEFAULT,
        };
        out = out.after(step);
    }
    out
}

/// From the file's view into the middle of [`ICON_VIEW`].
fn view_map(tag: &str) -> SvgMap {
    let r = match svg_numbers(attribute(tag, "viewBox"))[..] {
        [x, y, w, h, ..] => rect(x, y, w, h),
        _ => rect(0.0, 0.0, svg_length(tag, "width", 24.0), svg_length(tag, "height", 24.0)),
    };
    if r.is_empty() {
        return SvgMap::DEFAULT;
    }
    let k = (ICON_VIEW.w / r.w).min(ICON_VIEW.h / r.h);
    let c = r.center();
    SvgMap { a: k, d: k, e: ICON_VIEW.w * 0.5 - c.x * k, f: ICON_VIEW.h * 0.5 - c.y * k, ..SvgMap::DEFAULT }
}

pub(crate) fn shape_ops(name: &str, tag: &str) -> Vec<PathOp> {
    let length = |name| svg_length(tag, name, 0.0);
    let mut p = Path::DEFAULT;
    match name {
        "path" => p.svg(svg_value(tag, "d")),
        "circle" | "ellipse" => {
            let r = length("r");
            let c = vec2(length("cx"), length("cy"));
            let rx = svg_length(tag, "rx", r);
            let ry = svg_length(tag, "ry", r);
            if rx > 0.0 && ry > 0.0 {
                p.move_to(vec2(c.x + rx, c.y));
                push_arc(&mut p.ops, c, rx, ry, 0.0, 0.0, std::f32::consts::TAU);
                p.close();
            }
        }
        "rect" => push_rect(&mut p, tag),
        "line" => {
            p.move_to(vec2(length("x1"), length("y1")));
            p.line_to(vec2(length("x2"), length("y2")));
        }
        "polyline" | "polygon" => {
            let n = svg_numbers(attribute(tag, "points"));
            for (i, at) in n.as_chunks::<2>().0.iter().enumerate() {
                let at = vec2(at[0], at[1]);
                if i == 0 { p.move_to(at) } else { p.line_to(at) }
            }
            if name == "polygon" && n.len() > 1 {
                p.close();
            }
        }
        _ => {}
    }
    p.ops
}

fn push_rect(p: &mut Path, tag: &str) {
    let length = |name| svg_length(tag, name, 0.0);
    let r = rect(length("x"), length("y"), length("width"), length("height"));
    if r.is_empty() {
        return;
    }
    // One of the two counts for both
    let rx = svg_length(tag, "rx", length("ry"));
    let ry = svg_length(tag, "ry", rx).min(r.h * 0.5);
    let rx = rx.min(r.w * 0.5);
    let quarter = std::f32::consts::FRAC_PI_2;
    let corner = |p: &mut Path, x: f32, y: f32, start: f32| {
        if rx > 0.0 {
            push_arc(&mut p.ops, vec2(x, y), rx, ry, 0.0, start, quarter);
        }
    };
    p.move_to(vec2(r.x + rx, r.y));
    p.line_to(vec2(r.right() - rx, r.y));
    corner(p, r.right() - rx, r.y + ry, 0.0 - quarter);
    p.line_to(vec2(r.right(), r.bottom() - ry));
    corner(p, r.right() - rx, r.bottom() - ry, 0.0);
    p.line_to(vec2(r.x + rx, r.bottom()));
    corner(p, r.x + rx, r.bottom() - ry, quarter);
    if rx > 0.0 {
        p.line_to(vec2(r.x, r.y + ry));
        corner(p, r.x + rx, r.y + ry, quarter * 2.0);
    }
    p.close();
}

fn written(shapes: &[SvgShape]) -> String {
    let several = shapes.iter().any(|s| s.paint != shapes[0].paint);
    let mut out = String::new();
    for s in shapes {
        if !out.is_empty() {
            out.push('|');
        }
        if several && let SvgPaint::Color(c) = s.paint {
            out.push_str(&color_hex(unpacked(c), true));
            out.push(' ');
        }
        if s.width > 0.0 {
            out.push('~');
            push_short(&mut out, s.width);
            out.push_str(if s.round { " " } else { "b " });
        }
        if s.even_odd {
            out.push_str("! ");
        }
        for op in &s.ops {
            match op.verb {
                PathVerb::Move => push_points(&mut out, 'M', &[op.c]),
                PathVerb::Line => push_points(&mut out, 'L', &[op.c]),
                PathVerb::Quad => push_points(&mut out, 'Q', &[op.a, op.c]),
                PathVerb::Cubic => push_points(&mut out, 'C', &[op.a, op.b, op.c]),
                PathVerb::Close => out.push('Z'),
            }
        }
    }
    out
}

/// What [`Color::pack`] was given, in steps of 1/255.
fn unpacked(c: u32) -> Color {
    let [r, g, b, a] = c.to_le_bytes().map(|byte| f32::from(byte) / 255.0);
    Color { r, g, b, a }
}

fn push_points(out: &mut String, verb: char, points: &[Vec2]) {
    out.push(verb);
    for (i, p) in points.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        push_short(out, p.x);
        out.push(' ');
        push_short(out, p.y);
    }
}

/// Up to three digits after the point, and none that say nothing.
fn push_short(out: &mut String, x: f32) {
    let s = fixed(x, 3);
    let s = s.trim_end_matches('0');
    out.push_str(s.strip_suffix('.').unwrap_or(s));
}
