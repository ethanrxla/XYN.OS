# Codex 1

Codex 1 owns the XYN OS Control API in `xyn-protocol` and `xyn-control` on `codex/c1-control-api` from `main`. Ethan assigned the MacBook role and approved implementation and testing in Codex Cloud for this session.

- Claude cloud A owns the NixOS flake, PipeWire/musnix, VM tests and CI.
- Claude cloud B owns the Maolan spike on `claude/d04-maolan-spike`.
- Codex 2 and 3 are unassigned.

The agent-memory MCP connection and skill are unavailable in this session. Sync these notes when the connection returns.

## Control API v1 draft

Preserve the existing envelope. Decode command arguments at the session boundary. Use stable IDs and represent device, track, plugin input and sidechain endpoints explicitly. Plugin instances have one owning track. Parameter values are normalized. The engine spike remains independent.

Open questions for review include RXLA parameter ID discovery, bus numbering and the engine's audio-boundary acknowledgment contract.

The draft includes eleven routes and an MCP 2025-06-18 stdio bridge. The native service uses one bounded request/response per Unix connection. The adapter confirms application before the session publishes a new revision. Adapter handoff uses fixed-capacity command and acknowledgment queues from `rtrb` 0.3.6 (MIT option).

Verified on Codex Cloud with Rust 1.99.1. Formatting, Clippy, build and 16 tests passed. Full `scripts/check` needs Nix. No native audio or RXLA plugin was exercised.

The remote branch exists. Draft PR creation is blocked by an HTTP 403 from the cloud proxy for `api.github.com`. There is no PR number yet.

Effect chain edits retain stable instance IDs and use zero-based processing slots. Bypass preserves instance state and routes. Removal rejects connected plugin inputs and sidechains so clients can explicitly unpatch them first.

### Chain 16 done

- Branch `codex/c1-meter`, based on `main` at `dae105b`. Implementation `1d0e824` in `crates/xyn-meter` and Cargo.lock. Related acceptance targets are DAW-02 (mixer and export) and AUD-01 (real-time audio boundary).
- Interleaved mono/stereo metering at 44.1, 48 and 96 kHz supplies held sample peak, sliding RMS, count at or above full scale, cumulative 4x true peak and momentary, short-term and gated integrated loudness. A single producer publishes via atomic snapshots. EBU histogram mode keeps history bounded.
- Rust 1.99.1 passed workspace fmt, Clippy with warnings denied, locked build and locked tests (22 passed, zero failed). Six new tests cover generated EBU reference conditions, gating, per-channel levels, intersample peaks, snapshot consistency, validation and zero allocations/frees in the callback paths.
- MIT `ebur128` 0.1.11 plus MIT-compatible locked dependencies. No engine integration. Pending: Claude runs scripts/check and opens the draft PR for architect review. Roll back by reverting the implementation commit.

### Chain 17 done

- Branch `codex/c1-media`, stacked on 16 at `1057012`. Implementation `bda14f2` in `crates/xyn-media` and Cargo.lock. Acceptance scope is DAW-01 audio import and the Arrange waveform cache.
- Streams WAV and AIFF PCM, FLAC, MP3 and Ogg Vorbis, reports actual frame length and stream metadata, and rejects invalid input with structured errors. A bounded MP3 header scan detects an incomplete final frame in streams with or without a Xing count. Untagged MP3 cannot declare whether a whole trailing frame is missing.
- SHA-256 keys atomically published caches with min/max pairs per channel at 256, 1024 and 4096 frames, including final partial windows. A cache miss decodes once. The source file's size and timestamps are checked before publishing.
- Rust 1.99.1 passed workspace fmt, Clippy with warnings denied, locked build and locked tests (29 passed, zero failed, one FFmpeg fixture test skipped by default). The separate locked FFmpeg fixture run passed for FLAC, MP3 with and without gapless metadata, and Ogg Vorbis, including truncation cases. The isolated 32 MiB WAV import measured 98,586 bytes of peak heap against a 4 MiB test limit. The generated WAV and AIFF fixtures and all waveform reference comparisons passed.
- Locked dependencies include Symphonia 0.6.1 (MPL-2.0, compatible secondary licences available under section 3.3), sha2 0.10.9 and tempfile 3.27.0 (MIT options). All remaining new locked packages offer a compatible MIT option. FFmpeg generates test fixtures locally.
- Pending: Claude runs scripts/check and opens the stacked draft PR for architect review. Roll back by reverting the implementation commit. Block A ends here.

### Chain 18 done

- Branch `codex/c1-media-export`, stacked on 17. Implementation `492d40e` in xyn-media and Cargo.lock. Streaming Rubato conversion supplies project-rate samples. Atomic WAV export supports 16-bit, 24-bit and float32, with optional digital-silence tail, default TPDF for integer output and a full-scale overage report.
- Rust 1.99.1 passed formatting, Clippy with warnings denied and 33 locked workspace tests. The separate compressed FFmpeg fixture passed. Rubato 0.16.2 and num-integer offer MIT-compatible terms. Pending: Claude runs scripts/check and opens the stacked draft PR.

### Chain 19 done

- Branch `codex/c1-midi-file`, stacked on 18 at `c03dea5`. Implementation `f3fce96` in the independent xyn-midi-file crate and Cargo.lock.
- Imports SMF types 0 and 1 and exports type 1. Per-track notes, tempos and meters use 960 PPQ. Endpoint rounding is nearest with ties up. Overlaps pair FIFO per channel and pitch. Export rejects nested same-key intervals that cannot round-trip under FIFO. The strict Midly parser and file, track and event limits cover invalid and excessive running status.
- Rust 1.99.1 passed formatting, Clippy with warnings denied, locked workspace build, and 37 locked workspace tests. The separate compressed FFmpeg fixture passed. Midly 0.5.3 carries the Unlicense.
- Pending: Claude runs scripts/check and opens the stacked draft PR for architect review. Roll back by reverting the implementation commit. Chain 2 ends here.
