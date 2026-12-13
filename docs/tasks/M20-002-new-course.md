---
id: M20-002
title: New course in one line
phase: M20
status: doing
depends_on: [M18-002, M20-001]
branch: task/M20-002-new-course
---

## Goal

A student sets up a course in one prompt: `Algorithms mon,wed 10:00-11:30 until 2027-05-30`
in `New project` creates the project folder, registers it and writes the linked weekly
event; `Link repository` (M20-001) then offers the repo.

## Context

The plan sketched a multi-step flow (name, repo, timetable). The capture grammar already
carries name and timetable, `New project` already creates and registers, and the repo
picker is one hub action away, so this reuses all three instead of adding a flow.

## Scope

In: `New project` reads a timetable line (a weekday list and/or `until` plus a time) and
writes the event linked to the new folder. A name without one is used verbatim, as now.
Out: a separate New course command, a repo step inside the prompt, a semester folder
(type `Semester/Name`? no: projects live under `Projects/`; unchanged).

## Acceptance criteria

- [ ] The example line creates `Projects/Algorithms`, registers it and writes one weekly
      event linked to it.
- [ ] A plain name still creates just the project.
- [ ] A failed event write names the folder that was created.
- [ ] `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
