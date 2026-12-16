# Deep memory and resource ownership

Follow each large allocation or scarce resource through creation, use, sharing and release. Memory analysis should explain the live owners at a peak, how often they allocate, what stays resident after cleanup, and what happens under sustained pressure.

## Measure distinct quantities

| Quantity | What it answers |
| --- | --- |
| Allocations and cumulative bytes allocated or copied | How much churn, allocator work or data movement the operation causes. A low peak can coexist with high churn. |
| Unique live bytes and counts by owner | Which inputs, temporaries, outputs, pools and caches overlap at a particular point. Count shared backing allocations once. |
| Process resident or committed memory | What the operating system or runtime attributes to the process, including effects from allocators, mappings, shared pages or child processes as measured. Record the exact counter and scope. |
| Device allocation, residency and transfers | What device resources are live, reserved or resident, and whether eviction or host-to-device copies shift cost. Unified memory can make host and device counters overlap. Check the platform's accounting before combining them. |
| Peak, steady-state and post-drain floor | What the workload needs transiently, what stays live while it runs, and what remains after completion or cancellation. Distinguish useful retained state, allocator or pool retention, and ownership that grows unexpectedly. |

Measure at boundaries where ownership can overlap, including load, decode, replacement, retry, publish, snapshot or history growth, cache fill, and stage transitions. Separate fixture creation and teardown from the peak that supports the claim. Report sampling cadence and missed-peak limits, and use a high-water counter or allocation events when a short overlap can escape sampling. Capture runtime GC pauses, collection pressure, page faults or swap where relevant. Count resource handles, descriptors, threads or mapped buffers if they constrain the operation.

## Trace lifetimes and test the peak

1. Draw a timeline or table of large owners and backing allocations. Mark where inputs are validated, copied, moved, borrowed, pinned, queued or published. Include capacity and padding, outstanding callbacks, caches, hidden views, history and children where applicable. Find the last real use and release point.
2. Begin with a working resource, then replace it successfully, reject a replacement, cancel during preparation and retry while the old result is still available. Check whether temporary or discarded owners survive into the next allocation. Keep the working result valid where the contract promises rollback. Include replacement with reused identifiers and late results where they can retain the old owner.
3. Repeat open, work and close, or an equivalent allocation cycle. Establish the warmed post-drain floor, let queues and device work drain, and sample after each cycle. Compare live owners and count releases alongside allocator and OS measurements. When supported, use weak references, destruction events or allocation traces to verify release. Test cancellation and failure paths separately. A rising series of unique retained resources warrants investigation even if a process metric is flat.
4. Exercise supported constrained configurations or inject resource refusal with the test harness. Observe bounded work, cleanup, fallback and recovery through the next successful operation. Include cache budgets, concurrency and simultaneous old/new state in the total. [Cache capacity](caching.md#establish-correctness-and-ownership)

Also repeat the same small operation in an aged, still-open session where relevant. Build representative history, resource churn or long-lived indexes first. Measure latency, live data and reserved capacity before and after expiry, compaction or history pruning. This catches growth in ordinary use that a teardown soak can miss.

## Evaluate reductions and trade-offs

Try shortening lifetimes, reducing copies and representation overhead, reusing allocations, streaming or processing in bounded chunks, sharing immutable data or narrowing snapshots. Pooling and reuse can reduce churn and raise the retained floor. Chunking can lower peak bytes and increase I/O or synchronization. Compact storage can add decode cost or change precision. Compare time, unique live bytes, retained memory and output fidelity on both ordinary and high-pressure cases. Confirm release, thread safety and failure behavior where ownership changes. [Measurement design](measurement.md)
