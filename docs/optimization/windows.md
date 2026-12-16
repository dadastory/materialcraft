# Windows material and editor replay

With twelve recent files, the stock Atomic editor’s frame logic fell from 162.2 to 2.9 µs median. The same pass measured Library browsing, 2D painting, complete editor frames, 3D channel assignment and high-precision map exports. [Editor and export measurements](#editor-library-3d-assignments-and-precision-export)

An unrelated package edit used to trigger semantic hashing of each displayed library tile. Validating three previously displayed tiles took 99.455 ms median on the published draft and 0.428 ms on the Windows revision. Across seven runs the ranges were 88.016–102.005 ms and 0.385–1.337 ms. Both used the same real materials and independently compiled release engines. [Preview reuse, invalidation and restart measurements](#cache-and-resource-lifetime)

Windows 11 Home build 26300 ran the x86-64 MSVC release builds with Rust 1.100.0, LLVM 23.1.5 and the Visual Studio 2022 toolset 14.44.35207. Windows exposed eight cores and sixteen logical processors on a Xeon E5-2697 v4 with 32 GiB RAM. The active Windows power plan was Balanced. The physical adapter was an NVIDIA GeForce GTX 1080 with 8 GiB dedicated memory and driver 582.78 (32.0.15.8278). The system also listed a Virtual Display Driver. The native offscreen editor reported Vulkan on the GTX 1080 under default presentation settings.

The virtual display driver version was 11.30.4.434. The Vulkan 1.4.309 inventory listed the discrete NVIDIA device. Both explicit DX12 and default Vulkan presentation and filter compute reported the GTX 1080. The backend-exclusion run below exercises an unavailable compute route on this same machine.

The original CPU revision was `66d9cd293a48d1f2e02976df55de6033f8507298`. The published MaterialCraft revision was `0be0e93a1231d2e8a412cfda78495c79d3c7078f`. The corresponding published craft-libs draft was `7a3c7e5efbd698c90a26c8afe07d96c5b340d809`. The independent application build uses the merged craft-libs revision in Cargo.lock, `b8c299587211efa43d6dc7891924670b997d75ed`.

The “published” columns refer to the pre-Windows handoff. At the start and end of the resumed review, GitHub reported `dc03d031ebbfacb5f0f041dda10fdd974bf2630d` for MaterialCraft #400 and `2e3e68933eba59964fb75a6dd886c7d7df71ff2e` for craft-libs #7139. The later graph, diagnostics and validation commits were tested locally.

The initial Windows CPU and workflow samples used `a5c37535759f4d46c64da1c311719f87fd3ee467`. The instrumented DXC editor used `c0c082582d8960ce7727b3ecf051b970edd0d52b`. The corrected Windows release CLI was built from `dc03d031ebbfacb5f0f041dda10fdd974bf2630d`, with SHA-256 `98b3aba2fcfb99f7f472e1312b4317fe5ed23598796b7907fb9f04e4549134e7`. The machine-readable results retain the build, route, timings, mismatches and process samples for each run. [Windows replay results](windows-results.json)

The frozen original and published CLIs displayed their correct checkout in `--version`. The initial and corrected Windows CLIs displayed the older `9444f44` even though their worktrees, compiled fixes and executable hashes differed. The local fallback commit is read when the Cargo build script runs. The reproduction commands now supply the package build's explicit commit stamp for each named binary.

The final independent locked desktop and CLI both reported `0.5.0 (ce85ccf 2026-12-10)`. The desktop SHA-256 was `3dc4c2cc76e83a6979e5c61814f74a770ff6012ad7989266bb08eefc2fcc97e2`. The explicitly stamped CLI SHA-256 was `2d6b479842a4413be6e0123d29a3868aaeccb777f14e6d8c4e77715e5761240d`. Its named CPU replay matched all 18 original 1K and 2K PNG16 files and peaked at 4,998,308 KiB working set.

The corrected Bricks editor observer had SHA-256 `43b5d70a927d2f825f6dffac123bb55f73f162bfa16bc7e256f0b863cffa6adb`. The 800-node workload and Parent Size observer came from `2f81d0a7fb2ac4e8dc7b2110206f107badd30b2a`. The subsequent application graph change was `7e2027528423df24e210832afae55f055b408aa1`. Revision `fdda7c975dd205571c05d5cf59c89661cddf074b` supplied the Windows memory-counter reader. The 512² CPU replay at `ad2aae1df6750847f98bb82fab90840ac0606d4c` read an actual PowerShell UTF-16 JSONL reference from the published build and matched the staged outputs.

## Editor, Library, 3D assignments and precision export

The independent application reused the merged craft-libs pin. The Windows editor observer used source `be408589b0b8f8b3d19ca5306135d751c6ac63a3` before these changes and `929a9816777730783b07a48feded3f3b84bc5051` afterward. The stock Atomic document has eight nodes. The other document has 336 nodes, eight named channels and eight reroutes per channel. All eight maps were present. Each row uses 31 measured batches after four warmup batches, with accessibility enabled, the same 1280 × 800 viewport and warm in-memory caches. The runs used eight Rayon workers with compilation stopped. Editor times include native egui panel construction. They exclude GPU presentation, scanout and display latency.

| Warm editor operation | Unit | Before median / p95 | Revised median / p95 |
| --- | --- | ---: | ---: |
| Editor logic with twelve recent files | µs | 162.200 / 173.688 | 2.863 / 5.562 |
| Library panel, all entries | ms | 21.587 / 35.297 | 18.362 / 24.957 |
| Library panel with “blur” search | ms | 5.915 / 9.366 | 3.934 / 4.714 |
| Stock sample 2D panel | ms | 7.231 / 12.244 | 6.968 / 8.691 |
| Stock sample complete editor frame | ms | 66.413 / 88.859 | 48.677 / 64.414 |
| Eight-channel material key | µs | 50.288 / 66.231 | 1.041 / 1.588 |
| Eight-channel material maps | µs | 51.078 / 90.253 | 0.434 / 0.881 |

The menu now rebuilds when its language, recent-file order or permission to open a recent file changes. The Library keeps the filtered display order until its catalog, language, relevant filters or favorites change. A weak catalog reference allows replaced entries to be released. The 3D view reuses channel and port assignments while reading current cooked images and keys. Edits to nested graphs and document switches invalidate those assignments. The status bar shows “Updating” while the cook worker owns its cache lock. The regression holds that lock while requesting the readout.

The rooted export command wrote an sRGB color map and a linear data map in a fresh CPU process per format. The PNG used 16-bit samples, and the HDR and EXR used the floating-point output path. Both versions warmed the cook before export. Times are single command observations. The memory figures are Windows process high-water marks through export. The full private-byte and working-set checkpoints and SHA-256 for every file are in the machine-readable results. The earlier shipping CLI came from `ce85ccf123a16e0b6962c6c184fba9dd64a37612`. The revised CLI came from `929a9816777730783b07a48feded3f3b84bc5051`. Each writes the same six files byte for byte.

| 2048 × 2048 two-map export | Before / revised, ms | Before / revised peak working set, MiB | Matching files |
| --- | ---: | ---: | ---: |
| PNG | 576.2 / 552.4 | 353.7 / 365.5 | 2 / 2 |
| HDR | 1,168.3 / 1,120.8 | 368.8 / 321.1 | 2 / 2 |
| EXR | 755.8 / 570.9 | 386.4 / 384.6 | 2 / 2 |

PNG reached a higher absolute peak on the revised run. Its process was already 12.7 MiB larger immediately before export. Working-set growth from that checkpoint was 80.6 MiB before and 79.6 MiB after. HDR’s measured peak fell by 47.7 MiB. These are process measurements for the full encode and disk write.

The revised encoder writes high-precision samples directly into the codec’s native-endian input buffer. Warm UI cache lookups and export packing are CPU work. The physical GPU routing and filter measurements below cover the separate compute workload. The shared draft also measures the cost of inspecting an unchanged accessibility snapshot. [Machine-readable editor, export and accessibility results](windows-results.json)

The changed editor, file-format and engine paths passed 40 debug and 40 release checks. The paired offscreen editor passed studio lighting and material reassignment. Clippy, formatting, the 13-crate layer check and WebAssembly checking passed on the independent application.

Run from the matching checkout with the stock content and fresh process settings. The older editor observer has a fixed historical build stamp. The executable digests in the results identify the binaries used.

```powershell
$env:RAYON_NUM_THREADS = '8'
$env:MATERIALCRAFT_NO_PREFS = '1'
$root = (Resolve-Path .).Path
$run = Join-Path $env:TEMP ([guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $run | Out-Null
$oldEditor = Join-Path $run 'old-editor'
$oldCli = Join-Path $run 'old-cli'
$new = Join-Path $run 'revised'
git -C $root worktree add --detach $oldEditor be408589b0b8f8b3d19ca5306135d751c6ac63a3
git -C $root worktree add --detach $oldCli ce85ccf123a16e0b6962c6c184fba9dd64a37612
git -C $root worktree add --detach $new 929a9816777730783b07a48feded3f3b84bc5051
$env:MATERIALCRAFT_SBS_DIR = Join-Path $new 'assets/sbs'
$env:MATERIALCRAFT_COMPUTE = 'auto'
foreach ($checkout in $oldEditor,$new) {
    $env:MATERIALCRAFT_BUILD_SHA = (git -C $checkout rev-parse HEAD).Trim()
    if ($checkout -eq $oldEditor) { $env:MATERIALCRAFT_BUILD_SHA = 'a784765659ac733f0315440e0a233f139c744973' }
    cargo run --manifest-path "$checkout/Cargo.toml" --target-dir "$run/editor-build" --release --locked -p materialcraft-ui-egui --example editor_workflows
}
$env:MATERIALCRAFT_COMPUTE = 'cpu'
$env:MATERIALCRAFT_BUILD_SHA = (git -C $oldCli rev-parse HEAD).Trim()
cargo build --manifest-path "$oldCli/Cargo.toml" --target-dir "$new/target" --release --locked -p materialcraft-cli
$env:MATERIALCRAFT_BUILD_SHA = (git -C $new rev-parse HEAD).Trim()
cargo build --manifest-path "$new/Cargo.toml" --target-dir "$new/target/optimization/reproduction/candidate-build" --release --locked -p materialcraft-cli
python "$new/docs/optimization/workflow_replay.py" release precision-export
python "$new/docs/optimization/workflow_replay.py" candidate precision-export
```

## Original and published CPU results

The replay used eight Rayon workers and the default branch scheduler. Each column started a fresh CLI process. File-system cache state was uncontrolled. The unchanged repeat followed both the first full cook and the nine-map export. Native compilation overlapped these baseline runs. The durations describe this machine under that load.

On December 9, the original and published 1K and 2K CPU hashes were on disk by 10:50 Eastern. The original 4K error was recorded at 11:14. The replacement 4K CPU reference used the frozen published executable and ran from 11:16 to 11:24, spanning the first Windows craft-libs commit at 11:18. The reference process continued against its original code and inputs.

On this 16-logical-processor host, the automatic root scheduler can use up to eight branch workers at 1024², three at 2048² and one at 4096². Dependencies and prior per-node costs can lower that number. The historical CLI exposed cache hits and node timings but did not report the actual per-cook branch worker count. Explicit one-worker and four-worker runs at 1024² both matched all nine references, with full CPU cook times of 135.318 s and 88.177 s. Nested and budget-limited preview evaluations ran serially at the branch scheduler level. Pixel kernels used the Rayon pool.

| Bricks 001, CPU only | Original | Published draft | Initial Windows revision | Corrected release | Final stamped CLI |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1024² full graph | 80.797 s | 87.349 s | 82.378 s | 73.223 s | 19.577 s |
| 2048² full graph | 357.880 s | 187.330 s | 177.893 s | 141.527 s | 58.084 s |
| 2048² unchanged repeat | 411.443 s | 37.6 ms | 98.3 ms | 16.8 ms | 15.9 ms |
| Cached top-level nodes on repeat | 2 / 144 | 144 / 144 | 144 / 144 | 144 / 144 | 144 / 144 |
| Completed GPU operations on repeat | CPU implementation | 0 | 0 | 0 | 0 |

All nine Windows PNG16 exports at 2², 1024² and 2048² match between these revisions, including file bytes and dimensions. The original 4096² export stopped at node 18 when Clouds 2 exhausted its pixel budget. The published CPU build completed all nine 4096² outputs and peaked at 14,911,932 KiB working set in the export-only run. Its 4096² output supplies the Windows CPU reference at that resolution. All nine 1024² images agree with the recorded Linux reference. Base Color and Diffuse differed between the Windows and Linux 2048² CPU references. [36 Windows SHA-256 values](windows-bricks-png16.json)

The initial Windows CPU build matched all 18 original 1024² and 2048² files and peaked at 4,994,692 KiB working set. The corrected release peaked at 4,991,364 KiB against 5,012,128 KiB for the published build. The stamped CLI used the same CPU evaluation code as the corrected release. Its later run had fewer competing test processes. The large variation in full-cook time across these two runs shows why the timings alone cannot establish a Windows CPU speedup.

The original, published and stamped candidate subsequently ran in that order on the same machine with native compilation and other replays paused. The named builds used eight Rayon workers, CPU-only routing, a fresh process per build and the same graph, exports and unchanged repeat. All 18 actual PNG16 files per build matched the earlier Windows oracle. Windows retained control of its filesystem cache.

| Matched CPU replay | Original | Published | Revised |
| --- | ---: | ---: | ---: |
| 1024² full cook | 78.439 s | 18.910 s | 16.163 s |
| 2048² full cook | 237.519 s | 54.902 s | 49.116 s |
| 2048² unchanged repeat | 236.911 s | 16.58 ms | 15.75 ms |
| Cached nodes on repeat | 2 / 144 | 144 / 144 | 144 / 144 |
| Process peak working set | 7,063,660 KiB | 4,996,664 KiB | 5,007,372 KiB |

The revised full 2K CPU cook finished 5.786 s earlier than the published build in this series. Both drafts already reused every top-level node on the unchanged repeat. These are single process observations for the complete application at each revision. [CPU timings, hashes and counters](windows-results.json)

The first automatic DX12 4096² export matched seven maps. The decoded Base Color and Diffuse each differed at 340 of 16,777,216 pixels, with 126 red, 111 green and 104 blue samples affected. Alpha matched throughout. The maximum difference was 297 on the 0–65,535 scale. The 2² exports in the same process matched all nine files.

Both the revised CPU and the automatic Vulkan export matched all 18 files in the 2² → 4096² replay. Revised CPU peak working set was 14,520,520 KiB. A 1024² A/B on the same physical DX12 adapter reproduced the discrepancy with FXC and matched all nine files with DXC from the Windows SDK. DXC also reproduced all 18 files on the 1024² → 2048² replay.

Isolating eligible filters on the same 1024² material reproduced both wrong images only in the resident Switch and Warp group. The standalone Blur and Warp passes matched the CPU. FXC combined the foreground multiply with the final add in a different order from the CPU. Preserving the rounded, nonnegative foreground term in the already-normalized Switch kernel restored the CPU result. A synthetic U16 case at opacity 0.2713 also reproduced the original rounding error.

With the corrected shader and the ordinary Windows compiler, automatic DX12 matched **all 36 PNG16 files** at 2², 1024², 2048² and 4096². The 1024² full CLI cook took 58.352 s with 38 GPU dispatches. The 2048² cook took 118.744 s with 157 dispatches. The unchanged repeat took 20.3 ms with 144 cache hits and zero dispatches. The 1K → 2K process peaked at 5,209,008 KiB working set. The separate 2² → 4096² export peaked at 15,188,676 KiB. These times include the CPU portions of the graph. The shader regression passed on physical DX12 with FXC and on Vulkan.

The same frozen, corrected CLI also matched all 18 files in the 2² → 4096² export with default Vulkan routing and with CPU-only routing. Peak working sets were 14,387,020 KiB and 14,912,520 KiB respectively. Combined with the separate 2048² → 1024² replay, all 36 Windows hashes were verified on CPU, default Vulkan and explicit DX12.

## Native presentation and compute

| Published automatic editor | First resized frame | First newly computed detail | Exact Base Color | Full graph |
| --- | ---: | ---: | ---: | ---: |
| 1024² → 2048² | 680 ms | 97.763 s | 97.763 s | 122.488 s |
| 2048² → 1024² | 447 ms | 28.966 s | 28.966 s | 31.164 s |
| 2² → 4096² | 599 ms | 11.822 s | 465.371 s | 548.846 s |

The original CPU editor produced no resized placeholder during the upsize or downsize. Its first new 2K picture, exact selected output and full graph arrived together at 487.217 s. On the downsize all three arrived at 106.456 s. The frames were observed through the native offscreen editor's accessibility tree.

The original 2² → 4096² editor did not deliver the selected output and full graph within the 1,800-second observation window. The original export independently reported the Clouds 2 pixel-budget error at that size.

| Windows automatic editor, DX12 with SDK DXC | First resized frame | First newly computed detail | Exact Base Color | Full graph | GPU dispatches |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1024² → 2048² | 929 ms | 116.175 s | 116.175 s | 142.571 s | 157 |
| 2048² → 1024² | 734 ms | 33.221 s | 33.221 s | 35.535 s | 117 |
| 2² → 4096² | 592 ms | 19.036 s | 446.727 s | 540.464 s | 187 |

In these samples the DXC editor took longer than the published Vulkan editor to deliver the first resized frame, selected output and full graph for the 1K and 2K transitions. At 4K its first newly computed detail arrived later and its exact output and full graph arrived earlier. The DX12 4K cook had 142 fresh and two cached top-level nodes. It uploaded 1,405,091,840 bytes, reused 201,326,592 bytes of input, and read back 1,270,874,112 bytes. Backend selection and overlapping builds both affect the comparison.

| Corrected automatic editor with DX12 presentation and inbox FXC | First resized frame | First newly computed detail | Exact Base Color | Full graph | GPU dispatches |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1024² → 2048² | 1,045 ms | 146.509 s | 146.509 s | 174.704 s | 157 |
| 2048² → 1024² | 848 ms | 65.208 s | 65.208 s | 80.417 s | 117 |
| 2² → 4096² | 393 ms | 9.022 s | 258.812 s | 321.538 s | 187 |

Both 1K and 2K transitions were slower than the published runs on all four delivery measures. The 4K run after resuming the Windows review was faster on all four. The shader correction restores file parity. These individual frame timings vary with host load and backend.

| Corrected editor with Windows default Vulkan presentation and automatic compute | First resized frame | First newly computed detail | Exact Base Color | Full graph | GPU dispatches |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1024² → 2048² | 790 ms | 73.539 s | 73.539 s | 86.164 s | 157 |
| 2048² → 1024² | 883 ms | 37.467 s | 37.467 s | 42.680 s | 117 |
| 2² → 4096² | 435 ms | 17.880 s | 357.552 s | 438.262 s | 187 |

Under the same default routing, the 2K full cook finished 36.324 s earlier than the published run, although the first resized frame arrived 110 ms later. The downsize regressed on all four milestones. At 4K the first newly computed detail arrived 6.058 s later and the full graph finished 110.584 s earlier. Each row represents one material transition. The counts come from the normal editor cook on the physical adapter.

These four timing-only replays ran sequentially after native compilation and the graph comparisons had finished. Each process used default Vulkan presentation and automatic compute. The offscreen constructor uses in-memory thumbnails. The isolated directory supplied through `MATERIALCRAFT_CACHE_DIR` stayed empty. The published offscreen observer predates the per-cook GPU counters.

| Sequential native editor replay | First resized frame | First newly computed detail | Exact Base Color | Full graph | GPU dispatches |
| --- | ---: | ---: | ---: | ---: | ---: |
| Revised 1024² → 2048² | 332.2 ms | 41.419 s | 41.419 s | 50.113 s | 149 |
| Published 2048² → 1024² | 326.3 ms | 18.059 s | 18.059 s | 19.759 s | Unavailable |
| Revised 2048² → 1024² | 507.5 ms | 18.664 s | 18.664 s | 20.502 s | 116 |
| Revised 2² → 4096² | 384.6 ms | 8.469 s | 202.684 s | 244.260 s | 187 |

In the consecutive downsize runs, the revised editor showed the resized picture 181.2 ms later and completed the graph 0.744 s later. The upsize and 4K published samples above ran with other host work. The downsize is the transition measured on both builds under comparable load in this series. Each revised cook evaluated 142 top-level nodes and reused two. The 4K cook executed 16 Blend, 9 Blur, 10 Directional Blur and 17 Directional Warp operations across its 187 dispatches.

A follow-up compared **both builds at all three transitions** in fresh, consecutive editor processes on the same GTX 1080, with eight Rayon workers and default Vulkan. Native compilation and the other performance workloads waited until the six editor processes finished. The OS file cache was uncontrolled. Each row is one observation. The order was published then revised for upsize, revised then published for 4K, and published then revised for downsize. The frozen observers used the published application at `0be0e93a1231d2e8a412cfda78495c79d3c7078f` and revised application at `ad2aae1df6750847f98bb82fab90840ac0606d4c`.

| Matched Bricks editor | First resized frame | First newly computed detail | Exact Base Color | Full graph | GPU dispatches |
| --- | ---: | ---: | ---: | ---: | ---: |
| Published 1024² → 2048² | 406.5 ms | 44.630 s | 44.630 s | 53.478 s | Unavailable |
| Revised 1024² → 2048² | 437.0 ms | 47.383 s | 47.383 s | 55.620 s | 157 |
| Published 2048² → 1024² | 410.5 ms | 18.336 s | 18.336 s | 20.259 s | Unavailable |
| Revised 2048² → 1024² | 369.9 ms | 19.270 s | 19.270 s | 21.229 s | 117 |
| Published 2² → 4096² | 458.4 ms | 9.152 s | 203.424 s | 244.444 s | Unavailable |
| Revised 2² → 4096² | 441.5 ms | 8.960 s | 208.417 s | 252.566 s | 187 |

The revised full graphs took 2.142 s longer on upsize, 0.970 s longer on downsize, and 8.121 s longer at 4K. On the 4K resize the first new detail arrived 0.192 s earlier and exact Base Color arrived 4.993 s later. The large full-cook gains in the earlier, differently loaded runs did not reproduce in these matched editor runs. [All milestones, work counts and frame timings](windows-results.json)

A later downsize pair ran in reverse order. The revised editor finished in 20.173 s and the published editor in 21.744 s. Downsizing changed rank across the two pairs.

The final CLI replay explicitly rechecked the downward transition against the same original 2K and 1K exports. All 18 PNG16 files matched with the default backend and with explicit DX12. The default 1K recook took 24.243 s, then 18.9 ms on unchanged repeat. The explicit DX12 recook took 26.009 s, then 17.7 ms. Each 1K recook submitted 117 kernels and each repeat submitted zero.

The native worker-image observer at `ce85ccf123a16e0b6962c6c184fba9dd64a37612` had SHA-256 `5766f05593ded595663217c91cb8d3d2e3afe38842eb58759d36648b1bd4cbb9`. Its automatic DX12 downsize encoded the nine in-memory 2K images and the nine final 1K images, with all 18 hashes matching the CPU files. That final 1K cook submitted 107 kernels, including six Blur operations. The preceding DX12 timing run had seven Blur operations and 117 kernels. Both observed route mixes produced the same images.

Across all six normal editor transitions, the worker matched 108 of 108 PNG16 comparisons, covering 36 distinct output files on each backend. The verifier encoded one map at a time from the completed worker state. The initial boundary was checked before sending the resize command and the final boundary after the delivery timers stopped.

| Worker image check | Default Vulkan GPU dispatches | Explicit DX12 GPU dispatches | Exact hashes on each backend |
| --- | ---: | ---: | ---: |
| 1024² → 2048² | 157 | 156 | 18 / 18 |
| 2048² → 1024² | 116 | 107 | 18 / 18 |
| 2² → 4096² | 187 | 187 | 18 / 18 |

The published editor presented through Vulkan on the NVIDIA adapter. On the published CLI an explicit `WGPU_BACKEND=dx12` still dispatched Blur through Vulkan. The revised ordinary automatic 2048² Blur used Vulkan by default and used DX12 when explicitly selected. Each executed 10 kernels, uploaded 64 MiB and read back 64 MiB. The DX12 sample reported 1,361.59 ms for first device setup, 13.30 ms in the device pass and 104.97 ms from submission to host. The default Vulkan sample reported 1,776.35 ms setup and 17.62 ms in the pass. These are separate cold processes under load. CPU-only and GPU-preferred with no admitted backend (`WGPU_BACKEND=gl`) both completed with zero GPU work. The system still had a physical Vulkan device during the exclusion test.

On both backends the 2K Directional Warp replay dispatched on all six uncached cooks and matched the frozen CPU height SHA-256 `e5cd2e8b239aec5d715e6e8c336927d01b3f748694da6a14b8798fb620f99e40`. The backend-exclusion replay produced the same file using CPU. The compute executor still opens its device on demand through the cook worker. Shared resident Normal measurements belong to the separate craft-libs example. [Shared Windows measurements](https://github.com/storytold/craft-libs/pull/7139)

All six original application render regressions passed on the physical GTX 1080 on each backend. They exercised cancellation before and after submission, recovery with a new device after device loss, size-limit refusal followed by a valid dispatch, and every stored channel of the resident Warp and Switch output. A seventh test submitted eight 1024² Blur jobs on the same executor, cancelled each after submission, drained each result, then successfully retried and compared the pixels with the original completed GPU output. Both debug and release passed all seven tests on DX12 and Vulkan. [Physical cancellation test](../../crates/render/src/compute/tests.rs)

In the mixed graph, automatic DX12 left the 512² cold workload on CPU and dispatched both Blur and Directional Blur at 2048². GPU-preferred dispatched both at both sizes. CPU-only, automatic, GPU-preferred and the backend-exclusion route reproduced the Windows height and normal images across cold, repeat, edit and undo.

A connected Switch makes the distinction between an available backend and an eligible graph visible. Extracting the Warp and Switch through `graph.createFromSelection` authored three color input bridges. That graph completed on CPU under GPU preference. With explicit grayscale input bridges the instance submitted both Directional Warp and Switch on the physical GPU under normal routing. The rendered height hash was `a01f6ba370a8288587d39665e735f31a4e07bb077a8f766c581daab8184fd090` on CPU, Vulkan, DX12 and fallback. [Connected Switch replay](switch_replay.py)

## Cache and resource lifetime

The in-memory thumbnail-store replay requested the same texture three times per visible frame, omitted the tile for a frame to simulate scrolling away, requested it again, switched documents and reloaded the library. It recorded one render and one tile texture upload across the entire sequence. Both the first frame after switching and the first after reload had the texture ready. With disk caching enabled, a fresh process rendered three real previews. Another process read all three from the same directory without calling the renderer.

| Preview | First run, render / restart hit | Final run, render / restart hit |
| --- | ---: | ---: |
| Blur HQ | 2.214 s / 2.636 ms | 397.833 ms / 2.896 ms |
| Clouds 3 | 11.151 s / 6.988 ms | 5.094 s / 6.806 ms |
| Bricks 001 | 22.413 s / 56.353 ms | 8.575 s / 41.572 ms |

A separate three-tile invalidation replay counted three cold renders, zero on an unchanged reload, zero on a layout edit, two after changing a bitmap shared by two tiles and one after changing the independent bitmap. All 14 focused release cases passed, including cancellation, failed renders, eviction, live changes to the disk limits and Windows timestamp updates.

The file-backed follow-up wrote an SBS with a bitmap graph, a local instance of that graph and an independent bitmap graph. Every stage ran `library.reload` against the SBS and two PNG sidecars. The displayed tiles used the native persistence path and one thumbnail worker lane. The observer counted source requests, individual egui image uploads and new persistent PNG files. A second disk cache counted pixel renders and compared restarted results with fresh cooks.

| Library change | Source requests | Texture uploads | New cache files | Pixel renders |
| --- | ---: | ---: | ---: | ---: |
| Cold | 3 | 3 | 3 | 3 |
| Unchanged reload | 0 | 0 | 0 | 0 |
| Move a node in the SBS | 0 | 0 | 0 | 0 |
| Edit the shared PNG | 2 | 2 | 2 | 2 |
| Edit the independent PNG | 1 | 1 | 1 | 1 |
| Restart the process | 3 | 3 | 0 | 0 |

The restart needed three uploads into the new egui context. All three disk reads reproduced the fresh pixels. In the full native library panel, a wheel event moved the Blend tile out of the visible grid and a second event brought it back. The observer recorded four uploads while warming the path. Another round trip, `library.reload` and switching to a new document each added zero uploads. The returned tile kept its texture identifier and atlas coordinates. Both the on-disk and full-panel checks reproduced these counts in debug and release. [Native wheel replay](../../crates/ui-egui/tests/snapshot/library.rs)

The library reload path preserves an immutable package only after checking the SBS contents and each sidecar read by the parser. The revised thumbnail lookup follows those shared packages through instance dependencies. When a reachable package changes, it compares each requested graph's preview content, including resource bytes. A Windows disk cache reader now requests the right to update the tile's timestamp when the tile is old. A read-only handle returned Windows error 5. With another reader denying data writes, a read/write handle returned error 32 and the attribute-access handle succeeded.

Static graph dependencies permit per-graph invalidation. A dynamically chosen resource or an incomplete snapshot uses a conservative package fingerprint. Changes elsewhere in that reachable package can invalidate such a preview. Cancelled, failed and invalid renders are excluded from the disk cache.

The published 512² automatic lifetime replay ran 48 edits, 48 undos, 48 redos, close and reopen. Height changed on edit and restored exactly on undo. Normal stayed byte-identical. Before close, private memory was 309,160 KiB and working set was 314,644 KiB. After close, these were 179,748 KiB and 185,512 KiB. Peak working set was 321,816 KiB. GPU-preferred routed through Vulkan. On the final edit WDDM reported 204,840 KiB dedicated and 79,148 KiB shared. After close the process retained 1,096 KiB dedicated and 7,184 KiB shared. These are per-process driver allocations, sampled at checkpoints. Windows did not supply Linux `/proc` or `wait4` counters.

The corrected release repeated all 48 edits, undos and redos through the normal callers. Both routes reproduced the edited and restored PNG files. The checkpoint reader distinguishes a WDDM process row with zero allocation from an absent row. In the automatic 512² replay Windows supplied no GPU row at any checkpoint. DX12 supplied a row with zero bytes after document close and reported fresh allocations after reopen.

| Corrected release route and checkpoint | Private KiB | Working set KiB | Dedicated GPU KiB | Shared GPU KiB |
| --- | ---: | ---: | ---: | ---: |
| Automatic 512², before close | 307,752 | 313,704 | Unavailable | Unavailable |
| Automatic 512², closed | 178,352 | 184,568 | Unavailable | Unavailable |
| Automatic 512², reopened | 200,948 | 207,124 | Unavailable | Unavailable |
| GPU-preferred DX12, before close | 697,796 | 513,420 | 179,456 | 158,256 |
| GPU-preferred DX12, closed | 524,940 | 362,712 | 0 | 0 |
| GPU-preferred DX12, reopened | 724,228 | 543,244 | 179,456 | 158,256 |

An independent release process paused at each filter checkpoint for Windows memory sampling. The recorder sampled the process's private bytes and working set and summed the dedicated and shared WDDM allocations for that process. Each cell gives two measurements in KiB. Windows supplied no GPU process row before either device opened. The first submission paused before the host collected its result. A WDDM query can outlast the device work. [Checkpoint recorder](windows_cancel.py)

| Filter checkpoint | DX12 private / working set | DX12 dedicated / shared GPU | Vulkan private / working set | Vulkan dedicated / shared GPU |
| --- | ---: | ---: | ---: | ---: |
| Before opening device | 6,444 / 12,516 | Unavailable | 6,448 / 12,512 | Unavailable |
| After first successful filter | 416,736 / 225,864 | 179,456 / 157,232 | 345,372 / 132,404 | 204,820 / 79,148 |
| First new job submitted | 417,168 / 226,176 | 179,456 / 157,232 | 345,708 / 132,656 | 204,820 / 79,148 |
| First cancellation drained | 417,168 / 226,176 | 179,456 / 157,232 | 345,720 / 132,668 | 204,820 / 79,148 |
| Eighth cancellation drained | 415,952 / 226,420 | 179,456 / 157,232 | 345,728 / 132,692 | 204,820 / 79,148 |
| Successful pixel-identical retry | 420,060 / 230,520 | 179,456 / 157,232 | 349,848 / 136,800 | 204,820 / 79,148 |
| Executor dropped, process live | 370,360 / 200,792 | 0 / 0 | 345,444 / 131,944 | 1,092 / 7,184 |

The warm WDDM allocation stayed level at all five checkpoints through retry on each backend. After dropping the executor, DX12 reported zero dedicated and shared bytes. Vulkan retained 1,092 KiB dedicated and 7,184 KiB shared at that checkpoint. The process and test image were still live. [Per-checkpoint process and GPU samples](windows-results.json)

## Startup, edits and export

Each edit-history replay opened the 869-entry catalog and sampled the process after the same edit sequence. The BMP export used a separate process. All sixteen files and 268,437,408 total bytes were identical across the three builds.

| Windows workload | Original CPU | Published draft | Windows revision |
| --- | ---: | ---: | ---: |
| Ready for first command | 7,038 ms | 1,748 ms | 1,612 ms |
| Catalog reload, median of three | 6,660 ms | 728 ms | 846 ms |
| Edit, median / p95 | 244 / 517 ms | 18.4 / 46.1 ms | 18.0 / 22.4 ms |
| Undo, median | 382 ms | 13.0 ms | 12.7 ms |
| Working set after edits | 3,040 MiB | 390 MiB | 392 MiB |
| 16-map export, process peak working set | 533,308 KiB | 291,968 KiB | 292,264 KiB |

The published and revised builds had similar export memory use. The catalog reload median increased in the revised sample. The measured speedup for validating unchanged tiles covers one portion of a complete catalog reload.

With a Windows reader holding the destination open, the editor's `file.save` command and the rooted `package_save` automation call each reported error 5 for both SBS and MCRAFT on all three builds. The reader and destination retained the original bytes and the directory contained no leftover staging file. Releasing the reader allowed a retry. A second process reopened the edited graph in both formats. [File replacement replay](windows_save.py)

The follow-up held an SBS manifest open while adding a second bitmap. All six combinations of build and caller preserved the old manifest and its referenced bitmap on Windows error 5. Each wrote one new, content-addressed sidecar before manifest replacement failed. Retrying reused that file. A new process then opened the SBS and wrote an archive containing both exact input PNGs. A failed resource-bearing save can therefore leave a valid, as-yet unreferenced asset on disk. [File sharing and bitmap hashes](windows-results.json)

The native audits compared complete inspection means, an imported bitmap's exported images and archive members, and linked output pixels after a layout move, pixel edit and undo. Both drafts' application runs matched the original CPU references. Moving a linked source reused all three dependent nodes on the published and revised builds; the original evaluated all three. A separate cache-pressure replay trimmed 8,192 entries to 1,024. The graph-structure replay saved and reopened generated large graphs, wide interfaces and placeholder nodes, then exercised nested and portable materials.

Decoded bitmap planes are keyed by source content and color space. Concurrent workers share an in-flight decode of a live resource. The per-session cache has a 128 MiB and 128-entry ceiling, drops retired resources and bypasses planes larger than its budget. The archive replay exercises the decoder through package open, edit, undo and export. A separate replay isolates the session decoder. Each of seven new sessions decoded the same 931,153-byte grayscale PNG at 2048², verified all 4,194,304 U16 samples, and requested the same resource again. Each warm lookup returned the same pixel allocation. [Decoder replay](../../crates/engine/src/session.test.rs)

| 2048² bitmap, seven sessions | Median cold decode | Median cached lookup |
| --- | ---: | ---: |
| Debug | 59.376 ms | 24.4 µs |
| Release | 51.177 ms | 5.7 µs |

## Native regression results

The native graph replay creates 800 material instances with 12 input and 12 output ports each. The connected case has 799 wires. The ordinary editor lays out and paints its panels, requests visible thumbnail textures, applies interactions, and sends its AccessKit tree and texture deltas to the offscreen harness. Each motion has 24 timed frames. The harness renders screenshot pixels separately, so gesture timings exclude screenshot readback and physical display scanout. Drag, pan and zoom use pointer and wheel events. Selection uses the registered `graph.select` command. The delete timer covers `edit.delete` and the ensuing editor frame. Each subsequent untimed undo restores the deleted node and, in the connected case, the independently selected wire. [Native graph workload](../../crates/ui-egui/tests/snapshot/graph_workload.rs)

The old editor built a second 19,200-entry port list on every frame. The port ids and labels for wire lookup and inspection already exist on the node cards. Revision `7e2027528423df24e210832afae55f055b408aa1` reads that ordered list directly, eliminating 38,400 string copies per pass of this workload. Inspectable port ids, positions, directions, labels and node thumbnails are still populated at both zooms.

The following independent application run used the merged library pin. Normal zoom exposed 14 node centers and overview exposed all 800 at scale 0.09267526. For each 24-frame gesture the observer recorded the upper median and nearest-rank p95 in milliseconds, the 13th and 23rd sorted durations. Native builds and test suites were running concurrently in this first comparison.

| Wiring and zoom | Drag | Pan | Zoom | Select | Delete |
| --- | ---: | ---: | ---: | ---: | ---: |
| Connected, normal | 335.8 / 380.7 | 215.7 / 375.3 | 281.1 / 434.9 | 258.7 / 325.7 | 416.3 / 661.5 |
| Connected, overview | 1,285.8 / 1,970.3 | 1,346.8 / 2,270.8 | 1,324.8 / 1,835.6 | 1,536.4 / 1,641.4 | 1,745.0 / 2,089.9 |
| Disconnected, normal | 446.2 / 501.7 | 473.7 / 533.3 | 380.7 / 514.7 | 307.2 / 331.7 | 440.1 / 480.6 |
| Disconnected, overview | 1,825.5 / 2,251.1 | 1,683.9 / 2,159.4 | 1,601.1 / 1,663.6 | 1,630.1 / 1,710.7 | 1,768.8 / 2,056.4 |

| Full editor drag, median / p95 ms | Published | Before reusing card ports | Revised, merged library | Revised, paired drafts |
| --- | ---: | ---: | ---: | ---: |
| Connected, normal | 217.2 / 295.6 | 261.1 / 497.0 | 335.8 / 380.7 | 166.3 / 260.4 |
| Connected, overview | 739.8 / 1,112.8 | 1,037.8 / 1,771.0 | 1,285.8 / 1,970.3 | 693.4 / 1,024.9 |
| Disconnected, normal | 204.3 / 241.3 | 370.3 / 445.4 | 446.2 / 501.7 | 156.2 / 194.9 |
| Disconnected, overview | 962.7 / 1,135.0 | 1,133.1 / 1,701.6 | 1,825.5 / 2,251.1 | 914.6 / 1,011.8 |

The independent application's first revised overview runs were slower than the published samples. The paired draft was faster in all four loaded drag samples. Compilation and test load differed between invocations, and the paired build also used the newer shared egui revision. The table describes experience during those runs. The controlled comparison below isolates the application port change. [All five editor gestures by build](windows-results.json)

With builds and other review workloads finished, the independent editor repeated each overview in four successive rounds, in the order before, after, after, before. Both variants used the merged widget, eight Rayon workers, the default GPU backend and fresh in-memory thumbnail stores. Each cell is the mean of the two 24-frame medians and the mean of their p95 values, in milliseconds.

| Overview action | Connected before | Connected after | Disconnected before | Disconnected after |
| --- | ---: | ---: | ---: | ---: |
| Drag node | 724.7 / 1,006.2 | 701.8 / 991.8 | 678.7 / 856.9 | 779.3 / 956.6 |
| Pan | 723.8 / 1,203.5 | 728.6 / 1,157.0 | 707.2 / 1,022.1 | 716.5 / 999.7 |
| Zoom | 735.7 / 1,039.7 | 726.5 / 1,202.7 | 711.1 / 942.1 | 690.8 / 1,323.7 |
| Select | 636.1 / 915.7 | 711.4 / 1,322.6 | 708.7 / 947.2 | 700.3 / 1,119.8 |
| Delete | 748.3 / 1,184.8 | 788.3 / 997.4 | 706.1 / 1,147.5 | 790.6 / 1,207.4 |

The connected drag median fell 3.2%. The disconnected median rose 14.8% and both revised disconnected drag medians exceeded both earlier medians. Connected selection and deletion also took longer at the median, and zoom p95 increased in both configurations. The eliminated port copies therefore give a predictable reduction in allocation work with mixed observed frame times. [Individual rounds](windows-results.json)

The optional paired observer timed the shared widget callbacks inside the ordinary MaterialCraft editor. The complete frame includes the other editor panels, input handling, thumbnails and delivery of the accessibility tree. The port timer covers declaration of the accessible port nodes. The shared fixture separately measured host layout, CPU tessellation and the effect of enabling the complete accessibility tree.

| Connected drag, paired editor | Normal median / p95 ms | Overview median / p95 ms |
| --- | ---: | ---: |
| Complete editor frame | 185.569 / 232.638 | 794.466 / 1,532.588 |
| Graph spatial and curve synchronization | 0.224 / 0.284 | 0.194 / 0.352 |
| Wire hit geometry | 0.858 / 1.105 | 0.717 / 1.109 |
| Wire painting | 1.291 / 1.696 | 0.963 / 1.848 |
| Node painting | 1.021 / 1.274 | 34.037 / 55.531 |
| Declaring accessible ports | 0.530 / 0.705 | 15.555 / 27.595 |

In the disconnected overview, wire hit geometry and wire painting fell to 0.013 and 0.012 ms median, whereas the complete drag frame was 762.498 ms. Node painting took 44.603 ms and declaring accessible ports took 17.942 ms. The paired runs retained all 19,200 ports and used the same material thumbnails as the independent editor. [Per-gesture phase measurements](windows-results.json)

The first broad native offscreen run used the same 40 existing cases on the published and instrumented Windows builds. Each run passed 19 and failed 21, with 20 common failures. Several expected an obsolete or ambiguous accessible name. For example, both builds exposed the Explorer button as “Save” while the test requested “Save package.” The rectangular Parent Size test picked 1 and 8 while its default width/height lock was active and correctly obtained 8 × 8. The updated check uses the lock control before selecting independent dimensions. The full lists are preserved in the replay results. [Offscreen results by build](windows-results.json)

The original CPU editor ran all 38 of its general offscreen cases and passed 11. Nineteen cases failed on the original, the published draft, and the later run with the new gesture and lighting observers. In that later run, 21 of 41 passed. Its twentieth failure was the new lighting observer requesting an `Image` role for the interactive `3D view` canvas. The rectangular Parent Size replay and the native red-to-blue material assignment replay both passed. The latter rendered and checked both assigned colors and retained the material when switching to a function document.

The corrected observer queried the `Canvas` role, displayed the requested 160 × 120 rounded cube and checked the pixels of the actual 3D frame. The summed RGB difference between the two sampled faces was 160 under the default studio lighting and 19 with the environment turned to the front. The independent Explorer tree-indent assertion still failed on the original, published and revised builds.

The final general offscreen run passed 21 of 41 cases and failed 20. Every final failure also failed on both the original CPU build and the published draft. The Explorer resource-drag case passed in an intermediate run and failed again in the final one. The native Parent Size, material reassignment and studio-lighting observers all passed individually on the final graph code. Bricks and the wide graph ran in separate processes from these 41 cases. The independent application's four changed crates passed Clippy with all targets and warnings denied. The formatter, 13-crate layer check and WebAssembly build passed.

Separately, the Normal-map interaction test rendered different pixels when flipping the Y convention and restored the original pixels on the next toggle. The window-resize test verified that the 3D view did not launch a render on every frame of an active resize. Both passed on their first release run. A third, opt-in Normal screenshot failed to find “Default” after clicking “Materials.” Revision `52dec3a315ed3af7ec88451ba39e5e8233c3a268` runs that screenshot through the same native offscreen eframe startup and simulated-input runtime as the passing interaction test.

The Windows engine integration run passed all 230 active cases. These include a source changing after library load and a previously missing sidecar appearing. Six opt-in tests were listed as ignored in that invocation. The disposable two-draft build passed all 37 selected graph interaction tests, including mixed deletion, restoration of node pictures after cache clear and wiring from an unconnected input. Those tests compiled with application source `237df2ac381fa542c4ad6c70f67349696576dbad` and shared code `5d62215609bf3b4da83e6154cb95f99f14070788`.

The independent application's library suites passed the same 575 cases in debug and release. Engine passed 74, evaluation 102, render 16 and UI 383. Each ordinary invocation listed ten opt-in cases. Physical compute, disk-preview and offscreen workloads were also run explicitly. A fixed-source debug build at `ce85ccf123a16e0b6962c6c184fba9dd64a37612` reproduced the SHA-256 of all four debug test executables that ran.

The follow-up observers were built from `a784765659ac733f0315440e0a233f139c744973`, with the same merged dependency pin. The file-backed sidecar test, native wheel replay, existing scroll/store regression, bitmap decoder and all seven selected physical compute regressions passed in both Windows profiles. Both release cancellation runs identified the physical adapter and returned matching retry pixels. Scoped Clippy with warnings denied, workspace formatting and all 13 layer checks passed. The 41-case general offscreen result above predates the separately run wheel case. [Test binary SHA-256 values and follow-up measurements](windows-results.json)

The final paired release also passed all 106 formats tests with the reproduced lockfile. The paired graph and formats checkout used MaterialCraft `ad2aae1df6750847f98bb82fab90840ac0606d4c` and craft-libs `e56f9cc7ac42e86cb098c7d1f60fa368f0bf8dee`. The latter adds documentation to the shared code at `5d62215609bf3b4da83e6154cb95f99f14070788`.

The locked release command crash sweep, the node library's `every_node_cooks`, and all 19 render view-settings cases passed. The render cases include separating the two visible cube faces under default studio lighting. The release UI integration suite passed all 74 active cases and listed four opt-in cases as ignored. The corrected Normal interaction and GPU screenshot passed in both debug and release. Both captures were 1400 × 860 pixels. The machine-readable results record their individual SHA-256 values. [Test counts and captures](windows-results.json)

## Upstream follow-up

The shared graph workload still spent hundreds of milliseconds per overview frame with all 800 cards and 19,200 ports visible. The shared draft records the cost of preserving port access, drawing and tessellation. The application stays pinned to merged dependencies. Reprofile the normal material editor after a compatible shared widget revision merges. [Shared graph measurements](https://github.com/storytold/craft-libs/pull/7139)

The 16-map BMP export peaked near 285 MiB while producing 256 MiB of output. A writer-based image-codec API can be evaluated against the same byte comparisons and Windows replacement failure. A further resident Normal integration needs an application caller, a physical dispatch trace and an exact exported Normal. [Current shared filter and application boundaries](README.md)

## Reproduction in PowerShell

Run from the revised source tree. Use separate build directories for each revision and freeze their executables before replay. The replay's named builds are `original`, `release` and `candidate`. For the first two builds, set `$original` and `$published` to checkouts of the commits above. `$evidence` is an empty output directory.

```powershell
$env:RAYON_NUM_THREADS = '8'
$env:MATERIALCRAFT_SBS_DIR = (Resolve-Path assets/sbs).Path
$env:MATERIALCRAFT_COMPUTE_TIMESTAMPS = '1'
$env:MATERIALCRAFT_NO_PREFS = '1'
$env:PYTHONUTF8 = '1'
$root = (Resolve-Path .).Path
$builds = Join-Path $root 'target/optimization/reproduction'
$env:MATERIALCRAFT_BUILD_SHA = (git -C $original rev-parse HEAD).Trim()
cargo build --manifest-path "$original/Cargo.toml" --locked --release -p materialcraft-cli --target-dir "$builds/base-build"
$env:MATERIALCRAFT_BUILD_SHA = (git -C $published rev-parse HEAD).Trim()
cargo build --manifest-path "$published/Cargo.toml" --locked --release -p materialcraft-cli --target-dir "$published/target"
New-Item -ItemType Directory -Force "$root/target/release" | Out-Null
Copy-Item "$published/target/release/materialcraft-cli.exe" "$root/target/release/materialcraft-cli.exe"
$env:MATERIALCRAFT_BUILD_SHA = (git -C $root rev-parse HEAD).Trim()
cargo build --locked --release -p materialcraft-cli --target-dir "$builds/candidate-build"
$env:MATERIALCRAFT_BUILD_SHA = $null
$env:MATERIALCRAFT_COMPUTE = 'cpu'
python docs/optimization/brick_resize.py original "$evidence/original-up" --sizes 1024 2048 --export
python docs/optimization/brick_resize.py release "$evidence/published-up" --sizes 1024 2048 --reference "$evidence/original-up"
python docs/optimization/brick_resize.py candidate "$evidence/revised-up" --sizes 1024 2048 --reference "$evidence/original-up"
python docs/optimization/brick_resize.py release "$evidence/published-4k" --sizes 2 4096 --maps-only
python docs/optimization/brick_resize.py candidate "$evidence/revised-4k" --sizes 2 4096 --maps-only --reference "$evidence/published-4k"
foreach ($build in 'original', 'release', 'candidate') {
    python docs/optimization/windows_save.py $build "$evidence/save-$build"
    python docs/optimization/windows_save.py $build "$evidence/save-sidecars-$build" --sidecars
}
```

To reproduce the resource checkpoints, use the 512² `mixed.mcraft` produced by `replay.py`. The lifetime command runs each build in a fresh process, samples private bytes and working set through `K32GetProcessMemoryInfo`, and looks up dedicated and shared GPU allocations for that process. A missing WDDM row is written as JSON `null`.

```powershell
$env:MATERIALCRAFT_COMPUTE = 'auto'
$env:WGPU_BACKEND = $null
python docs/optimization/replay.py release "$evidence/mixed" --sizes 512 --repeats 1 > "$evidence/mixed.jsonl"
foreach ($build in 'release', 'candidate') {
    foreach ($route in 'auto', 'gpu') {
        $env:MATERIALCRAFT_COMPUTE = $route
        $env:WGPU_BACKEND = if ($build -eq 'candidate' -and $route -eq 'gpu') { 'dx12' } else { $null }
        python docs/optimization/session_lifetime.py $build "$evidence/mixed/512/mixed.mcraft" "$evidence/lifetime-$build-$route" --expect-release > "$evidence/lifetime-$build-$route.json"
    }
}
```

The ignored editor replay opens the bundled material, selects Base Color, sends the normal Parent Size and edit-finish commands, and advances native offscreen editor frames. It reads the accessibility tree for the resized picture, newly computed draft and exact output, and waits independently for the full cook. A resize can reach exact detail without an intermediate draft. The timings include editor work up to each observed frame. Physical display latency is unavailable in this harness.

For a direct pixel check, set `$env:MC_BRICKS_PNG16_REFERENCE = (Resolve-Path docs/optimization/windows-bricks-png16.json).Path` when running the revised offscreen Bricks command. It encodes each completed worker image at both boundaries with the export format and color-space policy and compares all nine file hashes at each size. Leave the variable unset for a timing-only run. The ordinary CLI file exports use the same Windows references.

For the two historical editors, add the observer to disposable checkouts before building their snapshot tests. The published observer was compiled at local instrumentation commit `c41f1a15388ee60809ed901ee7e968523ce32de1` on top of the published application. The original used the same observer with its legacy preview-size preference set to zero to allow authored resolutions. The following PowerShell installs the version from the Windows branch before dispatch counters were added. These commands only change test sources in the two historical checkouts. The measured original and published snapshot executables had SHA-256 `a6196bc88549041c0d88fde91f63c5c22ae14f6a6aeec36a4556ebd40a43474c` and `12edb4341ad0d5c1ca42956b5c0da8e0a126953c768e853d502258969a49bc8e`.

```powershell
$observer = (git show 9444f4478bbe63fe77083df4fc3f7589c90c7fe2:crates/ui-egui/tests/snapshot/brick_resize.rs) -join [Environment]::NewLine
$utf8 = [Text.UTF8Encoding]::new($false)
foreach ($checkout in $original, $published) {
    $tests = Join-Path $checkout 'crates/ui-egui/tests'
    $source = $observer
    if ($checkout -eq $original) {
        $anchor = '    app.run("graph.size", json!({"width":from})).unwrap();'
        $source = $source.Replace($anchor, '    app.run("view.previewSize", json!({"size":0})).unwrap();' + [Environment]::NewLine + $anchor)
    }
    [IO.File]::WriteAllText((Join-Path $tests 'snapshot/brick_resize.rs'), $source, $utf8)
    $snapshot = Join-Path $tests 'snapshot.rs'
    if (![IO.File]::ReadAllText($snapshot).Contains('mod brick_resize;')) {
        [IO.File]::AppendAllText($snapshot, [Environment]::NewLine + '#[path = "snapshot/brick_resize.rs"]' + [Environment]::NewLine + 'mod brick_resize;' + [Environment]::NewLine, $utf8)
    }
}
$wide = (git show 2f81d0a7fb2ac4e8dc7b2110206f107badd30b2a:crates/ui-egui/tests/snapshot/graph_workload.rs) -join [Environment]::NewLine
$tests = Join-Path $published 'crates/ui-egui/tests'
[IO.File]::WriteAllText((Join-Path $tests 'snapshot/graph_workload.rs'), $wide, $utf8)
$snapshot = Join-Path $tests 'snapshot.rs'
if (![IO.File]::ReadAllText($snapshot).Contains('mod graph_workload;')) {
    [IO.File]::AppendAllText($snapshot, [Environment]::NewLine + '#[path = "snapshot/graph_workload.rs"]' + [Environment]::NewLine + 'mod graph_workload;' + [Environment]::NewLine, $utf8)
}
```

```powershell
$env:MATERIALCRAFT_COMPUTE = 'auto'
foreach ($backend in 'default', 'dx12') {
    $env:WGPU_BACKEND = if ($backend -eq 'default') { $null } else { $backend }
    foreach ($direction in 'up', 'down', '4k') {
        $env:MC_BRICKS_RESIZE = $direction
        cargo test --locked --release -p materialcraft-ui-egui --test snapshot brick_resize::editor_resize_delivery -- --exact --ignored --nocapture --test-threads=1
    }
}
$env:WGPU_BACKEND = $null
foreach ($wiring in 'wired', 'unwired') {
    $env:MC_GRAPH_WIRING = $wiring
    foreach ($zoom in 'normal', 'overview') {
        $env:MC_GRAPH_ZOOM = $zoom
        cargo test --locked --release -p materialcraft-ui-egui --test snapshot graph_workload::wide_material_editor -- --exact --ignored --nocapture --test-threads=1
    }
}
cargo test --locked --release -p materialcraft-engine --lib validate_displayed_tiles_after_an_unrelated_library_edit -- --ignored --nocapture
cargo test --locked --release -p materialcraft-ui-egui --lib preview_disk_cache -- --include-ignored --nocapture --test-threads=1
cargo test --locked --release -p materialcraft-ui-egui --test snapshot library::wheel_scrolling_reuses_displayed_library_textures -- --exact --ignored --nocapture --test-threads=1
cargo test --locked --release -p materialcraft-engine --lib session::tests::measure_cold_and_cached_bitmap_decode -- --exact --ignored --nocapture --test-threads=1
```

For the first six matched timing samples, set `$publishedEditor` and `$revisedEditor` to the frozen snapshot executables. Run from the revised repository root after the builds have finished. Each invocation starts a new editor process with in-memory thumbnails. The subsequent downsize pair ran revised first and published second.

```powershell
$env:MC_BRICKS_PNG16_REFERENCE = $null
$env:WGPU_BACKEND = $null
$env:MATERIALCRAFT_COMPUTE = 'auto'
$env:MATERIALCRAFT_CACHE_DIR = (New-Item -ItemType Directory -Force "$evidence/bricks-timing-cache").FullName
$samples = @(
    @{ editor = $publishedEditor; size = 'up' }
    @{ editor = $revisedEditor; size = 'up' }
    @{ editor = $revisedEditor; size = '4k' }
    @{ editor = $publishedEditor; size = '4k' }
    @{ editor = $publishedEditor; size = 'down' }
    @{ editor = $revisedEditor; size = 'down' }
)
foreach ($sample in $samples) {
    $env:MC_BRICKS_RESIZE = $sample.size
    & $sample.editor brick_resize::editor_resize_delivery --exact --ignored --nocapture --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Editor timing failed for $($sample.size)" }
}
```

```powershell
$env:MATERIALCRAFT_COMPUTE = 'cpu'
python docs/optimization/warp_replay.py candidate "$evidence/warp-cpu" --expect cpu
python docs/optimization/switch_replay.py candidate "$evidence/warp-cpu/warp.mcraft" "$evidence/switch-cpu" --expect cpu
$env:MATERIALCRAFT_COMPUTE = 'auto'
foreach ($backend in 'dx12', 'vulkan') {
    $env:WGPU_BACKEND = $backend
    python docs/optimization/warp_replay.py candidate "$evidence/warp-$backend" --expect gpu
    python docs/optimization/switch_replay.py candidate "$evidence/warp-cpu/warp.mcraft" "$evidence/switch-$backend" --expect gpu --reference "$evidence/switch-cpu/results.json"
}
$env:WGPU_BACKEND = 'gl'
$env:MATERIALCRAFT_COMPUTE = 'gpu'
python docs/optimization/switch_replay.py candidate "$evidence/warp-cpu/warp.mcraft" "$evidence/switch-fallback" --expect cpu --reference "$evidence/switch-cpu/results.json"
```

### Repeat the overview drag comparison

The two diagnostic executables use the same shipping widget dependency. Build and freeze them before starting any timed process. The sequence below launches a fresh offscreen editor for each wiring. The native window's persistent Library cache is exercised by the separate thumbnail tests.

```powershell
$revisions = @{
    before = 'e1956557f6d63fd20675d23dfa8b91aacdd1e5bd'
    after = 'ad2aae1df6750847f98bb82fab90840ac0606d4c'
}
foreach ($variant in 'before', 'after') {
    $checkout = Join-Path $evidence "graph-source-$variant"
    git -C $root worktree add --detach $checkout $revisions[$variant]
    $artifacts = cargo test --manifest-path "$checkout/Cargo.toml" --target-dir "$evidence/graph-build" --locked --release -p materialcraft-ui-egui --test snapshot --no-run --message-format=json
    if ($LASTEXITCODE -ne 0) { throw "Could not build $variant observer" }
    $snapshot = $artifacts | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'snapshot' -and $_.executable } | Select-Object -Last 1
    Copy-Item -LiteralPath $snapshot.executable -Destination "$evidence/graph-$variant.exe"
}
$env:MATERIALCRAFT_CACHE_DIR = (New-Item -ItemType Directory "$evidence/overview-cache").FullName
$env:WGPU_BACKEND = $null
$env:MATERIALCRAFT_COMPUTE = 'auto'
$env:MC_GRAPH_ZOOM = 'overview'
$env:MC_GRAPH_PHASES = $null
foreach ($variant in 'before', 'after', 'after', 'before') {
    foreach ($wiring in 'wired', 'unwired') {
        $env:MC_GRAPH_WIRING = $wiring
        & "$evidence/graph-$variant.exe" graph_workload::wide_material_editor --exact --ignored --nocapture --test-threads=1
    }
}
```

### Pair the two drafts locally

Start with the application checkout on draft #400. The patch redirects its shared crates to a sibling checkout of craft-libs #7139 at `5171991726682fba1015f87d30c3d0b152082208`. The native observer passes a frame timer to the graph and its nodes. The paired build uses egui `c4550042e06a4bb43b2c453464b21e247e295dff`. Its lockfile has SHA-256 `2850a31c961804d3a684f03300b65cba7a57e7fa3e59e3004ca925d9fc381430` with LF line endings. Use the historical recipe to reproduce the Windows figures above. [Local pairing patch](windows-local-pair.patch) · [Recipe for the published Windows measurements](https://github.com/storytold/materialcraft/blob/86c5345f847cc01de3e268d815d75b3ac07ba51c/docs/optimization/windows.md#pair-the-two-drafts-locally)

```powershell
$comparison = Join-Path $evidence 'paired-source'
New-Item -ItemType Directory -Force $comparison | Out-Null
$appPair = Join-Path $comparison 'MaterialCraft'
git -C $root worktree add --detach $appPair HEAD
git -C $libsRepository fetch https://github.com/storytold/craft-libs.git refs/pull/7139/head
git -C $libsRepository worktree add --detach (Join-Path $comparison 'craft-libs') 5171991726682fba1015f87d30c3d0b152082208
git -C $appPair apply --check --unidiff-zero "$root/docs/optimization/windows-local-pair.patch"
git -C $appPair apply --unidiff-zero "$root/docs/optimization/windows-local-pair.patch"
Push-Location $appPair
cargo tree --locked -p materialcraft-ui-egui -i craft-ui-widgets
cargo test --locked --release -p materialcraft-ui-egui --lib graph::interaction_tests::
foreach ($measurePhases in '0', '1') {
    $env:MC_GRAPH_PHASES = $measurePhases
    foreach ($wiring in 'wired', 'unwired') {
        $env:MC_GRAPH_WIRING = $wiring
        foreach ($zoom in 'normal', 'overview') {
            $env:MC_GRAPH_ZOOM = $zoom
            cargo test --locked --release -p materialcraft-ui-egui --test snapshot graph_workload::wide_material_editor -- --exact --ignored --nocapture --test-threads=1
        }
    }
}
$env:MC_GRAPH_PHASES = $null
Pop-Location
```

### Linux measurements after the Windows review

Two synchronized 2048² grayscale blur branches ran through the normal node dispatch on an RTX 3070 with Vulkan. After warm-up, one of the two branches took the CPU route in each of five runs at the previous application head. Waiting for the busy GPU for large filters put both branches on the GPU in all five runs. Median time to finish the pair went from 496 ms to 69 ms. Small jobs still take the CPU route when the device is busy. A blur now uploads one settings buffer per job and binds its mip levels by offset.

The shared `gray_filters` example at 1024² uploaded 4 MiB of U16 inputs, allocated 6 MiB of scratch and read back a 4 MiB U8 normal in one transfer. The preceding shared head used 8, 12 and 16 MiB respectively. Both versions corrected the same 1,680 boundary pixels. Warm reuse uploaded zero bytes in both. The timing samples varied, including slower warm runs with packing. The repeatable gain here is fewer bytes transferred and retained. Five cold statistics scans of a 4096² RGBA float image on this Linux host had a median of 147 ms before and 9.8 ms after parallel reduction, with the same four channel means.

Headless Chromium ran the MaterialCraft editor with 800 connected graph instances, each with 12 inputs and 12 outputs, on a 1280 × 800 canvas. The table measures CPU time for 16 warm editor frames in a release WebAssembly build. It includes the accessibility mirror update and excludes GPU presentation. Disabling AccessKit was a test control. Normal routing keeps accessibility enabled.

| Graph view | Elements in the accessibility mirror | Median / p95 with accessibility | Median / p95 with the test control |
| --- | ---: | ---: | ---: |
| Normal zoom (1:1) | 876 | 122 / 212 ms | 136 / 386 ms |
| Fit all 800 nodes | 21,364 | 622 / 1,793 ms | 196 / 944 ms |

At normal zoom the samples did not establish a measurable accessibility overhead. At fit-all the median increased by 426 ms with accessibility enabled, even after the mirror began reconciling only changed parents. The next shared-runtime investigation should profile the cost of rebuilding unchanged node and port semantics while preserving keyboard navigation and screen-reader access.

### Crash fixes reviewed after the Windows run

The TextureCraft review covered the merged work around #1000 through #1059, including the 0.7.1, 0.7.2 and 0.7.3 releases. Three failure modes have matching callers here.

| Failure | Change and verification |
| --- | --- |
| Failure to allocate an upload buffer | MaterialCraft Blur and Warp and the shared filter worker now return control to the CPU caller when a mapped upload fails. The shared filter tests exercise a refused upload and a succeeding retry. MaterialCraft tests compare stored channels after device loss. [TextureCraft #1040](https://github.com/storytold/texturecraft/pull/1040) |
| Concurrent headless GL work | A shared EGL context could abort the process when two workers made it current. Each shared-library GL worker now opens an independent instance. The process keeps EGL initialized and serializes adapter discovery to avoid a reproduced NVIDIA driver crash when EGL setup overlaps Vulkan enumeration. All 75 tests passed on Mesa GLES and Lavapipe, and on three consecutive runs each with NVIDIA Vulkan and the mixed Vulkan/GL configuration. [TextureCraft #1038](https://github.com/storytold/texturecraft/pull/1038) |
| Export to a Windows network path | An earlier Wine replay tested a separate UNC workaround. This application refactor keeps authorized workspace operations rooted in the granted directory handle. A UNC fix that retains that boundary is separate work. [TextureCraft #1038](https://github.com/storytold/texturecraft/pull/1038) |

MaterialCraft's 3D preview shades its mesh on the CPU. Its compute pipelines use the default Vulkan heap policy and have no persistent pipeline cache. The large bake-mesh upload, custom Linux heap threshold and shared on-disk pipeline cache fixes in TextureCraft have no corresponding code path here. [Linux Vulkan startup](https://github.com/storytold/texturecraft/pull/1035) · [Bake-mesh staging](https://github.com/storytold/texturecraft/pull/1037) · [Pipeline cache](https://github.com/storytold/texturecraft/pull/1038)

The pinned presentation renderer can still panic if a GUI vertex or index upload fails. Adopt the merged egui fix in a coordinated dependency update and verify recovery of unsaved documents during a real Windows display-driver reset. The compute-device recovery test exercises a separate device. [egui #105](https://github.com/storytold/egui/pull/105)

### Repeat the application checks

Run these commands in the ordinary application checkout. The individual Bricks and wide-graph commands above exercise the two long-running observers separately from the general snapshot suite.

```powershell
$env:MC_SNAPSHOT_DIR = Join-Path $evidence 'native-snapshots'
New-Item -ItemType Directory -Force $env:MC_SNAPSHOT_DIR | Out-Null
$scope = @('-p','materialcraft-eval','-p','materialcraft-engine','-p','materialcraft-render','-p','materialcraft-ui-egui')
cargo fmt --all -- --check
cargo run --locked -p xtask -- layers
cargo run --locked -p xtask -- wasm
cargo test --locked @scope --lib
cargo test --locked --release @scope --lib
cargo test --locked --release -p materialcraft-engine --test it
cargo test --locked --release -p materialcraft-engine --test session panic_hunt
cargo test --locked --release -p materialcraft-nodes --lib every_node_cooks
cargo test --locked --release -p materialcraft-render --test view_settings
foreach ($backend in 'dx12', 'vulkan') {
    $env:WGPU_BACKEND = $backend
    cargo test --locked --release -p materialcraft-render --lib compute::tests -- --include-ignored --nocapture --test-threads=1
}
$env:WGPU_BACKEND = $null
cargo test --locked --release -p materialcraft-ui-egui --test it
cargo test --locked --release --no-fail-fast -p materialcraft-ui-egui --test normal_maps --test resize -- --include-ignored --nocapture --test-threads=1
cargo test --locked --release -p materialcraft-ui-egui --test snapshot -- --include-ignored --skip brick_resize:: --skip graph_workload:: --test-threads=1
cargo clippy --locked @scope --all-targets -- -D warnings
```

To sample the filter's memory at cancellation, obtain the exact release test executable from Cargo. The recorder pauses that test at each ownership boundary, reads its private bytes, working set and WDDM allocations, and lets it continue. It reports the selected adapter and requires a successful submission on the requested backend and a pixel-identical retry.

```powershell
$artifacts = cargo test --locked --release -p materialcraft-render --lib --no-run --message-format=json
if ($LASTEXITCODE -ne 0) { throw 'Could not build the render test executable' }
$renderTest = $artifacts | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object {
    $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'materialcraft_render' -and $_.executable -and $_.profile.test
} | Select-Object -Last 1
foreach ($backend in 'dx12', 'vulkan') {
    python docs/optimization/windows_cancel.py $renderTest.executable $backend
    if ($LASTEXITCODE -ne 0) { throw "Filter cancellation replay failed on $backend" }
}
```
