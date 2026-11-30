# Audio import and waveform cache

Use `decode_file` on a control or worker thread for WAV and AIFF PCM,
native FLAC, MP3, and Ogg Vorbis. It reports the actual decoded frame count,
sample rate, channel count and source bit depth where applicable. It passes
normalized, interleaved `f32` packet slices to the caller. Import supports
one to eight channels and a fixed rate and layout per stream. MP3 frame
extents are checked separately because the demuxer can accept EOF inside a
final frame. A valid untagged MP3 segment has no declared total frame count.

Use `hash_file` for the SHA-256 of the bytes on disk. `open_waveform` uses
that hash as the cache key, reads a matching cache when available, or decodes
once to write min/max pairs per channel in 256, 1024 and 4096 frame windows.
Use `Waveform::read_point` for random access. The final point in each level
can contain a partial window. The cache filename, header hash and version
must agree. The builder syncs a same-directory temporary file before rename
and checks that the source has not changed before publishing.

The application keeps a 64 KiB stack buffer for hashing, at most 2 MiB of
interleaved PCM staging, and three sets of per-channel extrema. The decoder
has its own packet and metadata buffers. Memory does not grow with the
decoded PCM duration or the number of waveform points. The generated 32 MiB
stereo WAV test enforces a peak heap allocation limit of 4 MiB for the entire
import and cache build.

Run the compressed fixture test with FFmpeg and its FLAC, libmp3lame and
libvorbis encoders. It generates all audio locally in a temporary directory.

```sh
cargo test -p xyn-media --locked -- --ignored
```

[Symphonia 0.6.1][symphonia] supplies demuxing and decoding. Its packages
use MPL-2.0 with secondary licences available under section 3.3, including
AGPLv3. The existing upstream source notices apply. The locked SHA-256 and
atomic-file dependencies, sha2 and tempfile, and their remaining
dependencies offer MIT-compatible terms. Exact releases and checksums are
in Cargo.lock.

[symphonia]: https://crates.io/crates/symphonia/0.6.1

## Conversion and WAV export

`resample_file` streams interleaved blocks at the project rate using the
MIT-licensed Rubato 0.16.2 sinc resampler. It uses fixed-size working buffers
and rounds output length to the nearest sample frame, ties up. It reads the
source without modifying it. The supported output/input rate ratio is
1/16 to 16.

Pass interleaved blocks to `export_wav` for 16-bit integer, 24-bit integer,
or 32-bit float WAV. Integer export defaults to reproducible TPDF dither.
Set `dither` to false to disable it. The optional tail appends exact digital
silence. The report counts input samples beyond full scale. Integer output
saturates those samples and float output preserves them.

### Live waveforms

`LiveWaveform` accepts decoded interleaved PCM on a worker thread.
Its reader captures an immutable prefix across the 256, 1,024 and
4,096-frame levels. Only complete windows are visible while recording.
Disk caches also contain the final partial window at each level.
Reading a point takes O(channels). Each level retains one packed
min/max pair per channel and point, with geometric pages reserving
less than twice the used capacity and fixed page metadata.

### Onsets and slice boundaries

`detect_onsets` uses rustfft, Hann-windowed spectral flux of first
differences, a trailing adaptive threshold and a minimum gap. It
returns frame positions and strengths. The defaults at 48 kHz are
a 1,024-frame window, 128-frame hop and 45 ms minimum gap. The
detector is tuned on generated signals. Tuning on real drums remains
pending. The first full window primes the detector.
`grid_starts` provides a constant-tempo fallback. `snap_slices`
moves starts back to preceding zero crossings where available and
returns contiguous source ranges.
