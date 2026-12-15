---
tags: [reference, rust]
created: 2026-08-30
---


# Rust notes

```rust
fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() { a } else { b }
}
```

Ownership: one owner, many shared borrows or one mutable borrow. The borrow checker
rejects what would be a data race.
