Effort: xhigh (block A, prompts 15 and 16)

# 16: Command journal, crash recovery and project lock (docs/07-runtime.md, T13)

Branch: `codex/c2-journal`, from 15's branch.

- An append-only journal of applied edits since the last save, beside the project file, written off any audio path. Each entry has the revision, the edit and a checksum. Choose and document the fsync policy (for example per edit, or batched with a bound on what can be lost).
- On open, if a journal is newer than the saved file, validate every entry and replay it onto the saved state to reach the last good revision. A torn or corrupt tail is cut at the last valid entry and reported, never applied. Save clears the journal after the atomic rename succeeds.
- A project lock so only one session writes a project. A second writer gets a clear error and may open read-only. Detect stale locks (dead process, other boot) and require an explicit takeover.
- No data from a journal is executed as code.

Done when: tests cover replay after a simulated crash at several points, a torn tail, a corrupt middle entry (stop and report, don't skip past it), journal cleared after save, a second writer refused, read-only open, and stale-lock takeover.
