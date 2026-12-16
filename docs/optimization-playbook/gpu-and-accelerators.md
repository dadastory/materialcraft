# GPU and other accelerators

## Implement GPU execution during a refactor

Start with an operation a caller can name and an observable result. Trace where its data is produced, transformed, cached and consumed. A GPU-backed display can present data computed entirely on the CPU. Record which stages actually execute today, which ones the brief asks to accelerate, which inputs and targets they must support, and what happens elsewhere. Keep the whole-project inventory open as implementation proceeds. [GPU coverage record](templates.md#gpu-implementation-coverage)

If the brief leaves the choice of operations open, derive a target list from the project-wide inventory. For CPU stages, profile the cost of actual execution on cache misses and how often the workload incurs it. Rank candidates by their contribution to elapsed time, the independent work available, and the expected cost of moving inputs and outputs. Two adjacent stages that share a large intermediate can be a better first implementation than either stage in isolation.

### Build the first operation through a real caller

1. **Pin the reference.** Capture the original CPU output, settings and errors before changing either implementation. Define exact or tolerance-based comparisons at the precision the consumer needs. Include dimensions, input defaults, channel and color conventions, sampling at boundaries, ordering and seeds where they affect results. Use an independent reference for an intentional correction or a new operation without a CPU counterpart.
2. **Choose the execution boundary.** Use the existing evaluator, scheduler or operation interface where it fits. Identify inputs, outputs, ownership, eligible device features and limits, and the outcome for an unsupported request. Keep validation, parameter resolution and publication with their established owners. Put device resources in the layer that can own their lifetime across the supported callers, including callers without a window where applicable.
3. **Connect one complete path.** Choose a requested operation with representative data and a result that can be checked at the public entry point. Implement device setup, data layout, kernel dispatch and delivery to that consumer. Exercise sizes that cross a dispatch boundary and inputs with distinctive outputs. In a parity replay, start with a cache miss, confirm the intended dispatch completed on the recorded adapter, then compare its result to the pinned reference. A kernel-only benchmark can help diagnose that replay.
4. **Exercise selection and recovery.** Drive the CPU and GPU paths explicitly through available controls or a test harness. Then use normal selection. Exercise unsupported operations, an unavailable or resource-limited device, and failure during in-flight work. Check the documented CPU fallback or explicit error, cancellation and the next valid operation. Publish at the caller's promised boundary. For progressive output, verify the current generation reaches final quality. Release partial device resources after failure.

Extend coverage by related operations or connected stages. Mark a requested operation delivered for a caller when its GPU dispatch, output parity and fallback or error behavior have been verified there. Keep outstanding targets visible. Use end-to-end results to decide when automatic selection should use the new path, including sizes and cold states that favor the CPU. [Execution route measurements](#choose-and-verify-execution-routes)

### Verify mixed pipelines and cache reuse

Track where each intermediate is valid, on the host, on a particular device, or in both places. Keep compatible stages resident when useful and materialize a host result when a consumer needs it. Include transfers at CPU-only boundaries, avoided or duplicate uploads, retained copies and peak memory in the comparison. Share cached values across routes only when their semantics and precision meet the consumer's contract. Invalidate device handles after device loss or recreation, and reject stale results after edits or cancellation. [Cache lifecycle](caching.md)

For a graph evaluator, use a small graph with two adjacent GPU-eligible operations, a shared intermediate feeding two outputs, and a CPU-only stage on one branch. Run it cold, repeat unchanged, edit one branch, then undo. Observe which nodes executed on each device, which outputs hit the cache, and where transfers occurred. Compare **both outputs** to the reference at each step. Exercise interactive preview and full-resolution batch export with matching settings for each reference comparison. Include a headless process or browser if the pass targets those callers. A linear batch processor can use adjacent accelerated stages followed by a host-side writer for the same check.

### Attribute the combined result

Use the same input, quality, cache state, measurement boundary and environment within each pair. Keep the original outputs as a correctness reference across all runs.

| Comparison | Question it answers |
| --- | --- |
| Original CPU vs. refactored CPU | What changed in output, time and resource use on the established CPU path, including any backend-selection overhead? |
| Refactored CPU vs. verified GPU or mixed execution on the same candidate | What does acceleration add once setup, transfers, synchronization and required readback are included? Identify the stages that used each device. |
| Original default vs. candidate default through the normal entry point | What did the combined changes deliver to users, including selection, cache hits, fallback and final output? |

If the baseline already accelerates some operations, include its existing accelerated route for those comparisons. For new coverage, identify the previously available route or mark a comparison unavailable. Record unverified operations, callers or platforms in the handoff. [Measurement and coverage tables](templates.md#measurement-and-coverage-tables)

## Trace the full operation

Track CPU preparation and encode, context or device creation, pipeline compilation or restore, allocation, host-to-device transfer, queued wait, device execution, synchronization, readback, and display or publication. Separate first-use costs from steady state. Measure CPU submission time, GPU execution time and user-visible completion as different intervals. A host timer through a fence can include queued work and waiting. Label it accordingly.

Use device timestamps or platform profilers where valid. Account for timestamp query overhead and queues that overlap. Record adapter, backend, driver, limits, production build, input, power state and whether buffers and pipelines were already resident. Confirm reported runs used the device, backend and operation claimed. Software or emulated devices can help establish correctness and support performance claims about that configuration. Measure relevant physical targets for claims about their hardware.

## Look for work and data movement to remove

- Inspect repeated context, buffer, bind group or pipeline construction. Record creation versus restore, and which factories share compatible results across consumers. Exercise selected work competing with background compilation. [Cache lifecycle and restart verification](caching.md)
- Track bytes uploaded, read back, copied, converted and retained. Identify round trips within a CPU/GPU loop and unnecessary waits that serialize independent work. Consider residency, bounded staging, partial uploads, batches or overlapping compute and transfer where measured. Verify alignment, aliasing, resource visibility, budget enforcement and cleanup after device work drains. [Memory ownership](deep-memory.md)
- Look for processing of unchanged regions, unused outputs or work that could be fused or skipped. Include expanded neighborhoods or borders when measuring partial dispatch. Compare one large job with several small jobs and measure setup, extra covered work, transitions and dispatch overhead.
- When device time remains dominant, inspect bandwidth, locality, occupancy, divergence, memory access patterns and contention with other GPU users. Try changes to kernel, layout, launch geometry or precision individually and measure their end-to-end effect. Check backend-specific code paths and numerical edges.

## Choose and verify execution routes

Compare CPU, GPU, hybrid or specialized paths using the same operation and output contract. Sweep input sizes, shapes, affected area, residency, reuse count and relevant host or device limits. Include preparation, transfer, waits, pipeline state, fallback and cleanup. Establish where a route wins with enough margin for variation. If the caller cannot observe a condition cheaply before dispatch, account for probing cost or keep the simpler route. Measure actual automatic selection around any crossover boundary on relevant environments.

Replay a sequence whose work size moves back and forth across the proposed threshold. Count route switches and repeated transfers or setup, then compare total time with keeping one eligible route. Record the range where timings are inconclusive. Base a live decision on information available when the caller makes it, including whether it knows the eventual sequence length. [Cost of repeated use](caching.md#decide-whether-reuse-pays-off)

Compare outputs to a fixed reference with exact equality or agreed tolerances. Test precision-sensitive operations, partial updates, large inputs near resource limits, and the real fallback after device absence, compile or allocation refusal, and device loss where supported. Validate final presented or consumed output, including concurrent uses, cancelled work and late results. Record unexercised backends and the claims they limit. [Measurement design](measurement.md)
