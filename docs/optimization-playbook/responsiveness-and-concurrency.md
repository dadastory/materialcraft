# Responsiveness, concurrency and scheduling

## Measure the complete timeline

Trace input or arrival, queueing, execution, first usable output, full result, commit and completion of downstream work. For interactive software record input-to-visible time, frame intervals, worst stalls and time until the final result. For services record queue delay, tail latency, deadlines, successful throughput and error or retry counts at comparable offered load. For background and batch work track age, progress, recovery time and completion. A faster acknowledgement can coexist with slower final work.

Inspect timer and wakeup behavior, blocking waits, critical sections, queue ownership, priority changes and transfers between executors, processes or devices. Separate running time from waiting. Count work performed after it becomes irrelevant. Use a realistic event or arrival replay and confirm that deferred work finishes under continued demand. [Measurement design](measurement.md)

## Change how work is scheduled

- **Remove or scope work.** Suppress redundant refreshes and share eligible in-flight operations. Coalesce requests only when ordering and delivery semantics permit it. Consider partial progress, dirty regions, batching or shorter work slices. Check the cost of many small operations versus one large one.
- **Follow demand across surfaces.** Test hidden or disabled views, offscreen items, inactive objects, background clients and headless consumers where they exist. Distinguish speculative previews and derived data from results an explicit command, save or downstream step needs. Count executions while there is no consumer, then exercise reactivation and a direct request while the view is hidden. Verify that needed work still runs and uses current state.
- **Manage contention.** Use appropriate worker counts and bounded queues. Measure lock hold time, allocator contention, scheduler overhead, context switching and resource competition. Test one worker, ordinary concurrency and saturation, including nested pools or background I/O and compilation. Check fairness and resource use across callers.
- **Protect foreground work.** Define priorities, when priority can change, and how idle or speculative work yields. Budget background time and resource use, including work already running that cannot be preempted. Test a late high-priority request and sustained foreground demand that could starve final completion or maintenance.
- **Handle overload.** Define admission and limits for work in flight, how backpressure reaches producers, and which work can be dropped or coalesced. Keep retries bounded and measure their effect on offered load. Test bursts, a slow consumer, full queues and the return to a steady state.
- **Publish correctly.** Carry the identity and revision that authorize applying each asynchronous result. Exercise two owners with matching local keys, same-owner edits, close or replacement, cancellation after start, and out-of-order completion. Preserve transactional and observable ordering guarantees when edits, previews, commits, saves or retries overlap.

## Verify progress and recovery

Drive selected completion orders with barriers, a controlled executor, a test clock or deterministic callbacks where available. Prove both valid progress and rejection of obsolete work. Compare the actual state, output and resource ownership after each transition. When results publish progressively, verify every affected output reaches final quality, including the less visible or lower-priority portions. Check early feedback and eventual publication separately, including visible progress or accessible status where applicable. Measure idle and busy replays and include post-burst recovery and queue drain time. [Transition checks](refactoring-and-review.md#preserve-behavior-through-real-callers)
