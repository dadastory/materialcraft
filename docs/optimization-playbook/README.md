# Project-wide optimization playbook

Copy this entire folder anywhere in the target repository and start here. The playbook uses the target project's architecture, supported environments, engineering rules and existing tools. Choose a location in that project for the pass brief, workload definitions and results.

By default, a **project-wide pass** retrospectively investigates the whole existing project. Review the baseline code, shipped behavior, tests and tooling, including areas outside the current change set and paths that predate the latest feature work. Give every subsystem a disposition and trace substantial costs through shared dependencies. A pass focused on topics such as CPU and caching still investigates them across the project. Narrow the subsystem inventory when the brief explicitly limits it. Screen for repeated work and cache state during discovery. Read the cache guide in full if caching could affect correctness or the measurement.

1. [Plan and execute the pass](workflow.md). Map the project, preserve its contracts, and choose the first investigations.
2. [Design and reproduce measurements](measurement.md). Pin the baseline, select workloads and compare revisions at the same observable boundaries.
3. Open the relevant workstream guides below. Record why an area is out of scope or inapplicable when that decision affects coverage.
4. [Refactor and review](refactoring-and-review.md). Preserve behavior across real entry points, audit duplication and tests, and verify the integrated change.
5. [Assemble the evidence](evidence-package.md) so another contributor can reproduce the results. Use the [templates](templates.md) for the brief, inventory, workloads, results and handoff.

## Workstream guides

| Area | Look for |
| --- | --- |
| [Caching and incremental recomputation](caching.md) | Repeated expensive work, stale results, unnecessary invalidation, cold start, cache pressure, and missed reuse within or across processes. |
| [CPU, algorithms and data layout](cpu-and-algorithms.md) | Work that grows with unrelated data, redundant scans, costly inner loops, locality, vectorization and parallel scaling. |
| [GPU and other accelerators](gpu-and-accelerators.md) | Implement new GPU operations alongside a refactor, extend partial coverage, or tune existing paths. Check output parity, residency, transfer, routing and fallback. |
| [Deep memory and resource ownership](deep-memory.md) | Allocation traffic, live and retained bytes, overlapping lifetimes, fragmentation, residency, pressure and leaks. |
| [I/O, storage and data movement](io-and-data.md) | Files and databases, serialization and compression, networking, streaming, durability, and retry costs. |
| [Responsiveness, concurrency and scheduling](responsiveness-and-concurrency.md) | Critical paths, input stalls and tail latency, queue growth, contention, cancellation, backpressure and recovery. |
| [Startup, builds and operations](startup-build-and-operations.md) | First use, dependency and build costs, package size, idle work, observability, resource cost and energy. |
| [Upstream optimization recommendations](dependencies-and-upstream.md) | Summarize worthwhile improvements in shared formats, codecs, runtimes and services using evidence from the project audit. |

## Prompt for the contributor

> Use this folder to run the requested optimization pass. Unless the brief narrows the scope, retrospectively investigate every subsystem in the existing project, including code and tests outside the current diff. Derive the plan from supported workflows and constraints. Inventory entry points, caches and shared dependencies. Prioritize measurable opportunities and pin correctness and performance baselines. For each change you carry out, verify the real path and output, measure the full operation, and record trade-offs, uncertainty and remaining coverage. Deliver findings and a plan for an assessment, or implement, verify and provide the linked review guide, replay instructions and results when the brief asks for implementation.

### For a refactor that also adds GPU execution

> Run a retrospective, project-wide refactor and implement the GPU work in the same pass. Inventory which operations actually run on each backend and choose the first GPU operation from the brief and workload profiles. Capture the original CPU results before changing shared code. Deliver the new path through a normal caller, verify output and fallback, then expand coverage toward the requested operations. Report what the refactor improved on CPU, what GPU execution added, and what users experienced with normal routing. Include upstream recommendations in the handoff.

Use the implementation guide whether the project starts with CPU-only execution, GPU presentation, or an existing compute backend. [GPU implementation during a refactor](gpu-and-accelerators.md#implement-gpu-execution-during-a-refactor)

## Prompt for the reviewer

> Review the documented pass against its pinned baseline, preservation contracts and scope. Trace shipping entry points, check cache and resource lifetimes, and replay material claims where possible. Report regressions and unsupported conclusions with a location, workload and evidence. Identify unresolved environments and distinguish defects reproduced on the baseline from those introduced by the candidate.
