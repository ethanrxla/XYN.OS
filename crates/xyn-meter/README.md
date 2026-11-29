# Xyn meters

Construct a `Meter` and its `MeterReader` on the control thread. Pass
interleaved mono or stereo `f32` blocks to `process` from one audio thread.
Move the meter off that thread for teardown. The reader can retain its last
snapshot when `try_read` returns `None` during an update.

Sample peak holds for the configured frame count before falling at the
configured dB per second. RMS uses a sliding frame window. Clip counts and
true peaks are cumulative from construction. Call `finish` for an offline
export to include the remaining true-peak FIR tail.

Loudness uses a 400 ms momentary window, a 3 s short-term window and
integrated gating in 100 ms steps. The fixed histogram uses 0.1 LU bins.
Loudness readouts use negative infinity for silence or a window that has
yet to fill. The allocation test exercises cold start, window updates and
gating with the reader active at 44.1, 48 and 96 kHz.

True peak uses the four phases in [ITU-R BS.1770-4 Annex 2, Table 1][itu].
Generated stereo steady tones and intersample test tones use the
[EBU Tech 3341][ebu] loudness and true-peak tolerances.

[ebur128 0.1.11][crate] supplies K-weighting, windowing and gated integration.
Its MIT licence and the MIT options in bitflags, dasp_frame, dasp_sample,
smallvec and the allocation-counter test dependency are compatible with
AGPL-3.0-or-later. Versions and registry checksums are in Cargo.lock.

[itu]: https://www.itu.int/rec/R-REC-BS.1770-4-201510-I/en
[ebu]: https://tech.ebu.ch/publications/tech3341
[crate]: https://crates.io/crates/ebur128/0.1.11
