# Plan: close the fixable gaps from the 2026-12-13 status review

Status: executed 2026-12-13 except the items waiting on the user (see Progress). Proposed 2026-12-13. Nothing here changes the stack. Task files are cut one
phase ahead, per PLAN.md; this file only fixes scope and order.

## Progress

Done 2026-12-13: **0.1**, **0.2**, **M18-004**, **M18-005**, **M24-001**, **M24-002**,
**M24-003**, **M23-001 to M23-004**, and the word-count measurement (**M23-005**: 0.52 ms p95
at 400 KB, no fix needed).

Deviations, with reasons (each in its task file): the tab replace read stays synchronous
(a no-flash swap needs it; its `shortcut:` stands); ctrl-s is async but the
save-then-quit/close/replace prompt flows still save synchronously; `project_marks`
(tree rebuild) stays on the UI thread; the sleeping-fs gate and a Xephyr walk per M24 item
were not built or run.

User items, settled 2026-12-13 ("assume the best"): 0.3 QUALITY.md header refreshed (kept,
not deleted: the quality round still reads it); 0.4 D-0045/47/48 accepted; 0.5 MIT, `LICENSE`
added; 0.6 `.delta/` (70 GB of clones of old `main`, all in `main`) and four clean stale
worktrees removed, their three unmerged branches kept; D-0053 accepted.

M21-003 done (no new dependency; D-0053 withdrawn). Left: one doc-aware
`/graphify . --update` (`graphify update .` only rebuilds code; not run).

## Fix list

Only gaps with a known, contained fix. Everything else is under "Not fixing".

### Step 0: housekeeping (no new code)

| # | Action | Who |
|---|---|---|
| 0.1 | M22-006 is `done` but uncommitted on `main`. Move it to `task/M22-006-retry-and-state-standard`, run `check.sh`, merge ff-only. | agent |
| 0.2 | PLAN.md: rewrite the status line, add M17 to M22 tables (one row per task, from `scripts/status.sh`). | agent |
| 0.3 | QUALITY.md: header was stale (round 1 narrative, old commit). Refreshed; areas stay `unaudited`. | done |
| 0.4 | Accept or reject D-0045, D-0047, D-0048. Shipped code already depends on them. | user |
| 0.5 | Add `LICENSE` and fill in the PRODUCT "licence TBD" line. All dependencies are permissive, so any permissive licence works. | user picks |
| 0.6 | Prune 3 stale OpenCode worktrees, `../sic-m9-001` and `.delta/` (70 GB, ignored). List each, check it is merged or abandoned, delete only after the user confirms. | user confirms |

### M18/M21 leftovers (task files already exist)

Order: **M18-004, M18-005, M21-003**.

- **M18-004 skip one occurrence.** EXDATE writer in `app-calendar`, byte-preserving like
  the other edits. Day-list action "Skip this one". Proptest: skip then expand never
  yields the skipped date, and nothing else in the file changes.
- **M18-005 recurring reminders.** `reminders.rs` iterates `CalendarFile::occurrences`;
  dedup key becomes `uid|occurrence_start|deadline`. Test: a weekly event fires on week 2
  and not twice.
- **M21-003 image paste.** Start with the half that costs nothing: an image provider so
  existing `![](attachments/x.png)` renders. Then the paste writer. Before adding a
  decoder crate, run `cargo tree -i image` or `png`. If GPUI already pulls one in, depend
  on that exact version. Otherwise it needs an ADR and a licence check. The writer uses
  the existing atomic write and a collision-safe name.

### M23: off the UI thread

All the `shortcut:` comments that say "runs on the UI thread" share one fix, so build
the pattern once and apply it.

- **M23-001 the pattern.** A small helper in `app-ui/src/shell`: background read, then
  an `update` on the UI thread that drops a stale result. "Stale" means the tab id and
  generation no longer match, or the buffer went dirty. `home.rs`, `calendar.rs`,
  `garden.rs` and `palette.rs` already use `background_spawn`, so reuse their guard style.
  Apply it first to the two cheapest sites: the tab replace read (`tabs.rs:576`) and the
  project load read (`projects.rs:790`).
- **M23-002 tree and rename.** `tree.rs:188` reads and `tree.rs:1256` runs the whole-vault
  link rewrite. The rewrite is the worst offender, because it scales with vault size.
  Run it in the background and show a busy state on the tree row. Keep the dirty-buffer
  refusal check on the UI thread, before the spawn.
- **M23-003 task toggle and project git discovery** (`tasks.rs:287`, `projects.rs:396`).
- **M23-004 save.** Last, because it carries the real risk. Snapshot the text and the
  expected on-disk hash on the UI thread, then do the guard read and the atomic write in
  the background. On completion, set `saved` to the snapshot, not the current buffer, so
  edits typed during the save stay dirty. A failed guard still produces the conflict
  copy. Tests: type during a slow save, close during a save, and an external change
  during a save.
- **Gate:** a test fs wrapper that sleeps 200 ms per read shows the UI task still
  processes events during open, rename and save. No data-loss test regresses.
  `check.sh` is green.

### M24: keyboard access

PRODUCT promises keyboard-first. Check whether gpui-kit 0.13 already ships the part
before writing any.

- **M24-001 top menus.** Replace the hand-built panel with the kit's popup menu if it
  has arrow traversal. If not, add up, down, Enter and Escape to the existing panel
  (about 40 lines, same action names).
- **M24-002 sidebar splitter.** A focusable handle with left and right arrow keys
  stepping the width, clamped by the existing min and max.
- **M24-003 calendar Day panel.** A focus handle with up and down over rows and Enter to
  open. This is the largest of the three, so do it last. Reuse the Tasks tab's row
  focus code if it has any.
- **Gate:** each item is reachable and operable with no pointer, shown by an app-ui
  test per item plus one Xephyr walk. Record the walk, or the skip, in the Result.

### Measure first, fix only if it fails

- **Per-frame word count** (`mod.rs:1323`) does `editor.text()` plus a string compare on
  every painted frame. Run the 400 KB typing spike. If p95 is over 50 ms, replace the
  compare with a revision counter from the editor and recount only on change. If it
  passes, delete the "upgrade if" worry from the comment and log the number.

## Not fixing (and why)

| Item | Reason |
|---|---|
| Drag to move or resize events (M18-003) | Cut by design; high hit-test cost for the gain. |
| Size and mtime collision in the index | Needs a tool that restores mtimes and keeps the size. A content hash adds a read per note per scan. Leave the shortcut. |
| One fixed calendar collection | Nothing asks for a second collection. Add one when something does. |
| Event capture limited to one day | Multi-day events already work through the event form. Not worth parser grammar yet. |
| Whole-tree rebuild and per-pane rebuild | Measured fine (RAM.md, 5,000 notes). Revisit only if the M23 gate shows it. |
| `line_scale` mirror, window max size, 32 px tabs | Upstream (zorite, GPUI, gpui-kit) owns the fix. Re-check on the next bump. |
| Google Drive ETag, non-UTF-8 names, `.gitignore` filtering, frontmatter closers | Dormant code, or no real vault hits them. |

## Order

0.1 first, then 0.2 to 0.6 in parallel with M18-004. Then M18-005, M21-003, M23-001 to
M23-004, M24-001 to M24-003, and the word-count measurement alongside M23.

One task per branch and worktree, and `check.sh` before every merge, per AGENTS.md.
Run `/graphify . --update` after the doc edits.
