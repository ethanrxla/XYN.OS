# 04: Channel clone and clone-except (T06)

Branch: `codex/c1-clone`, from 03's branch.

Add `track.clone` with `sourceTrackId`, `newTrackId`, a caller-supplied map or generator for new instance IDs, and optional `exceptInstanceIds`. The clone gets new track and instance IDs, copied gain, arm off, copied parameters and chain order, and keeps the source's outgoing bus routes, but does not duplicate physical device inputs (docs/04 rules for `channel3 = channel2` and `.except(...)`). One undo record.

Done when: a T06 test clones a channel with two effects, removes the compressor from the copy, and shows the original unchanged, unique IDs on the copy, and undo/redo restoring both.
