---
tags: [paper, distributed]
created: 2026-02-14
---


# MapReduce paper notes

Dean and Ghemawat, 2004. A programming model: map emits key/value pairs, reduce merges
values per key. The framework handles partitioning, scheduling and failures.

Takeaway: restrict the model so the runtime can do the hard parts.
