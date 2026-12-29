//! Draws into memory. On a Mac that's with its own card, elsewhere with the Metal of pretend/pretend.cpp, which also
//! complains about what Metal wouldn't allow and counts what's left.

use std::sync::{Mutex, PoisonError};

use oxblood_core::{
    Affine, AtlasPatch, Clip, ImageChange, ImageId, Quad, Rect, Scene, ShaderId, Shape, Step, rect, rgb,
};
use oxblood_pictures::{PANE, clear_pane};

use super::api::Constants;
use super::blur::{blur_plan, blur_variance};
use super::custom::{reading_params, whole_shader};
use super::image::premultiply;
use super::*;
use crate::objc::{Id, Receiver, class, msg};

/// What only the pretend Metal can do.
#[cfg(oxblood_pretend)]
mod pretend {
    use crate::objc::Obj;

    unsafe extern "C" {
        pub(super) safe fn pretend_living() -> u32;
        /// The next list of commands to run ends with an error.
        pub(super) safe fn pretend_fail();
        fn pretend_trouble(to: *mut u8, size: u64) -> u64;
        fn pretend_layer_empty(layer: Obj, empty: bool);
    }

    /// What it didn't like since the last call
    pub(super) fn trouble() -> String {
        let mut out = vec![0; 4096];
        // SAFETY: it writes at most as much as there's room for
        let n = unsafe { pretend_trouble(out.as_mut_ptr(), out.len() as u64) };
        String::from_utf8_lossy(&out[..n as usize]).into_owned()
    }

    /// Whether the layer has no room for a frame
    pub(super) fn set_empty(layer: Obj, empty: bool) {
        // SAFETY: the test keeps the layer
        unsafe { pretend_layer_empty(layer, empty) }
    }
}

type Tested = Result<(), Box<dyn std::error::Error>>;

/// Runs one test at a time, because the pretend Metal isn't for several threads. Afterwards nothing may have been
/// complained about, and nothing may be left.
fn checked(test: impl FnOnce() -> Tested) -> Tested {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    #[cfg(oxblood_pretend)]
    let before = {
        // That of a test that failed
        pretend::trouble();
        pretend::pretend_living()
    };
    test()?;
    #[cfg(oxblood_pretend)]
    {
        assert_eq!(pretend::trouble(), "");
        assert_eq!(pretend::pretend_living(), before, "objects left");
    }
    Ok(())
}

fn headless(w: u32, h: u32) -> Result<Gpu, Error> {
    Gpu::headless(w, h, Options { debug: true, ..Options::default() })
}

fn page(w: u32, h: u32, clear: u32) -> Scene {
    Scene {
        w,
        h,
        clear: rgb(clear),
        data: vec![[0.0; 4]],
        clips: vec![Clip::new(Rect::DEFAULT)],
        xforms: vec![Affine::DEFAULT],
        ..Scene::DEFAULT
    }
}

fn just(s: &mut Scene, q: Quad) {
    s.steps.push(Step::Quads { first: s.quads.len() as u32, count: 1 });
    s.quads.push(q);
}

fn plain(x: f32, y: f32, w: f32, h: f32, color: u32) -> Quad {
    Quad { color: rgb(color).pack(), ..Quad::new(rect(x, y, w, h)) }
}

fn picture(x: f32, y: f32, w: f32, h: f32, shape: Shape, b: u32) -> Quad {
    Quad { color: 0xffffffff, shape, b, ..Quad::new(rect(x, y, w, h)) }
}

/// Quad 0 with a shader that needs no numbers
fn custom(shader: ShaderId) -> Step {
    Step::Custom { quad: 0, shader, data: 0, rows: 0, count: 0, behind: false, reach: 0.0 }
}

/// Red of one pixel
fn red_at(pixels: &[u8], w: u32, x: u32, y: u32) -> i32 {
    pixels[((y * w + x) * 4) as usize].into()
}

