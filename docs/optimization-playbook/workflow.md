# Plan and execute an optimization pass

Follow the host project's engineering and approval rules. Define whether the deliverable is an assessment, an implementation, or a review. Identify existing or ongoing work that overlaps and begin from a pinned starting revision. Use the [pass brief](templates.md#pass-brief) to capture the goal and constraints.

## 1. Map user journeys and system boundaries

- List what users or downstream components need to do. Include supported UI, command line, API and library routes, offline or headless modes, workers, plugins, administrative and maintenance tasks, and deployment targets where applicable. Include default and fallback modes as well as feature-gated paths and older supported data.
- Trace each material journey through its owners, dependencies and execution boundaries. Mark eager and lazy work, processes or devices crossed, retained state, queues, inputs, outputs and when the result is usable, complete or durable. Record which parts run outside the initiating call.
- Inventory first use and idle paths, maintenance tasks, resource cleanup, and failed or cancelled operations. Review relevant tooling, test and build code when it affects the stated goal. For a project-wide pass, account for every subsystem, including code you have good reason to retain.
- Search for expensive repeatable results and inventory existing explicit and implicit caches and incremental paths. Note their ownership, lifetime and ability to affect benchmarks. For each affected workload, say which layers may be cold, warm, invalidated or bypassed. [Cache audit](caching.md)
- Identify shared dependencies along each material path. Use application evidence to spot costly parsing, format conversion, setup or other work at the boundary and note opportunities worth recommending upstream. [Upstream recommendations](dependencies-and-upstream.md)
- Record constraints on output, precision, ordering, error handling, public APIs, file formats, migrations, accessibility, security boundaries, dependencies, deployment and resource budgets as applicable. Confirm the constraints at the public entry points that promise them.

## 2. Investigate the existing project retrospectively

Start with the pinned baseline tree and existing release behavior. In a project-wide pass, review every component in the inventory even when the recent diff and prior benchmarks give no lead. Read relevant callers, shipped configurations and tests. Check the path under representative use when profiles, traces or reproduction can resolve the question. Include areas that have never been profiled, legacy implementations, recent changes, and boundaries where several subsystems repeat the same work.

Review earlier measurements, design decisions, changes and outstanding findings where they explain current behavior. Recheck their assumptions against today's call paths, data sizes, defaults and environments. Reproduce suspected cost or a defect on the baseline when practical. When comparing to an older release helps locate a regression, keep that historical comparison distinct from the fixed baseline used to judge this pass. Record when a path was inspected only, was measured, or could not be exercised.

Use user reports, existing traces or a walkthrough of the shipped interface to find sequences missing from the benchmark suite. Try the same final action reached by different histories. For example, open an item and edit it, then repeat after switching away and returning while preparation is in progress. Preserve the order and starting state that reproduced a stall. Use a shorter replay to isolate its cause, then verify the change on the original sequence.

For each subsystem, check applicable workstreams and record the observed costs, code or test findings, and evidence. Give unchanged areas a disposition with a reason. Use the inventory to see gaps that existing tests, benchmark suites and issue lists omit. [Coverage and candidate records](templates.md#coverage-and-candidate-records)

## 3. Turn observations into candidates

Start with workload-level observations and profiles. Examine small common inputs, large or constrained inputs and at least the important lifetime transitions. Follow the cost upstream to the producer or scheduler. Search for work that can be eliminated, scoped to changes, delayed or reused before making individual operations faster. [Measurement design](measurement.md)

For each candidate, state the observed bottleneck, a plausible cause, a proposed experiment or change and what would refute the hypothesis. Identify the metric and unit, acceptance threshold or resource budget where one matters, expected trade-offs and invariants. An improvement can be user-facing latency, capacity, lower resource peaks, better scaling or reduced maintenance risk. Name which one you intend to improve.

Rank candidates by user impact, frequency or scale, strength of evidence, cost to implement and correctness risk. Prefer changes with a clear boundary and a straightforward way to verify or revert them. Include rare failures if their impact warrants it. Use the [coverage and candidate records](templates.md#coverage-and-candidate-records) for project work and summarize [upstream recommendations](dependencies-and-upstream.md#summarize-upstream-recommendations) in the handoff.

## 4. Establish the baseline and test a narrow change

When the brief includes new GPU execution, plan it alongside the retrospective refactor. Choose the operations and callers in scope and capture their original CPU results before editing shared evaluation, storage or scheduling. Keep the refactored CPU route runnable while implementing each GPU operation so its effects can be measured on the same revision. [GPU implementation during a refactor](gpu-and-accelerators.md#implement-gpu-execution-during-a-refactor)

1. Define and run a representative replay with the normal entry point. Capture reference output and the effective execution route before changing shared code. Keep the setup reproducible for another contributor.
2. Isolate the smallest experiment that can test the hypothesis. Measure it against the immediate predecessor or a matched control on the same revision. Include the relevant cold, warm, pressure and fallback cases. Expose counters for the mechanism and measure the user's end-to-end boundary.
3. Add or adjust behavior checks when a real invariant lacks coverage. Keep behavior-preserving moves, style changes, intentional corrections and performance changes independently reviewable under the host project's rules. [Refactoring and test audit](refactoring-and-review.md)
4. Keep, narrow, defer or drop the candidate based on evidence. Quantify meaningful losses even when the intended target improved. Record uncertainty when the effect overlaps ordinary variation and record any trade-off requiring an owner's decision. Update priorities after a material improvement moves the bottleneck.

## 5. Verify the integrated result and hand it off

- Re-run the full affected workload matrix against the original baseline. Multiple changes can compete for CPU, memory, bandwidth or queue priority and can invalidate earlier crossover measurements. For related work that adds or modifies a producer, check that it still uses the intended cache, scheduler, fallback and resource budget after integration. Exercise the normal, constrained, failure, retry and cleanup scenarios that carry risk. Confirm output fidelity and working fallbacks before accepting a speed claim.
- Run the host project's affected checks and report which actually ran. Point to each supporting measurement, test or trace. Mark unmeasured paths and unavailable environments clearly, with the claim each gap limits. Record defects already reproducible on the original baseline.
- If rollout matters, define how to recognize a regression, who can intervene, and how to return to the previous implementation and data format. Include cache compatibility and gradual drain or regeneration where applicable. Use the host project's release and authorization process.
- Complete the inventory and provide the [review guide, replay and verification records](evidence-package.md#deliverables). A reviewed area can close with no change when its disposition and evidence explain the decision.
