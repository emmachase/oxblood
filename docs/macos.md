# macOS

`oxblood-mac` has it all: `metal` draws a `Scene`, `coretext` implements `Fonts`, and `cocoa` has the windows.
[oxblood/src/platform/mac.rs](../oxblood/src/platform/mac.rs) puts them under the loop. All of it was written without a Mac.
**Nothing here has run on macOS yet.**

## A quarter of an hour on a Mac

Apple silicon, macOS 15 or later, Xcode's command line tools and Rust. Everything in the main folder of this repository. Each
step needs the ones before. Where one fails, its output is what's wanted, and the right column says where to look.

**1. Building (3 minutes).** This finds misspelled functions and frameworks that aren't linked.

```text
cargo build --release -p counter -p gallery --features counter/drive,gallery/drive
cargo build --release -p ox
```

**2. Without a window (3 minutes).** Text and drawing alone, into pictures.

```text
printf 'snap\nclick More\nshot x\nquit\n' | target/release/counter --drive | cut -c1-300
```

| What comes | It means |
|---|---|
| four lines with `"ok":true`, the second says `"1" (was "0")` | go on |
| `The graphics card can't be used: ..` or `the renderer doesn't work here` | Metal refused something, most likely a shader: doubt 1. `METAL_DEVICE_WRAPPER_TYPE=1 cargo run -p oxblood-pictures -- .` prints Metal's own message |
| buttons, but a crash or strange sizes | Core Text: `cargo test -p oxblood-mac coretext` |

```text
target/release/ox start target/release/gallery
target/release/ox shot 1.png
target/release/ox click '#Shaders'
target/release/ox shot 2.png
target/release/ox stop
```

`2.png` is the page in the README: red cells, a bag and a card of foil, each compiled from HLSL text. An empty box is a
shader that didn't compile. Letters should stand on their lines and not be cut off.

**3. A window (3 minutes).** `cargo run --release -p counter`. The window comes to the front, both buttons count, by mouse
and with Tab and Space. Pull all edges and corners: window and contents should stay together (doubt 4). Then leave it alone
and look at Activity Monitor: 0% CPU, also when it's covered. Close it with the red button, and once more with Command Q.

**4. The gallery (5 minutes).** `MTL_HUD_ENABLED=1 target/release/gallery` shows frames per second. Go through the pages and
try:

- scrolling with two fingers, with and without a swing, and with a wheel
- typing, a held key, `Option E` then `e`, Command C and V, Japanese or Chinese input and where its list opens
- something that moves: as many frames as the display has, 120 on a MacBook Pro
- another display with another scale, full screen, dark mode in the system's settings while it runs, sleep and waking up

**5. What the gallery doesn't show (1 minute).** `cargo run -p oxblood-mac --example window`, and the same with `-- own` for
its own title bar (doubt 3). It lists every event it gets and has buttons for dialogs and a menu.

With time left: `cargo test -p oxblood-mac`. It opens two small windows without focus.

## What is known without a Mac

- Everything compiles for `aarch64-apple-darwin`. Nothing was linked against Apple's frameworks.
- The renderer and its shaders run on Linux in tests, on a pretend Metal in C++: `oxblood-mac/pretend/run.sh test -p
  oxblood-mac`. It compiles the `.metal` files as C++, draws with them, counts references and refuses what Metal's
  documentation forbids. The scenes of `oxblood-pictures` differ from Vulkan on the CPU by at most 3 of 255. This shows that
  the shaders calculate the same and that the calls fit *our reading* of Metal, not that Apple's compiler and driver agree.
  The gallery's own shaders use more functions than the pretend one has, so they weren't tried.
- Tested by themselves, also on Linux: everything in `coretext` between Core Text's answers and `Shaped`, choice of styles,
  boxes and pixels of glyphs; in `cocoa` the keys, scroll phases, pulled edges and answers.
- Not tested at all: every call to Core Text, Core Graphics and AppKit, and what `platform/mac.rs` does with a window.

## What's different for an app

- The loop has to be on the program's first thread. `ox::open` says so otherwise.
- `Placement` is in points and its y goes up. An app must not mix it with one from Windows.
- With an own title bar macOS keeps its three buttons at the left, about 78 points wide, unless a node is a `BAR_CLOSE`.
- A shader is the text of the app's `.hlsl`. `ox shader` puts it into the `Shader`, and `oxblood-mac`
  compiles it between `custom_head.metal` and `custom_tail.metal` when it's first drawn. That works for `shade` functions
  that use what HLSL and MSL have in common, which the head completes (`lerp`, `frac`, `ddx`, `Color`). What doesn't compile
  is written to the standard error with Metal's message.
- Missing compared with Windows: tray icon, notifications, starting at login, a single instance (macOS does that for apps in
  a bundle), backdrops, accessibility. A menu stops the app's loop while it's open.
- An app needs a bundle (`Contents/Info.plist`, `Contents/MacOS/name`) for its icon and name.

## Doubts, the most likely first

1. **Shaders**: all functions are members of a `struct Shader` with pointers to buffers, so that the text stays that of the
   HLSL. MSL allows it on paper. Textures are read through a table of `MTLResourceID` in a buffer, which needs argument
   buffers tier 2. Every texture is announced with `useResources`.
2. **Fast math**: Metal's compiler assumes that there are no NaN. `curve_x` in `main.metal` has a guard for 0/0 that the HLSL
   hasn't: there `saturate(NaN)` is 0 by definition. SPIR-V doesn't promise that either.
3. **The title bar's height** with an own bar: whether the view gets clicks there, and `performWindowDragWithEvent:` on a
   window with `movable` off.
4. **Pulled edges**: AppKit's own resizing blocks the loop, so [pump.rs](../oxblood-mac/src/cocoa/pump.rs) takes presses up to 4 points from an edge and sets
   the frame itself, in a `CATransaction` that ends with the frame. Whether window and contents stay together, and whether
   AppKit's cursor and ours agree on where the edge is, has to be seen. A press AppKit gets still works, but the app draws
   only when it ends.
5. **Pens of right to left lines** (`give_runs`): it takes the pen at 0 at the left of a line and adds up advances. If Core
   Text puts a line with spaces at its end elsewhere, `dx` is off. The first test of coretext looks at that.
6. **Same font, same number**: The number of a font recognizes fonts with `CFEqual`. If copies aren't equal, the atlas fills with the
   same glyphs again. The test "other fonts help out and keep their numbers" looks at that.
7. **The system font's optical size** is chosen from its size. Glyphs are drawn from the font of the text's own size, enlarged,
   so they should fit the advances. For other weights a trait is asked for, as WebKit does, not the axis.
8. **Coverage** comes from a context with only alpha and smoothing off, so text is a little lighter than AppKit's with "font
   smoothing" on.
9. **The end of a scroll** is told 0.06 seconds after the fingers left, unless it coasts by then. Slow machines may need more.
10. `setAllowedFileTypes:` is marked as old since macOS 12. A menu stops the app's loop while it's open.
11. `read_back` of a window copies the drawable after it was presented. It's meant for tests, which draw into memory.
