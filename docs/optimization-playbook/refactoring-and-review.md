# Refactor and review the existing project

## Audit reachability, duplication and style

Review production code, tests, generated or embedded code, scripting, entry points, build helpers and configuration that affect shipped behavior or developer workflows. Start with duplicate work that a profile or trace detects. Also look for superseded implementations, inert config, redundant validation, inconsistent errors or ordering, obsolete workarounds and avoidable complexity. The project's current style and layering rules apply to the refactor.

Before removing code, check public exports, registrations, feature switches, dynamic loading, serialized identifiers, cross-platform builds, generated inputs, test entry points and downstream use. For similar code, compare observable contracts, failure semantics, performance, ownership and acceptable precision before consolidating. Use the lowest appropriate existing owner when contracts agree. Record what replaced removed code and what evidence shows it covers the affected callers. Keep behavior-preserving moves and cleanup independently verifiable from changes to output, limits or algorithms.

## Preserve behavior through real callers

Choose checks that reproduce the failure or guard the invariant at an entry point that can exercise it. Verify the result and path when multiple implementations are eligible. For behavior-preserving changes, characterize outputs and ordering before the change. For deliberate corrections, use an independent reference and show that the regression check fails for the intended reason on the previous behavior. Distinguish existing defects from regressions due to the refactor.

| Transition | Evidence to collect when applicable |
| --- | --- |
| Ordinary action, small edit or partial recompute | Correct values, side effects and ordering. Agreement with full recomputation, including boundary conditions. |
| Rejected or interrupted replacement | Prior working state remains available when promised. Report the error, clean up partial work and show a later valid request succeeds. |
| Deferred work after an edit, deletion, restart or swap | A legitimate result publishes, stale work is rejected or rerun according to policy, and the next operation works. Use distinguishable data with a reused local key when relevant. |
| Persistence and compatibility | Current and older supported data reopen through the real reader. Writes preserve the promised state and metadata. Check migration and rollback expectations. |
| Limits, cancellation or fallback | The expected fallback or error actually runs, resources drain, and the caller continues or reports the expected outcome. |
| Observable behavior across surfaces | Supported UI, API, CLI, library or worker paths still satisfy their contracts. Where relevant, verify keyboard and assistive use, progress, task cancellation and final output. |

## Audit coverage and test cost

- Map existing tests to behavior, the plausible break they catch and the platforms or modes that actually execute them. Include skipped or resource-dependent cases when assessing coverage and the distinct tests behind each shared helper.
- Add missing coverage for a concrete regression risk when the host project's rules call for it. Prefer control over time and completion order for correctness checks. Use explicit work counts for complexity invariants where stable, and measure speed in an appropriate benchmark environment.
- Improve duplicated harness work or expensive fixtures when it serves the brief. Before removing or consolidating a test, record its unique assertions and which surviving checks reach the same behavior. Keep failure, data-integrity and platform coverage. Follow the project's policy for removals and quarantine.

## Review the integrated result

Trace each material claim from normal caller through implementation, exercised configuration, correctness result and measurement. Inspect beyond the changed lines where an ownership, dependency or scheduling decision relies on existing code. Re-run the affected workload matrix and gates on the integrated revision. For each finding, record its trigger, practical impact, reproducibility, reference output or expected limit, and change or follow-up. Keep measured results, inspection findings and unverified hypotheses distinguishable. [Handoff template](templates.md#handoff)
