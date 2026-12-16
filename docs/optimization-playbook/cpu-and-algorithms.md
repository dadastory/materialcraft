# CPU, algorithms and data layout

## Locate and explain the work

- Map the call path from the user operation to the hot stage. Sample on-CPU time and measure stage wall time. Use off-CPU, I/O and lock observations to explain time blocked on other resources. Separate process startup, parse or validation, setup, apply and cleanup where their costs differ.
- Sweep sizes and shapes. Hold the actual edit, query or payload constant as unrelated state grows. Increase useful work independently and vary distribution, sparsity, ordering and locality. Count visits, comparisons, queries, rebuilds or bytes per operation to explain growth that timings alone cannot resolve.
- Look for whole-state scans, repeated validation, repeated traversal or conversion, work with no consumer, unused outputs and per-item overhead. Check dirty, incremental or indexed alternatives against initial construction, updates and [cache state](caching.md). Measure the inputs where a simple scan or fresh compute still wins.

## Choose a change that matches the bottleneck

| Suspected cost | Experiments |
| --- | --- |
| Growth with data or repeated operations | Try a more appropriate algorithm, index, sparse representation, incremental update, or batch. Measure build, lookup, update, and maintenance as well as the fast operation. |
| Pointer chasing or bandwidth | Try contiguous layout, smaller working sets, scanning the required fields, more direct access, fewer copies or loops that share traversal. Include duplicate storage and conversion cost. Compare hardware counters only under compatible configurations. |
| Inner-loop overhead | Measure repeated branches, allocation, parsing, bounds work, logging, virtual calls, and expensive arithmetic. Let a production compiler optimize ordinary loops first. Benchmark explicit specialization or vectorization against the portable path where warranted. |
| Parallel work | Compare serial and a sweep of worker counts. Measure total CPU time, task setup and joins, granularity, work imbalance, cache or bandwidth contention, and nested schedulers. Check scaling under competing workloads. |
| Uneven partitions | Measure skew and worst-case input distribution. Compare split sizes, batch limits and work balancing. Include the cost of ordering or merging outputs. |

## Verify the fast path and its costs

Compare representative shapes in production-equivalent builds at fixed thread counts, then vary worker count or instruction support when changing dispatch. Capture percentiles where interactions are sensitive to jitter. For SIMD, check actual vector use and scalar fallback, alignment, short inputs and remainder lengths. Verify arithmetic overflow, rounding, special values and operation order where the contract makes them observable. Parallel reductions may change results or ordering, so compare them to the fixed reference under the agreed tolerance or determinism requirement.

Measure the full operation, including layout conversion, index upkeep, dispatch, merging and cleanup. Report the range where a different implementation helps and where its setup dominates. If compute could move to another device, compare the full route, including data movement and initialization. [Accelerator routing](gpu-and-accelerators.md#choose-and-verify-execution-routes)
