# Caching and incremental recomputation

## Inventory reuse and repeated work

Trace the expensive operations that repeat on edits, requests, view or context changes, launches, retries and builds. Count what gets rebuilt and why. Look for already-computed intermediate or final results, overlapping inputs, identical in-flight work, reusable compiled artifacts and places where independent consumers need the same answer. Measure the existing behavior before introducing another cache.

Inventory application memory and disk caches, memoized state, materialized or indexed results, shared services, client and intermediary caches, runtime or driver caches, filesystem page caches, and build caches where applicable. Include caches that your code does not control. For each relevant layer, record producers, consumers, effective key, dependencies, storage owner, lifetime, capacity, eviction, fallback, and how to observe a hit or miss. CPU hardware cache locality belongs in the [CPU guide](cpu-and-algorithms.md).

Trace actual creation sites and callers for each expensive artifact. Check whether cache restore finishes before the first possible use and whether each eligible creation path consults it. Include alternate surfaces, error recovery, new factories from concurrent work, and deliberate bypass for incompatible backends or precision-sensitive data. In a warm result path, count work done after the hit, such as per-item decoding, copies, uploads or repeated neighborhood sampling. Measure whether batching, better representation or direct use of resident data removes that work within the same output contract.

## Establish correctness and ownership

- **Identity.** Define the operation and inputs that determine the result. Consider content or revisions, settings and flags, ordering, dimensions, quality or precision, format version, execution backend and compatibility of compiled artifacts. Include tenant, authorization scope or owner instance when reuse crosses a boundary. A local ID, address, slot or reused revision can identify different data after replacement. Test with distinguishable results for both owners. Share results only where the observable contract agrees.
- **Freshness.** State when results may be reused and how invalidation is triggered. Trace direct and transitive dependencies, range boundaries, hidden state, external changes and operations such as undo and redo. Choose an appropriate scope from item, range, tile or partition through full rebuild. Use expiry when the contract permits time-bounded staleness. Specify how expiry, refresh errors and unavailable freshness signals affect callers.
- **Incremental work.** Compare the result after a narrow update with a full rebuild. Exercise unrelated edits that should keep existing results, related edits that must invalidate them, and dependencies that cross region boundaries. Test sparse and empty inputs, removal of the first or last item, and broad changes where full recomputation may be cheaper than bookkeeping.
- **Concurrency.** Validate identity and generation at publication, including same-owner edits and replacement while work is in flight. Decide when identical callers share one producer. Bound concurrent fills and waiter queues. Define behavior when a producer fails, times out or loses a waiter. A cancelled requester may share work with another requester that still needs it. Preserve ordering of edits and writes and prevent old work from overwriting newer results. Where negatives or failures can be cached, define their scope, expiry and recovery.
- **Capacity.** Budget retained and in-flight bytes or another resource that actually limits the system. Include metadata, backing storage, temporary decode or rebuild buffers, and old versions still in use. Decide what is admitted, retained, pinned, evicted or bypassed under pressure. Test skew, a working set larger than capacity and a large insert beside smaller hot entries. Shared caches may need per-client limits or fair eviction. Compare total memory and recomputation after eviction with the [memory guide](deep-memory.md).
- **Persistence.** Distinguish regenerable artifacts from authoritative data with a durability promise. Version persisted entries for compatible code, data, configuration and runtime or device changes. Consider partial writes, competing readers and writers, storage quota, corruption and upgrades or rollback. Publish coherent entries and verify recovery to a known-good previous entry or safe recomputation as appropriate. Preserve access and freshness guarantees. Test obsolete or incompatible entries with the normal recovery path.
- **Preparation.** Measure prefetch, prewarming and speculative work together with first-use latency, useful reuse, memory and foreground contention. Prioritize confirmed demand and bound speculative work. Delay or abandon work that will no longer become useful, subject to the producer's cancellation contract. [Priority and cancellation](responsiveness-and-concurrency.md)

