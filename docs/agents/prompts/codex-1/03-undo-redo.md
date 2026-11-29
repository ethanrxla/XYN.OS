# 03: Undo/redo and track removal

Branch: `codex/c1-undo-redo`, from 02's branch.

1. Add `track.remove` (rejects while routes still target the track or its plugins, like `fx.remove`).
2. Undo/redo as a bounded stack of reversible records, one record per command or per transaction. A new edit clears redo. Repeated `track.set gainDb` or `fx.setParam` on the same target within one gesture coalesce into one record (define "gesture" explicitly, for example an optional `gestureId`).
3. Add `project.undo` and `project.redo` routes and expose undo and redo depth in `project.get`. Undo of a removal restores the same IDs.

Done when: tests cover undo/redo for every mutating route, redo clearing, coalescing, the depth bound, and removal round-trips.
