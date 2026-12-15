---
tags: [cs101, lecture]
created: 2026-11-04
---

# CS101 Lecture 07: Graph search

BFS, DFS and what the timestamps tell you.

## Key points

- BFS finds shortest paths in unweighted graphs
- DFS finish times give a topological order of a DAG
- Both run in O(V + E) with adjacency lists

```python
def bfs(g, s):
    seen, queue = {s}, [s]
    for u in queue:
        for v in g[u]:
            if v not in seen:
                seen.add(v)
                queue.append(v)
    return seen
```

See also the [[Big-O cheat sheet]]. Previous: [[CS101 Lecture 06]]. Next: [[CS101 Lecture 08]]. Exam material: [[Exam prep]].
