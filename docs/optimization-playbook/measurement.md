# Measure and verify performance

## Define the workload and boundaries

Describe the actual entry point, input or generator, settings, sequence, initial state and expected result. Record the timestamps that matter. An interactive workload might start at input and end at visible output, then continue to full quality and durable save. A server workload might start at scheduled arrival and end when the caller can parse its response. A batch workload might end when publish or durability succeeds. Measure intermediate spans to explain where time went.

Choose rows according to the claim and supported environments. Vary one dimension initially to explain the effect, then combine dimensions that can interact.

| Dimension | Cases to consider |
| --- | --- |
| Data and useful work | Tiny, typical, large and supported limits. Sparse and dense, homogeneous and skewed. Hold useful work fixed while unrelated data grows, then increase useful work separately. |
| Lifetime | Fresh install or process, first use, warm steady state, a long session with accumulated history or churn, invalidation, pressure or eviction, restart, upgrade and cleanup. Specify the state of each relevant cache layer. |
| Load | Idle or alone, expected concurrency, burst, sustained saturation, background activity, and recovery after the burst. |
| Route and resources | Default selection, viable alternatives and forced fallback. Supported backends, storage and network conditions, device sizes, memory limits, worker counts, runtime versions, and power profiles relevant to the claim. |
| Outcome | Success, cancelled or superseded work, handled failures and subsequent valid requests. Check correctness with the same result used for the performance claim. |

Use representative inputs with reproducible provenance and seeds where applicable. Add purpose-built workloads to reveal a specific scaling boundary or rare state. Keep synthetic and real workloads identifiable. Use the [workload definition](templates.md#workload-definition) to document setup and reset steps.

## Capture a comparable baseline

1. Pin the code and artifacts, including local changes if present. Match production build settings, dependencies, runtime, platform, hardware, input, worker counts, limits and flags unless a difference is the subject of the experiment. Record virtualization, power settings, temperature or throttling, background load and device or driver versions where they can change the result.
2. Isolate outputs, application or service state and build artifacts as needed. Define how to produce the intended cache state for **each** run. A fresh process can retain filesystem, driver, database or upstream cache state. Keep non-target cache layers equivalent, or measure and name the combined condition. Set aside production or user-owned data and caches when preparing test state. [Cache-state controls](caching.md#design-comparable-cache-runs)
3. Establish expected outputs on a pinned reference or an independent oracle. Compare parsed metadata, pixels, records or bytes as the contract specifies. Validate side effects, order, security boundaries, completion status and quantitative tolerances where applicable. Fix tolerances before comparing, including special cases and worst affected regions. Observe the actual path taken on every run that supports a route-specific claim.
4. Take exploratory profiles and stage traces, then use a comparable timing configuration for reported samples. Control profiler overhead, event buffering, dropped events, counter multiplexing and cross-process clock alignment. Record instrumentation versions, settings and when they differ from the production build. Use a stable clock for elapsed time.

## Validate the measurement

For a new or suspect benchmark, run the same build on both sides with independently reset state (an A/A comparison). Look for run-order bias and estimate timer resolution, harness overhead and run-to-run noise at the scale of the expected effect. Drive an input with a known observable effect and confirm that the timer and counters cover it. For time-sliced operations, use an independent trace or clock to check that the budget clock advances, work yields and pending work eventually completes on the target platform.

Exercise the harness with an incomplete operation or a deliberately bypassed path when that could produce an apparently fast result. Verify that it records a timeout, fallback or invalid sample as appropriate. Confirm that completion markers and checked outputs belong to the current run.

## Compare equivalent work and output fidelity

Match effective settings such as input dimensions, precision, sample counts and quality modes, and verify that each output reaches the promised completeness. Check that a candidate is doing the same useful work when comparing time or throughput, including any outputs or background steps moved out of the timed interval. Report valid scope reductions and intentional output corrections with their own evidence and effect on cost.

For approximate or adaptive paths, choose a representative error or quality metric and tolerance before tuning. Include worst affected cases such as discontinuities, low-precision inputs, threshold decisions and error accumulated across repeated updates. Compare speed at equivalent quality or show the measured quality and cost together. For stochastic output, control seeds and sample budgets where possible and report variability at the appropriate level. Use independent references where sharing an implementation could make both paths agree on the same defect.

## Compare and interpret

- Alternate or randomize baseline and candidate within comparable groups. Repeat independent runs until ordinary variation and run-order effects are understood. Choose sample size according to the workload and effect size. A long run provides many observations, but correlated frames or requests may come from the same conditions. Report counts at both levels when useful.
- Report units, sample count, median and spread for repeated latency samples. Report tails and timeouts or missed deadlines when users experience them. Choose percentiles the sample can support and keep failure and timeout counts visible. For throughput use successfully completed useful work per interval, and record offered load, concurrency and queue growth. Under overload, measure scheduled arrival or queueing time so longer waits are represented in the latency distribution.
- Pair wall time with evidence of the intended mechanism. Useful evidence may include calls avoided, items scanned, bytes transferred, total CPU time, GPU timestamps, allocation counts, live-byte peaks, cache hit or miss outcomes, queue wait and cancellation waste. State which interval and population each metric describes. Separate initialization, measurement, cleanup and post-drain sampling when they answer different questions.
- Keep raw samples or trace references and the setup command, expected output, and reset steps. Compare like-for-like runs. Quantify repeatable gains, regressions and trade-offs, and mark results inconclusive when noise or coverage limits the claim. Repeat material wins with the production entry point and integrated candidate. [Reproducible evidence](evidence-package.md#make-a-result-reproducible)

## Choose the tool for the question

| Question | First useful tools |
| --- | --- |
| Where is CPU time spent? | Sampling profiler, call stacks, stage timing, work counters. Hardware counters can distinguish bandwidth, branch and cache effects when available. |
| Where does elapsed time go? | End-to-end harness, timeline for caller and workers, off-CPU or lock traces, I/O and queue metrics. |
| Which allocations are still live? | Allocation profiler or owner counters, lifetime traces, runtime or GC telemetry, and process or device memory counters. |
| Which GPU work completed? | Device timestamps or profiler, submit and fence events, pipeline creation events, transfer and residency counters. |
| Why does a cold or warm run differ? | Stage timings, path or cache hit events, I/O bytes, compilation counts, first-result and full-result markers. |
| Did the work improve for users? | Replayed actions or requests through the public interface, observable output verification, and tail latency, memory, throughput or cost under representative load. |

Use a microbenchmark to isolate a suspected mechanism and an end-to-end run to support the user-facing claim. Choose CI assertions that match their environment. Deterministic work-count or behavior checks suit ordinary test suites. Use noise-aware timing budgets on controlled runners where the project supports them. [Evidence tables](templates.md#measurement-and-coverage-tables)
