# Decisions

One file per decision (ADR), numbered in order, never renumbered. Copy
[0000-template.md](0000-template.md) for a new one and add a row here. A decision is
changed only by a newer one that says so; the old file keeps its text and its status
names the newer one.

| ID | Decision | Status |
|---|---|---|
| [D-0001](0001-nixpkgs-rust-toolchain.md) | Use the nixpkgs Rust 1.99.1 toolchain in the dev shell | accepted |
| [D-0002](0002-advisory-policy.md) | Advisory policy under cargo-deny 0.21 | accepted |
| [D-0003](0003-gpui-kit-route.md) | Adopt the gpui-kit 0.11.0 snapshot route | accepted |
| [D-0004](0004-mpl-transitive-exceptions.md) | Allow three MPL-2.0 GPUI transitive dependencies | accepted |
| [D-0005](0005-runtime-dependencies.md) | Runtime dependencies for logging and paths | accepted |
| [D-0006](0006-vault-dependencies.md) | Vault dependencies and atomic note writes | accepted |
| [D-0007](0007-markdown-parsing.md) | Markdown and frontmatter parsing | accepted |
| [D-0008](0008-sqlite-index.md) | SQLite index, migrations and FTS5 | accepted |
| [D-0009](0009-cli.md) | CLI surface and dependencies | accepted |
| [D-0010](0010-ui-shell-theme.md) | UI shell layout and theme baseline | accepted; native title bar clause superseded by D-0063 |
| [D-0011](0011-palette-matcher-keymap.md) | Palette matcher, licence exception and default keymap | accepted |
| [D-0012](0012-live-preview.md) | Live-preview editing path | accepted; editor replaced by D-0035 |
| [D-0013](0013-settings-keymap.md) | Minimal JSONC settings and keymap | accepted; amended by D-0048 |
| [D-0014](0014-task-model.md) | Task model and parsing | accepted; amended by D-0037, D-0047 |
| [D-0015](0015-task-view-index.md) | Task view reads a throwaway index | accepted |
| [D-0016](0016-quick-capture.md) | Quick capture target and format | accepted; amended by M10-005, D-0038, D-0048 |
| [D-0017](0017-agenda.md) | Task agenda | accepted |
| [D-0018](0018-calendar-boundary.md) | Calendar event model and iCalendar boundary | accepted |
| [D-0019](0019-vtodo-mapping.md) | VTODO model and Markdown task mapping | accepted |
| [D-0020](0020-vdir-store.md) | vdir calendar store | accepted |
| [D-0021](0021-calendar-views.md) | Calendar month and week views | accepted; amended by D-0039 |
| [D-0022](0022-event-editor.md) | Calendar event editor | accepted; amended by D-0040 |
| [D-0023](0023-reminders.md) | Reminders while the app runs | accepted |
| [D-0024](0024-ics-transfer.md) | ICS import and export | accepted |
| [D-0025](0025-caldav-sync.md) | CalDAV two-way sync | accepted |
| [D-0026](0026-caldav-discovery.md) | CalDAV collection discovery | accepted |
| [D-0027](0027-project-frontmatter.md) | Project frontmatter schema | superseded by D-0036 |
| [D-0028](0028-git2-read-only.md) | Read-only git2 boundary | accepted |
| [D-0029](0029-github-follow-ups.md) | GitHub follow-ups and automatic completion | superseded by D-0037 |
| [D-0030](0030-remote-store-webdav.md) | RemoteStore and the OpenDAL WebDAV backend | accepted |
| [D-0031](0031-vault-sync.md) | Three-way vault sync, merge limits and conflict copies | accepted |
| [D-0032](0032-keyring-secrets.md) | OS keyring storage for CalDAV, WebDAV and GitHub secrets | accepted; amended by D-0037 |
| [D-0033](0033-oauth-drive.md) | PKCE loopback OAuth, keyring tokens and the Google Drive backend | accepted |
| [D-0034](0034-remote-sync-dormant.md) | Remote sync is dormant until after v1 | accepted; narrowed by D-0058, restored in full by D-0072 |
| [D-0035](0035-live-preview-editor.md) | Live Preview editor path | accepted; amended by D-0044 |
| [D-0036](0036-project-folders.md) | Projects are folders | accepted; amended by D-0038, D-0046 |
| [D-0037](0037-no-task-metadata.md) | No task metadata, forge follow-ups or GitHub token | accepted |
| [D-0038](0038-project-page-job.md) | One project identity and a project work surface | accepted; amended by D-0041, D-0046, D-0048 |
| [D-0039](0039-task-date-surfaces.md) | One task pane and one shared date axis | accepted; amended by D-0040, D-0045, D-0047 |
| [D-0040](0040-event-links.md) | Events link to one vault path | accepted; amended by D-0042, D-0043, D-0046, D-0052 |
| [D-0041](0041-repository-link-row.md) | The repository row is a link, not a status surface | accepted; amended by D-0046 |
| [D-0042](0042-rename-rewrites-links.md) | Rename and move rewrite note links | accepted; amended by D-0052 |
| [D-0043](0043-event-categories.md) | Event categories and the Link picker | accepted |
| [D-0044](0044-zorite-vendor-patches.md) | Vendor zorite-editor for the grip, caret and reveal patches | accepted |
| [D-0045](0045-navigation-model.md) | One navigation model: the sidebar navigates, the main area shows | accepted; amended by D-0049 |
| [D-0046](0046-project-hub-registry.md) | Projects come from a registry and `.git`; the page becomes a hub | accepted |
| [D-0047](0047-item-input-shared-row.md) | Items: one input, one date picker, one row | accepted |
| [D-0048](0048-ksic-storage-capture.md) | Everything ksic remembers lives in `.ksic/`; capture routes to a note | accepted |
| [D-0049](0049-rail-actions.md) | The rail carries the sidebar toggle and the create actions again | accepted |
| [D-0050](0050-ram-diet.md) | RAM diet: Vulkan-only graphics, LTO release profile, a vendored wgpu patch | accepted |
| [D-0051](0051-events-stay-ics.md) | Events stay `.ics` | accepted |
| [D-0052](0052-event-links-follow-renames.md) | Event links follow renames and moves | accepted |
| [D-0053](0053-image-decoder-dependency.md) | `image` as a direct, exact-pinned `app-ui` dependency | withdrawn |
| [D-0054](0054-event-form-repeat-reminder.md) | Repeat and reminder in the event form | accepted |
| [D-0055](0055-events-on-the-viewers-clock.md) | Events show and edit on the viewer's clock | accepted |
| [D-0056](0056-one-malloc-arena.md) | One glibc malloc arena for the packaged app | accepted |
| [D-0057](0057-vendored-wgpu-hal.md) | Vendored wgpu-hal with smaller command-buffer batches | accepted |
| [D-0058](0058-web-build-nextcloud.md) | ksic in the browser on one `fs` seam; Nextcloud sync wakes up | accepted; Nextcloud clauses superseded by D-0072 |
| [D-0059](0059-drawing-format.md) | Drawings are SVG files with the scene embedded | accepted |
| [D-0060](0060-math-rendering.md) | Math typeset with ratex-svg, edited in a pane-scoped form | accepted |
| [D-0061](0061-png-export-image-dependency.md) | `image` as a direct `app-ui` dependency, for PNG export | accepted |
| [D-0062](0062-drawing-format-additions.md) | Drawing format additions: styles, arrow types, text and rotation | accepted |
| [D-0063](0063-in-app-window-bar.md) | In-app window bar on client-side decorations | accepted |
| [D-0064](0064-notes-calendar-garden.md) | Notes, a plain .ics calendar and the Garden; projects and tasks are cut | accepted |
| [D-0065](0065-event-references.md) | Notes reference events with `event:` links | accepted |
| [D-0066](0066-faster-gpu-start.md) | Pin the Vulkan loader to one GPU vendor, probe adapters once | accepted |
| [D-0067](0067-precompiled-shaders.md) | One shader module, precompiled to SPIR-V at build time | accepted |
| [D-0068](0068-pdf-rendering.md) | PDFs render in-process with hayro | accepted |
| [D-0069](0069-smaller-gpu-blocks.md) | Smaller GPU memory blocks, atlases and instance buffer | accepted |
| [D-0070](0070-fixed-address-executable.md) | Link the desktop binary at a fixed address | accepted |
| [D-0071](0071-cap-background-workers.md) | Cap GPUI's background workers at four | accepted |
| [D-0072](0072-nextcloud-not-planned.md) | Nextcloud is not planned; the web build stays, sync is open | accepted |
| [D-0073](0073-scan-system-fonts-on-demand.md) | Scan the system fonts on demand, not at start | accepted |
| [D-0074](0074-trim-the-heap-after-large-notes.md) | Give freed heap back to the OS after a large note | proposed |
