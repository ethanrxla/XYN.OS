Effort: medium (block F, prompts 24 to 26)

# 24: Test-signal generator and fixture manifest (docs/06-plugin-lab.md fixture library)

Branch: `codex/c1-test-signals`, from 23's branch. New crate `crates/xyn-test-signals` with a `xyn-signal` binary.

Generate the Plugin Lab's open fixtures, so tests and hardware checks never need downloaded or personal audio:

- Sine, exponential (log) sweep, impulse, click train at a tempo, white noise and pink noise from a seeded generator, and silence.
- A MIDI chord and note sweep written through `xyn-midi-file`.
- Each has a set length, rate, channel count and level in dBFS.
- Write WAV through `xyn-media`.
- Write a manifest JSON for each fixture: SHA-256, format, rate, length, level, generator name and parameters, seed, and licence CC0-1.0.

Done when:

- Golden SHA-256 tests prove the output is deterministic across runs.
- Level and frequency checks pass (RMS of a 1 kHz sine at -18 dBFS, sweep start and end frequencies, impulse position).
- Pink noise slopes about -3 dB per octave within a stated tolerance.
- A test regenerates a fixture from its manifest and matches the hash.
