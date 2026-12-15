---
tags: [cs101, lecture]
created: 2026-09-30
---

# CS101 Lecture 02: Recurrences

Solving T(n) with the substitution method and the master theorem.

## Key points

- Merge sort: T(n) = 2T(n/2) + n, so Theta(n log n)
- Master theorem compares n^(log_b a) with f(n)
- A recursion tree is the quickest sanity check

```python
def merge_sort(a):
    if len(a) < 2:
        return a
    mid = len(a) // 2
    return merge(merge_sort(a[:mid]), merge_sort(a[mid:]))
```

See also the [[Big-O cheat sheet]]. Previous: [[CS101 Lecture 01]]. Next: [[CS101 Lecture 03]]. Exam material: [[Exam prep]].
