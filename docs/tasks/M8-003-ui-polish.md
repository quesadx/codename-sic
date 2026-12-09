---
id: M8-003
title: UI polish pass
phase: M8
status: doing
depends_on: []
branch: task/M8-003-ui-polish
---

## Goal

One pass over every `app-ui` surface that makes flow, consistency, looks and UX match
[docs/DESIGN.md](../DESIGN.md) and feel finished: top bar, sidebar, tabs, editor,
preview, project dashboard, calendar, reminders, palette, menus/dialogs, empty states
and status bar. Fix shared causes first, then per-site spillover. No new dependency, no
GPUI outside `app-ui`, no keybinding, design-token or product-behavior change without
asking.

This task is orthogonal to M8-002 (tab safety): it does not change tab ownership, save
or quit rules.

## Context

- Audit run on `main @ a9f585c`, 2026-12-08, with the app under X11
  (`env -u WAYLAND_DISPLAY`, `xdotool`, ImageMagick). Evidence screenshots:
  `/tmp/opencode/polish-*.png`; the 120% zoom run uses `/tmp/opencode/final-vault`.
- The design world is Operate: flat solid fills, 1px hairlines, no radius or shadows,
  one accent, 14/12px type, 26px rows, 34px bars.
- `TabBar`, `Command`, `Button` and `Input` come from the pinned `gpui-kit 0.11.0`;
  theme radius/shadow overrides already make them square. Where the kit's fixed row
  height differs from a sidebar row, that is accepted as a popover/list distinction.

## Findings (ranked by user impact)

| # | Surface | Finding | Evidence |
|---|---|---|---|
| 1 | Preview | YAML frontmatter renders as content: a horizontal rule, then `title: …` as a setext H2. The preview should read the note body, not its file envelope. | `app-ui/src/shell.rs:705` (`sync_preview`), `shell.rs:5483` (`TextView::markdown`); screenshot `polish-preview.png` |
| 2 | Palette | Search status and prompt errors (`2 matches`, `capture-message`, `new-note-message`, `ics-message`) are siblings of the `Command` panel, so they float on the dimmed backdrop with no popover fill or border. | `shell.rs:5979-6013`; screenshot `polish-search.png` |
| 3 | Project dashboard | Commit rows wrap to two lines; five commits push `Tasks` below the fold and the dashboard reads as a wall of text. | `shell.rs:5107-5122`; screenshots `polish-project-open.png`, `polish-project-timeline.png` |
| 4 | Project list | The row detail is `active · 2 owners`; at the default 248px sidebar it squeezes the title to `sic worksp…` even though the title is the row's key. Owners are already shown in the dashboard. | `shell.rs:6977-7015`; screenshot `polish-projects.png` |
| 5 | Sidebar panes | Notes, Tasks, Agenda, Links and the project list have no visible key path. Tasks/Agenda also ignore Escape, while Links/Projects return to Notes, so keyboard users hit a dead end. DESIGN requires a muted hint line per surface. | `shell.rs:4119-4122` (body), `shell.rs:6129-6210` (keys); screenshots `polish-tasks.png`, `polish-agenda.png` |
| 6 | Palette focus | Closing the quick switcher/search always focuses the shell, even when it was opened from the editor; typing afterwards does nothing until the editor is clicked again. | `shell.rs:3586-3590` (`close_palette`) |
| 7 | Note list | A long directory is `flex_none`, so it can consume the row and leave no width for the file name. | `shell.rs:7060-7097` |
| 8 | Calendar month | The weekday header uses `px_2` and `gap_1`, while the 42 day cells are a gapless bordered grid; labels drift off their columns. | `shell.rs:4702-4711` |
| 9 | Calendar month | `+N more` is plain text; hidden events have no path even though the week view can show them. | `shell.rs:4843-4850`; screenshot `polish-calendar-month.png` |
| 10 | Calendar status | The status bar says `Calendar` instead of counting events, unlike every other pane. | `shell.rs:6021-6023` |
| 11 | Calendar hint | The hint omits the existing `m`/`w` (month/week), `t` (today) and `esc` (close) keys, so the visible path is incomplete. | `shell.rs:4457`, `shell.rs:2131-2149` |
| 12 | Event form | No visible `enter save · esc cancel` path. | `shell.rs:2516-2645` |
| 13 | Timeline | Month labels are ISO (`2026-12`) and the dashboard hint never mentions the arrow-key month shift or Enter. | `shell.rs:5342`, `shell.rs:4950`; screenshot `polish-project-timeline.png` |
| 14 | Quick switcher | Paths render in one colour; the note list and tabs already use muted directory + text file name. | `shell.rs:5817-5821` |
| 15 | Commands | `Switch to note mode` is inconsistent with the `Notes` pane label used by the View menu. | `shell.rs:84` |

