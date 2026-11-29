Effort: medium (block B, prompts 15b, 18 and 19)

# 19: MIDI file import and export (docs/03-daw.md P0 MIDI import, P1 export)

Branch: `codex/c1-midi-file`, from 18's branch. New crate `crates/xyn-midi-file`.

- Read Standard MIDI Files, type 0 and 1, with a well-known crate such as `midly` (check the licence). Produce a neutral note list (pitch, velocity, channel, start and length in ticks rescaled to 960 PPQ) plus tempo and meter events, per track. Pair note-on and note-off correctly, including note-on with velocity 0 and overlapping notes of the same pitch.
- Write the same neutral form back out as a type 1 file.
- Keep it independent of `xyn-model`, so Codex 2's pattern routes can use it later without this crate depending on theirs.
- Structured errors for malformed or truncated files, and bounds on track count, event count and running-status abuse.

Done when: tests build their own files in memory and cover type 0 and 1, PPQ rescaling with the rounding rule documented, the note pairing cases above, tempo and meter events, a write and read round trip, and malformed inputs.
