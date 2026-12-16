# Templates for an optimization pass

Copy the relevant sections into the target project's pass record and fill them with project-specific evidence. Keep raw measurements or trace references alongside commands another contributor can replay.

## Pass brief

- **Request and deliverable** — project-wide assessment, implementation or review. Record any explicit topic or subsystem limits.
- **Baseline** — revision or artifact identifier, reference behavior, known defects and prior results worth rechecking.
- **User workflows and surfaces** — main journeys, normal and fallback entry points, supported environments and observable completion boundaries.
- **Constraints** — compatibility, correctness, quality, budgets, resource limits, dependencies and architecture, authorization, and release or rollout requirements.
- **Priorities and decisions** — the workload that motivates each target, the metric, existing budget or evidence that will guide selection, and acceptable trade-offs.

## Coverage and candidate records

Build the inventory from the existing tree and shipped routes, then update it as the investigation progresses. Give each subsystem a row. Add rows for important routes, transitions or platform differences that a single disposition would obscure.

| Subsystem and public routes | Workstreams and cache layers screened | Baseline investigation and evidence | Constraints or coverage gaps | Disposition and reason |
| --- | --- | --- | --- | --- |
| | | | | |

Example dispositions are changed and verified, inspected and retained, measured and retained, deferred with follow-up, blocked by missing evidence, out of scope and inapplicable. Record the limitation behind a gap and use explicit scope from the brief for out-of-scope work.

Use the [upstream recommendations table](dependencies-and-upstream.md#summarize-upstream-recommendations) for the handoff summary of shared dependency opportunities.

| Candidate and observed symptom | Hypothesis and proposed experiment | User impact and evidence strength | Cost, risks and trade-offs | Decision, owner and evidence |
| --- | --- | --- | --- | --- |
| | | | | |

## GPU implementation coverage

When the pass adds GPU execution, use a row for each operation or family with the same eligibility and behavior. Split rows when a caller, input format, quality setting or platform changes the route. Record the starting capability before refactoring, then fill in what the integrated revision actually exercised.

| Operation and supported inputs | Caller and target | Baseline route and requested coverage | Observed route, fallback or reason deferred | Output parity and performance evidence |
| --- | --- | --- | --- | --- |
| | | | | |

In the results table, compare the original and refactored CPU paths, candidate CPU and verified GPU or mixed execution, and both revisions under normal routing. Record the device, which stages dispatched or hit the cache, and how the result reached the consumer. [Combined comparison method](gpu-and-accelerators.md#attribute-the-combined-result)

## Workload definition

- **ID and claim** — what question the workload answers and how the result will guide a decision.
- **Inputs and starting state** — fixture source or generator, version, size and seed, settings, preconditions, previous state and all relevant cache layers. Identify how to get the intended state for each run.
- **Execution** — pinned base and candidate, build flags and dependency versions, hardware, platform and backend, limits, concurrency and instrumentation. Record how to observe the actual route.
- **Replay** — exact setup, commands or user actions, operation order and concurrency, number of runs or sampling method, cleanup and reset. Include output paths and how stale outputs are excluded.
- **Timing and counters** — start and end events, intermediate boundaries, units, cache and work counters, required resource samples and collection method.
- **Correctness** — output or invariant, reference, tolerances, required side effects and completion evidence. State how to observe failure, cancellation and eventual recovery where applicable.

For an interactive editor, a replay could open a representative document in a fresh session, make the same small edit as document size grows, save while preview work is active, and reopen the result. Time first feedback, full output and verified save. Count affected regions, reused results and peak live buffers. For a service, replay a mixed request trace through the normal API at fixed offered load, then repeat with empty, steady-state and pressured caches. Record accepted and successful requests, latency including queueing, backend work, resident bytes and response agreement.

## Measurement and coverage tables

Give statistics units and specify what a change means. For example, a reduction in median latency and an increase in successful throughput can both be improvements. Link each result to its workload, environment, raw samples and verified output. Include failed or timed-out runs even when they cannot contribute a completion time.

| Workload, route and state | Metric and boundary | Base revision, value and spread | Candidate revision, value and spread | Sample counts and failures | Delta and decision | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| | | | | | | |

| Contract or risk | Entry point, environment and configuration | Check and how the path was confirmed | Result and evidence | Remaining limits |
| --- | --- | --- | --- | --- |
| | | | | |

For verification results, include the command, tested revision, cases executed and any skipped or unavailable resource. If the check produces an artifact, link the artifact and its success condition. [What each check establishes](evidence-package.md#show-what-actually-ran)

For caching, include the relevant layer and identity, whether each lookup built, hit, restored, bypassed or fell back, and the work and bytes involved. For deep memory, include who owned the peak, what drained and the retained floor. For concurrent work, report offered load, useful work and queueing. For acceleration, record both actual route and timing boundary.

## Handoff

- State the scope and point to the completed subsystem inventory, baseline and candidate revisions.
- Report the most important wins, regressions, inconclusive effects and trade-offs against the original baseline. Cite operation, configuration and output evidence for each material claim. Include isolated comparisons that explain the mechanism.
- List checks that ran and those still unverified, with the claim or decision each gap affects. Include existing defects confirmed on the baseline.
- Record rejected experiments and the next validation step for deferred project work. Include the short summary of upstream recommendations from the audit. When changes will be deployed, include rollout signals and the rollback or recovery plan.
