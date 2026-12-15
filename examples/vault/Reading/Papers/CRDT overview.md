---
tags: [paper, distributed]
created: 2026-11-22
---


# CRDT overview

Conflict-free replicated data types merge without coordination.

- State-based (CvRDT): merge is a join on a semilattice.
- Operation-based (CmRDT): operations commute.
- Sequence CRDTs (RGA, Logoot) give collaborative text editing.

Cost: metadata that grows with history. See [[Topic shortlist]] and [[Thesis topic notes]].
