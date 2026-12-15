---
tags: [reading, programming]
created: 2026-09-18
---


# SICP notes

*Structure and Interpretation of Computer Programs.*

Chapter 1: procedures and processes. Recursion versus iteration is about the shape of
the process, not the syntax.

```scheme
(define (fact n)
  (if (= n 0) 1 (* n (fact (- n 1)))))
```

Chapter 2: data abstraction. Barriers between use and representation are the idea
behind every module system. Connects to [[CS101 Lecture 03]].
