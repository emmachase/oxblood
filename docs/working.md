# Working on oxblood

Read [DESIGN.md](DESIGN.md) first, then the files your change is about. [research](research) has the reasons, formulas and
API details.

## Checks

```text
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt
```

After a change in `oxblood-core` a debug build takes about 1.3 seconds, and twice that without incremental compilation. Some
compiler caches turn that off: `RUSTC_WRAPPER= cargo build` goes around them. Cranelift isn't faster here, as LLVM is only a
fifth of the work.

Windows and macOS compile from anywhere once their targets are installed with `rustup target add`:

```text
cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu
cargo clippy --workspace --all-targets --target aarch64-apple-darwin
```

- **Renderers** have to draw alike. `cargo run --release -p oxblood-pictures -- FOLDER` draws the same scenes on every system,
  `software` behind it takes the CPU on Linux, and `ox diff a.png b.png` compares two of them.
- **Windows on Wayland** are tried against a stand-in for a compositor, which plays input and checks what comes back. Nothing
  shows up on the desktop: `python3 tools/linux/fake_compositor.py target/debug/examples/window`, after
  `cargo build -p oxblood-linux --examples`. `fake_desktop.py` does the same for D-Bus. The top of each file has more.
- **Windows programs** run under Wine with [vkd3d-proton](https://github.com/HansKristian-Work/vkd3d-proton) as Direct3D 12,
  since Wine's own doesn't take the shaders. 18 tests of DirectWrite need the fonts of a real Windows or what Wine's lacks.
- **Metal** has a pretend one for tests on Linux, see [macos.md](macos.md).
- **Shaders** in `shaders/` are compiled with `ox shader --own`, and the results are committed. `oxblood-mac/shaders` has
  the same in Metal's language, written by hand with the functions in the same order.

## Rules

- No new dependencies, build scripts or procedural macros. Compiling fast is a feature.
- `oxblood-core` and `oxblood-drive` have no `unsafe`. Elsewhere every block has a `// SAFETY:` line that says why it's sound.
- Pure code gets tests that would fail if it were wrong, with numbers worked out by hand.
- Say what isn't obvious, in short plain sentences. `///` on what others use. No comments that repeat the code.
- Small functions, plain data, no cleverness. Lines have 120 characters at most.
- Code blocks in the documentation are compiled by `cargo test`.
