# 05: Project save and open (T13, model side)

Branch: `codex/c1-persistence`, from 04's branch.

Add `project.save` and `project.open` for the in-memory model: a versioned JSON project file with a schema version, atomic write (temp file in the same directory, fsync, rename), and a refusal to write outside an allowed project root (no `..`, no symlink escape). `open` validates everything before replacing the session state and clears undo history. Simulate a crash between write and rename in a test and show the previous file survives. Keep file IO off any audio path and behind a small trait so tests can use a temp dir.

Done when: save/open round-trips a project with tracks, effects, parameters and routes; corrupt, future-version and path-escape inputs are rejected with structured errors; the crash test passes.
