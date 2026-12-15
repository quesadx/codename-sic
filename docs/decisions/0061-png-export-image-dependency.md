# D-0061: `image` as a direct, exact-pinned `app-ui` dependency, for PNG export

- Status: accepted (the user delegated the choice and asked for a complete feature)
- Date: 2026-12-15
- Task: M35-008

## Context

A drawing exports to PNG so it can go where SVG is not accepted. GPUI's SVG renderer already
rasterises a drawing (it draws the math in notes and the SVG icons), but nothing in ksic
encodes PNG. `image 0.25.10` with `png 0.18.1` is already in the tree through `gpui-pre`, so it
ships today; `app-ui` cannot name a transitive crate. D-0053 faced the same question for
decoding and was withdrawn because GPUI exposed a decoder. GPUI exposes no encoder.

## Decision

Add `image = { version = "=0.25.10", default-features = false, features = ["png"] }` to `app-ui`,
matching the version already resolved, so no new crate enters `Cargo.lock`. Licence: MIT OR
Apache-2.0. Upgrade it only with `gpui-kit`, keeping the two `image` versions equal.

## Consequences

No new code is compiled that is not already in the binary. A `gpui-kit` bump must keep the
versions equal or the build carries two copies. Considered and rejected: a hand-written PNG
encoder (stored deflate blocks make a screen-sized export several megabytes).