Accepted as-is (no change): the event form dims the calendar pane only; switching panes
while a draft exists is intentional and tested. Popover rows use the kit's 32px height.
`[ ]`/`[x]` task markers and the recurrence `↻` are text data, not control icons.

## Scope

In:

- Shared helpers first: strip a leading YAML frontmatter block for preview only; keep
  the editor bytes, save path and word/character counts untouched. Add a small
  `pane_hint` helper for the muted sidebar hint line.
- Palette: move status and prompt errors into `Command::footer` so they sit inside the
  bordered popover; keep the existing test-support ids. Remember whether the palette was
  opened from the editor and return focus there on close.
- Sidebar: one muted 12px hint line per pane above the bottom edge, with a top hairline;
  hide it while the calendar replaces the content. Escape from Tasks/Agenda returns to
  Notes, matching Links/Projects.
- Note list: let the directory shrink and truncate so the file name keeps room; render
  quick-switcher paths with a muted directory and text file name.
- Project dashboard: truncate each repo path, status and commit to one line; keep the
  full text in the aria label. Project rows show the status only; owners stay in the
  dashboard. Timeline months use `Dec 2026` and the hint names the arrow keys.
- Calendar: align the weekday header with the day grid; make `+N more` select the day
  and switch to Week; count events in the status bar; add `m/w`, `t`, `esc` to the hint
  and handle Escape; add `enter save · esc cancel` to the event form.
- Copy: `Switch to note mode` -> `Show notes`.

Out:

- New keybindings, changed DESIGN.md values, calendar feature work, a custom palette,
  board/timeline redesign, tab behavior, save/quit rules, dependency changes.
- The event form stays scoped to the calendar pane; its pane-switch behavior is
  deliberate.

## Acceptance criteria

- [ ] Preview hides a leading YAML frontmatter block and still follows unsaved edits;
      raw mode and saved bytes are unchanged.
- [ ] Palette status/errors render inside the popover; closing a palette opened from the
      editor returns focus to that editor.
- [ ] Every sidebar pane shows a muted key hint; Escape from Tasks/Agenda returns to
      Notes.
- [ ] Project dashboard commits are one line and Tasks is reachable without scrolling
      through wrapped commits; project rows show the title, not `sic worksp…`.
- [ ] Calendar weekday labels sit on the day grid; `+N more` opens the week for that
      day; the status bar counts events; Escape closes the calendar; the hint names the
      existing m/w/t keys.
- [ ] No new dependency, no GPUI outside `app-ui`, no DESIGN.md/keybinding change.
- [ ] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh`
      pass, with X11 evidence recorded.

## Verification

```
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m8-003-config \
  env -u WAYLAND_DISPLAY nix develop -c cargo run -p app-ui -- /tmp/opencode/final-vault
nix develop -c ./scripts/check.sh
```

Record: preview without frontmatter, palette footer, palette cancel returning to the
editor, sidebar hints, Tasks Escape, project commits in one line, project row title,
calendar weekday alignment, `+N more` -> Week, status event count, calendar Escape, and
the event-form hint. Capture X11 screenshots under `/tmp/opencode/sic-m8-003-*.png`.

## Log

- 2026-12-08 agent: branch `task/M8-003-ui-polish`; audit completed on `main @ a9f585c`.
  Findings ranked above; no new feature tasks needed. Scope starts with the preview and
  palette shared causes.