#[test]
fn a_layers_opacity_counts_once_where_its_content_overlaps() -> Tested {
    checked(|| {
        let mut gpu = headless(32, 16)?;
        let mut s = page(32, 16, 0x000000);
        let bounds = rect(0.0, 0.0, 32.0, 16.0);
        s.steps.push(Step::Begin { bounds, opacity: 0.5, blur: 0.0, clip: 0, keep: 0, by: 0 });
        just(&mut s, plain(0.0, 0.0, 20.0, 16.0, 0xffffff));
        just(&mut s, plain(10.0, 0.0, 10.0, 16.0, 0xffffff));
        s.steps.push(Step::End);
        gpu.render(&s)?;
        let got = gpu.read_back()?;
        assert!((red_at(&got, 32, 5, 8) - 128).abs() <= 1);
        assert!((red_at(&got, 32, 15, 8) - 128).abs() <= 1);
        assert_eq!(red_at(&got, 32, 25, 8), 0);
        Ok(())
    })
}

/// Whether a point is in two circles that melt together, one `apart` from the other
fn in_drops(x: f32, y: f32, apart: f32) -> bool {
    let a = ((x - 26.0) * (x - 26.0) + (y - 26.0) * (y - 26.0)).sqrt() - 20.0;
    let b = ((x - 26.0 - apart) * (x - 26.0 - apart) + (y - 26.0) * (y - 26.0)).sqrt() - 14.0;
    let h = (24.0 - (a - b).abs()).max(0.0) / 24.0;
    a.min(b) - h * h * 6.0 <= 0.0
}

