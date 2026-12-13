# D-0053: `image` as a direct, exact-pinned `app-ui` dependency

- Status: accepted (2026-12-13), then not needed: withdrawn the same day
- Date: 2026-12-13
- Task: M21-003

## Context

Inline images in notes need a decoded `Arc<RenderImage>` from the editor's block image
provider. `image 0.25.10` (with `png 0.18.1`) is already in the tree through
`gpui-pre` -> `gpui-base` -> `gpui-kit`, so it ships today; but `app-ui` cannot name a
transitive crate, and a loose version could drift from the one GPUI renders with.

## Decision

Add `image = "=0.25.10"` to `app-ui` with default features off and only `png` on, matching
the version already resolved, so no new crate enters `Cargo.lock`. Licence: MIT OR
Apache-2.0 (permissive, within the allowed set). Upgrade it only with `gpui-kit`.

## Consequences

No new code is compiled that is not already in the binary. A `gpui-kit` bump must keep
the two `image` versions equal, or the build carries both. M21-003 can then ship its
provider and the paste writer.

## Alternatives

Decode through GPUI's own image path if `gpui-kit` exposes one for raw bytes; not found in
0.13, hence this record.

## Outcome

Withdrawn while building M21-003: `gpui::Image::to_image_data` decodes PNG, JPEG, GIF, WebP
and BMP with the `image` crate GPUI already links, so `app-ui` needs no direct dependency
and `Cargo.toml` is unchanged.
