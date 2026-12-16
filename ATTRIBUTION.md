# Attribution

Every bundled non-code asset in this repository, with its author, source and license. The rule:
**each asset is covered by a row here in the same change that adds it.**
The original SBS library shares one recursive entry below; its separately sourced resources keep
their own entries and licenses. MaterialCraft's own code and
original assets are MIT OR Apache-2.0 (see [`LICENSE-MIT`](LICENSE-MIT),
[`LICENSE-APACHE`](LICENSE-APACHE) and [`NOTICE`](NOTICE)); third-party assets must be permissively
licensed and keep their license file next to them. No asset from any commercial product (icons,
images, materials, sample graphs, presets, environments) may ever be added.

| Path | Title | Author | Source | License |
|---|---|---|---|---|
| `assets/app-icon/materialcraft.svg` | App icon (engraved rhino), master vector traced at 2048 px | Project owner (ArtCraft team) | Original artwork made for MaterialCraft, vectorised with craftrules `vectorize_tile.py` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/materialcraft-small.svg` | App icon (engraved rhino), lighter vector traced at 1024 px | Project owner (ArtCraft team) | Original artwork made for MaterialCraft, vectorised with craftrules `vectorize_tile.py` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/materialcraft-1024.png` | App icon (engraved rhino), 1024 px | Project owner (ArtCraft team) | Original artwork made for MaterialCraft, rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/materialcraft.ico` | App icon (engraved rhino), Windows (16-256 px) | Project owner (ArtCraft team) | Original artwork made for MaterialCraft, rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/materialcraft.icns` | App icon (engraved rhino), macOS (16-1024 px) | Project owner (ArtCraft team) | Original artwork made for MaterialCraft, rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/{16x16,24x24,32x32,48x48,64x64,128x128,256x256,512x512}/apps/ai.storyteller.materialcraft.png` | App icon (engraved rhino), hicolor theme PNGs | Project owner (ArtCraft team) | Original artwork made for MaterialCraft, rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/scalable/apps/ai.storyteller.materialcraft.svg` | App icon (engraved rhino), hicolor scalable (copy of `materialcraft-small.svg`) | Project owner (ArtCraft team) | Original artwork made for MaterialCraft, vectorised with craftrules `vectorize_tile.py` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/LICENSE.txt`, `assets/app-icon/README.md` | App icon licence and notes | MaterialCraft contributors | original | MIT OR Apache-2.0 |
| `assets/app-icon/materialcraft-nightly.png`, `materialcraft-nightly-1024.png`, `materialcraft-nightly.ico`, `materialcraft-nightly.icns` | MaterialCraft Nightly deep-background derivative icons | @skylartaylor | Code-generated from the project-owned masters; input and output hashes and the recipe are in `assets/app-icon/nightly-provenance.json`; only the background contribution changes, with no badge or crescent | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/hdr/spiaggia_di_mondello_1k.exr` | Spiaggia di Mondello (1K EXR HDRI) | Andreas Mischok | [Poly Haven](https://polyhaven.com/a/spiaggia_di_mondello) | CC0-1.0 ([license](assets/hdr/LICENSE.txt)) |
| `assets/hdr/monochrome_studio_02_1k.exr` | Monochrome Studio 02 (1K EXR HDRI) | Grzegorz Wronkowski | [Poly Haven](https://polyhaven.com/a/monochrome_studio_02) | CC0-1.0 ([license](assets/hdr/LICENSE.txt)) |
| `assets/hdr/metro_noord_1k.exr` | Metro: Noord (1K EXR HDRI) | Greg Zaal | [Poly Haven](https://polyhaven.com/a/metro_noord) | CC0-1.0 ([license](assets/hdr/LICENSE.txt)) |
| `assets/hdr/brown_photostudio_02_1k.exr` | Brown Photostudio 02 (1K EXR HDRI) | Sergej Majboroda | [Poly Haven](https://polyhaven.com/a/brown_photostudio_02) | CC0-1.0 ([license](assets/hdr/LICENSE.txt)) |
| `docs/images/materialcraft-workspace.png` | README screenshot: the workspace with the brick wall sample | MaterialCraft contributors | Offscreen render of MaterialCraft's UI (`crates/ui-egui/tests/snapshot.rs`) | MIT OR Apache-2.0 |
| `docs/images/materialcraft-wood.png` | README screenshot: the wood planks template | MaterialCraft contributors | Offscreen render of MaterialCraft's UI | MIT OR Apache-2.0 |
| `docs/images/materialcraft-lava.png` | README screenshot: the lava rock template | MaterialCraft contributors | Offscreen render of MaterialCraft's UI | MIT OR Apache-2.0 |
| `docs/images/materialcraft-ground.png` | README screenshot: the mossy ground template | MaterialCraft contributors | Offscreen render of MaterialCraft's UI | MIT OR Apache-2.0 |
| `docs/images/materialcraft-new-graph.png` | README screenshot: the New graph dialog | MaterialCraft contributors | Offscreen render of MaterialCraft's UI | MIT OR Apache-2.0 |
| `docs/images/materialcraft-alpha-transparency.png` | Docs screenshot: a cut-out material in the 3D view and a reroute dot on a wire | MaterialCraft contributors | Offscreen render of MaterialCraft's UI (`crates/ui-egui/tests/snapshot.rs`) | MIT OR Apache-2.0 |
| `docs/images/materialcraft-alpha-channel.png` | Docs screenshot: the 3D view's alpha channel view | MaterialCraft contributors | Offscreen render of MaterialCraft's UI (`crates/ui-egui/tests/snapshot.rs`) | MIT OR Apache-2.0 |
| `docs/images/materialcraft-materials.png` | README render: eight sample materials on spheres | MaterialCraft contributors | `materialcraft-cli render --scene sphere --full --hq` of the templates, eight renders in a grid | MIT OR Apache-2.0 |
| `docs/images/materialcraft-levels-editor.png` | Docs screenshot: the Levels editor with the input histogram | MaterialCraft contributors | Offscreen render of MaterialCraft's UI (`crates/ui-egui/tests/snapshot.rs`) | MIT OR Apache-2.0 |
| `docs/brand/artcraft-*.svg`, `docs/brand/artcraft-*.png` | ArtCraft logo and mark | ArtCraft Team | storytold/craftrules `assets/brand/` | ArtCraft brand terms, not open source ([`docs/brand/LICENSE-brand.txt`](docs/brand/LICENSE-brand.txt)) |
| `crates/nodes/src/atomic/text.rs` (`GLYPHS`) | Single-stroke vector font of the Text node (A–Z, a–z, 0–9, punctuation) | MaterialCraft contributors | Original, designed as stroke data in code | MIT OR Apache-2.0 |
| `contributors/contributors.json` | Contributor and model credit snapshot | MaterialCraft contributors | Generated by the suite's [refresh-contributors action](https://github.com/storytold/craft-common-actions/tree/main/actions/refresh-contributors) from [MaterialCraft history at 26840887](https://github.com/storytold/materialcraft/commit/26840887d35038f3d3adb2d8f09780cf0510c512) and GitHub contribution metadata | MIT OR Apache-2.0 |
| `assets/sbs/` (every `.mcraft` package, recursively) | Procedural node, function graph and material library | ArtCraft Team and the MaterialCraft contributors | Original work created for MaterialCraft. The project maintainer confirmed authorship of the collection. Packaged from the [original library at b72ccf7](https://github.com/storytold/materialcraft/tree/b72ccf7c3a1d7155145ef75216cac3accaaf271a/assets/sbs) as ZIP archives with `package.sbs` and shared `sbs://` links. The graph bodies are unchanged. | MIT OR Apache-2.0 |
| [examples/atomic_sample.sbs](examples/atomic_sample.sbs) | Atomic sample graph | ArtCraft Team and the MaterialCraft contributors | [Rust graph generator](crates/engine/src/atomic_sample.rs) and [SBS example writer](crates/engine/examples/atomic_sample.rs) | MIT OR Apache-2.0 |
| `assets/sbs/resources/bluenoise_256.png` | 256 × 256 grayscale blue noise, contributor-supplied PNG | Christoph Peters | [Moments in Graphics](https://momentsingraphics.de/BlueNoise.html); contributor-supplied provenance | CC0-1.0 ([license](assets/sbs/resources/LICENSE_BLUE_NOISE.txt)) |
| `assets/sbs/resources/bluenoise_256_c.exr` | 256 × 256 color blue noise, contributor-supplied EXR conversion | Christoph Peters | [Moments in Graphics](https://momentsingraphics.de/BlueNoise.html); contributor-supplied provenance | CC0-1.0 ([license](assets/sbs/resources/LICENSE_BLUE_NOISE.txt)) |
| `assets/sbs/resources/shuf4_64_32.exr` | 64 × 32 sampling lookup, contributor-supplied EXR | Lukas Hosek and Alexander Wilkie | [Skylight Modelling](https://cgg.mff.cuni.cz/projects/SkylightModelling/); contributor-supplied provenance | BSD-3-Clause ([license](assets/sbs/resources/LICENSE_HOSEK_WILKIE.txt)) |
| `assets/sbs/resources/sun.exr` | 512 × 16 solar coefficient lookup, contributor-supplied RGBA32F EXR | Lukas Hosek and Alexander Wilkie | [Skylight Modelling](https://cgg.mff.cuni.cz/projects/SkylightModelling/), source archive 1.4a identified in EXR metadata | BSD-3-Clause ([license](assets/sbs/resources/LICENSE_HOSEK_WILKIE.txt)) |
| `assets/sbs/resources/scratch_damage.png` | Scratch damage texture | Nick Rose | Original artwork supplied by the contributor; [artist website](https://www.artstation.com/nrose3d) | CC0-1.0 ([license](assets/sbs/resources/LICENSE_NICK_ROSE.txt)) |
| `assets/sbs/resources/leather.png` | Leather texture | Nick Rose | Original artwork supplied by the contributor; [artist website](https://www.artstation.com/nrose3d) | CC0-1.0 ([license](assets/sbs/resources/LICENSE_NICK_ROSE.txt)) |
| `assets/sbs/resources/scratched_metal.png` | Scratched metal texture | Nick Rose | Original artwork supplied by the contributor; [artist website](https://www.artstation.com/nrose3d) | CC0-1.0 ([license](assets/sbs/resources/LICENSE_NICK_ROSE.txt)) |
| `assets/sbs/resources/moss01_bmp.bmp` | Moss texture | Nick Rose | Original artwork supplied by the contributor; [artist website](https://www.artstation.com/nrose3d) | CC0-1.0 ([license](assets/sbs/resources/LICENSE_NICK_ROSE.txt)) |
| `assets/sbs/resources/perm.png` | Horizontal Bar Noise | Nick Rose | Original artwork supplied by the contributor; [artist website](https://www.artstation.com/nrose3d) | CC0-1.0 ([license](assets/sbs/resources/LICENSE_NICK_ROSE.txt)) |

## Windows installer test fixtures

`packaging/windows/test-install-policy.ps1` generates each non-executable fixture from
literal placeholder text in the script and the repository's Windows icon listed above.
The test writes the fixtures to the designated output directory. The test harness was adapted
from [AniCraft v0.3.0](https://github.com/storytold/anicraft/tree/e2e8a68d6791d088553fb295d6820f2eb72015b7/packaging/windows)
under MIT. See [NOTICE](NOTICE) for its copyright and license.

## Third-party assets compiled into the binary

These come from Rust crate dependencies or the optional craft-fonts build input (not font files
in this repository) and keep their licenses.

| Asset | Used for | Author | Source | License |
|---|---|---|---|---|
| Phosphor Icons (regular), via the `egui-phosphor` crate (vendored in `vendor/egui-phosphor` for egui 0.37) | Every UI icon (toolbars, panels, node quick-insert buttons) | Phosphor Icons (Helena Zhang, Tobias Fried) | https://phosphoricons.com, https://github.com/amPerl/egui-phosphor | MIT (icons); crate MIT OR Apache-2.0 |
| `assets/icons/phosphor/` (39 regular-weight SVGs, compiled in by `crates/ui-egui/src/app_icons.rs`) | The app's own icons beside the framework catalog: library categories, Explorer rows, 3D view and graph toolbars | Phosphor Icons | https://github.com/phosphor-icons/core v2.1.1 (`@phosphor-icons/core`), copied unchanged | MIT ([`assets/icons/phosphor/LICENSE.txt`](assets/icons/phosphor/LICENSE.txt)) |
| egui default fonts (Ubuntu-Light, Hack, Noto Emoji, emoji-icon-font), via `epaint_default_fonts` | UI text | Canonical / Source Foundry / Google / Jessie Jung | https://github.com/emilk/egui | Ubuntu Font Licence 1.0, MIT + Bitstream Vera License, OFL 1.1, MIT |
| Liberation Mono Regular 2.1.5, from the optional `CRAFT_FONTS_DIR` Latin catalog; exposed as `sbs://resources/LiberationMono-Regular.ttf` | Fallback for missing SBS fonts on native and web builds | Red Hat, Inc.; digitized data Google Corporation (Cousine) | [craft-fonts](https://github.com/storytold/craft-fonts/blob/c1db6d1a8ed772191241c3d185e2104be84d8691/ATTRIBUTION.md), from the Liberation Fonts 2.1.5 release | OFL-1.1 ([license](https://github.com/storytold/craft-fonts/blob/c1db6d1a8ed772191241c3d185e2104be84d8691/fonts/liberation-mono/OFL.txt)); embedded as `sbs://resources/OFL-LiberationMono.txt` and included in [`NOTICE`](NOTICE) for all packages and installers |

## Nested function execution

| Crate | Source | License |
|---|---|---|
| stacker, psm | [rust-lang/stacker](https://github.com/rust-lang/stacker) | MIT OR Apache-2.0 |
| ar_archive_writer (build dependency) | [rust-lang/ar_archive_writer](https://github.com/rust-lang/ar_archive_writer) | Apache-2.0 WITH LLVM-exception |
| object (build dependency) | [gimli-rs/object](https://github.com/gimli-rs/object) | Apache-2.0 OR MIT |

## Contributor credits build

| Crate | Source | License |
|---|---|---|
| serde_json | [serde-rs/json](https://github.com/serde-rs/json) | MIT OR Apache-2.0 |
| toml | [toml-rs/toml](https://github.com/toml-rs/toml) | MIT OR Apache-2.0 |

## FreeBSD runtime packages

FreeBSD `pkg` installs the dependencies declared in `packaging/freebsd/runtime-deps` from its
package repository. The package licenses below come from the FreeBSD catalog. The dependency
files and their license texts are supplied by their respective FreeBSD packages.

| Package | FreeBSD port | Catalog license |
|---|---|---|
| `dbus` | [`devel/dbus`](https://cgit.freebsd.org/ports/tree/devel/dbus) | GPLv2 (`LICENSE` and `GPLv2` in `/usr/local/share/licenses/dbus-<package-version>/`) |
| `fontconfig` | [`x11-fonts/fontconfig`](https://cgit.freebsd.org/ports/tree/x11-fonts/fontconfig) | MIT |
| `libX11` | [`x11/libX11`](https://cgit.freebsd.org/ports/tree/x11/libX11) | MIT |
| `libXcursor` | [`x11/libXcursor`](https://cgit.freebsd.org/ports/tree/x11/libXcursor) | MIT |
| `libXi` | [`x11/libXi`](https://cgit.freebsd.org/ports/tree/x11/libXi) | MIT |
| `libglvnd` | [`graphics/libglvnd`](https://cgit.freebsd.org/ports/tree/graphics/libglvnd) | Apache-2.0 AND MIT |
| `libxkbcommon` | [`x11/libxkbcommon`](https://cgit.freebsd.org/ports/tree/x11/libxkbcommon) | MIT |
| `mesa-dri` | [`graphics/mesa-dri`](https://cgit.freebsd.org/ports/tree/graphics/mesa-dri) | MIT |
| `mesa-libs` | [`graphics/mesa-libs`](https://cgit.freebsd.org/ports/tree/graphics/mesa-libs) | MIT |
| `vulkan-loader` | [`graphics/vulkan-loader`](https://cgit.freebsd.org/ports/tree/graphics/vulkan-loader) | Apache-2.0 |
| `wayland` | [`graphics/wayland`](https://cgit.freebsd.org/ports/tree/graphics/wayland) | MIT |
