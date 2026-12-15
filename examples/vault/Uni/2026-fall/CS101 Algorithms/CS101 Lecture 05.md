---
tags: [cs101, lecture]
created: 2026-10-21
---

# CS101 Lecture 05: Hash tables

Chaining, open addressing and universal hashing.

## Key points

- Expected O(1) lookup with load factor bounded by a constant
- Open addressing clusters; double hashing helps
- Never roll your own hash for untrusted keys

```python
def probe(h1, h2, i, m):
    return (h1 + i * h2) % m
```

See also the [[Big-O cheat sheet]]. Previous: [[CS101 Lecture 04]]. Next: [[CS101 Lecture 06]]. Exam material: [[Exam prep]].
