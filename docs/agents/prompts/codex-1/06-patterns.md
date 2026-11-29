# 06: Patterns and clips (model only)

Branch: `codex/c1-patterns`, from 05's branch.

Add a pattern model and routes from the contract: `pattern.create`, `pattern.setSteps` (16-step default, configurable length, velocity per step), `pattern.setNotes` (start and length in ticks at a fixed PPQ, pitch, velocity), and `clip.place` (pattern reference at a bar or tick position on a track). Use integer ticks, never floats, for musical time. Validate overlaps and bounds. All routes undoable and saved by 05's format (bump the schema version with a migration test).

Done when: a test builds a 16-step kick pattern, places it twice on a track, saves, reopens and gets identical state (the model half of T08).
