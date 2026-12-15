---
tags: [paper, distributed]
created: 2026-11-18
---


# Raft paper notes

*In Search of an Understandable Consensus Algorithm*, Ongaro and Ousterhout, 2014.

Raft splits consensus into leader election, log replication and safety.

- Terms are logical clocks; a node with a higher term wins.
- A log entry is committed once a majority has stored it.
- Followers reject appends whose previous entry does not match.

Tied to the thesis: [[Literature map]].