## Design comparable cache runs

Use isolated cache locations or controlled reset hooks for the layers you vary. Record cache seed, namespace, policy, limits, driver or runtime state and expected route. Hold unrelated layers equivalent, including filesystem, driver and upstream caches where practical. Measure combinations separately when more than one layer matters. A restart can leave cache files and external caches warm.

Use observable readiness or a verified count of available entries for comparable warm or partially warm runs. Equal waits can leave different amounts of work pending on two builds. Measure warm-up as its own interval, then time the foreground operation both while it is in progress and at comparable readiness. Keep startup, first demand, settled output and total preparation costs visible.

Compare baseline and candidate in matched states. Where safe and available, compare cached and bypassed paths or use a fresh authoritative computation on the same input. A persisted-cache replay needs a producer process that finishes writing and a new consumer process. Verify that the consumer accepted the exact compatible artifact and observe reuse during the timed operation. Useful evidence includes artifact identity, restore or rejection events, lookup outcomes, build counts and unchanged output. Recording a file read alone establishes that bytes were read. Where restoration cannot be observed, report the timing as a restart comparison and identify the missing evidence.

Select applicable rows and include a valid control for each failure or invalidation check. Drive them through the public caller where possible.

| Scenario | What to verify |
| --- | --- |
| Empty cache, first request | Useful output, work to populate it, miss cost, and whether population blocks the caller. |
| Repeat and read through a second consumer | Actual hits at the intended layer, reduced producer work and output agreement. Test same-process and cross-client sharing where supported. |
| First demand during initialization or prewarm | Eligible callers consult the restored or partially ready state. Actual demand can advance ahead of speculation. Confirm output, work still done on a hit, and any deliberate bypass. |
| Partial hit or small change | Correct reuse for clean inputs and recomputation for affected inputs including dependency boundaries. Compare with a fresh full result. |
| Unrelated and relevant mutations | Preserve the reusable result for the unrelated edit. Invalidate on changes to every important dependency class. |
| Reorder, undo, redo or owner replacement | Match the current input, including when identifiers repeat. Verify the behavior of late results from prior owners. |
| Concurrent misses and cancellation | Count duplicate fills, waiters and abandoned work. Check isolation, waiter recovery and correct final publication. |
| Eviction and memory pressure | Force release under the intended budget, revisit an evicted key, and confirm bounded rebuild cost and correct output. Count bytes still held by borrowers. |
| New process restores a prior artifact | Observe the expected artifact accepted and reused. Compare with an isolated cold run and record first usable and full completion times. |
| Unreadable, truncated or incompatible entry | Observe rejection and safe recovery. Verify the first valid result and its cost. Exercise upgrade or rollback where supported. |
| Failed write or competing publishers | Check old or new complete state according to the contract and successful later reads. For durable state, use the promised completion boundary. |
| Bursty or low-reuse workload | Check peak bytes, contention, speculative waste and end-to-end latency when lookup, populate and eviction overhead can dominate. |

## Decide whether reuse pays off

Report cold creation, warm hit, miss, partial update, invalidation and restore time where applicable. Count requests, useful hits, builds, evictions, bytes written and retained, work avoided, contention and peak during fill. A high hit rate can hide expensive misses or negligible savings on cheap entries. Include the cost of key construction, hashing, bookkeeping, serialization, restoration, synchronization and reclaiming resources. Assess both latency and memory under the target workload mix and compare with simpler recomputation or a smaller cache. [Measurement and coverage tables](templates.md#measurement-and-coverage-tables)

Estimate how many uses recover the setup cost. For serial requests that reuse the same resident data, compare `first use time + (repeat count × warm use time)` for each path. Verify the estimated break-even point with short and sustained sessions, including a switch or invalidation before reuse. When prewarming overlaps other work, time the actual session and record how much prepared work was consumed before eviction or exit.
