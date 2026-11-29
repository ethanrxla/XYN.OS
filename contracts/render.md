# Reference rendering and export contract

## In-memory renderer

| Public item | Contract |
|---|---|
| `Frame`, `Source` | Stereo output is `[f32; 2]` in left/right order. A source supplies `channels` (1 or 2) and shared interleaved `samples: Arc<[f32]>` at the plan rate. Samples must be finite. |
| `Clip`, `Clip::new(source, timeline_start, length)` | Half-open source and timeline ranges. Fields are source ID, `source_offset`, `timeline_start`, positive `length`, nonnegative linear `gain`, optional `fade_in` and `fade_out`. Defaults are source offset zero, unity gain and absent fades. |
| `Fade`, `FadeCurve::level(progress)` | A fade has positive `frames` within clip length and a `curve` of `Linear`, `EqualPower` or `Exponential`. The curve clamps progress to [0, 1]. Equal power uses sqrt(progress) and exponential uses (2^(4 × progress) − 1) / 15. Endpoints are included and a one-frame fade silences that endpoint. |
| `Point`, `PanLaw` | A point is `frame` and `value`. Gain and pan lanes use ascending frames, linear interpolation and held endpoints. Pan is in [−1, 1]. `PanLaw.centre_db` defaults to −3.0103 dB, with unity hard-pan endpoints and the same gains used as stereo balance. |
| `Track::audio(id)`, `Track::bus(id)` | A track has `id`, `clips`, optional `output`, `sends`, `gain`, optional `pan`, `gain_automation`, `pan_automation`, `mute`, `solo` and `inserts`. IDs are unique and nonempty. Constructors give unity gain, empty clips/lanes/sends/inserts, and mute/solo false. Audio starts with centre pan and buses pass at unity unless panned. Non-master output defaults to master. |
| `Send`, `Tap` | A send has `target`, `tap` and nonnegative finite `gain`. `PreFader` takes the post-insert signal before fader and pan, and `PostFader` takes the final track signal. |
| `Processor` | A `Debug` trait with `prepare(sample_rate)` (default success), `latency_samples()` (default zero), and `process(input: Frame) -> Frame`. Reported latency must stay constant through the render. Prepare owns allocation and delaying inserts start with silence. |
| `Gain(pub f32)`, `Polarity`, `Delay::new(samples)` | Reference inserts multiply by finite gain, invert polarity, or delay by N samples. Gain and polarity take O(1) per frame. Delay takes O(N) preparation and storage and O(1) per frame. |
| `RenderPlan::new(sample_rate, length_frames, block_size)`, `prepare(self)` | Public inputs are these three dimensions plus `pan_law`, `sources`, `tracks` and `master`. The constructor sets the default pan law, empty assets/tracks and a master named `master` with bus defaults. The rate is positive, blocks are 1–8,192 frames and the master has no outgoing routes. Prepare consumes the plan and validates graph and source bounds. |
| `Renderer::sample_rate()`, `length_frames()`, `latency_samples()`, `next_block()` | Metadata accessors are O(1). `next_block` returns a borrowed block, possibly short at the end, then an empty slice. Length includes the compensated leading latency and cuts output at exactly the chosen count. |

The graph aligns local and received paths to the longest input latency
at each node and includes insert latency up to the master. Automation
uses program frames. Summing uses local audio first, then receives in
source track ID order, with the main route ahead of that track's sends.
Mute closes both taps. Solo preserves required buses, and soloed buses
include the upstream mix. Overlaps crossfade at equal power into the
later clip and back out for contained clips. Simultaneous clip starts
follow plan order. The one-sample overlap uses the midpoint.

`Error` is `InvalidPlan`, `DuplicateTrack`, `InvalidSource { id, reason }`,
`InvalidTrack { id, reason }`, `InvalidClip { track, source, reason }`,
`MissingTrack { from, target }`, `Cycle` with the closed path,
`LatencyOverflow`, or `Allocation`.

## Version 1 file plan and output

Run `xyn-render plan.json out.wav [--format 16|24|32] [--rate HZ] [--allow-clip]`.
The JSON uses `schemaVersion: 1`, `sampleRate`, `lengthFrames`, optional
`blockSize` (1,024), optional `centrePanDb`, `sources`, `tracks` and optional
`master`. Each source maps its ID to `{path, sha256}`. Paths are relative
to the plan directory, with `..` and escaping symlinks rejected.
The SHA-256 is checked on the opened regular file. The input sample rate
must match the plan rate.

Track fields mirror the in-memory model in camelCase, with optional
`kind` of `audio` (default) or `bus`. A clip uses `source`,
`sourceOffset`, `timelineStart`, `length`, `gain`, `fadeIn` and `fadeOut`.
Each fade uses `frames` and `curve` (`linear`, `equalPower`,
`exponential`). A send taps `preFader` or `postFader`. Automation points use
`frame` and `value`. Inserts have `kind` of `gain` with `gain`,
`polarity`, or `delay` with `samples`. Sources, tracks and track arrays
default empty. Master defaults to unity bus behavior.

Output is stereo, defaults to 24-bit and uses the plan rate by default.
Metered export accepts 44,100, 48,000 and 96,000 Hz. Integer WAV uses
TPDF. Rate conversion streams float PCM into the resampler. The sidecar `out.wav.json`
contains `schemaVersion`, `sampleRate`, `lengthFrames`, linear
`samplePeak` and `truePeak`, `integratedLufs`, `maxShortTermLufs`,
`clippedSamples` and `clipped`. Measurements use the output-rate samples
before quantization. Unavailable loudness is null. Full-scale samples
or true peak above 1.0 mark clipping. The report is published first
with an atomic rename, and the WAV is published last with its own
atomic rename. Writers targeting the same directory serialize publication.
A clipping rejection publishes `out.wav.rejected.json`, preserves the
last successful WAV and report, and exits nonzero. Rejection reports include
`kind: "xyn-render.rejected"` alongside `schemaVersion: 1` and `clipped: true`.
Under the publication lock, the renderer reads at most 4 KiB plus one byte to
identify an existing rejection report. A clipping rejection can replace a
verified report and returns a path conflict for any unrelated file at that
path. A successful export, including one accepted with `--allow-clip`, removes
only a verified rejection report. All output paths are checked for collisions
with the plan or any opened source. CLI parsing, source and output errors also
exit nonzero.

## Complexity and verification

Prepare visits source samples, sorts nodes and clips, resolves routes and
sources and allocates block and delay storage. Its cost is O(source samples
+ source count + nodes log(nodes + 1) + routes log(nodes + 1) + clips
log(source count + 1) + sum of per-track clip sort costs + automation
points + inserts + total delay storage + block size), plus custom setup.
Each block costs O(frames × (nodes + routes + inserts) + active clip
visits and starts + reached automation points), plus custom DSP.
Core `next_block` uses prepared memory without heap allocation, locks
or syscalls if the inserts meet the trait contract. Plan loading, asset
decode, meter finishing, file export and publication are worker-side
operations. The file adapter holds decoded assets in memory and adds
encoded-byte hashing/decoding, rendering and output frame processing.

Generated fixtures verify exact length, deterministic block sizes,
path alignment, and render-to-WAV metrics. Engine and plugin parity,
device timing and subjective listening await separate tests.

**Architect questions.** Which adapter owns the model-to-plan mapping,
and how should the export job publish progress, cancellation and clipping
results? What timing convention should the live engine use for reported
latency and render tails?
