# Follow-up optimization audit

The first pass missed an incorrect graph-instance cache hit, repeated scans in inspection and budget changes, a lost GPU intermediate, and a display precision error. A second replay found that moving a node inside a linked source needlessly invalidated its callers. Running the browser exposed a preview preference that never reached the engine. The following results use the same pinned CPU executable as the first pass. [First-pass profiles and backend inventory](README.md) · [Audit measurements](audit-samples.jsonl) · [Audit replay](audit_replay.py)

## CPU and cache behavior

A subsequent replay measured resources after closing the last document and followed the desktop Export action through file delivery. It also covered graph changes before a cook finishes, concurrent bitmap reads and output precision. [Session and export audit](lifetime.md)

| User operation | Before | Integrated working tree |
| --- | --- | --- |
| Inspect an already cooked 12-node 2048² graph through confined MCP | 43.7 ms on the original. Two first-pass processes had repeat medians of 43.7 and 64.1 ms. | 0.82 and 1.00 ms in two CPU processes, 0.89 ms with automatic routing. The timer includes JSON transfer and parsing. |
| Inspect immediately after editing the second filter | The first-pass process rescanned all image nodes and displayed material channels on every request. | First replies took 6.8 and 7.2 ms on CPU. Following replies took about 1 ms. The height mean changed, the normal mean stayed stable, and undo restored both. |
| Reduce 8,192 resident 16² results from 8 MiB to 1 MiB | 52.0 ms for the complete first-pass resource-setting reply. | 2.8 ms. Both versions retained the newest 1,024 entries and charged 1 MiB. At 4,096 entries the same control went from 10.6 to 1.2 ms. |
| Report a fully cached 8,192-node cook through MCP | 66.1 ms for the first-pass reply, including 15.4 ms of evaluator time. | 47.3 ms for the reply, including 15.3 ms of evaluation. At 4,096 nodes the reply went from 27.8 to 26.2 ms and evaluator time rose from 7.2 to 8.6 ms. |
| Move a node in the source of a 512² graph instance, then cook its caller | The original took 40.2 ms. The first pass took 20.1 ms. Each missed all three caller nodes while exporting identical pixels. | 0.02 ms and three hits in both CPU runs. Changing the source color missed all three, changed the 16-bit export, and undo restored the previous image. |

Each inspection stage includes five complete replies in a single session. Cache-pressure figures are medians of six fresh processes per build and graph size. CPU affinities, workload and release settings match the first pass. Cold inspection still scans each distinct plane once. The first reply after a cold CPU cook took 35–37 ms. [Raw samples](audit-samples.jsonl)

**Cache identity and invalidation.** Two SBS call sites can expose the same child’s outputs in opposite orders. The original and first-pass builds both returned the first caller’s low and high planes to the second caller in the wrong order. A cached result could also hide a missing output error. The key now includes the ordered input and output identifiers and types. The linked digest includes resource and parameter dependencies and resolved defaults. It excludes material-node positions, frames, comments, pins and the next authoring identifier. Exhaustive matching makes a new graph or material-node field a compile-time decision. The tests check both port orders and a missing port across cold and retained cooks. [Instance regression](../../crates/eval/tests/instance_image_properties.rs) · [Linked graph digest](../../crates/eval/src/graph_digest.rs)

**Ownership and reporting.** Inspection reuses a mean across aliases and across consecutive requests. A weak reference protects the address from recycling. Dimensions and channel count distinguish different interpretations of the same storage. Only the current inspection’s index survives the request. An access queue with bounded stale stamps lets history evict in LRU order. The command that reports cooked nodes now borrows the preview and builds one identifier lookup. It previously cloned the preview results and searched the graph for every reported node. [Inspection cache](../../crates/engine/src/inspection_means.rs) · [Output history](../../crates/eval/src/cache.rs) · [Cook command](../../crates/engine/src/graph_cmds.rs)

## GPU and normal routing

The stock 2K profile still selects Blur first, followed by wide axial Directional Blur. A rejected HDR input previously discarded the preceding device result before checking the candidate’s range. On the RTX test this caused an extra 8,192-byte upload on the next eligible operation. The corrected sequence reports zero input-upload bytes. The range check now runs before per-job scratch allocation. Both Vulkan adapters passed the stored-channel comparison, cancellation, loss, limit and recovery tests. A parameter-function conversion now uses the same session executor and environment as preview, full cook and material export. Its regression exercises a declined dispatch and confirms the resulting constant. [Device lifetime](../../crates/render/src/compute/blur_device.rs) · [Hardware tests](../../crates/render/src/compute/tests.rs) · [Parameter command](../../crates/engine/tests/it/parameter_functions.rs)

