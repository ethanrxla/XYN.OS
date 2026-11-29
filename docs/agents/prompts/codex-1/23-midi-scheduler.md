Effort: high (block E, prompts 20, 22 and 23)

# 23: Real-time MIDI event scheduler (docs/03-daw.md transport, docs/05-audio.md)

Branch: `codex/c1-midi-sched`, from 22's branch. New crate `crates/xyn-midi-sched`.

Turn tick-based note and controller events into sample-timestamped events per audio block, safe to run on the audio thread. This is the part of "MIDI timing unproven" that can be proven without a device.

- Input is events at 960 PPQ, the same as `xyn-midi-file`, plus a crate-owned tempo map of constant-tempo segments with meter changes. Don't depend on `xyn-model`; note in the README that an adapter maps Codex 2's tempo map later.
- `process_block(start_frame, frames, out)` fills a caller-provided, preallocated buffer with events and their sample offsets inside the block.
- Transport: play, stop, seek, and a loop region.
- Never leave a note hanging. Stop, seek and the loop wrap emit note-offs for every sounding note, in the same block.
- Events at the same tick come out in a stable order (note-offs before note-ons at the same sample).
- All storage is fixed at construction, with a stated event capacity. On overflow, count and drop new note-ons, never note-offs, and report the count.
- `process_block` never allocates, locks or makes syscalls. Prove it with an allocation-counting test.
- Ticks convert to samples with exact integer or rational maths, so no drift builds up over a long song. Seek is O(log n) over the events.

Done when tests cover:

- Sample positions across tempo changes matching the closed-form answer.
- Block-size invariance.
- No drift after a long song (for example 24 hours at 48 kHz).
- Loop wraps with notes spanning the loop point.
- Seek and stop releasing every sounding note.
- Same-tick ordering.
- The overflow policy.
- The zero-allocation block call.
