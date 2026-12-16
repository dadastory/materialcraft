# 3D preview brightness

The filter project supplies height and normal maps. Its two numerical outputs do not provide a base-color image. The 3D material therefore uses its default light gray, and the two map channels describe surface relief. The 2D panel shows the selected node independently of those material assignments. [Channel resolution](../../crates/engine/src/material_preview.rs) · [Material defaults](../../crates/geom/src/view/material_parameter.rs)

Two things made surface detail hard to read. The filmic curve included a fixed exposure increase even with the camera at zero EV. The author of the fitted curve gives an input scale of 0.6 for its original exposure. The renderer now applies that scale before filmic mapping. The studio light also pointed close to the starting camera, illuminating the cube's two side faces almost equally. A new view starts with its environment rotated 45 degrees. Explicit saved rotations and exposure values still apply. [Filmic curve and calibration](https://knarkowicz.wordpress.com/2016/01/06/aces-filmic-tone-mapping-curve/) · [Renderer](../../crates/render/src/preview.rs) · [View defaults](../../crates/geom/src/view/view3d.rs)

## Render checks

The shipping headless renderer displayed a constant 18% linear gray base-color texture on a sphere with a Lambert material under unit ambient light. At zero exposure the filmic path changed from 141 to 105 in each 8-bit sRGB channel. Plain sRGB and the unlit material each produced 118 before and after. Increasing the corrected exposure by one stop lifted the filmic result to 154. The renderer has separate regressions for the gray card, cube face contrast, background color, unlit color and raw mesh data. [Rendering tests](../../crates/render/tests/view_settings.rs)

The images use MaterialCraft's built-in atomic sample extended with its Directional Blur and Normal branches. Both render the same authored 2048 × 2048 maps on the rounded cube in a 384 × 384 frame. They were generated locally with the shipping CLI. The two sample coordinates are in image pixels, measured from the top left.

| Side-face sample | Original RGB | Exposure correction alone | Corrected exposure and default studio angle |
| --- | --- | --- | --- |
| Left face at (145, 210) | 202, 200, 199 | 172, 170, 168 | 134, 135, 137 |
| Right face at (265, 203) | 208, 207, 205 | 180, 178, 175 | 187, 185, 182 |

| Original studio | Revised studio |
| --- | --- |
| ![Original filter material on a pale, front-lit gray cube](studio-before.png) | ![Same filter material with a shaded left face and a lit right face](studio-after.png) |
