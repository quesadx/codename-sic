---
tags: [reference, git]
created: 2026-02-20
---


# Git cheat sheet

```sh
git status -sb                 # short status
git switch -c feature/x        # new branch
git add -p                     # stage hunks
git commit -m "message"
git rebase -i HEAD~3           # tidy up
git log --oneline --graph --decorate -20
git stash push -m "wip"
```

Never rewrite published history.
