# Upstream optimization recommendations

Screen for upstream opportunities during the project-wide audit. The deliverable is a short, prioritized summary of recommendations for shared libraries, runtimes, drivers, build tools or services that perform meaningful work.

## Identify worthwhile recommendations

Use the profiles, workload results and code inspection from the application pass. Identify the version and call site where known. Check whether the cost is inside the dependency, in the way the caller uses it, or in work on both sides. An existing API may already avoid the expensive work. Keep likely application changes with the application's findings.

| Boundary | Opportunities to look for |
| --- | --- |
| File formats, parsers, codecs and archives | Repeated scanning or validation, eager decode, redundant copies or conversion, and large scratch buffers. Look for existing row, chunk, reader or writer APIs. |
| Shared compute, rendering and UI | Repeated plan or pipeline creation, duplicate layout and resource work, and unnecessary transfers or conversions. |
| Protocol, storage and service clients | Redundant requests, repeated serialization, retry or connection churn, and opportunities for batch or streaming APIs. |
| Build, runtime and platform dependencies | Duplicate artifacts, unused features, generated code, link or load cost, and repeated runtime compilation. |

## Summarize upstream recommendations

For each recommendation, name the workload and observed cost, suggest an improvement, and explain its expected benefit and relevant contracts. For a format library, those contracts can include compatibility, metadata, precision, resource limits and partial-read errors. Mark hypotheses and unmeasured benefits as such. Include the summary in the [project-wide handoff](evidence-package.md#deliverables).

| Priority and dependency | Caller, workload and available evidence | Recommendation and expected benefit | Contracts or uncertainty |
| --- | --- | --- | --- |
| | | | |