/// The neck between them gets thinner and tears where they're 46 apart.
#[test]
fn shapes_that_melt_have_clean_edges_also_where_they_tear() -> Tested {
    for apart in [30.0, 42.0, 45.0, 46.0, 47.0] {
        checked(|| {
            let mut s = page(96, 52, 0x000000);
            s.data.extend([
                [0.0, 0.0, 0.0, 0.0],
                [26.0, 26.0, 20.0, 0.0],
                [0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 24.0, 0.0],
                [26.0 + apart, 26.0, 14.0, 0.0],
                [0.0, 0.0, 0.0, 0.0],
                // The shape is these two operations, with one white fill
                [0.0, 1.0, 2.0, 0.0],
                [0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 0.0],
                [1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 0.0],
            ]);
            let all = Quad::new(rect(0.0, 0.0, 96.0, 52.0));
            just(&mut s, Quad { color: 0xffffffff, shape: Shape::Layers, a: 7, b: 10, c: 1, ..all });
            let mut gpu = headless(96, 52)?;
            gpu.render(&s)?;
            let got = gpu.read_back()?;
            let mut worst = 0.0f32;
            for (x, y) in (0..52).flat_map(|y| (0..96).map(move |x| (x, y))) {
                let at = |i: u32| (x as f32 + ((i % 8) as f32 + 0.5) / 8.0, y as f32 + ((i / 8) as f32 + 0.5) / 8.0);
                let inside = (0..64).map(at).filter(|&(x, y)| in_drops(x, y, apart)).count();
                worst = worst.max((red_at(&got, 96, x, y) as f32 - inside as f32 * 255.0 / 64.0).abs());
            }
            assert!(worst <= 26.0, "{apart} apart: {worst}");
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn a_kept_layer_is_used_again_also_with_another_opacity() -> Tested {
    checked(|| {
        let mut gpu = headless(64, 64)?;
        gpu.use_blur();
        let expected = [
            (0.5, 0.0, 7, 0, 128),
            (1.0, 0.0, 7, 1, 255),
            (1.0, 2.0, 7, 1, 255),
            (0.5, 2.0, 7, 1, 128),
            (1.0, 0.0, 8, 0, 255),
            (1.0, 0.0, 7, 0, 255),
        ];
        for (opacity, blur, keep, reused, red) in expected {
            let mut s = page(64, 64, 0x000000);
            let bounds = rect(-8.0, -8.0, 80.0, 80.0);
            s.steps.push(Step::Begin { bounds, opacity, blur, clip: 0, keep, by: 0 });
            just(&mut s, plain(-8.0, -8.0, 80.0, 80.0, 0xffffff));
            s.steps.push(Step::End);
            let d = gpu.render(&s)?;
            assert_eq!(d.reused, reused, "reused at blur {blur}");
            let got = gpu.read_back()?;
            assert!((red_at(&got, 64, 32, 32) - red).abs() <= 1, "layer {keep}");
        }
        Ok(())
    })
}

/// Blurs also read around what they painted, and new textures can have anything in them.
#[test]
fn what_was_in_memory_before_doesnt_show() -> Tested {
    checked(|| {
        let mut gpu = headless(200, 200)?;
        gpu.use_blur();
        let mut s = page(200, 200, 0x000000);
        let bounds = rect(51.0, 51.0, 98.0, 98.0);
        s.steps.push(Step::Begin { bounds, opacity: 1.0, blur: 3.0, clip: 0, keep: 0, by: 0 });
        just(&mut s, plain(60.0, 60.0, 80.0, 80.0, 0xffffff));
        s.steps.push(Step::End);
        gpu.render(&s)?;
        let got = gpu.read_back()?;
        // The same from the top and from the bottom
        for i in 0..12 {
            let (top, bottom) = (red_at(&got, 200, 100, 55 + i), red_at(&got, 200, 100, 144 - i));
            assert!((top - bottom).abs() <= 1, "row {i}: {top} and {bottom}");
        }
        assert_eq!(red_at(&got, 200, 100, 100), 255);
        Ok(())
    })
}

#[test]
fn what_an_app_didnt_turn_on_is_reported_and_drawn_without() -> Tested {
    checked(|| {
        let mut gpu = headless(16, 16)?;
        let mut s = page(16, 16, 0x000000);
        let bounds = rect(0.0, 0.0, 16.0, 16.0);
        s.steps.push(Step::Begin { bounds, opacity: 1.0, blur: 4.0, clip: 0, keep: 0, by: 0 });
        just(&mut s, plain(0.0, 0.0, 8.0, 16.0, 0xffffff));
        s.steps.push(Step::End);
        s.steps.push(Step::Backdrop { quad: 0, blur: 4.0, by: 0 });
        s.steps.push(custom(ShaderId { n: 1 }));
        let d = gpu.render(&s)?;
        assert_eq!(d.needs_blur, 2);
        assert_eq!(d.needs_shader, 1);
        let got = gpu.read_back()?;
        assert_eq!(red_at(&got, 16, 7, 8), 255);
        assert_eq!(red_at(&got, 16, 8, 8), 0);
        Ok(())
    })
}

#[test]
fn pictures_come_change_under_the_same_id_and_go() -> Tested {
    enum Change {
        Nothing,
        Replace(u8),
        Drop,
    }
    use Change::{Drop, Nothing, Replace};

    checked(|| {
        let mut gpu = headless(16, 16)?;
        gpu.use_images();
        let id = ImageId { n: 3 };
        // What should be seen. One that was dropped goes with the frame.
        let changes = [
            (Replace(200), 4, 200),
            (Nothing, 4, 200),
            (Replace(100), 4, 100),
            (Replace(50), 8, 50),
            (Drop, 8, 50),
            (Nothing, 8, 0),
            (Replace(70), 8, 70),
        ];
        for (i, (change, w, expected)) in changes.into_iter().enumerate() {
            let mut s = page(16, 16, 0x000000);
            match change {
                Nothing => {}
                Replace(value) => {
                    let rgba = [value, value, value, 255].repeat((w * w) as usize);
                    s.images.extend([ImageChange::Drop(id), ImageChange::Add { id, w, h: w, rgba }]);
                }
                Drop => s.images.push(ImageChange::Drop(id)),
            }
            just(&mut s, Quad { flags: 1, ..picture(0.0, 0.0, 16.0, 16.0, Shape::Image, 3) });
            gpu.render(&s)?;
            assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), expected, "change {i}");
        }
        Ok(())
    })
}

/// Without reading back in between, so that two frames are on their way at once
#[test]
fn frames_on_their_way_dont_get_in_each_others_way() -> Tested {
    checked(|| {
        let mut gpu = headless(16, 16)?;
        gpu.use_images();
        let id = ImageId { n: 1 };
        for i in 0..9 {
            let mut s = page(16, 16, 0x000000);
            let w = 4 + i % 3;
            let rgba = vec![255; (w * 16) as usize];
            s.images.extend([ImageChange::Drop(id), ImageChange::Add { id, w, h: 4, rgba }]);
            s.atlas.push(AtlasPatch { color: false, page: i / 4, x: 0, y: 0, w: 8, h: 8, pixels: vec![255; 64] });
            just(&mut s, Quad { flags: 1, ..picture(0.0, 0.0, 8.0, 16.0, Shape::Image, 1) });
            just(&mut s, Quad { c: 8 | (8 << 16), ..picture(8.0, 0.0, 8.0, 8.0, Shape::Glyph, i / 4) });
            gpu.render(&s)?;
            gpu.wait_for_frame();
        }
        let got = gpu.read_back()?;
        assert_eq!(red_at(&got, 16, 4, 4), 255);
        assert_eq!(red_at(&got, 16, 12, 4), 255);
        assert_eq!(red_at(&got, 16, 12, 12), 0);
        Ok(())
    })
}

#[test]
fn a_shader_that_doesnt_compile_is_refused_and_the_renderer_goes_on() -> Tested {
    checked(|| {
        let mut gpu = headless(16, 16)?;
        // Something that can't work
        let id = gpu.add_shader("nonsense");
        let mut s = page(16, 16, 0x000000);
        s.quads.push(plain(0.0, 0.0, 16.0, 16.0, 0xffffff));
        s.steps.push(custom(id));
        let why = gpu.render(&s).expect_err("it isn't a shader");
        assert!(why.code != 0 && why.what.starts_with("compiling a shader: "), "{why}");
        assert!(gpu.replace_shader(id, "nonsense").is_err());
        // Without it the next frame is fine
        s.steps = vec![Step::Quads { first: 0, count: 1 }];
        gpu.render(&s)?;
        assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), 255);
        Ok(())
    })
}

