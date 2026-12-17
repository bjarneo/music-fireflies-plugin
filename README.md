# Fireflies

Fireflies is a WebAssembly visualizer for Listening mode in Music.
Fireflies drift over a wooden boardwalk in a dark forest.
Each firefly follows 1 band: the bass fireflies fly low, and the treble fireflies fly high in the trees.
Each beat sends a wave of flashes along the boardwalk toward you.
Loud parts of a song wake more fireflies, and each track gets its own bend of the boardwalk.

[![Fireflies glow over a wooden boardwalk in a dark forest](preview.png)](preview.mp4)

[Watch the 6-second preview](preview.mp4)

The plugin uses the colors of your Omarchy theme. The preview uses the Night Owl theme.

## Install

1. From the root of this repository, install the plugin.

   ```sh
   install -Dm644 fireflies.wasm ~/.config/music/visualizers/fireflies.wasm
   ```

2. In Music, open **Settings → Visualizer**.
3. In the **Plugins** row, select **Reload**.
4. Select **Fireflies**.

## Build from source

The build needs Rust, the `wasm32-unknown-unknown` target, and the Music SDK at `../Music/plugins/sdk`.
The prebuilt plugin needs none of these tools.

```sh
cargo test --locked
cargo build --locked --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/fireflies.wasm fireflies.wasm
cargo run -q --manifest-path ../Music/Cargo.toml -p music-plugin --example check -- fireflies.wasm
```
