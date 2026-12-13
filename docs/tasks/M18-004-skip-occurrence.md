---
id: M18-004
title: Skip this occurrence of a series
phase: M18
status: doing
depends_on: [M18-001]
branch: task/M18-004-skip-occurrence
---

## Goal

A student can cancel one lecture (a holiday) without editing the `.ics` by hand.

## Scope

In: an EXDATE writer in `app-calendar` (byte-preserving like the other edits) and a
"Skip this one" action on a recurring item in the Day list. Out: moving one instance.

## Acceptance criteria

- [ ] Skipping writes one EXDATE and the day disappears; the rest of the series stays.
- [ ] Round-trips through `calcard` unchanged otherwise.

## Log

- 2026-12-13 agent: split from M18-001 so recurrence display ships first.
