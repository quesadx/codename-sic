---
tags: [cs101, assignment]
created: 2026-11-20
---


# Assignment 3

Graph algorithms: BFS, DFS and Dijkstra on a road network, due 2026-12-16.

> [!warning] Deadline
> Late hand-ins lose 10% per day. Plan to finish by 2026-12-15.

## Tasks

- [x] Part 1: BFS and DFS from scratch
- [ ] Part 2: Dijkstra with a binary heap 📅 2026-12-15 ⏫ #cs101
- [ ] Part 3: write up the complexity analysis 📅 2026-12-16 #cs101
- [ ] Add tests for the disconnected-graph case due:2026-12-16
- [ ] Proofread the PDF [due:: 2026-12-16]

## Notes

The road network has 2.1 million nodes, so the adjacency-list layout matters. Using a
dictionary of lists is fine; a flat array of offsets is faster. Background:
[[CS101 Lecture 07]] and [[CS101 Lecture 08]].

```python
import heapq

def dijkstra(g, s):
    dist = {s: 0}
    heap = [(0, s)]
    while heap:
        d, u = heapq.heappop(heap)
        if d > dist.get(u, float("inf")):
            continue
        for v, w in g[u]:
            nd = d + w
            if nd < dist.get(v, float("inf")):
                dist[v] = nd
                heapq.heappush(heap, (nd, v))
    return dist
```
