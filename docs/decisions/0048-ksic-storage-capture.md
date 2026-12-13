# D-0048: Everything ksic remembers lives in `.ksic/`; capture routes to a note

- Status: accepted (2026-12-13, shipped code depends on it)
- Date: 2026-12-12
- Task: M15-002
- Amends: D-0013, D-0016, D-0038, DESIGN ".ksic/ is disposable"

## Context

"Things ksic remembers" live in four places: a marker file in each project folder, the
capture target as a hardcoded `Inbox.md` (in `shell/mod.rs:109` and `shell/rows.rs:187`),
settings and keymap in the config directory, and layout in `.ksic/`. The per-folder
`Inbox.md` that capture creates dirties repositories. DESIGN says to delete every `.ksic/`
file and lose nothing, which stops being true once a registry exists (D-0046).

## Decision

- **User files stay user files:** notes are `.md`; events stay `calendar/*.ics` (kept,
  hidden from the tree, Garden, search and tab titles; moving them into `.ksic/` risks
  losing them to an ignore rule). The SQLite index stays a rebuildable cache outside the
  vault and is untouched.
- **Everything else is JSON in `<vault>/.ksic/`:** `settings.json` (vault settings,
  including `inbox`), `keymap.json`, `projects.json` (D-0046) and `workspace.json` (tabs,
  filters, layout). Only `workspace.json` is disposable. ksic writes `.ksic/.gitignore`
  containing `workspace.json`, so the durable files commit with the vault.
- **ksic never writes marker or metadata files inside a user's project folder, and
  capture and New task write nothing inside a repo.** The one file it may create in a
  non-repo project is a `Tasks.md` the user asked for with **New task**. Notes the user
  creates with **New note** are theirs, repo or not.
- **File rules:** atomic writes (temp file, sync, rename); hand edits tolerated;
  unreadable means defaults and a visible warning; a file that fails to parse is never
  overwritten.
- **Read-through fallback.** A vault without `.ksic/settings.json` or `keymap.json` reads
  the old config-directory file, so existing users keep their bindings. The old files are
  never deleted or moved. Only what exists before a vault is open stays in the config
  directory: the recent-vaults list. Secrets stay in the OS keyring (D-0032), never in
  files.
- **Capture routing, one sentence:** the note you are in; else the project hub's
  `Tasks.md`; else the vault inbox. The note is the active note tab only; on a view tab
  it is the inbox. A note or hub inside a repo routes to the inbox and the prompt says
  so. The prompt shows its target (`Add to Week 3`).
- **The vault inbox is a setting:** `settings.json` → `"inbox": "Inbox.md"`, vault
  relative, any note, created on first use; both hardcoded sites read it, and the palette
  gains **Open inbox**. A task row hides its source note only when it is the inbox.
- **Per-folder `Inbox.md` is no longer created.** Existing ones stay as ordinary notes
  and their tasks still count.
- **Unsaved active note:** capture saves it first through the normal save path and
  refuses, with the error under the prompt, if that fails. Safety as before: refuse when
  the file changed between read and write; errors keep the typed text.
- **Cut, so it does not creep back:** a `projects.json` `capture` key, sibling inbox
  notes, extra project-membership rules.

## Consequences

Moving to a new machine is moving the folder; the repository stays clean. A user who
ignores all of `.ksic/` loses settings, keymap and registry, though repos re-detect from
`.git`, so the real loss is manual registrations and descriptions; DESIGN documents which
files are durable. A new vault starts without the user's bindings unless the old file
exists.

shortcut: capture appends to the file, not the editor buffer; upgrade to buffer insertion
if saving mid-edit proves annoying. shortcut: keymap and settings are per vault; upgrade
to a global layer under the vault one if per-vault keymaps annoy people.
