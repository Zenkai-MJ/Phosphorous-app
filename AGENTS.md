# Working on Phosphorous

Read [HANDOFF.md](HANDOFF.md) at the start of a task, especially the current state and latest entry. Check `git status -sb` and recent commits for changes since that entry. Preserve unrelated work, including uncommitted edits. The user's current request sets the scope. For a read-only review, leave files and Git history untouched.

## Keep the next session informed

- For each meaningful change, update the current state if needed and add a dated entry to HANDOFF.md, newest first. Include the reason, behavior changed, important files, verification results and any open work. Record failed approaches when they help prevent a repeat. If interrupted, mark work in progress and give the next concrete check.
- Keep past entries intact. Git holds the exact diffs. Group related edits into one entry and give it the same subject as the commit so it can be found with `git log --oneline`. Omit credentials, personal data and raw logs.
- Test the affected workflow. Distinguish preview, automated tests, packaged app and physical device checks. Preserve the audio behavior documented in HANDOFF.md unless the user requests a change.

## Version control

HANDOFF.md is local context. Keep it on this machine and excluded from Git. Never stage it, force-add it, or copy its contents into public documentation. On a fresh clone where it is absent, use Git history and the README for context and create a new ignored local log when needed.

For completed changes, unless the user specifies otherwise, review the diff, stage only the intended source and public documentation, run `git diff --cached --check`, commit and push to the configured GitHub remote. Update the local handoff separately. Verify that the remote branch points to the local commit. Report any unpushed work or failed checks explicitly.

Use the current task branch. For substantial new work starting on main, use a descriptive feature branch and push it with upstream tracking. Keep small fixes and documentation updates on the current branch. Avoid force pushes, automatic merges, releases and unrelated staged changes. If the remote diverged or the destination changed, preserve local work and report what needs reconciling.