#[test]
fn a_scene_of_another_size_changes_the_renderers() -> Tested {
    checked(|| {
        let mut gpu = headless(16, 16)?;
        for (w, h) in [(40, 20), (8, 60), (300, 200)] {
            let mut s = page(w, h, 0x000000);
            just(&mut s, plain(w as f32 - 2.0, h as f32 - 2.0, 2.0, 2.0, 0xffffff));
            gpu.render(&s)?;
            let got = gpu.read_back()?;
            assert_eq!(got.len(), (w * h * 4) as usize);
            assert_eq!(red_at(&got, w, w - 1, h - 1), 255);
            assert_eq!(red_at(&got, w, w - 3, h - 1), 0);
        }
        Ok(())
    })
}

#[test]
fn a_size_that_cant_be_is_an_error_as_often_as_it_comes() -> Tested {
    checked(|| {
        let mut gpu = headless(16, 16)?;
        // Also the second time, when it could seem to have the size already
        for _ in 0..2 {
            assert!(gpu.render(&page(40000, 40000, 0x000000)).is_err());
        }
        let mut s = page(16, 16, 0x000000);
        just(&mut s, plain(0.0, 0.0, 16.0, 16.0, 0xffffff));
        gpu.render(&s)?;
        assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), 255);
        Ok(())
    })
}

#[test]
fn frames_go_to_a_layer_also_while_its_size_changes_or_it_has_no_room() -> Tested {
    checked(|| {
        // SAFETY: `new` is there for every class, and what it returns belongs to the caller
        let layer = unsafe { msg!(class(c"CAMetalLayer"), c"new", fn() -> Option<Id>) }.expect("a layer");
        // SAFETY: it's a layer nobody else has
        let mut gpu = unsafe { Gpu::window(layer.obj().0, 16, 16, Options::default()) }?;
        let frames = [(16, false, false), (16, false, false), (24, true, false), (24, false, true), (24, false, false)];
        for (w, with_window, empty) in frames {
            #[cfg(oxblood_pretend)]
            pretend::set_empty(layer.obj(), empty);
            // A Mac's always has room
            if cfg!(not(oxblood_pretend)) && empty {
                continue;
            }
            gpu.with_window = with_window;
            let mut s = page(w, 16, 0x000000);
            just(&mut s, plain(0.0, 0.0, 8.0, 16.0, 0xffffff));
            let d = gpu.render(&s)?;
            assert_eq!((d.hidden, d.missed, d.lost), (empty, empty, false));
            if empty {
                continue;
            }
            let got = gpu.read_back()?;
            assert_eq!(got.len(), (w * 16 * 4) as usize);
            assert_eq!(red_at(&got, w, 7, 8), 255);
            assert_eq!(red_at(&got, w, 8, 8), 0);
        }
        Ok(())
    })
}

