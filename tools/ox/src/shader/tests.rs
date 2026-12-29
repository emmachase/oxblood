use super::{
    camel, module,
    params::{Kind, params_of, read_params, rust_params},
    wrap,
};
use crate::args::Trouble;

fn whys(hlsl: &str) -> String {
    params_of(hlsl).expect_err("it's refused").why
}

#[test]
fn fields_get_places_that_dont_cross_four_floats() -> Result<(), Trouble> {
    let p = params_of("struct Params { float speed; // how fast; really\n float4 tint; float2 a, b; };")?;
    let places: Vec<_> = p.iter().map(|p| (p.name.as_str(), p.at)).collect();
    assert_eq!(places, [("speed", 0), ("tint", 4), ("a", 8), ("b", 10)]);
    assert_eq!(p[1].kind, Kind::Float4);
    Ok(())
}

#[test]
fn a_shader_without_numbers_has_none() -> Result<(), Trouble> {
    assert!(params_of("float4 shade(Pixel p, Params u) { return 1; }")?.is_empty());
    let whole = wrap("a\n//@ the app's file\n//@ u.name = ..\nb\n", "shade", "C:\\x.hlsl", &[]);
    assert_eq!(
        whole,
        "a\ntypedef float4 Color;\nstruct Params { float none; };\n#line 1 \"C:/x.hlsl\"\nshade\n#line 3 \"custom.hlsl\"\nb\n"
    );
    assert!(module("plain", "oxblood", &[]).contains("use oxblood::Shader;\n"));
    Ok(())
}

#[test]
fn there_can_be_any_number_of_them() -> Result<(), Trouble> {
    let p = params_of("struct Params { float4 a, b, c, d; float e; Color f; };")?;
    assert_eq!((p[4].at, p[5].at), (16, 20));
    let code = rust_params("Many", "many.hlsl", &p);
    assert!(code.contains("-> [f32; 24]"));
    assert!(code.contains(
        "            self.e, 0.0, 0.0, 0.0,\n            self.f.r, self.f.g, self.f.b, self.f.a,\n        ]"
    ));
    Ok(())
}

#[test]
fn lists_and_unknown_types_are_refused() {
    assert!(whys("struct Params { float a[8]; };").contains("value(i)"));
    assert!(whys("struct Params { int a; };").contains("only float"));
    assert_eq!(whys("struct Params"), "struct Params has no {");
}

#[test]
fn numbers_are_read_back_from_where_they_are_put() -> Result<(), Trouble> {
    let p = params_of("struct Params { float x; float3 y; Color z; };")?;
    assert_eq!(read_params(&p), "    u.x = numbers(0).x;\n    u.y = numbers(0).yzw;\n    u.z = numbers(1).xyzw;\n");
    let code = rust_params("Glow", "glow.hlsl", &p);
    assert!(code.contains("            self.x, self.y[0], self.y[1], self.y[2],\n"));
    assert!(code.contains("            self.z.r, self.z.g, self.z.b, self.z.a,\n"));
    Ok(())
}

#[test]
fn a_file_becomes_a_module() -> Result<(), Trouble> {
    let p = params_of("struct Params { Color tint; float2 at; float2 to; };")?;
    let code = module("soft-glow", "oxblood", &p);
    assert!(code.contains("use oxblood::{Color, Shader, Vec2};\n"));
    assert!(code.contains("pub static SOFT_GLOW: Shader") && code.contains("include_bytes!(\"soft-glow.spv\")"));
    assert!(code.contains("pub struct SoftGlow {\n    pub tint: Color,\n    pub at: Vec2,\n"));
    assert_eq!(camel("a_bcd-e"), "ABcdE");
    Ok(())
}
