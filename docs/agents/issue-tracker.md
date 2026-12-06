# Issue tracker: GitHub

Issues and specs for this repo live as GitHub issues. Use the `gh` CLI for all operations.

## Conventions

- **Create an issue**: `gh issue create --title "..." --body "..."`.
- **Read an issue**: `gh issue view <number> --json number,title,body,labels,comments`.
- **List issues**: `gh issue list --state open --json number,title,body,labels,comments`.
- **Comment**: `gh issue comment <number> --body "..."`.
- **Labels**: `gh issue edit <number> --add-label "..."` / `--remove-label "..."`.
- **Close**: comment the explanation, then `gh issue close <number>`.
- **Sub-issue**: `gh issue create --parent <parent> ...` (`gh` 2.94+); otherwise put `Part of #<parent>` at the top.
- **Blocking**: `--blocked-by <n>` / `--add-blocked-by <n>` (`gh` 2.94+); otherwise `Blocked by: #<n>`.

Infer the repo from `git remote -v`; `gh` does this inside a clone. File issues only into `bl1nk-bot/bl1z`.

## Pull requests as a triage surface

**PRs as a request surface: no.**

## When a skill says "publish to the issue tracker"

Create a GitHub issue.

## When a skill says "fetch the relevant ticket"

Read it with `gh issue view`.
