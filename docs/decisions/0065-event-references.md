# D-0065: Notes reference events with `event:` links

- Status: accepted
- Date: 2026-12-16
- Task: M40-001

## Context

D-0064 left events linking to notes only. The user asked for the other direction: a note
can point at a calendar event, inserted from the editor's right-click menu.

## Decision

A reference is a plain Markdown link, `[Exam - Wed 16 Dec 14:00](event:UID)`: the label
is the event's title and first occurrence, the UID is percent-escaped so any imported UID
is one destination. The editor's right-click menu gains "Insert event reference" (a
vendor patch beside "Insert math block", listed in `vendor/zorite-editor/PATCH.md`); the
palette command of the same name does the same by keyboard. Both open a palette list of
events, one row per stored event, upcoming first. Enter inserts the link at the caret.
Clicking it opens the event's form in the Calendar on its next (else latest) day; an
event that is gone says so in the note's message line.

The reference is not tracked: the label is a snapshot, a renamed event leaves the old
label, and deleting an event leaves a link that reports it is gone. No index table, no
backlinks from events to notes, no rewrite on edit.

## Consequences

Other Markdown apps show a link that does nothing. The reading view does not open
`event:` links yet. Listing a note's references next to its linked events, or keeping
labels current, would be new tasks.
