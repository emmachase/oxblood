//! The numbers of an app's shader: from `struct Params` in HLSL to a struct in Rust and the code that hands them over.

use std::fmt::Write;

use crate::args::{Trouble, fail};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Float,
    Float2,
    Float3,
    Float4,
    Color,
}

/// Where a number is: `at` counts floats. No field crosses a multiple of 4.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Param {
    pub(super) name: String,
    pub(super) kind: Kind,
    pub(super) at: usize,
}

impl Kind {
    fn of(hlsl: &str) -> Option<Self> {
        Some(match hlsl {
            "float" => Self::Float,
            "float2" => Self::Float2,
            "float3" => Self::Float3,
            "float4" => Self::Float4,
            "Color" => Self::Color,
            _ => return None,
        })
    }

    fn floats(self) -> usize {
        self.parts().len()
    }

    fn rust(self) -> &'static str {
        match self {
            Self::Float => "f32",
            Self::Float2 => "Vec2",
            Self::Float3 => "[f32; 3]",
            Self::Float4 => "[f32; 4]",
            Self::Color => "Color",
        }
    }

    /// What of oxblood the type is.
    pub(super) fn imported(self) -> Option<&'static str> {
        matches!(self, Self::Float2 | Self::Color).then(|| self.rust())
    }

    /// How to get at each of its floats.
    fn parts(self) -> &'static [&'static str] {
        match self {
            Self::Float => &[""],
            Self::Float2 => &[".x", ".y"],
            Self::Float3 => &["[0]", "[1]", "[2]"],
            Self::Float4 => &["[0]", "[1]", "[2]", "[3]"],
            Self::Color => &[".r", ".g", ".b", ".a"],
        }
    }
}

/// The fields of `struct Params { .. }`, none if there is no such struct.
pub(super) fn params_of(hlsl: &str) -> Result<Vec<Param>, Trouble> {
    let text = without_comments(hlsl);
    let Some((_, rest)) = text.split_once("struct Params") else { return Ok(Vec::new()) };
    let Some((_, rest)) = rest.split_once('{') else { fail!("struct Params has no {{") };
    let Some((body, _)) = rest.split_once('}') else { fail!("struct Params has no }}") };
    let mut out = Vec::new();
    let mut at = 0_usize;
    for field in body.split(';').map(str::trim).filter(|field| !field.is_empty()) {
        let Some((kind, names)) = field.split_once(char::is_whitespace) else {
            fail!("can't read `{field}` in struct Params")
        };
        let Some(kind) = Kind::of(kind) else {
            fail!("{kind} in struct Params: only float, float2, float3, float4 and Color")
        };
        for name in names.split(',').map(str::trim) {
            if name.contains('[') {
                fail!("{name} in struct Params: a list goes into the `values` of p.shader, read with value(i)");
            }
            if at % 4 + kind.floats() > 4 {
                at = at.next_multiple_of(4);
            }
            out.push(Param { name: name.into(), kind, at });
            at += kind.floats();
        }
    }
    Ok(out)
}

fn without_comments(hlsl: &str) -> String {
    hlsl.lines().flat_map(|line| [line.split("//").next().unwrap_or(""), "\n"]).collect()
}

/// Reads them with `numbers` in shaders/custom.hlsl.
pub(super) fn read_params(params: &[Param]) -> String {
    let mut out = String::new();
    for Param { name, kind, at } in params {
        let places = &"xyzw"[at % 4..at % 4 + kind.floats()];
        let _ = writeln!(out, "    u.{name} = numbers({}).{places};", at / 4);
    }
    out
}

/// The struct, and how it becomes what `Painter::shader` takes.
pub(super) fn rust_params(name: &str, file: &str, params: &[Param]) -> String {
    let mut fields = String::new();
    let mut numbers = Vec::new();
    for Param { name, kind, at } in params {
        // What crosses a multiple of 4 begins at the next, and what's between isn't read
        numbers.resize(*at, "0.0".to_string());
        numbers.extend(kind.parts().iter().map(|part| format!("self.{name}{part}")));
        let _ = writeln!(fields, "    pub {name}: {},", kind.rust());
    }
    numbers.resize(numbers.len().next_multiple_of(4), "0.0".into());
    let count = numbers.len();
    let rows: String = numbers.chunks(4).map(|row| format!("            {},\n", row.join(", "))).collect();
    format!(
        "\
/// The numbers of `struct Params` in {file}.
#[derive(Clone, Copy, Debug, Default)]
pub struct {name} {{
{fields}}}

impl {name} {{
    /// For `Painter::shader`.
    #[rustfmt::skip]
    pub fn numbers(&self) -> [f32; {count}] {{
        [
{rows}        ]
    }}
}}
"
    )
}
