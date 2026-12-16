# I/O, storage and data movement

## Map the path and completion contract

Follow data from producer through buffers, parsers, indexes, codecs, network and storage to its consumer. Capture total and useful bytes, copy counts, batched versus small operations, round trips, queue wait, time to first usable data and full completion. State whether the operation promises acknowledgement, a durable commit, an atomic replacement, or availability to another reader. Time to the boundary the caller actually depends on.

Match input bytes, data distribution, environment, storage or service limits and relevant cache states for comparison. Record storage type and filesystem when relevant, network latency and bandwidth constraints, connection reuse, and database statistics or planner settings. Measure both cheap common paths and large, older or awkward inputs within support.

## Investigate each boundary that applies

| Boundary | What to investigate |
| --- | --- |
| Local storage or blob stores | Repeated open, metadata or stat calls, small writes, random and sequential access, read-ahead, batching, temporary files, file sync, and repeated passes over the same payload. Compare cold and warm file data. |
| Databases and indexes | Query plans and actual rows examined, cardinality and skew, repeated per-row queries, index selectivity, update and maintenance cost, connection pool contention, transaction duration, lock wait, and consistency. Check expected concurrent readers and writers. |
| Serialization and compression | Validation, format translation, parse and encode time, copies, buffering, compression level or dictionary setup, compressed and decoded size, peak memory and compatibility. Compare full decode with incremental consumption when supported. |
| Network, IPC and service calls | Connections and handshake cost, request fan-out, round trips and chatty calls, framing or compression, bandwidth, incomplete responses, timeouts, retry or reconnect amplification, connection pools and concurrency. Include degraded latency or bandwidth cases when material. |
| Streaming and batch pipelines | Bound buffers and in-flight bytes. Observe slow consumers, progress, ordering, cancellation, incomplete streams and recovery. Check that batching amortizes cost without breaching time-to-first-result or retry budgets. [Scheduling and backpressure](responsiveness-and-concurrency.md) |

## Verify output, durability and recovery

- Use a fresh output location for each write, or restore the exact required starting file for replacement. Require a successful production operation before reading the candidate output. Reopen in a fresh process, session or supported independent consumer and compare parsed structure, binary payloads, metadata, ordering and expected migration or defaults.
- Where atomic or durable writes are promised, exercise the actual replacement and synchronization steps. Check partial failures at meaningful stages such as unavailable storage, interrupted transfer or rejected write. Verify the previous valid data or the permitted new data, visible errors, cleanup and successful retry. For streams and services that retry, check duplicate effects, deduplication scope and the work spent on failed attempts.
- Compare output sizes, end-to-end elapsed time, throughput, CPU spent encoding, storage or network requests, peak live memory and bytes left pending. Recheck I/O gains at relevant bandwidth, latency and concurrency. Keep security, access and format guarantees at the public boundary. [Measurement design](measurement.md)
