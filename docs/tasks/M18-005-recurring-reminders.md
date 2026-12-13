---
id: M18-005
title: Reminders for every occurrence
phase: M18
status: doing
depends_on: [M18-001]
branch: task/M18-005-recurring-reminders
---

## Goal

An alarm on a weekly lecture fires every week, not only for the stored first occurrence.

## Context

`app-ui/src/reminders.rs` reads stored events; M18-001 left it untouched.

## Acceptance criteria

- [ ] Reminders use `CalendarFile::occurrences` for recurring events.
- [ ] Dedup keys include the occurrence start (today `uid|deadline`).

## Log

- 2026-12-13 agent: filed from M18-001.
