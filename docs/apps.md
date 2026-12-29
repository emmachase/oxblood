# Apps

What an app needs around its `view`. Widgets are in [widgets.md](widgets.md), driving an app from a shell in
[agents.md](agents.md). `ox new my-app` makes one to start from.

## A whole one

It works on another thread, asks for a file, stays in the tray when it's closed, runs once and opens where it was.

```rust,no_run
use oxblood as ox;
use oxblood::{Answer, FileKind, Question, TrayIcon, Ui, style};

#[derive(Default)]
struct App {
    found: Vec<String>,
}

fn main() {
    let mut app = App::default();
    let mut win = ox::open(ox::window("Notes", 700.0, 500.0).min_size(400.0, 0.0));
    if !win.single("notes") {
        return;
    }
    win.tray("tray", "Notes", &["Open", "", "Quit"], &TrayIcon::default());

    let (outbox, inbox) = win.inbox();
    std::thread::spawn(move || outbox.send("from another thread".to_string()));

    while win.frame() {
        app.found.extend(inbox.take());
        if win.closing {
            win.keep_open();
            win.hide();
        }
        match win.ui.answer("tray") {
            Some(Answer::Item(0)) => win.show(),
            Some(Answer::Item(2)) => win.close(),
            _ => {}
        }
        if win.ui.answer("notes").is_some() {
            win.show();
        }
        view(&mut app, &mut win.ui);
    }
}

fn view(app: &mut App, ui: &mut Ui) {
    let bg = ui.theme.bg;
    ui.col(style().fill().pad(20.0).gap(10.0).bg(bg), |ui| {
        if ui.button("Open", style()) {
            let texts = FileKind { name: "Texts".into(), endings: vec!["txt".into()] };
            let (title, folder) = (String::new(), String::new());
            ui.ask("file", Question::OpenFile { title, kinds: vec![texts], many: false, folder });
        }
        if let Some(Answer::Paths(paths)) = ui.answer("file") {
            app.found.extend(paths);
        }
        for found in &app.found {
            ui.text(found, style());
        }
    });
}
```

## Its Cargo.toml

```toml
[features]
# For agents and scripts, who drive it with `ox`. People don't need it.
drive = ["oxblood/drive"]

[dependencies]
oxblood = { git = "https://github.com/emmachase/oxblood" }

[profile.release]
panic = "abort"
lto = "fat"
codegen-units = 1
strip = true
```

The profile makes the program small. The feature is for a build that `ox` can drive: `cargo build --features drive`.

## Other threads

`ui` and the app belong to the thread with the loop. `win.inbox()` makes a pair: any thread puts things in with
`outbox.send(..)`, which wakes the loop, and everything sent comes out of `inbox.take()` in the next frame. The outbox can be
cloned for several threads. When the inbox is gone, `send` returns false, a good moment for a thread to end. A
`win.waker()` only wakes the loop.

The loop sleeps while nothing happens. `ui.wake_in(60.0)` asks for a frame in a minute, `ui.awake = true` for the next one.

## Questions to the system

`ui.ask(key, question)`, and later `ui.answer(key)` once with the same key: `Question::OpenFile`, `SaveFile`,
`PickFolder` and `Menu`. An answer is `Answer::Paths`, `Item` or `Cancelled`. Files dropped on a node are in `ui.dropped_files()`. `ui.open_url("https://..")` opens the browser.

## The window

- `win.placement()` is where it is. Keep it, and give it to `ox::window(..).placement(..)` next time.
- `win.closing` is true in the frame after the user closed it. `win.keep_open()` says no.
- `win.single("name")` is false when the app already runs. That one then gets the folder and arguments of this one as
  `ui.answer("name")`.
- `win.tray(key, tip, items, icon)` puts an icon next to the clock. Its items are answered like a menu's, a click is the first.
  GNOME shows such icons only with an extension, and the app isn't told: hide the window there only if the app can be
  opened again, with `win.single` for example.
- `win.notify(title, text)` shows a message of the system's, `ui.toast(text, ToastOptions::DEFAULT)` one inside of the window.
  `ui.toast_place = From::Top` says where those are and `ui.toast_pad = edges(24.0)` how far from the edges.
- `ox::start_at_login("Notes", true, "--hidden")`, and `ox::window(..).hidden(true)` for a window that waits in the tray.
- An own title bar: `ox::window(..).own_bar(true)`, and in the view a row with `key(BAR)` that has buttons with the keys
  `BAR_MINIMIZE`, `BAR_MAXIMIZE` and `BAR_CLOSE`. They only need a look, the system does the rest.
  `ui.window_buttons(WindowButtons::DEFAULT)` at the end of the row are ready ones, `ui.maximized` says which picture an own one needs. On macOS
  it adds nothing, there the system's stay at the left: `if !own_window_buttons()` leaves 78 points for them.
- `win.set_dark(Some(true))` switches title bar and theme, `None` follows the system.
- `ox pack app.exe --icon app.ico` makes the program to give away, with an icon and without a console.
- `ox::relaunch(&["--updated"], false)` starts the program again, with `true` as an administrator on Windows. When it says
  `Relaunch::Started`, close this one: with `win.single` the new one waits for that.
- `ox::frames(&mut windows)` is `win.frame()` for several.

## Icons

An icon is the text of an SVG path in a view of 24 x 24: `ui.icon("M4 12h16", style())`, `ui.icon_button("Save", SAVE, style())`. With `|`
between them it has several parts, and what a part starts with says how it's drawn: `~2 ` for a line 2 wide, `! ` for holes
where it overlaps itself, `#d11f3a ` for a color of its own. `ox svg heart.svg` prints that text for a file from any icon
set, and `ox::svg(text)` makes it while the app runs.

## Texts

`ox::fonts().add(&bytes)` takes a font file and returns the names it can be used by, for `font(..)` on a text or `win.ui.font` for
everything. A family may come in one file for each weight.

`line_height` is a multiple of the size: 1.5. `ui.text_area` breaks a word that's longer than a line. For code turn that off
with `AreaOptions::DEFAULT.wrap(false)`, and lines go on sideways.

## Shaders of its own

A shader is an HLSL file with a function for the color of each pixel, and a struct for the numbers it gets:

```hlsl
struct Params { Color ink; float2 middle; float width; };

float4 shade(Pixel p, Params u) {
    float ring = saturate(1.0 - abs(length(p.at - u.middle) - u.width) / p.scale);
    return u.ink * ring;
}
```

`p` says where the pixel is, see [custom.hlsl](../shaders/custom.hlsl). The color is premultiplied. Then:

```text
ox shader src/shaders/ring.hlsl
```

writes `ring.dxil` for Windows, `ring.spv` for Linux and `ring.rs`, which has the shader and the struct for Rust. Metal
compiles the text itself. Commit all of them, so that nobody else needs the compiler. In the app:

```rust,ignore
#[path = "shaders/ring.rs"]
mod ring;

// Once, before the loop
app.ring = win.add_shader(&ring::RING);

// In the view
ui.canvas(style().fill(), |p| {
    let numbers = ring::Ring { ink: WHITE, middle: p.size * 0.5, width: 40.0 }.numbers();
    p.shader(app.ring, rect(0.0, 0.0, p.size.x, p.size.y), &numbers, &[], ShaderInk::DEFAULT);
});
```

`ox shader` runs Microsoft's [dxc](https://github.com/microsoft/DirectXShaderCompiler/releases), from the `PATH` or where
`OXBLOOD_DXC` says. The one in the Windows SDK can't write SPIR-V. The gallery has six such shaders in
[examples/gallery/shaders](../examples/gallery/shaders).
