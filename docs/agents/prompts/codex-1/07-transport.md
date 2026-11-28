# 07: Transport routes against the mock engine

Branch: `codex/c1-transport`, from 06's branch.

Add `transport.play`, `transport.stop`, `transport.record`, `transport.seek` and `transport.setTempo`. The session reports transport state only after the engine acknowledges it (never optimistic, per docs/03 and docs/13). Extend `EngineControl` and the mock with acknowledgement and failure cases. Transport commands are side effects: not undoable and not allowed inside a transaction. Record refuses with a clear error when no track is armed.

Done when: tests cover acknowledged and refused transport changes, seek bounds, tempo validation, and that undo skips transport.
