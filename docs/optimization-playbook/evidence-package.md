# Assemble the optimization evidence

## Deliverables

Use the tables in the [templates](templates.md) to make the evidence navigable. For a project-wide implementation pass, provide the records below in the host project's chosen format. For an assessment or read-only review, identify the checks that still require an implementation or a different environment.

| Record | What a reviewer should be able to find |
| --- | --- |
| Review guide | What improved for users, what changed, the original baseline and integrated revision, and where to find the replay, results and verification. State the most consequential trade-offs and open gaps. |
| Retrospective coverage and workstreams | Disposition for each subsystem, including style, duplicate or unreachable code, test coverage, caches and shared dependencies. Link to evidence for changes and for significant areas retained as-is. |
| Replay instructions and artifacts | Exact build, setup, run, validation and reset steps. Identify raw samples, traces and generated outputs, and provide an input manifest or deterministic generation recipe. |
| Results and decisions | Matched before-and-after timings and resource counts, paired with output checks. Include meaningful regressions, inconclusive results, rejected experiments and comparisons that isolate each cause. |
| GPU coverage when the pass adds acceleration | Operations, callers and platforms reached, parity against the pinned reference, verified dispatch or fallback, and the end-to-end impact of the combined changes. [GPU coverage record](templates.md#gpu-implementation-coverage) |
| Verification and outstanding work | Commands and revisions for checks that actually ran, their results and affected routes, and unresolved coverage by platform or capability. List deferred project work and summarize [upstream recommendations](dependencies-and-upstream.md#summarize-upstream-recommendations). |

## Make a result reproducible

- Describe how to start from a clean checkout and build the measured artifacts. Give the input digest or fixture provenance, generated seed and settings, exact comparison revisions including dependency pins, environment, resource limits, and artifact paths. Keep commands and inputs usable without a contributor's private paths. Store authorized raw data or identify its available location and give a replay recipe when it cannot be shared.
- Give each material claim a workload name and a link to raw samples, trace or relevant output. State how the harness confirms the path, completes the action and validates the result. Include observable markers such as completed work count, expected content or metadata, and a fresh-reader check where appropriate. Retain failure and timeout rows. When the baseline crashed or timed out, report that outcome and the candidate result with their limits. A measured speed ratio needs comparable successful endpoints.
- Keep earlier experiment results labeled with their exact revisions. Compare the integrated revision to the original baseline for the overall result. Compare each change to its immediate predecessor for attribution. When changes are layered or interact, compare with the parent change and replay the combination. Run isolated variants where practical to establish which change produced the gain. Separate a comparison between releases from a comparison between cold and warm states of one revision.
- Give the command or calculation used to produce the headline results. Rebuild those figures from the saved run data, checking pairing, units, failures and sample counts. A ratio of medians, a median of paired ratios and the count of pairs that improved answer different questions. Label the statistic reported in each table.

## Show what actually ran

Distinguish building a target, exercising the native path, exercising software or emulated parity, and timing physical hardware. An installed or packaged run, a real-process API or CLI replay, and an offscreen or headless check each support different claims. Record the actual backend and route, expected and executed cases, skipped work or early exits, and the status of the final result. Mark an environment pending when the required assertion or path did not run. If checks on an earlier revision are used, identify them and rerun the affected checks on the integrated revision.

For user-facing changes, collect the artifact that supports the claim. Where applicable, pair UI captures with the accessibility tree of the same state, record actual keyboard or pointer interaction, and compare automated or headless results where parity is promised. Label timing boundaries precisely. An offscreen readback, frame submission and image visible on a physical display happen at different points.

For verification of a fix, give the trigger, expected result and known-bad control. For a preserved behavior, include a passing characterization or independent reference. Where an optional test can exit early, make the actual feature or resource use observable. Record whether a defect reproduces on the base. Include package, compatibility, resource and failure checks according to the host project's supported surfaces and the claim under review.

## Keep the useful checks repeatable

Prefer a small deterministic behavioral or work-count regression for routine tests. Keep larger benchmark, long-session or hardware replays runnable with explicit prerequisites and known success markers. Use existing release or controlled benchmark environments for timing budgets where available. Record thresholds and the effect size or workload that motivated them, and reassess when inputs, tools or environments change. [Test coverage audit](refactoring-and-review.md#audit-coverage-and-test-cost)
