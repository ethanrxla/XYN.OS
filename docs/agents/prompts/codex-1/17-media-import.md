Effort: high (block A, prompts 15a, 16 and 17)

# 17: Audio import, asset hashing and the waveform cache (docs/03-daw.md P0 WAV import)

Branch: `codex/c1-media`, from 16's branch. New crate `crates/xyn-media`. Nothing here runs on the audio thread.

- Decode WAV, AIFF and FLAC (MP3 and Ogg Vorbis if the same library covers them) with a well-known decoder such as `symphonia`, after checking its licence against AGPL-3.0-or-later. Read format, channels, sample rate, bit depth and length. Return a structured error for corrupt, truncated, empty or unsupported files; never panic.
- A streaming SHA-256 of the file contents, so a project can reference an asset by hash (Codex 2's asset registry uses this later; don't edit its crates).
- A waveform peak cache decoupled from the engine: min/max pairs per channel at several zoom levels (for example 256, 1024 and 4096 frames per point), built in one pass in O(frames), stored in a small versioned file keyed by the asset hash, written atomically and rebuilt when the version or hash doesn't match.
- Bound memory: decode and build peaks in chunks, never the whole file at once.

Done when: tests write their own fixtures (generated tones in a temp dir, no downloads) and cover each format the decoder supports, corrupt and truncated files, hash stability, the peaks matching a brute-force reference, cache invalidation on version and hash changes, and a large generated file processed within a stated memory bound.
