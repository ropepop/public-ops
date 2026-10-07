# Resource efficiency investigations

Use this guide for a measured performance or resource-cost task, not as an
extra checklist for every change.

1. Trace the complete user journey or scheduled job. Measure cold and warm
   behavior, success rate and tail latency; compare database time with total
   endpoint time before blaming either layer.
2. Count calls per action, refresh frequency, concurrent clients/jobs, rows
   scanned, bytes read/written/sent and retained state. Check current platform
   metering before estimating money; historical pricing is not a current quote.
3. Rank repeated total work: cost per call × calls per hour × active clients.
   An inexpensive public poll can cost more overall than an occasional slow job.
4. Remove duplicated work first. Reuse an existing owner and preserve correctness,
   privacy, retention and physical-action controls.

| Symptom | First thing to inspect |
| --- | --- |
| Polling or background sweeps | Actual demand, duplicate timers, unchanged work and expiry range |
| One request fans out into many | Repeated lookups and an existing batched/indexed access path |
| Full scans then filtering | Query/index selectivity and the necessary result bound |
| Reads perform writes | Whether correctness needs the write; avoid no-op updates |
| Small changes rewrite large blobs | Hot summary versus retained history; measure before splitting |
| Large public responses | Fields and history the current screen actually needs |

Subscriptions, summaries and caches are options when measurements justify them,
not default additions. Keep application state in its owner; private runtime
history follows [operational logging](runbooks/OPERATIONAL_LOGGING.md).

Report the measured path, representative input/concurrency, frequency, ranked
cost drivers and smallest justified change. Re-run the same journey after a
change and disclose missing live or tail-latency evidence. Avoid optimizing a
single phase while the complete journey remains slower or less reliable.
