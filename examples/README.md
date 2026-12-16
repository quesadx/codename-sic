# Example vault

`vault/` is a complete pretend vault for trying ksic: 150 notes in 36 folders, a
calendar, templates, daily notes and a drawing. It follows one second-year
student through the fall of 2026 (dates sit around 2026-12-15).

```sh
examples/age-vault.sh                        # back-date notes so the Garden has age
nix develop -c cargo run -p app-ui -- examples/vault
```

Run `age-vault.sh` first: git does not keep modification times, and the Garden colours
plants by last edit. To keep your edits out of git, work on a copy:

```sh
cp -r examples/vault /tmp/ksic-example && examples/age-vault.sh /tmp/ksic-example
nix develop -c cargo run -p app-ui -- /tmp/ksic-example
```

Open `Welcome.md` first; it says where each feature lives.

| Folder | What it is for |
|---|---|
| `Uni/2026-fall/*` | four courses with lectures, assignments and math |
| `Uni/2026-spring/*` | finished courses, resting (pines in the Garden) |
| `Projects/*` | a site, an open-source log and a thesis (plain folders of linked notes) |
| `Daily/`, `Templates/` | daily notes (`ctrl-alt-d`) and note templates |
| `Reading/`, `Journal/`, `Recipes/`, `Travel/`, `Health/`, `Finance/` | everyday folders of mixed age |
| `Archive/`, `Journal/2025`, `Travel/Japan 2025` | very old notes: gray plants, pines |
| `Drawings/` | an SVG drawing and a note that embeds it |
| `calendar/` | one `.ics` per event: weekly lectures, exams, a trip, a yearly birthday, each linked to a note |
| `.ksic/` | per-vault settings, keymap starter and Garden layout |

Checkboxes in the notes are plain Markdown. Event dates are fixed; the weekly lectures
end in December.
