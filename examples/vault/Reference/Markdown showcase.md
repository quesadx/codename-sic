---
tags: [showcase, reference]
created: 2026-12-12
---


# Markdown showcase

## Text

**Bold**, *italic*, ~~strike~~, ==highlight==, `code`, and a [link](https://example.com).
A wikilink: [[Welcome]]. A tag: #showcase. A footnote.[^1]

[^1]: Footnotes render at the bottom.

## Lists

1. Ordered
2. Lists
   - with nested
   - bullets

- [ ] an open task
- [x] a done task

## Callouts

> [!note] A note
> Callouts are block quotes with a type.

> [!warning]
> Warnings stand out.

> [!tip] Open tasks inside quotes count too
> - [ ] a task inside a callout

## Table

| Left | Right |
|:---|---:|
| a | 1 |
| b | 22 |

## Code

```rust
fn main() {
    println!("hello, vault");
}
```

## Math

Inline $e^{i\pi}+1=0$ and a block:

$$\int_0^\infty e^{-x^2}\,dx=\frac{\sqrt\pi}{2}$$

## Embed

![[Big-O cheat sheet]]
