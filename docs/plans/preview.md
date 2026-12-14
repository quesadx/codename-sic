# Plan: ship a preview of ksic

Status: done 2026-12-14 except publishing (M30-005 waits on the user's go-ahead). Was proposed 2026-12-14. Nothing here changes the stack (AGENTS.md rules apply). Task files
are cut one phase ahead, per PLAN.md; this file fixes scope and order only.

## Goal

A stranger can install ksic, open a vault of Markdown notes, and use notes, tasks, calendar
and projects for a week without losing data or hitting a dead end. "Preview" means: honest
about what is missing, safe with their files, not feature-complete.

## Preview bar (the gate)

1. No data loss: notes, tasks and events survive save, rename, delete, external edits and a
   crash. Every destructive action is recoverable or asks first.
2. No dead ends: every palette command, menu row and keybinding does something or is gone.
3. Clean first run: a new user picks a folder and reaches Home with nothing broken.
4. Installable: Nix (`nix run`, `nix profile install`, `install.sh`) works from a clean clone.
5. Honest docs: README and the release note state what works and what is deferred, for
   public readers.
6. `nix develop -c ./scripts/check.sh` green; one Xephyr walk of the first-run path
   recorded (or the skip recorded, per AGENTS.md).

## Step 0: close what is already built

| # | Action |
|---|---|
| 0.1 | M29-001 and M29-003: commits landed (`50b8864`, `709ddbe`) but both task files still say `doing`. Check each acceptance box against the code, run `check.sh`, set `done` with a Result, merge ff-only. If a box is not met, finish it. |
| 0.2 | Refresh the PLAN.md status line and add M28/M29 rows (derive from `scripts/status.sh`). |

## Step 1: finish the open tasks (order = risk to user data first)

| Order | Task | Why it gates the preview |
|---|---|---|
| 1 | M29-004 Notes safety, links, live editor dead ends | Caret trap in live mode, `#tag` click creating `tag.md`, clean tabs not reloading on disk change, wrong-tab context menu. All are notes-user dead ends or silent surprises. |
| 2 | M29-005 Settings, window and app basics | Settings files that cannot open, unreported config mistakes, no About, no window title/size memory, project removal without a prompt. A preview without these feels unfinished. |
| 3 | M29-002 Calendar time zones, location and notes | The grid and reminders disagree on imported `TZID`/UTC events. That is a correctness bug, not polish. |
| 4 | M28-002 Backlinks panel after cold start | Small; visible on first use. |

Each follows the AGENTS.md task workflow (branch, log, Result, check, ff-only merge).
Do not widen scope; new findings become new task files.

## Step 2: preview-specific work (new tasks, cut as M30)

These are not in any task file yet. Cut one file each. The user settled scope on
2026-12-14: all five stay, distribution is Nix only, audience is a public GitHub release,
and no deferred feature joins the preview.

| # | Task | Scope |
|---|---|---|
| M30-001 | Clean-vault walk | In a fresh empty vault and in a copy of a real one: first run, new note/folder, task capture, event capture, project add, search, rename with links, delete and undo, quit with a dirty tab. Record in a Result what was seen. File every failure as a task; fix only blockers. |
| M30-002 | Crash and data-safety pass | Kill the process mid-save and mid-rename; confirm no truncated file (atomic writes) and no lost dirty buffer without a prompt. Check a panic leaves a readable log in the logging dir, not a silent exit. |
| M30-003 | Large and odd vaults | Open a vault with thousands of notes, non-UTF-8 or CRLF files, symlinks, a read-only file and a note with broken frontmatter. None may crash, hang the UI or rewrite the file unprompted. |
| M30-004 | Nix install check | Decided 2026-12-14: Nix only, no tarball. From a clean clone, prove `nix run .# -- <vault>`, `nix profile install .#` and `./scripts/install.sh` (install, update, uninstall) work, and the desktop entry and icon land. Fix README steps that are wrong. No CI release job. |
| M30-005 | Public release | Decided 2026-12-14: public GitHub release. Set a preview version (e.g. `0.1.0-preview`) and show it in About (M29-005); add a "Preview" section to `docs/RELEASE.md`; README gets a short pitch, a screenshot, install steps, a "Known limits" list from Deferred below and a note that it is a preview; add an issue template (bug: version, OS, steps; no vault contents); confirm `LICENSE` and `deny.toml` licence check pass; confirm no secrets or telemetry in the tree; tag and publish the GitHub release only after the user approves. |

## Deferred (do not build for the preview; list in README)

Remote sync (WebDAV/Nextcloud, Google Drive, CalDAV; D-0034), HTML/ICS/CSV/PDF/DOCX export,
updater, AppImage and platform installers, accessibility/performance hardening, editor
splits, graph view, mobile, plugins.

## Order and parallelism

0 first (sequential). Steps 1.1 to 1.4 touch different files (`app-ui` editor/tabs, settings
and window, calendar, sidebar panel): run them in separate worktrees, one task each, never two
agents in one tree. M30-001 to M30-003 run after Step 1 merges, since they test the merged
result. M30-004 and M30-005 run last.

## Done when

All Step 0 and Step 1 tasks are `done`, M30 tasks are `done` or explicitly dropped, the
preview bar above holds, and PLAN.md says so. After merging doc changes run
`/graphify . --update` (AGENTS.md).

## Caveat

Built from `status.sh`, PLAN.md and the task files on 2026-12-14. The app was not built or run
for this plan, and the M29-001/M29-003 completion claims are unchecked.

Outward-facing steps (tagging, publishing the GitHub release, pushing the screenshot) need
the user's explicit go-ahead at that moment; this plan does not pre-approve them.
