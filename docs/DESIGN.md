# oxblood's design

oxblood is a native GUI library in Rust, a port of [spectrin](https://github.com/emmachase/spectrin). App code reads like
immediate mode: a function declares the whole window every frame. Behind it is a retained tree, so nodes keep state, move smoothly and can be
inspected. It draws with D3D12, Vulkan or Metal directly.

The research behind these decisions is in [research](research). It was made for spectrin, so its code is in Blood. Where it
differs from this file, this file wins.

## What an app looks like

```rust,no_run
use oxblood as ox;
use oxblood::{Ui, style};

#[derive(Default)]
struct App {
    count: i64,
}

fn view(app: &mut App, ui: &mut Ui) {
    let bg = ui.theme.bg;
    ui.col(style().fill().center().gap(16.0).bg(bg), |ui| {
        ui.text(&app.count.to_string(), style().size(48.0).bold());
        ui.row(style().gap(8.0), |ui| {
            if ui.button("Less", style()) {
                app.count -= 1;
            }
            if ui.button("More", style().accent()) {
                app.count += 1;
            }
        });
    });
}

fn main() {
    let mut app = App::default();
    let mut win = ox::open(ox::window("Counter", 420.0, 280.0));
    while win.frame() {
        view(&mut app, &mut win.ui);
    }
}
```

- Every element takes the same flat `Style`, filled in by chained setters: `style().gap(8.0).pad(12.0)`. It's a plain struct
  with public fields, so `Style { gap: 8.0, ..base }` works as well, and shared styles are functions that return a `Style`.
  Setters come from the macro `options!`, which also makes the struct and its defaults. Macros by example are all there is:
  no procedural ones, which would cost every app seconds to compile.
- The app owns the loop. Files, network and anything else with effects go between frames. `Ui` itself has no effects, so
  views run in tests without a window.
- Containers return nothing. Inside one, `ui.clicked()`, `ui.hovered()`, `ui.drag()` and the like are about the open
  node. Widgets that are pressed or edited return `bool`.
- Sizes are known after layout: `ui.laid()` and `ui.rect_of(id)` give the last one, and when it changes the app declares
  again before anything is painted.
- `ui.wake_in(secs)` asks for a frame later. Without it, and with nothing moving, there are no frames.
- No closure is stored, so nothing has to live longer than the call and views borrow the app as they like. Questions to the
  system have a key instead: `ui.ask("save", Question::SaveFile { .. })` now, `if let Some(a) = ui.answer("save")` some
  frames later. The headless driver sees and answers them too.
- `hover`, `press`, `focus`, `enter` and `exit` each take a `Look`, and everything moves there by itself. What's new
  comes in as a whole: `enter` inside something that's new itself only plays with `enter_nested(true)`. What leaves needs
  its parent to stay, and is painted above its siblings until it's gone.

## A frame

`Ui.begin(events, now)` → the app declares → `Ui.finish()`, see [frame.rs](../oxblood-core/src/frame.rs):

1. `route`: every event goes to **one** node of the last tree and becomes its `Signals`. One press, release or key per
   pass, the rest waits for the next.
2. The app declares. Reading a signal that says something happened sets `ui.again`.
3. `retire`: nodes that weren't declared go, or play their `exit` as ghosts.
4. `layout`: the final rectangles, relative to the parent. It never sees animated values. `arrange` then sets the order
   for painting and the pointer: siblings by `z`, floating nodes last.
5. `move_on`: springs take what's shown toward the target.
6. `settle_input`: what's under the pointer now that things have moved.
7. `paint`: writes the `Scene`.

If input was used, the app declares again before anything is painted (3 passes at most), so nothing shown is a frame
old. When nothing moves and nothing arrives, the host sleeps in the system: 0% CPU and GPU.

## Threads

The window has a thread of its own that only pumps messages, so the app's loop keeps running while the user drags or
resizes. It puts `Event`s into a queue and wakes the app's thread, which owns everything else: tree, fonts, GPU.

Dragging a border on Windows goes to an overlay. A window's place and its pixels reach the screen on two ways that nothing
keeps in step, so when a border is pressed the app's window is cloaked, and a transparent window over the desktop shows it
instead, with the shadow, line, corners and title bar that Windows would draw. Each frame is one present that has both. When
the user lets go, the window gets the last frame and comes back. [drag.rs](../oxblood-win/src/win32/drag.rs) says when, and
[overlay.rs](../oxblood-win/src/d3d12/overlay.rs) draws. What Windows draws is taken from a capture of the window.

The drag mustn't begin late, so a helper thread does what takes long before it: the shadow and the devices when the pointer
first comes into the window, the capture while it rests on a border. The first step waits 100 ms at most for the app to have
it all. Without it by then, which happens when the press also activates the window and the pointer moves at once, that drag
goes on without the overlay. So it does if the capture doesn't explain the picture, on Windows 10 and with Mica, and other
changes of the size never have one: there `WM_SIZE` waits a moment for the frame in the new size instead.

## Identity

`id = hash(parent, scope, key)`, or the label for things that are pressed, or how many unnamed siblings with the same
role came before in the same `ui.each`. Lists use `ui.each(item.id, |ui| ..)`, so an item keeps its state and glides to its new place. Widgets with state that matters (text fields, scroll areas,
popovers) have a required key. The same key twice gets a different id and is reported by the lint.

## Motion

- What's animated is relative to the parent, so nested moves don't add up. Springs in closed form keep their speed when
  the target changes and give the same result at any frame rate.
- Endless animations (`ui.cycle`, `ui.pulse`, `ui.elapsed`) get every frame the screen can show while the window is in
  use, 30 a second when it lost the keyboard or had no input for `ui.easy_after` seconds, and none while it's hidden.
- Snaps instead: the first frame of a node or window, resizing the window, scrolling by touch, dragging, typing, and
  position and size with reduced motion.
- Followed directly: a target that changes in two frames in a row, since something else is moving it already, and floating
  nodes with an `anchor` of their own.
- `ui.unsettled` says something is still on its way, without counting endless animations. Tools wait for that.
- Boxes are painted at their shown size with true corners and borders, never scaled. Text wraps once, at its final width.
- By hand: `motion(Motion::None)` or another motion on any node (and everything inside it), `ui.animate(key, to, motion)` for any
  number, and `ui.drive(..)` when a gesture owns the value.

## Painting

One instance type (`Quad`, 48 bytes, with rarer numbers in a side buffer), one buffer and one shader for boxes, shadows, gradients, images, glyphs, lines
and shapes in layers. Instances are drawn in declaration order, so there's nothing to sort and usually one draw call.
Opacity groups, blurs and custom shaders are separate steps between. Colors blend as sRGB, like in browsers and design
tools.

A node doesn't have to be a rounded box. `outline` gives it a shape from SDF operations that follow its size, and fill,
border, shadow, clip and pointer follow that. `fade` and `mask` let content run out softly. Cutting by any of them is a
factor in the shader (`Clip`), so it costs no layer.

Any shape can have any number of fills, gradients, borders and shadows, also shadows inside. A list of `Paint` says
which, the first at the bottom: `paints(ui.paints(&[..]))` for a node, on what its style says and under its border, and
`p.paint(&[..], |s| ..)` for shapes in a canvas.

```rust
use oxblood::{BLACK, From, Paint, SdfJoin, Ui, Vec2, WHITE, radial, rgb, shadow, style};

fn ring(ui: &mut Ui, part: f32) {
    let arc = ui.outline(|s| s.from(From::Center, |s| s.arc(Vec2::default(), 120.0, -0.25, part, 54.0, SdfJoin::DEFAULT)));
    let glow = ui.paints(&[
        Paint::Gradient(radial(rgb(0xf91e50), rgb(0xba0057))),
        Paint::InnerShadow(shadow().color(WHITE.alpha(0.4)).y(5.0).blur(25.0)),
        Paint::Shadow(shadow().color(rgb(0xea1c5a)).blur(90.0)),
        Paint::Shadow(shadow().color(BLACK.alpha(0.3)).y(3.0).blur(10.0)),
    ]);
    ui.block(style().w(300.0).h(300.0).outline(arc).paints(glow));
}
```

All of a shape's layers are one quad (`Shape.Layers`). The shader puts together what's inside as if the shape had no
edge, and what's around it, and then the edge divides each pixel between the two. So many layers have the same clean
edge as one, and a node that fades does so as one, without a layer for the GPU. Outlined boxes and SDF shapes are always painted this
way. Plain boxes without `paints` keep their own shorter path. The gallery's page Drawing has a slider made of this.

`blur` and `backdrop` are the same everywhere, or grow with the distance from a shape with `blur_by`: sharp up to its
edge, and at full strength `reach` points away. The shape follows its box, so it moves and grows along.

```rust
use oxblood::{BlurBy, ImageId, SdfJoin, Ui, style};

fn sharp_near_the_picture(ui: &mut Ui, photo: ImageId) {
    let near = ui.outline(|s| s.beside("picture", |s| s.fill(16.0, SdfJoin::DEFAULT)));
    ui.block(style().image(photo).blur(32.0).blur_by(BlurBy { from: near, reach: 500.0 }));
}
```

`s.beyond(Edge::Bottom, 0.0, ..)` is everything below a box. With a negative reach the blur grows inside the shape, or inside the box
itself when there's no `from`.

An app's own shader fills a rectangle of a canvas: `p.shader(app.heat, area, &map.numbers(), &[], ShaderInk::DEFAULT)`. It's
an HLSL file with `struct Params` and `float4 shade(Pixel p, Params u)`. `ox shader file.hlsl` compiles it into files next to
it and makes a Rust file, with a `Shader` for `win.add_shader` and a struct for the numbers, of which there can be any
number, see [apps.md](apps.md). Besides those a shader can read

- a list of any length: `p.shader(id, area, &numbers, &app.values, ..)`, then `value(i)` and `value_count()`, 0 past the end,
- pictures: `image(id, uv, lod)`, with the `n` of an `ImageId` as one of the numbers,
- what's painted under it: `ShaderInk::DEFAULT.behind(true)`, then `behind(p, at)`, where `at` counts like
  `p.at`, also when the canvas is turned. It gets the color at the edge when it reads further out than the area plus `reach`.
  This part is copied first, so ask only where it's used. In a layer, as a blurred node has one, only the layer counts.

The gallery's page Shaders has a whole scene in a box, a gauge, a foil, a heat map from a list and a lens that bends what's under it.

Pictures: `ui.images.add(w, h, rgba, Keeping::DEFAULT)` once, then `image(id)` with `fit` in a style. The core keeps the pixels in case the
graphics device is lost. The host calls `ui.sent()` after each render and `ui.resend()` after a loss.

Files are decoded by the app, so that nobody carries decoders they don't use:

```rust
use oxblood::{ImageId, Keeping, Ui};

/// `rgba` is 4 bytes for each pixel, not premultiplied, as most decoders give it.
fn picture(ui: &mut Ui, w: u32, h: u32, rgba: Vec<u8>) -> ImageId {
    ui.images.add(w, h, rgba, Keeping::DEFAULT)
}
```

## Text

The platform only shapes and rasterizes (the trait `Fonts`). Breaking lines, aligning, carets, selection and caching are
in the core, so text behaves the same everywhere. `ui.rich` makes one paragraph of parts with their own style.

Fonts of the app's own come from files, whose bytes the app reads. A family can be one file for each weight:

```rust,no_run
use oxblood as ox;

fn main() -> std::io::Result<()> {
    for file in ["Inter-Regular.ttf", "Inter-SemiBold.ttf"] {
        let _names = ox::fonts().add(&std::fs::read(file)?);
    }
    let mut win = ox::open(ox::window("Fonts", 800.0, 600.0));
    win.ui.font = "Inter".into();
    while win.frame() {}
    Ok(())
}
```

`add` returns the names that work as `font`, first the family (`Inter`), then the name old Windows programs use for it
(`Inter SemiBold`), and none when it can't read the file. `ui.font` counts for everything without a `font` of its own, also
toasts, menus and canvases. A name nobody has falls back to the system's font, and the lint reports it (`no-font`).

## Crates

| Crate | What it has | `unsafe` |
|---|---|---|
| `oxblood` | What apps use: `ox::open`, the loop, choosing the platform | one call on Linux and macOS |
| `oxblood-core` | Tree, layout, motion, input, painting, widgets, semantics | forbidden |
| `oxblood-linux` | Wayland, D-Bus, `Fonts` with fontconfig, HarfBuzz and FreeType, the renderer on Vulkan | yes |
| `oxblood-win` | Win32, `Fonts` with DirectWrite, the renderer on Direct3D 12 | yes |
| `oxblood-mac` | AppKit, `Fonts` with Core Text, the renderer on Metal | yes |
| `oxblood-drive` | Agent protocol, snapshots, lint, record and replay | forbidden |
| `oxblood-pictures` | Scenes that every renderer has to draw alike, not published | no |
| `ox`, in `tools/ox` | The command line tool | one call on Windows |

`oxblood` re-exports all of `oxblood-core`, so apps name one crate.

### Few dependencies

Apps get one crate from others, `unicode-segmentation`, for what a person counts as one character. The driver has
`miniz_oxide` for its PNG files. Everything else is written here. `winit`, `windows` or `zbus` alone take longer to compile than
all of oxblood.

- System libraries on Linux are loaded with `dlopen` when a window opens. `std` links libc already, so there's no crate for it.
- DLLs on Windows are named with `#[link(kind = "raw-dylib")]`, which needs no import libraries. COM objects are structs of
  function pointers.
- On macOS everything goes through `objc_msgSend` with a type at each call.
- There are no build scripts. Compiled shaders are files in the repository.

## Platforms

An app has the same source everywhere. `oxblood/src/platform/{linux,windows,mac}.rs` know the systems, nothing else in that
crate does, and only one of them is compiled. All three have a `Host` for a window and a `Screen` for a renderer with the
same functions.

What a platform has to provide:

- A window for `Host`: open, close, events as `Event`, sleeping on several windows until something happens or a time,
  a waker for other threads, and when the next frame may be painted (`Host::is_ready`, `Host::pace`), or a renderer that waits
  (`Screen::wait`). It says when nobody sees the window (`is_covered` of either).
- `SystemFonts`, which implement `Fonts`: opening, shaping, rasterizing and adding a font.
- A renderer for `Screen`: open for a window or in memory, `render(scene)` with lost and hidden, reading back, shaders.
- Tray, notifications, dialogs, one instance and start at login may be missing. They return false or do nothing.

Linux needs Wayland and Vulkan 1.2 with descriptor indexing and timeline semaphores (Mesa's lavapipe will do). Where the
compositor draws no title bars (GNOME) a window has none unless the app has its own (`own_bar`).

The rest of the desktop is `oxblood_linux::bus`, which speaks D-Bus itself. A window has one connection, whose socket is in the same
`poll` as the compositor's. Only two things wait for an answer: the first frame for the theme, 0.1 seconds at most, and
`single`, 3 seconds at most. Each thing an app can use is a part whose function hears every message. Only the call that
starts it takes its address, so other apps don't have its code. An app
without a session bus does without.

- Dialogs come from the desktop's portal (`xdg-desktop-portal`). Without one they are cancelled, and why is written to the
  standard error output.
- Wayland has no menus for apps to open. `Question::Menu` is drawn with the core's menu, inside of the window.
- Dark mode and less motion follow the desktop's settings while the app runs. Light is what no wish means there.
- The tray icon needs a desktop that shows them (KDE, or GNOME with an extension), and nobody tells whether there's one.
- A window comes to the front only with a token from what the user pressed. The tray, a notification and a second instance
  hand one over, and `Window::show` uses it.
- A path from a save dialog is as the user typed it. Windows adds the ending of the first kind when there's none.
- Not there: the accent color (the core has no place for it), and the buttons of notifications that `bus` can do
  (`Window::notify` has none).

`tools/linux/fake_compositor.py` tests windows, `tools/linux/fake_desktop.py` the bus, with a private `dbus-daemon`, and
`fake_compositor.py --desk` both together.

## An app and its system

What an app can ask for while it declares is in `ui`: `copy_text`, `paste`, `open_url`, `set_title`, and `ask` for dialogs
and menus, whose answer comes later. The rest belongs to the window or the program:

- `win.set_dark(Some(true))` for a setting with "System", "Dark" and "Light": title bar and theme. `None` is the system's.
- `win.set_icon(&[..])`, or the same icon for the program and all its windows with `ox pack app.exe --icon app.ico`.
- `win.tray`, `win.notify`, `win.reveal`, `win.single`, `win.placement`, `ox::start_at_login`: see
  [desktop.rs](../oxblood/src/desktop.rs).
- `ox::relaunch(&["--updated"], false)` starts the program again, for example after it put a new version in its place, and
  `ox::relaunch(&["--fix"], true)` with an administrator's rights, for which Windows asks. After `Relaunch::Started` the app
  closes. With `win.single` the new one waits for that instead of handing over.

macOS needs version 15 on Apple silicon. There's no tray, notifications, single instance, start at login or backdrops yet.
Nothing has run on a Mac so far: [macos.md](macos.md).

## Small programs

The linker drops what isn't reached, so that's the feature system:

- No registry, no table of widgets, no `match` over kinds of widgets. The core knows boxes, text and marks.
- Widgets are functions that handle their own events. The core never calls the text editor or any widget.
- A shader's bytes are only named by the function that needs it.
- The driver for `ox` is the one cargo feature, `drive`. Without it an app doesn't have `oxblood-drive` at all.

And for compiling them fast, a widget that takes a closure is a thin generic function around one that isn't generic.