| 2048² mixed workload | Pinned original CPU | Integrated CPU | Integrated automatic |
| --- | ---: | ---: | ---: |
| Retained preview, unchanged cook | 1,448.7 ms | 0.09 ms | 0.09 ms |
| Retained preview, directional-filter edit | 1,458.5 ms | 148.6 ms | 43.8 ms |
| Four full cooks and eight 16-bit exports | 13.07 s | 3.37 s | 2.19 s |
| Peak process RSS for that full sequence | 642 MiB | 676 MiB | 871 MiB |

These are individual integrated replays. The first-pass handoff includes repeated CPU and mixed-route distributions. On a 2K automatic cold preview both filters completed on the RTX 3070. On repeat both hit cache. On edit only the directional filter dispatched. The same default starts the 512² preview on CPU. The CPU 3D renderer and the browser graph cooker retain their own budgets and routes. [Routing samples](audit-samples.jsonl) · [Backend eligibility and thresholds](README.md#which-operations-execute-where)

The native editor worker delivered the 512² edit in 15.4 ms with default CPU routing. At 2048² the same edit reached the editor in 158.4 ms with CPU preference and 57.6 ms with automatic hardware dispatch. Each replay checks the selected node’s status, both CPU-oracle planes, and that replacing the document discards an in-flight completion. The worker harness polls every 5 ms. The separate frame measurements below extend through presentation. [Editor replay](../../crates/ui-egui/src/cook.test.rs) · [Worker samples](audit-samples.jsonl)

## End-to-end checks

- **Project and portable material with real resources.** The replay authors two distinct RGBA bitmaps, binds each to the same graph input, and exports height and normal before the replacement, after it, and after undo. It saves a project, publishes a portable material, removes the loose inputs from their original paths, and reopens each archive in fresh processes. Both member lists contain the original bitmap bytes. Both edited channels change, and every restored or reopened PNG matches the pinned original. [Fixture generator and assertions](audit_replay.py)
- **2D output precision.** A multi-output graph instance can have a U8 first port and an F32 second port. Its size line and histogram used the first port’s precision for either selection. The viewer now uses the actual displayed port, including when an unavailable selection falls back to port zero. The fallback reuses that port’s display revision. [Viewer regression](../../crates/ui-egui/src/view2d/shown.rs)
- **Backend fallback.** The shipping CLI and confined MCP replays compare the staged height and normal exports with the frozen original. They exercise native automatic routing, CPU-only, preferred hardware GPU, software Vulkan and an absent Vulkan ICD. Per-node adapter, hit and transfer records accompany the outputs. [Caller replay](replay.py) · [Samples](audit-samples.jsonl)

## What reached the screen

The 512² linked editor workload produced a completed offscreen frame on an RTX 3070. The frame carried the expected 2D pixels after opening, editing and undo. The table gives three-process medians on the same eight cores, using the same frame probe on the original and integrated code. Timings include UI layout, upload and render readback. Renderer startup occurs before the timer. These figures describe this linked graph and panel layout. [Frame probe](../../crates/ui-egui/tests/snapshot/linked_preview.rs) · [Individual timings and texture bytes](audit-samples.jsonl)

| Completed editor action | Original | Integrated |
| --- | ---: | ---: |
| First linked 2D frame | 81.6 ms | 77.5 ms |
| Frame showing the color edit | 48.2 ms | 30.4 ms |
| Frame after undo | 27.2 ms | 20.8 ms |
| Texture uploads over five settled frames | 0 | 0 |

The integrated app issued 52 texture updates totaling 2,727,836 bytes through the first frame. Updates include the atlas and graph thumbnails. Each edit issued five updates totaling about 1.07 MiB. A settled view retained its display buffer across all five frames. The forced software-Vulkan replay also presented the expected linked pixels. [Offscreen replay](../../crates/ui-egui/tests/snapshot/linked_preview.rs)

**Browser startup and output.** A release build in a fresh Brave profile displayed a 512 × 512 preview before the browser fix. Startup clamped the preference after the session had applied it. The first integrated release displayed 256 × 256 for the same atomic template and exported at 1024 × 1024. The subsequent Parent Size change made both follow the graph. In the release WebGL2 replay, a newly created graph displayed and exported at its 256 × 256 default. Its downloaded project reopened, and the browser and native CPU returned identical RGBA16 pixels with SHA-256 `fa758b539376ab6629d046589f26d2198f4967d0005b822a7a102c940e5aedb2`. The page now also ships the existing product icon, which resolves the browser's missing favicon request. [Startup preference](../../crates/ui-egui/src/material_craft_app.rs) · [Browser page](../../apps/materialcraft-web/index.html)

In the earlier 1024 × 1024 export comparison, Brave 158.1.100.58 selected WebGL2 for the fresh Linux profile. The normal route and the explicit `?webgl` route displayed the graph, the correct height preview and the 3D object. Browser downloads reopened successfully. The browser and both native executables exported the same 1,048,576 RGBA16 pixels with the same dimensions and depth. The native and wasm encoders produced different compressed PNG streams. Their decoded big-endian RGBA16 SHA-256 was `73c7a36a1be4494d2816e99b477cb9cf327bdd1a144863329589c60cf7fffcec`. The release ZIP passed its integrity check and contained the measured site byte for byte, including the 16,222,685-byte compressed wasm module. [Browser output records](audit-samples.jsonl) · [Packaging checks](../../packaging/web/package.sh)

**Open WebGPU presentation issue.** With WebGPU explicitly enabled, the browser created a WebGPU canvas and processed the same save, open and export actions. Its exported pixels still matched the CPU oracle. The visible canvas was blank in headless and virtual X11 sessions. Chromium reported a shared-image allocation failure in the X11 test. Software-adapter and compositor-readback variants also produced blank captures. With WebGPU enabled in that browser configuration, `?webgl` restored the visible editor. These observations leave the cause on a physical WebGPU display unverified. The browser performs graph evaluation on CPU under both presentation backends. [Captured outcomes](audit-samples.jsonl) · [Backend selection](../../apps/materialcraft-web/src/web.rs)

## Verification on the integrated branch

| Check | Observed result |
| --- | --- |
| Locked release workspace suite | 1,759 tests passed, with 57 optional tests marked ignored by the default run. All workspace doctest targets completed. |
| Formatting, Clippy, layering and web compilation | `cargo fmt --all -- --check` and `git diff --check` passed. Workspace Clippy passed with all targets and warnings denied. The layer check covered 13 crates. All nine wasm targets passed. |
| Focused evaluator and editor regressions | The ordered ports, missing output, linked move, weak mean ownership, parameter-function fallback and per-port viewer tests passed. The separate hostile-command sweep and library disk-cache relaunch passed. |
| Device and screen | Two device tests passed on each of the RTX 3070 and llvmpipe. All ten targeted offscreen editor cases passed, including the linked frame, resource settings, material channels, keyboard navigation and undo. Four worker runs verified 512² and 2048² routing and cancellation. |
| Release artifacts | The Linux x86-64 tarball opened the mixed project, displayed its 16-bit image and reported CPU at 512² and GPU at 2048² for the selected Directional Blur. The web ZIP passed its size and integrity gates. The release site downloaded and reopened its project. |

The desktop tarball smoke test used MaterialCraft’s ordinary executable with the project path as its argument and an empty profile. The first launch displayed the 512² RGBA16 preview. For the routing check we moved the overlapping Directional Blur node to an open spot on the same graph, selected it with the mouse, and used the editor’s preview resolution control. The accessibility tree identified the selected node’s properties, the new 2048² image and the GPU status. The virtual window and accessibility client shared a private session bus. [Replay data](audit-samples.jsonl) · [Linux packaging](../../packaging/linux/package.sh) · [Web packaging](../../packaging/web/package.sh)

## Reproduce the audit

Use the original and candidate builds and the generated 2048² mixed package from the [first-pass recipe](README.md#replay). Use fresh directories. The original predates the cache-budget command, so run its pressure comparison with the frozen first-pass executable if available. The frozen first-pass Linux executable is at `target/optimization/final-resource-cli` in the measurement workspace. The original is at `target/optimization/original/cli` and the audited executable at `target/optimization/audit/integrated-cli`. The raw samples identify all three by SHA-256. The first pass and follow-up were measured as working trees on branch HEAD `378b874922af3c0d2f8038315024fad0d6f22bb4`. The original comes from main at `66d9cd293a48d1f2e02976df55de6033f8507298`.

```sh
export RAYON_NUM_THREADS=8 MATERIALCRAFT_NO_PREFS=1
mixed="$work/base/2048/mixed.mcraft"
MATERIALCRAFT_COMPUTE=cpu python3 docs/optimization/audit_replay.py original "$mixed" "$work/original-audit" --work inspection bitmap linked > "$work/original-audit.jsonl"
MATERIALCRAFT_COMPUTE=cpu python3 docs/optimization/audit_replay.py candidate "$mixed" "$work/cpu-audit" --work inspection bitmap linked pressure --reference "$work/original-audit.jsonl" > "$work/cpu-audit.jsonl"
env -u MATERIALCRAFT_COMPUTE python3 docs/optimization/audit_replay.py candidate "$mixed" "$work/auto-audit" --work inspection bitmap linked --reference "$work/original-audit.jsonl" > "$work/auto-audit.jsonl"
```

### Editor and browser replay

Run the linked-frame replay with an offscreen Vulkan adapter. It uses a real 512² graph instance and drives the editor through a color edit and undo. It waits for the expected 2D pixels, reads the accessibility tree, completes an offscreen render and counts the texture updates and pixel payloads egui sends to the renderer. The timer starts after opening the renderer. The library and 3D panels are closed for this measurement. [Frame replay](../../crates/ui-egui/tests/snapshot/linked_preview.rs)

```sh
cargo test --locked --release -p materialcraft-ui-egui --test snapshot linked_preview_delivers -- --ignored --nocapture --test-threads=1
```

Build the release browser app and serve the generated site locally. Trunk's generated loader decompresses the wasm. Use a fresh browser profile and open the local site. Choose **Atomic sample** on Home and **Create** in New graph. After the height image appears, use **File → Save**, choose **MaterialCraft Project**, and download it. Reopen the downloaded file and export the height output with its default PNG depth. Record the 2D size label and the exported image dimensions. [Browser release configuration](../../apps/materialcraft-web/index.html)

```sh
(cd apps/materialcraft-web && trunk build --release --locked)
python3 -m http.server --bind 127.0.0.1 --directory dist/web 8080
```

### Upstream handoff and remaining coverage

- **craft-texture.** The 2K inspection replay gives a shared statistics API a concrete workload and lifetime contract. Preserve separate gray and RGBA interpretations of shared storage, allow aliases to reuse the result, and release the pixel vector with the last image owner. The new engine regression exercises both layouts and release. [Ownership test](../../crates/engine/src/inspection_means.rs)
- **craft-gpu-device and craft-gpu-wgpu.** Include a declined or cancelled job between a producer and its consumer when testing shared-device handoff. Check the next input upload count and host pixels. The device API already supports opening from an existing handle. An editor integration also needs compatible device-health ownership and recovery. [Device tests](../../crates/render/src/compute/tests.rs) · [First-pass GPU recommendations](README.md#upstream-recommendations)
- **eframe web accessibility.** The native offscreen harness exposes graph controls and their roles. In the browser, the captured tree exposed the canvas and text input while the graph controls were visible in the screenshots. The pinned web runner drops the AccessKit update. Passing that tree through the web runner would make these controls available to assistive technology and allow browser replays to use their labels. [Pinned web runner](https://github.com/storytold/egui/blob/079906a4e03f06680c1e971808416a25827c6685/crates/eframe/src/web/app_runner.rs#L420)
- **Codecs and the 3D renderer.** The integrated automatic export peaked at 871 MiB RSS. Direct attribution across host graph images, staging and driver buffers is still open. Measure multi-output streaming at the codec boundary. The mixed cold 2K auto preview also spent 22 ms in CPU Normal. It is a candidate for a measured continuation of the resident filter chain. [Ownership and codec recommendations](README.md#upstream-recommendations)

Platform coverage still needed includes packaged macOS and Windows interaction, Metal and DX12 compute, physical-display latency, peak per-process GPU memory during dispatch, and browser engines beyond Chromium. The session replay measured settled process VRAM on Linux. CPU filters continue to cover unsupported formats and directions. Node-catalog parity is deferred. [Process-level measurements](lifetime.md)
