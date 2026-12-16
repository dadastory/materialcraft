# Startup, builds and operations

## Startup and first use

- Measure process or application launch through first usable state and through full readiness. Also time the first real action and repeat it warm. Use isolated first-install state where relevant and separately test fresh launches, restored state, restart with populated caches, and upgrade or migration. [Cache-state controls](caching.md#design-comparable-cache-runs)
- Trace dependency loading, device initialization, pipeline or runtime compilation, plugin and resource discovery, index construction, network calls, input parsing and background setup. Compare doing work eagerly, on demand or in the background. Verify that deferral leaves the first action responsive and all required capabilities ready when called.
- For constrained targets, exercise limited devices, memory or bandwidth and supported offline or fallback modes. Check time to recovery after failure, degraded startup or unsupported configuration. Confirm what the user can do during any progressive initialization.

## Build, test and distribution costs

- Profile clean builds, small incremental edits, dependency changes and representative CI configurations separately. Trace dependency resolution, code generation, compilation, link, test collection and setup, packaging and artifact transfer. Record reused build artifacts, builder resources, wall time and cumulative CPU or memory where useful.
- Audit dependency and feature graphs, expensive generated code, duplicate artifacts, asset transforms, build-cache keys and invalidation. Check relevant release size, compressed download size, installed footprint, cache storage and build time. Preserve supported targets, artifact contents, visible features, provenance, reproducibility and release guarantees.
- Exercise the shipped package or delivery path when startup depends on it. Separate artifact bytes, bytes actually transferred, decompression and initialization time, and time until the app can use the asset. When an update can encounter cached artifacts, verify cold delivery, repeat delivery and a new version over previously warmed client state. Check that a smaller transfer still delivers compatible assets and that version changes invalidate the right data.
- If test execution is a bottleneck, inspect repeated setup, processes, oversized fixtures, serialization of independent checks and flaky timing. Improve setup and harnesses while preserving meaningful coverage, isolation and diagnostic clarity. [Test audit](refactoring-and-review.md#audit-coverage-and-test-cost)

## Runtime cost and operations

- Trace idle wakeups, polling, maintenance, GC, log or trace overhead, metrics cardinality, periodic rebuilds, and recurring network or disk work. Compare diagnostics enabled and disabled where their cost matters. Preserve errors, progress and enough evidence to distinguish slow routes and failures.
- If the project uses capacity or energy budgets, measure the equivalent useful work and fidelity. Record cost per completed job or request, steady and peak resource use, energy per operation or average idle power where measured, and effects on recovery and latency. State what the counter includes and account for work shifted to other processes, services, devices or clients.
- Where deployment matters, track readiness and cold-deploy health, tail latency, errors, saturation and fallback rates using the relevant existing signals. Exercise restarts, scale changes and mixed versions where supported. Leave a way to identify regressions and reverse a change under the host project's rollout process. [Execution and handoff](workflow.md#5-verify-the-integrated-result-and-hand-it-off)