#[test]
fn a_window_without_a_height_still_takes_its_pictures() -> Tested {
    checked(|| {
        let mut gpu = headless(16, 16)?;
        gpu.use_images();
        let mut none = page(16, 0, 0x000000);
        none.images.push(ImageChange::Add { id: ImageId { n: 1 }, w: 1, h: 1, rgba: vec![90, 90, 90, 255] });
        gpu.render(&none)?;
        let mut s = page(16, 16, 0x000000);
        just(&mut s, Quad { flags: 1, ..picture(0.0, 0.0, 16.0, 16.0, Shape::Image, 1) });
        gpu.render(&s)?;
        assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), 90);
        Ok(())
    })
}

/// The second time within ten seconds is a failure.
#[cfg(oxblood_pretend)]
#[test]
fn a_card_that_gives_up_is_opened_again() -> Tested {
    checked(|| {
        let mut gpu = headless(16, 16)?;
        let mut s = page(16, 16, 0x000000);
        just(&mut s, plain(0.0, 0.0, 16.0, 16.0, 0xffffff));
        for again in [false, true] {
            assert!(!gpu.render(&s)?.lost);
            assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), 255);
            pretend::pretend_fail();
            gpu.render(&s)?;
            gpu.finish()?;
            assert_eq!(gpu.messages(), ["the card: made to fail"]);
            let told = gpu.render(&s);
            if again {
                assert_eq!(told.expect_err("it's the second time").what, "the card: made to fail");
            } else {
                assert!(told?.lost);
            }
            assert_eq!(gpu.losses, 1 + u32::from(again));
            // Nothing is there now, and everything can still be called
            assert!(gpu.read_back().is_err());
            gpu.finish()?;
            gpu.wait_for_frame();
        }
        gpu.resize(24, 20)?;
        gpu.render(&s)?;
        assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), 255);
        Ok(())
    })
}

/// A pane that shows what's behind it can't be seen, however it's turned.
#[test]
fn a_shader_reads_exactly_whats_behind_it() -> Tested {
    checked(|| {
        let mut gpu = headless(64, 64)?;
        let pane = gpu.add_shader(PANE.metal);
        // Until the renderer can blur it can't copy either, and says so
        assert_eq!(gpu.render(&clear_pane(Some(pane), 0.0, 0.0))?.needs_blur, 1);
        gpu.use_blur();
        gpu.render(&clear_pane(None, 0.0, 0.0))?;
        let plain = gpu.read_back()?;
        for turns in [0.0, 0.25, 0.07] {
            assert_eq!(gpu.render(&clear_pane(Some(pane), turns, 0.0))?.needs_blur, 0);
            let most = plain.iter().zip(&gpu.read_back()?).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(most <= Some(1), "turned by {turns}: {most:?}");
        }
        // 12 pixels from below
        gpu.render(&clear_pane(Some(pane), 0.0, 12.0))?;
        let moved = gpu.read_back()?;
        for y in 50..150 {
            let row = |y: usize| (y * 300 + 100) * 4..(y * 300 + 200) * 4;
            assert!(moved[row(y)] == plain[row(y + 12)], "row {y}");
        }
        Ok(())
    })
}

