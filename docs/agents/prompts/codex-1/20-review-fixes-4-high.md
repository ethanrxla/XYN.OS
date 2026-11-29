Effort: high (block E, prompts 20, 22 and 23)

# 20: Devin review fixes for PRs #25, #26, #27 and #28

Fix each item on the branch that owns its code, commit each fix with its test, then merge that branch forward through the rest of the stack: `codex/c1-meter` → `codex/c1-media` → `codex/c1-media-export` → `codex/c1-midi-file`. Never rebase or force-push. Each test must fail before its fix and pass after. Claude checked every item below against the code and, for the two library items, against the Symphonia 0.6.1 and Midly 0.5.3 sources.

## First: merge main into the stack

Ethan merged #5 to #20 into `main` on 2026-11-29, so `main` now has the Control API chain and 15b. `codex/c1-meter` (PR #25) branched before that and now conflicts with `main` in `Cargo.lock` and `docs/agents/codex-1.md`. Before the fixes below, merge `origin/main` into `codex/c1-meter`, then merge forward into `c1-media`, `c1-media-export` and `c1-midi-file`. Push each branch after its checks pass.

- `Cargo.lock`: take `main`'s file, then run `cargo build --workspace --locked` (drop `--locked` once if it refuses) so the lock gains only this stack's crates and their dependencies. Don't upgrade anything else.
- `docs/agents/codex-1.md`: keep both sides' entries in date order.

Never rebase or force-push.

## On `codex/c1-media` (PR #26)

1. Untagged VBR MP3 loses its tail on import (red; `audio.rs` `decode`). With no Xing, Info or VBRI header, Symphonia's MP3 demuxer sets `track.num_frames` from a bitrate estimate of the first frames and builds every packet with `trimmed_dur` against it, so gapless trimming silently drops audio past the estimate. `decode` skips the empty packets, and the length check is off for this case, so import and the waveform cache both succeed short. Fix: when the frame count does not come from a real Xing, Info or VBRI header, don't let the estimate trim audio (disable gapless for that stream, or clear the estimate before decoding). Keep trimming when real delay and padding exist. Test: an untagged VBR fixture whose opening bitrate is above its average (generate it with the FFmpeg fixture path, nothing committed); assert the exact decoded frame count and the cached waveform's frame count.

2. Truncated VBRI MP3 imports (`audio.rs` `decode`, `mp3.rs` `check_extent`). VBRI declares a frame count but no delay or padding, so `expected` is `None` and a copy missing whole final frames passes. Fix: record whether the count came from a real Xing, Info or VBRI header instead of using the gapless fields as a proxy, and compare declared against decoded counts for tagged files. Never use a bitrate estimate as a truncation check. Test: a VBRI file with its last whole frame removed returns `Truncated`.

3. Appended ID3v2.4 tag rejects a valid MP3 (`mp3.rs` `check_extent`). A tag placed after the audio, with its `3DI` footer at the end of the file, is scanned as an MPEG frame and fails sync. Fix: detect the footer, check its synchsafe size against the matching `ID3` header, and shrink the audio extent. Test: a valid appended tag imports, and a partial MPEG frame followed by an appended tag still returns `Truncated`.

## On `codex/c1-media-export` (PR #27)

4. Float WAV header is incomplete (`wav.rs` `finish` and `export_wav`). Float32 writes format tag 3 in a 16-byte `fmt ` chunk with no `fact` chunk. Fix: an encoding-specific header. For tag 3, an 18-byte `fmt ` chunk with an extension size of 0, then a `fact` chunk holding the total frame count including the silent tail. Use the chosen header size in the RIFF size and the size limit. Test the chunk bytes directly, not only by decoding.

5. Dither lifts negative clips (`wav.rs` `write`). A sample below -1.0 is clamped to -1.0 and then dithered, so it can round to one code above the integer minimum, while the positive side saturates. Fix: saturate out-of-range samples of either sign without adding dither. Test: with dither on, -1.5 lands on the minimum and 1.5 on the maximum, at 16 and 24 bit.

## On `codex/c1-meter` (PR #25)

6. Final loudness is stale (`lib.rs` `finish`). Momentary and short-term loudness are only queried on 100 ms ticks, and `finish` only flushes the true-peak tail, so audio in the last partial interval is missing from the final reading. Fix: in `finish`, query momentary and short-term again at the real end of input when their windows are full. Keep live publishing on the 100 ms cadence and integrated gating on whole 100 ms steps. Test: 3 s of silence then 50 ms of tone at 48 kHz, finished between ticks; both readings are above negative infinity.

## On `codex/c1-midi-file` (PR #28)

7. Round trips shorten tracks (red; `lib.rs` `Track`, `read`, `encode_track`). The end-of-track tick defines a track's length for looping, but `Track` has no field for it, so export ends at the last retained event and drops a trailing rest. Fix: add an end tick to `Track` (rounded to 960 PPQ like other ticks), set it on import, and on export write the end-of-track event at that tick. A track built without one keeps deriving it from its last event. Reject an end before any event, and keep the four-byte VLQ limit on the final delta. Tests: a one-bar 4/4 loop ending at tick 3840 whose last note ends at 2880 round-trips to 3840, and a silent track with a nonzero length keeps it.

8. Short tempo and meter events vanish (`lib.rs` `read`). Midly returns `MetaMessage::Unknown(0x51 | 0x58, _)` when a tempo payload is under 3 bytes or a time-signature payload under 4, and `read` ignores it. Fix: return `Malformed` for those two cases. Test both.

Done when: each test fails before its fix and passes after, every branch in the stack has the fixes merged forward, and fmt, clippy with `-D warnings` and `cargo test --workspace --locked` pass on each branch. Push all four branches. Log as chain 20 in `docs/agents/codex-1.md` on `codex/c1-midi-file`, with `scripts/check` marked "pending: Claude runs scripts/check". Then stop.
