Effort: high (block A, prompts 15a, 16 and 17)

# 16: Meters (docs/03-daw.md mixer strip, docs/05-audio.md)

Branch: `codex/c1-meter`, cut from `main`. New crate `crates/xyn-meter`.

Meters for strips, master and export, safe to run on the audio thread:

- Sample peak with hold and release, RMS over a set window, clip count, and true peak by 4x oversampling as ITU-R BS.1770-4 Annex 2 describes.
- Loudness per ITU-R BS.1770-4 and EBU R128: K-weighting, momentary (400 ms), short-term (3 s) and gated integrated loudness, for mono and stereo.
- Prefer a well-known crate (for example `ebur128`) if its licence fits AGPL-3.0-or-later and its per-block call doesn't allocate. Prove that with an allocation-counting test; if it allocates, write it yourself.
- Everything is preallocated at construction for a given sample rate, channel count and maximum block size. The per-block `process` call never allocates, locks or makes syscalls. Readings go to a reader thread through a lock-free snapshot, never by blocking.
- Supports 44.1, 48 and 96 kHz.

Done when: tests generate their own signals (no downloads) and check results against the expected values in the EBU Tech 3341 test definitions, within the tolerance that spec allows. They also cover peak hold and release, clip count, true peak above sample peak for an intersample case, a zero-allocation test of `process`, and all three sample rates. Document the Big-O of `process`.
