# Stack — Revision 2

**Status:** Revision 2 (2026-11-25). Supersedes Revision 1 (same date). Written for review and revision by other agents.

**Nothing here is a fixed decision.** Every choice below can be changed if a better option appears, a spike fails, or a constraint was missed. The stack was chosen to minimize the chance that a change is needed later (see section 1), not to forbid one.

**Product:** Desktop app on GPUI (Zed's UI framework). Markdown vault notes (Obsidian competitor), full calendar, task management, project management with linked git repositories and follow-ups. Aimed at developers. Cloud integrations (Google Drive, Nextcloud), iCal, and export.

**Verification note:** Facts were checked on 2026-11-25 against crates.io / docs.rs / lib.rs pages, upstream repos, issues, advisory databases, and Zed's official docs found by web search. Nothing was built or spiked; "verified" means the crate exists, the version and licence were read, and the stated capability appears in its own docs. Rows marked **(unverified)** were not checked and come from prior knowledge. Rows marked **(proposed)** are changes made in this revision on documentary evidence only and need a spike.

**Verdict:** Still OK to build on. The GPUI snapshot route is unofficial but actively maintained, and domain-crate isolation (rule 2) limits the blast radius of upstream churn. **Fix before coding:** establish the `chrono` and unmaintained-advisory policy in `cargo-deny`, bump the `gpui-kit`, `calcard`, and `libdav` pins, and standardize on `ring` as the single TLS crypto provider.

---

## Changelog (Revision 1 to Revision 2)

### Changed, with reason

1. **GPUI distribution (sections 1, 3, risk 1).** Official `gpui` on crates.io is still `0.2.2` from 2025-10-22. An issue asking for a new release was opened on 2026-10-29. `gpui_macros`, `gpui_shared_string`, and `gpui_util` are `publish = false`, so `gpui` alone cannot be published, and a Zed maintainer said on 2026-10-30 that automated weekly releases were being set up. No evidence was found that this has shipped. Fallback (c) stays "not shipped".
2. **`gpui-kit` bumped `0.10.0` → `0.11.0` (section 3, risk 26).** `0.10.0` is stale; `0.11.0` shipped 2026-11-23. It moves to `gpui-pre` `0.3.14` (unconfirmed on crates.io, read via release notes), makes Linux `x11` an optional feature, replaces `chrono` with `jiff` in date and time components, and changes upstream GPUI APIs. Bump the exact pin deliberately (`=0.11.0`). Apps built with `default-features = false` must now explicitly request `x11`.
3. **Time stack & `chrono` unmaintained advisory (section 6, rule 7, new risk 19). (proposed)** `RUSTSEC-2026-0543` marks all `chrono` versions unmaintained and recommends `jiff` or `time`. `calcard` `0.3.14` still depends on `chrono` and `chrono-tz`, and `oauth2` `5.0.0` and `octocrab` `0.54.7` also pull it. `cargo-deny` would fail as previously written.
   - **Proposed:** Use `jiff` for app-wide time types, matching `gpui-kit` `0.11`. Confine `chrono` + `chrono-tz` strictly to the `app-calendar` boundary with a time-boxed, justified `cargo-deny` ignore.
   - **Caveat:** `jiff` has no stated 1.0 timeline (latest seen is `0.2.37`; the `gpui-kit` `0.11` release note mentions "jiff 1.0", which could not be confirmed).
   - **No better calendar crate found:** No maintained recurrence crate off `chrono` was found (`rrule` and `rrule2` use `chrono`; a single-author `jiff`-based `rrule` fork exists on GitHub but is not on crates.io and is not adopted).
4. **`cargo-deny` advisory policy updated (rule 7, section 12, new risk 20).** `ttf-parser` is flagged unmaintained (`RUSTSEC-2026-0192`); another GPUI app's deny config notes it arrives transitively through GPUI (`fontdb`, `usvg`), and `RaTeX` also depends on it (not yet verified in our own dependency tree). **New rule:** unmaintained advisories **warn**, with justified ignores that expire. Vulnerabilities and yanked crates still **fail**.
5. **`calcard` bumped `0.3.4` → `0.3.14` (section 6).** Released 2026-11-09 (`Apache-2.0 OR MIT`). `mail-builder` and `mail-parser` are non-optional dependencies; run `cargo-deny` on them.
6. **`libdav` bumped `0.10.3` → `0.11.2` & Google CalDAV limits clarified (section 6, risks 5, 7, new risk 21).** `libdav` `0.11.2` shipped 2026-10-30 (`ISC`; `hyper-rustls` is still dev-only). It depends on `domain ^0.12` (licence not yet checked; verify with `cargo-deny`). The EUPL version floor stays.
   - **Google CalDAV limits:** Google CalDAV has no `VTODO`, no `MKCALENDAR`, and an always-empty scheduling inbox (invitations land directly in the events collection). Consequently, Google tasks cannot sync over CalDAV, and Google invites require no client-side iTIP. Requires OAuth 2.0 over HTTPS.
   - **Google Calendar scope tier resolved:** Google lists reading Calendar events as a **sensitive** scope, requiring Google app verification but *not* the restricted-scope security assessment. Whether Google's CalDAV endpoint accepts narrower Calendar scopes remains unverified.
7. **`oauth2` & loopback OAuth spike (section 9). (proposed)** `oauth2` `5.0.0` is still the latest stable and pulls `chrono`, `reqwest ^0.12`, `rand 0.8`, and `thiserror`, while `oauth2-reqwest` is only `0.1.0-alpha.3`. Spike a small PKCE, refresh-token, and loopback flow (`hyper` 1 / Tokio `TcpListener`) of our own in `app-sync` behind a trait. Fallback: keep `oauth2` `5.0.0` with the `chrono` ignore and custom HTTP client adapter.
8. **Single `rustls` crypto provider chosen: `ring` (section 1, section 9, new risk 23). (proposed)** `reqwest` `0.13` defaults to `aws-lc-rs` (with `rustls-no-provider` available), whereas `octocrab` `0.54.7` defaults to `rustls` with `ring` (and OpenSSL is opt-in only, resolving the `openssl-sys` question). To avoid carrying two crypto providers in the build tree, pick **`ring`** everywhere. With `rustls-no-provider` on `reqwest`, the app must install the `ring` crypto provider at startup before building any HTTP client, or `reqwest` will panic.
9. **`notify` pinned to `8.2.x` (section 5, new risk 22).** `notify-debouncer-full` `0.8.0` (2026-11-21) depends on `notify ^9.0.0` (implying `9.0.0` is stable, though its crates.io page was not read). `notify` v9 removes `paths_mut` and rewrites the macOS FSEvents backend, which needs revalidation. Keep `notify` `8.2.x` with the last debouncer that uses `^8` (`0.6.0`), matching `gpui-component` `0.10`'s `^8.2` pin.
10. **Live-preview editor candidate added (section 4, risk 9). (proposed spike)** `zorite-editor` `0.11.7` (2026-11-22, `MIT`) is a GPUI live-preview Markdown editor built on `gpui-pre ^0.3.12`. It covers wiki-links, tags, tables, images, marker hiding with reveal-on-caret, IME, and undo; math and Mermaid render as host-supplied rasters. Caveats: single-maintainer, auto-grows with no inner scrollbar, and large-file behaviour is unknown. Spike and compare it against custom work on `gpui-kit`'s `editor_host`, keeping the `gpui-component` editor for raw and code mode.
11. **Math and Mermaid rendering narrowed (section 4, risk 3, new risk 20).** `RaTeX` (`ratex-render` `0.1.7`, `MIT`) plus `mermaid-rs-renderer`, rasterised to images, is a pattern shipped in production in another editor (`writ`, not GPUI). Note that `RaTeX` depends on `ttf-parser` (`RUSTSEC-2026-0192`).
12. **Versions refreshed:** `pulldown-cmark` `0.13.4`; `octocrab` `0.54.7`; `rusqlite` `0.40.1` (with SQLite `3.53.2`); `rusqlite_migration` `2.6.0` (read from Debian tracker pages); OpenDAL `0.59.5` (now shipping weekly patch releases); `keyring-core` `1.0.1`; `apple-native-keyring-store` `1.0.2` (`MIT OR Apache-2.0`); `zbus-secret-service-keyring-store` `1.0.1` (`MIT OR Apache-2.0`); `windows-native-keyring-store` `1.1.0` (licence not yet read; check via `cargo-deny`).

### Verified, unchanged

- **`tiny_http` drop:** `CVE-2026-66752` (request smuggling) and `CVE-2026-66753` (header injection) affect all versions through `0.12.0`; Debian lists both as unfixed.
- **`#[gpui::test]`:** `gpui-pre` docs document the `#[gpui::test]` macro and `TestAppContext`; `gpui-kit` also includes its own headless test module.
- **Calendar UI primitives:** `Calendar`, `DatePicker`, and `TimeField` components exist in `gpui-kit`. Month, week, and day grids remain custom.
- **GPU and OS desktop requirements (read directly from Zed docs):** Linux requires Vulkan 1.3 plus the `FileChooser`, `OpenURI`, and `Secret` desktop portals (new risk 24). Windows requires a DirectX 11 GPU and a current vendor driver, explicitly excluding the Microsoft Basic Display Adapter (making RDP and VM sessions a new risk 25).
- **Vulkan surface-drop panic (risk 14):** Published `gpui-fast` crates lacked the wgpu fix; the fix is in wgpu trunk (not seen in wgpu `30.0.2` notes). Whether `gpui-pre` `0.3.14` includes it remains unverified.

### Alternatives checked, not adopted

- `gpui-unofficial` `1.29.3`: still described as needing a maintainer.
- `gix`: its crate-status document still does not clearly show push, and `gix-transport` is on fast churn (`0.61.0`).
- Hand-rolled `rrule` replacements: none with evidence (including the single-author GitHub `jiff` fork).

### Still unverified

Not re-checked in this pass:
- `git2` `0.21.0`, `diffy`, `tree-sitter-md`, `wasmtime`, `typst`, `docx-rs`, `interprocess`, `cargo-packager`, `notify-rust`, `comrak`, `gpui-ce`
- Every mainstream crate listed in Revision 1 (`thiserror`, `anyhow`, `tracing*`, `serde`, `schemars`, `petgraph`, `winnow`, `nucleo-matcher`, `ignore`, `blake3`, `uuid`, `similar`, `minijinja`, `tree-sitter-highlight`, `clap`, `csv`, `zip`, `cargo-nextest`, `proptest`, `insta`, `divan`)
- `ropey` pin in `gpui-component` `0.11`
- Whether `gpui-component` `0.11` still pins `notify ^8.2`
- `jiff` `1.0` status (vs. `0.2.37`)
- Whether `rustybuzz` (flagged unmaintained, `RUSTSEC-2026-0206`) or `ttf-parser` (`RUSTSEC-2026-0192`) is in our dependency tree
- Licences of `domain ^0.12`, `mail-builder`, `mail-parser`, and `windows-native-keyring-store` `1.1.0`
- `libdav` and RFC 6638 scheduling; whether Google CalDAV accepts narrower Calendar scopes
- OpenDAL `gdrive` under real load
- Windows screen-reader behaviour under AccessKit (`gpui-pre` does expose `accesskit`)
- Zed theme import

---

## 1. Hardening rules (why this stack is safe to commit to)

1. **Files are the source of truth, the database is a rebuildable index.** Notes are `.md`, events/todos are `.ics`, projects are `.md` with frontmatter. SQLite can be deleted and rebuilt at any time. This makes the storage, search and sync choices swappable without data migration, and keeps vaults Obsidian-compatible.
2. **GPUI is isolated in one crate.** `core`, `calendar`, `tasks`, `projects`, `git`, `sync`, `export`, `runtime` do not depend on GPUI. GPUI's churn (it is pre-1.0, has no official current crates.io release, and `gpui-kit` shipped minor releases `0.6` through `0.11` in under three months with breaking API and feature changes) cannot reach the domain code. Anything that needs GPUI types, including the tokio bridge and the editor's text buffer, lives in `app-ui`; core exchanges plain `&str`/`String` and byte ranges with it.
3. **Exact version pins for GPUI** (`=0.11.0` on `gpui-kit`, which pins `gpui-pre` and `gpui-component` in turn), `Cargo.lock` committed, upgraded deliberately in batches, never by `cargo update` drift. Same for `opendal-*`.
4. **Standards over libraries.** iCalendar (RFC 5545), CalDAV, WebDAV, Markdown/GFM, plain git. If a crate dies, the data and protocols survive.
5. **Rustls with `ring` everywhere, no OpenSSL. C only where no pure-Rust option is proven, and each use is listed:** SQLite (bundled), tree-sitter and its grammars (via `gpui-component`), libgit2 (`git2`, local operations only), and the single `rustls` crypto provider (`ring`, chosen over `aws-lc-rs` so `reqwest` and `octocrab` share one provider). Configure `reqwest` with `rustls-no-provider` and install the `ring` provider at startup before building any client. Windows builds need MSVC. Anything else that pulls C, `aws-lc-sys`, or `openssl-sys` is a review item.
6. **No telemetry, no required account.** Local-first; cloud is opt-in per vault/calendar.
7. **Licences and advisories:** permissive licences only (`Apache-2.0`, `MIT`, `ISC`, `0BSD`, `CC0-1.0` for `notify`, `BSD`, `Unicode`, `OFL` for any embedded fonts). No GPL/AGPL/EUPL. `gpui` crates are `Apache-2.0`, but most of the rest of the Zed repository is not; depend only on `gpui*` crates from it. `cargo-deny` enforces licences (including a `libdav` version floor above the older EUPL-1.2 releases) and advisories: **vulnerabilities and yanked crates fail CI; unmaintained advisories warn, with justified, time-boxed ignores that expire** (currently needed for `chrono` at the `app-calendar` boundary and potentially transitive `ttf-parser`/`rustybuzz`).

---

## 2. Language and toolchain

| Choice | Used for | Why |
|---|---|---|
| Rust, edition 2024, stable channel, pinned in `rust-toolchain.toml` | Everything | Required by the request. `gpui-kit`/`gpui-component`, `calcard` and `libdav` are on edition 2024. Highest MSRV seen in the selected set: 1.89 (`serde-saphyr`); others lower (`libdav` 1.86, `notify` 1.77). MSRV also follows the pinned GPUI snapshot (not checked). |
| Cargo workspace (multi-crate) | Project structure | Enforces rule 2 at the compiler level (UI crate is the only GPUI dependent). |
| `thiserror` (libraries), `anyhow` (app/binary edges) | Errors | Standard split; matches Zed's conventions. |
| `tracing` + `tracing-subscriber` + `tracing-appender` | Logging, diagnostics | Structured, async-aware, rolling log files. |
| `serde`, `serde_json`, `serde_json_lenient` | Serialization, JSONC settings | Lenient parser (comments, trailing commas) is a `serde_json` fork, `Apache-2.0 OR MIT`. Zed using it was not re-checked. |
| `schemars` | JSON Schema for settings/keymaps | Gives in-app autocompletion/validation of the settings file. `gpui-component` uses `schemars ^1`, so keep one major. |

---

## 3. UI layer

| Choice | Used for | Why |
|---|---|---|
| **GPUI** via **`gpui-kit` `=0.11.0`** (2026-11-23; umbrella; re-exports `gpui-pre`, `gpui-base`, `gpui-component`, assets), exact-pinned | Windowing, rendering, layout, input, async executors | Required. Official `gpui` on crates.io is still `0.2.2` (2025-10-22) and Zed's current `gpui` cannot be published as is because `gpui_macros`, `gpui_shared_string`, and `gpui_util` are `publish = false`. Apps outside Zed use Longbridge's snapshots (`gpui-pre` `0.3.14` in `gpui-kit` `0.11.0`, read from release notes; snapshots update every one to two weeks). Note: `gpui-kit` `0.11.0` makes Linux `x11` an optional feature (request `x11` explicitly if disabling default features) and switches its date/time widgets from `chrono` to `jiff`. Both crates show one owner account on crates.io (bus factor, risk 1; rapid minor churn, risk 26). Zed itself reached 1.0 on 2026-04-29. |
| **`gpui-component`** (via `gpui-kit` `0.11.0`) | Component library | 60+ components, Tree-sitter code editor (stable to ~200K lines, LSP hooks), dock layout (resizable panels, draggable tabs, nested splits, serializable), native Markdown/HTML rendering, charts, themes. Production-proven (Longbridge Pro). `Calendar`, `DatePicker`, and `TimeField` components are confirmed present in `gpui-kit`. In `0.10`, it pinned `ropey =2.0.0-beta.1`, `notify ^8.2`, `tree-sitter ^0.26.13`, `schemars ^1`, `lsp-types ^0.97` (`0.11` pins for `ropey` and `notify` are **(unverified)**; keep our pins compatible, risks 13 & 22). |
| GPUI executors + a small **tokio bridge** in `app-ui` | Async | GPUI uses its own executors. `libdav`, `reqwest`, `opendal` need tokio. Run one tokio runtime (owned by `app-runtime`) and bridge results into GPUI. Zed's `gpui_tokio` is about 80 lines: it spawns on a tokio handle and returns a GPUI task that aborts the tokio task on drop. Write our own against the pinned snapshot; the community port `gpui-tokio-bridge` `0.1.0` (`Apache-2.0`, one release, 2026-01) is a reference, not a dependency. |
| Custom GPUI elements | Calendar grids (month/week/day/agenda), kanban, gantt/timeline, graph view | No crate exists for these on GPUI. `gpui-component` supplies list/table primitives and `Calendar`/`DatePicker`/`TimeField` widgets to build on. |
| `petgraph` + custom force-directed layout | Note graph view data/layout | Mature graph structure; layout drawn on a GPUI canvas. Not rechecked. |

**Platforms:** macOS (Metal), Linux (X11/Wayland; wgpu renderer, blade removed), Windows (DirectX 11 + DirectWrite; Zed has shipped it as a stable platform since 2025-10-15). Zed's official docs specify:
- **Linux:** Vulkan 1.3 support, plus the `FileChooser`, `OpenURI`, and `Secret` XDG desktop portals (risks 11, 24).
- **Windows:** A DirectX 11 GPU with a current vendor driver; the Microsoft Basic Display Adapter is unsupported (making RDP/VM environments a risk; risks 2, 11, 25).

**Fallbacks if the snapshot route breaks (in order):**
(a) git dependency on `zed-industries/zed` at a pinned rev (only `gpui*` crates) + `gpui-component` from git;
(b) `gpui-unofficial` (`1.29.3`; gpui-archipelago; crates published on each Zed release tag, versions mirror Zed's, `Apache-2.0`; currently described as needing a maintainer and cannot be patched in place) or `gpui-ce` (community fork, `0.3.0`). Neither can be mixed with `gpui-component`'s exact `gpui-pre` pin, so this path means using `gpui-component` from git against that GPUI;
(c) official `gpui` from crates.io once Zed ships it: still not shipped as of 2026-11-25 (issues opened 2026-10-29 and earlier remain open; Zed maintainer said on 2026-10-30 that weekly automated releases were being set up, blocked on non-publishable internal `gpui_*` crates).
Because of rule 2, each fallback is a `Cargo.toml` + `app-ui` change only.

---

## 4. Markdown and editing

| Choice | Used for | Why |
|---|---|---|
| `gpui-component` editor (rope-based, Tree-sitter) + **`zorite-editor` `0.11.7` spike** **(proposed)** | Text buffer, editing surface, syntax highlighting, undo; raw/code mode vs. live-preview mode | Keep the tested 200K-line-capable `gpui-component` editor for raw Markdown and code editing. For Obsidian-style live-preview mode, spike `zorite-editor` `0.11.7` (2026-11-22, `MIT`, built on `gpui-pre ^0.3.12`), which already implements wiki-links, tags, tables, images, marker hiding with reveal-on-caret, IME, undo, and host-supplied raster embeds for math/Mermaid. Compare it against custom work on `gpui-kit`'s `editor_host` (caveats: single-maintainer, auto-grows with no inner scrollbar, large-file scaling unknown; risk 9). Lives in `app-ui`. |
| `tree-sitter-md` `0.5.3` (`MIT`; `tree-sitter ^0.26`, matches `gpui-component`) + per-language grammars via gpui-component features | Editor-time incremental highlighting, fenced code blocks | Incremental parsing suited to keystroke-rate updates; same approach as Zed. |
| `pulldown-cmark` `0.13.4` (`MIT`; offset iterator) | Indexing: headings, links, wikilinks, embeds, tags, tasks, source ranges | Fast, event-based, byte offsets; GFM tables/tasklists/footnotes, math and wikilinks are options. Use an explicit options allow-list. **Do not enable its YAML metadata option**: split frontmatter ourselves (see below). Alternative: `comrak` **(unverified)** if tree transforms become dominant. |
| `gpui-component` Markdown `TextView` + own extension layer | Rendered reading preview | Native rendering (no webview); extension layer adds callouts, embeds `![[note]]`, wikilinks, task checkboxes. |
| `serde-saphyr` `2.2.0` (`MIT OR Apache-2.0`, MSRV 1.89, `unsafe` forbidden) | YAML frontmatter | `serde_yaml` is archived. `serde-saphyr` is maintained and supports typed structs, `serde_json::Value`, and `Commented<T>`. Limits: free-standing comments are dropped; duplicate keys and null into `String` are errors by default. So: parse into typed structs plus a generic map for unknown keys, tolerate parse failure by leaving the file untouched, and **write changes by patching the specific lines**, not by re-serializing. Fallback `serde_norway` **(unverified)**. |
| `winnow` | Parsers for inline task metadata and the query syntax | Small, fast, composable parser combinators. Not rechecked. |
| `ropey` **removed from core** | — | Core uses `&str` with byte offsets from `pulldown-cmark`. If a rope is ever needed in core, pin the exact version used by `gpui-component` (`2.0.0-beta.1` in `0.10`; `0.11` pin unverified) to avoid two incompatible `ropey` versions. |

**Obsidian compatibility target:** wikilinks, embeds, callouts, frontmatter, tags, backlinks, `.obsidian/` ignored but preserved, attachments folder.

**Mermaid and LaTeX math rendering (narrowed candidate path; spike required):** `RaTeX` (`ratex-render` `0.1.7`, `MIT`, pure Rust) plus `mermaid-rs-renderer` `0.3.1` (`MIT`, pure Rust), rasterised to images (a pattern proven in `writ`, a non-GPUI editor, and compatible with `zorite-editor`'s host-supplied raster slots). Alternative math crate: `latex-rust` `3.0.0` (`MIT OR Apache-2.0`, MSRV 1.99, embeds STIX Two Math under `OFL`). Note: `RaTeX` depends on `ttf-parser` (flagged unmaintained in `RUSTSEC-2026-0192`, covered by rule 7's expiring warning-ignore policy). See risks 3 and 20.

---

## 5. Storage, index, search

| Choice | Used for | Why |
|---|---|---|
| Plain files in a vault folder | Source of truth | Rule 1. Works with any sync tool, git, backups. |
| `rusqlite` `0.40.1` (feature `bundled`, ships SQLite `3.53.2`) + `rusqlite_migration` `2.6.0` | Derived index (links, backlinks, tags, tasks, events by date range, project/repo mapping), app state, sync state | Synchronous, light, ships its own SQLite with FTS5, no compile-time DB coupling. `sqlx` rejected: async not needed, heavier build. One writer thread plus WAL read connections. |
| SQLite **FTS5** (unicode61 + trigram tokenizers) | Full-text search, identifier/substring search for code-heavy notes | No extra dependency; enough for personal and team vaults. Upgrade path: `tantivy` if ranking/scale needs it. |
| `nucleo-matcher` | Fuzzy quick-switcher, command palette, file finder | Fast, high-quality matcher (Helix). Not rechecked. |
| `notify` `8.2.x` + `notify-debouncer-full` `0.6.0` (both `MIT OR Apache-2.0` / `CC0-1.0` as stated by the project) | Watching the vault for external changes (git pulls, sync clients) | Stay on `8.2.x` and the last debouncer using `^8` (`0.6.0`). `notify-debouncer-full` `0.8.0` (2026-11-21) moved to `notify ^9.0.0`, which removes `paths_mut` and rewrites the macOS FSEvents backend (needing revalidation), and `gpui-component` `0.10` pins `notify ^8.2` (`0.11` pin unverified; risk 22). Known limit: network filesystems; use the poll watcher with content comparison there (risk 16). |
| `ignore` | Vault walking that respects `.gitignore` | Same walker as ripgrep. |
| `blake3` | Content hashing for change detection and sync | Very fast, no collisions concern. |
| `uuid` (v4/v7) | Stable IDs, iCalendar UIDs | Standard. |

---

## 6. Calendar and time

| Choice | Used for | Why |
|---|---|---|
| `calcard` `0.3.14` (2026-11-09, Stalwart Labs, `Apache-2.0 OR MIT`, edition 2024, pre-1.0) | iCalendar parse/generate (`.ics`, VEVENT/VTODO/VALARM), RRULE expansion, IANA timezone handling, iCalendar to JSCalendar conversion | Verified: iCalendar, vCard, JSCalendar, JSContact, recurrence expansion, tolerant of non-conformant input, fuzz targets in the repo. Default feature `jmap` pulls `serde`/`serde_json`/`uuid`; disable it if unused. `mail-builder` and `mail-parser` are non-optional dependencies (verify licences with `cargo-deny`). `icalendar`/`rrule` crates rejected: separate parsing/recurrence adds integration risk, and no maintained recurrence crate off `chrono` exists. |
| **`jiff`** (`0.2.37` latest seen) app-wide; `chrono` `0.4` + `chrono-tz` `0.10` **isolated to `app-calendar`** **(proposed)** | Application-wide time types vs. `calcard` boundary | `RUSTSEC-2026-0543` flags all `chrono` versions as unmaintained and recommends `jiff` or `time`. `gpui-kit` `0.11.0` also migrated its date/time widgets to `jiff`. Use `jiff` across all core and UI crates, and confine `chrono`/`chrono-tz` (required by `calcard` `0.3.14`) strictly inside `app-calendar` behind conversion helpers, covered by a time-boxed, justified `cargo-deny` ignore (risk 19). Note: `jiff` has no stated 1.0 timeline. |
| **vdir layout** (one `.ics` per event/todo in a calendar folder) | Local calendar storage | Standard used by vdirsyncer/pimsync/khal. Readable, diffable, git-friendly, tool-interoperable. |
| `libdav` `0.11.2` (2026-10-30, `ISC`, edition 2024, MSRV 1.86; pimsync project, NLnet-funded) | CalDAV (and CardDAV later): discovery, etags/ctags/sync-tokens, create/update/delete | Maintained. Built on hyper/tokio and does **not** include a TLS stack (`hyper-rustls` is dev-only), so we supply a hyper client with `rustls` + `ring`. Depends on `domain ^0.12` (verify licence in `cargo-deny`). Keep the EUPL version floor in `cargo-deny`. Error types are documented as subject to change; wrap it. Targets: Nextcloud, Radicale, Fastmail, iCloud, Google Calendar (OAuth 2.0 over HTTPS). |
| `reqwest` `0.13.x` (`rustls-no-provider` + `ring`) | Read-only ICS/webcal subscriptions | Plain HTTP fetch + `calcard`. |
| `notify-rust` `4.18.0` (`MIT OR Apache-2.0`) | Reminder notifications (VALARM) | Verified: Linux/BSD (pure Rust D-Bus), macOS (feature subset, needs an app identity), Windows (toasts). Only fires while our process runs (risk 15). |

**Calendar features and Google CalDAV constraints:**
- Covered by this set: recurring events with exceptions, time zones, all-day events, reminders (while running), multiple calendars, subscriptions, import/export `.ics`, two-way CalDAV sync, tasks (`VTODO`) on standard CalDAV servers (e.g., Nextcloud, Radicale).
- **Google Calendar CalDAV limits (risk 21):** Google's CalDAV endpoint does **not** support `VTODO`, does **not** support `MKCALENDAR`, and exposes an always-empty scheduling inbox (invitations land directly in the user's events collection). Thus, Google tasks cannot sync over CalDAV, and Google invitations require no client-side iTIP processing. Reading Google Calendar events is classified as a **sensitive** OAuth scope (requires Google app verification, not the restricted-scope assessment), though whether Google's CalDAV endpoint accepts narrower Calendar scopes remains **(unverified)**.

---

## 7. Tasks and projects

| Choice | Used for | Why |
|---|---|---|
| Markdown checkbox lines (`- [ ]`) with inline metadata (due, scheduled, priority, project, repo, follow-up) | Tasks inside notes | Obsidian-style; tasks live where the thinking happens. Parsed by `pulldown-cmark` + `winnow`; indexed in SQLite. Reads Obsidian Tasks syntax; writes one canonical format. |
| iCalendar `VTODO` (via `calcard`) | Standalone tasks, CalDAV task sync (Nextcloud/Radicale), export | Standard mapping so tasks round-trip with CalDAV servers supporting `VTODO` (note: Google CalDAV does not support `VTODO`; see section 6). |
| Project = Markdown note with frontmatter (status, milestones, linked repos, owners) | Project management | Keeps projects readable and diffable. Kanban, list, timeline and gantt are views over the index, built as custom GPUI elements. |
| **Follow-up** = task with a link target (note, commit, branch, PR/issue, calendar event) and a due date | Developer follow-ups | Surfaces in agenda, calendar and project views; resolved automatically when the linked PR/issue closes (via forge API). |

---

## 8. Git and developer integration

| Choice | Used for | Why |
|---|---|---|
| `git2` `0.21.0` (libgit2 1.9.x), **`default-features = false`** | Repo discovery, status, branches, log, diff, blame, remotes, worktrees (read and local operations) | Mature and complete for local work. Network features pull `openssl-sys`/`libssh2-sys`; we do not need them because network operations use the CLI. libgit2 is bundled C (rule 5). |
| System `git` CLI as subprocess | `fetch`/`pull`/`push`, anything needing credential helpers, SSH config, hooks, LFS | Matches the user's real git environment exactly; avoids reimplementing auth. |
| `gix` (gitoxide) **not selected** | — | Pure Rust and attractive, but its crate-status document still does not clearly show push implemented, and `gix-transport` is on fast churn (`0.61.0`). Revisit for read paths later; `git2` and `gix` can coexist behind the same trait. |
| `octocrab` `0.54.7` (`MIT OR Apache-2.0`; MSRV 1.85) for GitHub; `reqwest`+`serde` for GitLab/Gitea/Forgejo | Issues, PRs, CI status linked to projects and follow-ups | Forge access behind a `Forge` trait so new providers are additive. Verified: defaults to `rustls` with `ring` (OpenSSL is opt-in only, resolving `openssl-sys` concerns). Pulls `chrono`, covered by the time-boxed `cargo-deny` warning ignore. |
| `clap` | Companion CLI (`quick capture`, `task add`, hooks, scripting) sharing the core crates | Developers expect a terminal entry point. |
| `interprocess` `2.4.6` (`0BSD OR Apache-2.0`, 2026-10-16) | Single-instance and CLI-to-app IPC, `app://` deep links | Local sockets on Unix, named pipes on Windows; async support is Tokio only. Its docs carry a notice about LLM-generated contributions; read it before agents open changes against it. |

---

## 9. Cloud sync and integrations

| Choice | Used for | Why |
|---|---|---|
| **Tier 0: vault is a normal folder** | Works with Google Drive for Desktop, Nextcloud client, Syncthing, iCloud, git | Zero-code baseline. File watching (section 5) handles external changes. |
| **Tier 1: built-in sync engine** over Apache OpenDAL (`opendal-core` + `opendal-service-webdav`, `opendal-service-gdrive`, others) `0.59.5`, **exact-pinned, behind our own `RemoteStore` trait** | Nextcloud (`webdav`), Google Drive (`gdrive`), OneDrive, Dropbox, SFTP, S3 | One `Operator` abstraction over many backends, Apache-governed, active (`0.59.5`, now shipping weekly patch releases). Services are separate crates; select the `rustls` HTTP transport (`ring`). High historical breaking-release rate warrants the trait and exact pin. |
| Sync state in SQLite (path, blake3 hash, remote etag/revision) with 3-way merge via `diffy` `0.5.x`; conflict copies when merge fails; `similar` for diff display | Conflict handling | Deterministic and inspectable. CRDTs rejected as over-engineering for Markdown files edited by one person at a time. `diffy` merge verified, including a bytes variant. |
| `libdav` `0.11.2` | Nextcloud/Google/iCloud calendars (section 6) | Calendar sync is protocol-native, not file sync. |
| **Custom PKCE + refresh-token + loopback (`hyper` 1 / Tokio `TcpListener`) flow behind an `OAuthProvider` trait in `app-sync`** **(proposed; replaces `tiny_http` and avoids `oauth2` `5.0.0`)** | Google/Microsoft/Dropbox authorization | Standard desktop OAuth flow; no embedded browser. `tiny_http` has two unfixed 2026 CVEs (`CVE-2026-66752`, `CVE-2026-66753`). Meanwhile, `oauth2` `5.0.0` pulls unmaintained `chrono`, older `reqwest ^0.12`, `rand 0.8`, and `thiserror`, while `oauth2-reqwest` is still `0.1.0-alpha.3`. Spiking a minimal, auditable PKCE + loopback flow over our `reqwest` `0.13` + `hyper` 1 stack avoids all of those extra transitive dependencies. **Fallback:** `oauth2` `5.0.0` with a custom `reqwest` `0.13` HTTP adapter and a `chrono` ignore. |
| `keyring-core` `1.0.1` + `apple-native-keyring-store` `1.0.2` (`MIT OR Apache-2.0`), `windows-native-keyring-store` `1.1.0` (licence unverified), `zbus-secret-service-keyring-store` `1.0.1` (`MIT OR Apache-2.0`, feature `crypto-rust`) | Tokens and passwords in OS keychain (Keychain, Credential Manager, Secret Service) | Secrets never in config files. Matches `keyring` v4 guidance for apps. Linux requires a running Secret Service daemon / `Secret` desktop portal (define fallback behaviour when absent; risk 24). Confirm `windows-native-keyring-store` licence with `cargo-deny`. |
| `reqwest` `0.13.x` with **`rustls-no-provider` + `ring`** **(proposed)** | All HTTP | No OpenSSL. `reqwest` `0.13` defaults to `aws-lc-rs`, whereas `octocrab` `0.54.7` defaults to `ring`. Standardizing on `ring` everywhere keeps one crypto provider in the dependency tree (risk 23). Install the `ring` crypto provider globally on startup before constructing any `reqwest` client or it will panic. |

---

## 10. Export and import

| Choice | Used for | Why |
|---|---|---|
| `calcard` `0.3.14` | `.ics` export/import (events, tasks) | Section 6. |
| `pulldown-cmark` `0.13.4` HTML renderer + `minijinja` templates + `tree-sitter-highlight` | HTML export (single note, folder, static site) | Reuses the existing parser and grammars. `minijinja`, `tree-sitter-highlight` not rechecked. |
| `typst` as a library, feature-gated crate **(spike)** | PDF export | Verified: embedding is done in practice (`typst-as-lib` `0.15.5` wraps `typst` + `typst-pdf`; Typst is `Apache-2.0`; Typst's own library API is not stable and embedding fonts enlarges the binary). Compile time, binary size and a Markdown-to-Typst mapping are still untested. Fallback: HTML to PDF via the system. |
| `docx-rs` `0.4.22` (`MIT`, 2026-07-21, pre-1.0) | DOCX export | Pure Rust, maintained. Writes and reads `.docx`; fidelity for our Markdown mapping untested. |
| `csv`, `serde_json`, `zip` | Task/event tables, JSON dumps, vault archives | Standard. |
| Obsidian vault import | Open an existing vault in place | Compatible by design (section 4); no conversion step. |

---

## 11. Extensibility

| Choice | Used for | Why |
|---|---|---|
| `wasmtime` + WIT component model **(deferred; reserve the API boundary now; not rechecked)** | Plugins/extensions | Same model Zed uses for extensions: sandboxed, language-agnostic, safe to install. Deferred to avoid blocking the MVP, but core crates expose stable service traits so plugins can be added without refactoring. |
| Settings/keymap/theme files (JSONC + schema) | User customization | Section 2. Goal: Zed theme compatibility via import **(unverified)**. |

---

## 12. Build, test, release

| Choice | Used for | Why |
|---|---|---|
| `#[gpui::test]` + `TestAppContext` (`gpui-pre`) and `gpui-kit` headless test module | UI and view-model tests without a window | Verified in `gpui-pre` and `gpui-kit` documentation. |
| `cargo-nextest` | Test runner | Faster, better isolation. |
| `proptest` | Recurrence expansion, sync conflict logic, Markdown and frontmatter round-trips | These are the bug-dense areas. |
| `insta` | Snapshot tests (exports, parsers) | Easy review of output changes. |
| `criterion` (`0.8` seen in current use); `divan` **(unverified)** | Benchmarks (indexing, search, editor on large files) | Guard the "lightweight" goal. |
| `cargo-deny`, `cargo-audit`, `clippy`, `rustfmt`, `cargo-machete` | Supply-chain, lint, hygiene | Licence allow-list includes `0BSD` and `CC0-1.0` alongside `Apache-2.0`/`MIT`/`ISC`; no GPL/EUPL (enforce the `libdav` version floor; audit `domain ^0.12`, `mail-builder`, `mail-parser`, and `windows-native-keyring-store` `1.1.0`). Advisories: **fail** on vulnerabilities and yanked crates; **warn** on unmaintained crates with justified, time-boxed ignores (`chrono` in `app-calendar`, transitive `ttf-parser`/`rustybuzz` if present). Run `cargo tree -d` and assert `openssl-sys` and `aws-lc-sys` are absent. |
| `cargo-packager` `0.11.8` + `cargo-packager-updater` | `.dmg`/`.app`, NSIS `.exe`, WiX `.msi`, `.deb`, AppImage, pacman, auto-update | Verified formats; `MIT` or `MIT/Apache-2.0`, pre-1.0, maintained by CrabNebula. Flatpak is not in its format list, so it is a separate Linux target. |
| GitHub Actions matrix (macOS, Linux, Windows) | CI | Windows in CI from day one. CI images need a C toolchain (MSVC on Windows). |

---

## 13. Workspace layout

```
app-ui          GPUI views, tokio bridge, editor buffers (gpui-component + zorite-editor spike); only crate depending on gpui-kit
app-core        vault, markdown parsing, frontmatter, index, search (uses jiff; no UI types)
app-calendar    calcard, recurrence, vdir, CalDAV via libdav (isolates chrono/chrono-tz at the calcard boundary)
app-tasks       task model, parsing, VTODO mapping (uses jiff)
app-projects    project model, views' data, follow-ups (uses jiff)
app-git         git2 + CLI wrapper, Forge trait
app-sync        RemoteStore trait, OpenDAL engine, conflict handling, PKCE/loopback OAuth trait, keyring-core
app-export      HTML/PDF/DOCX/ICS/CSV
app-runtime     tokio runtime handle, settings, logging (no GPUI)
app-cli         clap binary
app-plugin-api  (reserved) WIT definitions
```

---

## 14. Known risks and open spikes (for the next revision)

1. **GPUI distribution. Status: open, route confirmed workable.** Depends on Longbridge's `gpui-pre` snapshots through `gpui-kit` (`=0.11.0`). Official crates.io `gpui` is still `0.2.2` (2025-10-22) and cannot be refreshed alone (`gpui_macros`, `gpui_shared_string`, and `gpui_util` are `publish = false`); Zed's promised automated weekly releases (2026-10-30) have not shipped. `gpui-kit`/`gpui-component` show a single crates.io owner account. Re-check at each revision; migrate when official releases exist.
2. **GPUI on Windows. Status: narrowed.** Zed's official docs confirm stable Windows support (DirectX 11 + DirectWrite) with a current vendor GPU driver (see risk 25 for RDP/VM exclusions). Remaining: our own app's text input/IME in the editor, packaging, and screen-reader behaviour (risk 12). Spike early.
3. **Mermaid and LaTeX rendering. Status: candidate path narrowed, spike needed.** `RaTeX` (`ratex-render` `0.1.7`, `MIT`) + `mermaid-rs-renderer` `0.3.1` (`MIT`), rasterised to images, is proven in `writ` and aligns with `zorite-editor`'s host-supplied raster embeds. Test diagram/math coverage and raster performance in GPUI, and note that `RaTeX` pulls unmaintained `ttf-parser` (risk 20). Do not use a webview unless unavoidable.
4. **PDF export via `typst`. Status: open.** Embedding is proven elsewhere; verify compile time, binary size, Markdown to Typst mapping quality.
5. **Google OAuth. Status: narrowed, open.** Google's Drive docs: `drive.file` is non-sensitive and sees only files the app created or the user hands over (normally via Google's Picker); `drive` and `drive.readonly` are restricted scopes needing restricted-scope verification (with a security assessment if data touches servers). **Calendar scope tier resolved:** reading Calendar events is a **sensitive** scope (needs Google app verification, not the restricted-scope assessment). Tier 0 stays the Drive baseline; native Drive sync and CalDAV require an app verification plan.
6. **OpenDAL `gdrive` quality. Status: open.** Validate against Nextcloud WebDAV first (primary target). Churn is high (`0.59.5` now shipping weekly patch releases; see section 9).
7. **iTIP/iMIP. Status: narrowed for Google, open for standard CalDAV.** Google CalDAV has no `VTODO`, no `MKCALENDAR`, and an always-empty scheduling inbox (invitations land directly in the events collection), so Google invites need no client-side iTIP (risk 21). For standard CalDAV servers (e.g., Stalwart, Xandikos), whether `libdav` `0.11.2` exposes RFC 6638 scheduling inbox/outbox remains unverified, and `mailrs-ical` `2.0.0` remains the candidate if client-side iTIP parsing/REPLY generation is needed.
8. **YAML frontmatter fidelity. Status: narrowed.** Untyped values and comment capture exist in `serde-saphyr` `2.2.0`. Remaining: free-standing comments dropped, duplicate keys and null-for-String rejected, key order and formatting. Mitigation is line-level patching (section 4). Test with `proptest` round trips and a corpus of real Obsidian vaults.
9. **Editor ceiling and live-preview mode. Status: candidate path identified, spike needed.** The 200K-line claim applies to `gpui-component`'s code/raw editor. For Obsidian-style live-preview mode, spike `zorite-editor` `0.11.7` (2026-11-22, `MIT`) against custom work on `gpui-kit`'s `editor_host`, specifically testing large-file behaviour and scroll container integration (since `zorite-editor` auto-grows with no inner scrollbar).
10. **Unverified items. Status: tracked.** Licences of `domain ^0.12`, `mail-builder`, `mail-parser`, and `windows-native-keyring-store` `1.1.0`; `gpui-component` `0.11` pins for `ropey` and `notify`; Google CalDAV scope acceptance; `libdav` RFC 6638 scheduling; and items listed under "Still unverified" in the changelog.
11. **GPU requirement. Status: narrowed from Zed docs.** Zed requires Vulkan 1.3 on Linux and DirectX 11 on Windows. Old hardware without Vulkan 1.3 or DX11 will fail to start. Document minimum hardware specs and provide a clear startup diagnostic.
12. **Accessibility. Status: partly narrowed.** `gpui-pre` exposes `accesskit`, confirming the underlying integration exists, but Windows screen-reader completeness and `gpui-component` / `zorite-editor` widget accessibility remain untested.
13. **Dependency coupling. Status: active.** `gpui-component` pins narrow versions of `gpui-pre`, `ropey`, `notify`, `tree-sitter`, `schemars`, `lsp-types`; `calcard` pulls `chrono`; OpenDAL churns weekly. Run `cargo tree -d` in CI and treat any unexpected duplicate major as a review item.
14. **Snapshot lag. Status: open.** Published snapshots depend on crates.io versions, not git revisions. Published `gpui-fast` crates lacked the upstream wgpu fix for a Vulkan surface-drop panic (the fix is in wgpu trunk and was not seen in wgpu `30.0.2` notes). Whether `gpui-pre` `0.3.14` has it is unverified; test window close on Linux/Vulkan.
15. **Reminders while the app is closed. Status: open.** `notify-rust` fires only while our process is running. Decide: background agent/tray, OS scheduler hooks, or "reminders need the app open".
16. **File watching on synced folders. Status: open.** `notify` documents problems on network filesystems; Drive for Desktop and Nextcloud virtual folders may behave similarly. Plan a poll-with-content-hash fallback and a "rescan vault" command.
17. **C toolchain and build time. Status: narrowed.** Standardizing on `ring` avoids `cmake` requirements from `aws-lc-sys`, while SQLite, tree-sitter grammars, libgit2, and `ring` still require a C compiler/assembler (MSVC on Windows). Document per-platform prerequisites and measure clean build time early.
18. **Bus factor of small crates. Status: active.** `serde-saphyr`, `libdav`, `docx-rs`, `calcard` (company-backed), `gpui-kit`, and `zorite-editor` have one or few maintainers. Rule 4 limits the damage; keep them behind traits where swap cost is high (`RemoteStore`, `Forge`, `OAuthProvider`, frontmatter patcher).
19. **`chrono` unmaintained (`RUSTSEC-2026-0543`) (new).** All `chrono` versions are marked unmaintained, yet `calcard` `0.3.14` (and `octocrab` `0.54.7` / `oauth2` `5.0.0`) still depend on it, and no maintained recurrence crate off `chrono` exists. Mitigate by adopting `jiff` app-wide, isolating `chrono`/`chrono-tz` strictly inside `app-calendar`, and configuring a time-boxed, justified ignore in `cargo-deny`.
20. **Unmaintained transitive crates via GPUI and rendering dependencies (new).** `ttf-parser` (`RUSTSEC-2026-0192`, reported via GPUI's `fontdb`/`usvg` and required by `ratex-render`) and potentially `rustybuzz` (`RUSTSEC-2026-0206`) may enter the dependency tree. Inspect `cargo tree` and `cargo deny` output and manage via warning-level unmaintained advisories with expiring, justified ignores.
21. **Google CalDAV limits and scope verification (new).** Google CalDAV does not support `VTODO`, `MKCALENDAR`, or server-side scheduling inboxes (invites land directly in the events collection), and mandates OAuth 2.0 over HTTPS. While Calendar read access is confirmed as a sensitive scope, whether Google's CalDAV endpoint accepts narrower Calendar scopes is unverified and must be spiked before relying on CalDAV for Google Calendar.
22. **Two `notify` majors (new).** `notify-debouncer-full` `0.8.0` (2026-11-21) depends on `notify ^9.0.0` (which removes `paths_mut` and rewrites the macOS FSEvents backend), while `gpui-component` `0.10` pins `notify ^8.2` (`0.11` pin unverified). Stay on `notify` `8.2.x` and `notify-debouncer-full` `0.6.0` until `gpui-component` upgrades and v9's macOS backend is validated.
23. **Two `rustls` crypto providers (new).** `reqwest` `0.13` defaults to `aws-lc-rs`, whereas `octocrab` `0.54.7` defaults to `ring`. Standardize on `ring` by enabling `rustls-no-provider` on `reqwest` and installing the `ring` crypto provider on startup before creating any HTTP clients (failing to install it causes a runtime panic).
24. **Linux Secret Service or desktop portal absent (new).** Zed's Linux documentation requires the `FileChooser`, `OpenURI`, and `Secret` desktop portals, and `zbus-secret-service-keyring-store` requires a running Secret Service daemon. Minimal window managers, containers, or headless sessions without `xdg-desktop-portal` or GNOME Keyring/KWallet will fail credential storage or file dialogs unless graceful fallback/error handling is implemented.
25. **Windows without a real GPU driver (RDP / VMs) (new).** Zed's Windows documentation requires a DirectX 11 GPU with a current vendor driver and explicitly does not support the Microsoft Basic Display Adapter. Remote Desktop (RDP) sessions and virtual machines without GPU passthrough may fail to create a rendering surface; test under RDP/VM early and surface a clear diagnostic message.
26. **Frequent breaking minor releases in `gpui-kit` (new).** `gpui-kit` shipped minor versions `0.6` through `0.11` in under three months, introducing breaking upstream GPUI API changes, optional feature shifts (`x11` in `0.11.0`), and dependency migrations (`chrono` to `jiff`). Enforce exact pins (`=0.11.0`), upgrade only in deliberate batches, and keep all GPUI types confined to `app-ui`.