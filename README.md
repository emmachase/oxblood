<p align="center"><img src="docs/logo.svg" width="112" alt=""></p>
<h1 align="center">oxblood</h1>

A native GUI library for Rust: code that reads like immediate mode, a retained tree that remembers and animates, and
drawing straight on Vulkan, Direct3D 12 and Metal.

![The gallery's page about shaders: red blood cells drifting through a vessel, a bag that fills, and a card of foil](docs/pictures/hero.png)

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
        if ui.button("More", style().accent()) {
            app.count += 1;
        }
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

- **It compiles fast.** A clean `cargo build` of the counter takes 4 seconds on a 16-core desktop, and 0.2 after a change to
  the app. Apps get one crate from others, `unicode-segmentation`. No build scripts, no procedural macros.
- **Everything moves by itself.** Sizes, places and looks glide to their new values, what's removed fades out. Switch it
  off or steer it wherever you like.
- **Only what's used is in the app.** The counter is one file of 1.4 MB, without a runtime to install.
- **Nothing to do, nothing used.** An app at rest takes no CPU time.
- **Made to be worked on by agents.** `ox` clicks, types, reads and photographs a running app without a window, and says
  what's wrong with it: [docs/agents.md](docs/agents.md).

| | |
|---|---|
| ![Gradients, shadows, a round slider made of layers, and a shape made of distances](docs/pictures/drawing.png) | ![A table with a hundred thousand rows and a tree, in the light theme](docs/pictures/collections.png) |
| ![Buttons, switches, sliders and progress, in the light theme with a blue accent](docs/pictures/controls.png) | ![Text in many scripts, weights and sizes](docs/pictures/text.png) |

## Try it

```text
cargo run --release -p gallery         # everything there is, to look at
cargo install --path tools/ox          # the tool
ox new my-app                          # an app to start from
```

It isn't on crates.io. An app takes it from here:

```toml
[dependencies]
oxblood = { git = "https://github.com/emmachase/oxblood" }
```

## Where it runs

| | |
|---|---|
| **Linux** | Works. Needs Wayland, Vulkan 1.2, fontconfig, FreeType and HarfBuzz, which desktops have. No X11. |
| **Windows** | Complete, but only tried under Wine so far, never on a real Windows. |
| **macOS** | Complete, but it has never run on a Mac: [docs/macos.md](docs/macos.md) says how to try it. |

There's no support for screen readers yet, although every widget has a role, a name and a state.

## Where things are

| | |
|---|---|
| [docs/apps.md](docs/apps.md) | the loop, threads, dialogs, tray, window and shaders: what an app needs around its view |
| [docs/widgets.md](docs/widgets.md) | the widgets and how to write your own |
| [docs/agents.md](docs/agents.md) | driving an app from a shell |
| [docs/DESIGN.md](docs/DESIGN.md) | how it works and why |
| [docs/working.md](docs/working.md) | working on oxblood itself |
| [examples](examples) | a counter, the gallery with shaders of its own, and more |

## Where it comes from

oxblood is a port of [spectrin](https://github.com/emmachase/spectrin), the same library for
[Blood](https://blood-lang.org). On Linux the two were compared pixel by pixel. *Ox* is for oxide, and oxblood is the color.

## License

[MIT](LICENSE). [docs/third-party.md](docs/third-party.md) has the notice for what comes from others.
