---
tags: [cs101, reference]
created: 2026-09-15
---


# Big-O cheat sheet

| Structure | Access | Search | Insert | Delete |
|---|---|---|---|---|
| Array | O(1) | O(n) | O(n) | O(n) |
| Linked list | O(n) | O(n) | O(1) | O(1) |
| Hash table | - | O(1) avg | O(1) avg | O(1) avg |
| Balanced BST | O(log n) | O(log n) | O(log n) | O(log n) |
| Binary heap | - | O(n) | O(log n) | O(log n) |

| Algorithm | Time | Space |
|---|---|---|
| Merge sort | O(n log n) | O(n) |
| Quicksort | O(n log n) expected | O(log n) |
| BFS / DFS | O(V + E) | O(V) |
| Dijkstra (heap) | O((V + E) log V) | O(V) |

Used in: [[Exam prep]], [[CS101 Lecture 01]].