/// The shaders of both, the one from Vulkan on the CPU.
#[cfg(all(oxblood_pretend, target_os = "linux"))]
#[test]
fn metal_draws_what_vulkan_draws() -> Tested {
    use oxblood_linux::vulkan;
    use oxblood_pictures::{RINGS, pages};

    let fonts = oxblood_linux::fonts::SystemFonts::open()?;
    let options = vulkan::Options { card: vulkan::Card::Software, ..Default::default() };
    let mut there = vulkan::Gpu::headless(64, 64, options)?;
    there.use_blur();
    there.use_images();
    checked(|| {
        let mut here = headless(64, 64)?;
        here.use_blur();
        here.use_images();
        let (rings, pane) = (there.add_shader(RINGS.spirv), there.add_shader(PANE.spirv));
        assert_eq!((here.add_shader(RINGS.metal), here.add_shader(PANE.metal)), (rings, pane));
        for p in pages(rings, pane, &fonts) {
            there.render(&p.scene)?;
            here.render(&p.scene)?;
            let (theirs, ours) = (there.read_back()?, here.read_back()?);
            assert_eq!(theirs.len(), ours.len());
            // The most of any channel at every pixel
            let off = |(a, b): (&[u8; 4], &[u8; 4])| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max();
            let off: Vec<_> = theirs.as_chunks().0.iter().zip(ours.as_chunks().0).filter_map(off).collect();
            let most = off.iter().max();
            let count = off.iter().filter(|&&d| d > 2).count();
            // One pixel of a stretched arc is 3 off, where a derivative is taken across a corner
            assert!(most <= Some(&3) && count <= 1, "{}: {most:?} at most, {count} pixels", p.name);
        }
        Ok(())
    })
}

#[test]
fn blur_plans_reach_the_variance_asked_for() {
    assert_eq!(blur_plan(3.0).down, 0);
    for sigma in [3.6, 5.0, 8.0, 16.0, 40.0, 90.0] {
        let p = blur_plan(sigma);
        assert!(p.down >= 2);
        assert!(p.offset >= 1.0 && p.offset < 3.0);
        assert!((blur_variance(p.down, p.offset).sqrt() / sigma - 1.0).abs() < 0.001);
    }
}

#[test]
fn pixels_are_premultiplied() {
    let mut out = [9; 8];
    premultiply(&[255, 100, 0, 128, 1, 2, 3, 255], &mut out);
    assert_eq!(out, [128, 50, 0, 128, 1, 2, 3, 255]);
}

#[test]
fn records_are_as_big_as_the_shaders_think() {
    assert_eq!(size_of::<Quad>(), 48);
    assert_eq!(size_of::<Clip>(), 48);
    assert_eq!(size_of::<Affine>(), 48);
    assert_eq!(size_of::<Constants>(), 64);
}

#[test]
fn the_numbers_of_an_apps_shader_are_read_where_its_struct_has_them() -> Tested {
    // By hand: b would cross 4, so it begins the second entry. c fills up the rest of it.
    let read = reading_params("struct Params { float3 a; float2 b; float c, d; Color e; }; // } \n")?;
    let expected = [
        "    u.a = numbers(0).xyz;\n",
        "    u.b = numbers(1).xy;\n",
        "    u.c = numbers(1).z;\n",
        "    u.d = numbers(1).w;\n",
        "    u.e = numbers(2).xyzw;\n",
    ];
    assert_eq!(read, expected.concat());
    assert_eq!(reading_params("float4 shade(Pixel p, Params u) { return 1; }")?, "");
    assert!(reading_params("struct Params { float4x4 m; };").is_err());
    assert!(reading_params("struct Params { float a[8]; };").is_err());
    assert!(reading_params("struct Params { float4 a, b, c, d; float e; };")?.ends_with("u.e = numbers(4).x;\n"));
    Ok(())
}

/// The reading takes the place of the line with @, and a shader without numbers gets an empty struct.
#[test]
fn an_apps_shader_is_put_between_head_and_tail() -> Tested {
    let whole = whole_shader("float4 shade(Pixel p, Params u) { return 1; }")?;
    assert!(whole.contains("struct Params {};\nfloat4 shade(") && !whole.contains("//@"));
    let whole = whole_shader("struct Params { float a; };")?;
    assert!(whole.contains("    Params u;\n    u.a = numbers(0).x;\n    return u;\n") && !whole.contains("Params {}"));
    Ok(())
}
