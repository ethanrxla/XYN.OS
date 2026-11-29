Effort: xhigh (block D, prompt 21)

# 21: Offline reference renderer (docs/05-audio.md DSP graph, docs/10-verification.md T08 and T10)

Branch: `codex/c1-render`, cut from `main`. New crate `crates/xyn-render`. It depends on nothing else in the workspace, so it doesn't wait on 20 or the Control API PRs.

Build a deterministic offline renderer. It's the reference that tells us what a project should sound like, so T08 (render length, no unexpected clipping) and T10 (path alignment within a stated sample tolerance) have something exact to compare the engine against. It is not the live engine and never loads plugins.

Input is a crate-owned `RenderPlan`, not `xyn-model` (Codex 2 owns that; a later adapter maps the model to a plan):

- Sample rate, length in frames, and a block size.
- Sources: decoded interleaved `f32` buffers by ID, shared without copying.
- Tracks with a stable ID: clips (source, source offset, timeline start, length, gain, fade in and out with linear, equal-power and exponential curves, and crossfades where clips overlap), gain and pan (constant-power pan law, -3 dB at centre by default, configurable), mute and solo with the usual solo-safe rule for buses, and an insert chain.
- Inserts are a small `Processor` trait with a reported latency in samples. Ship only test processors: gain, polarity, and delay by N samples. No plugin hosting.
- Buses, sends with pre- or post-fader taps and gains, and a master. Reject cycles with a structured error naming the path.
- Automation: breakpoint lanes for track gain and pan, applied sample-accurately with linear interpolation.
- Plugin delay compensation: delay every path to the longest path latency to the master, so the same impulse sent down paths with different insert latencies lands on the same sample.

Rules:

- Summing order is fixed by track ID, so output is bit-identical run to run.
- Output is bit-identical for any block size from 1 to 8192.
- Everything is allocated in `prepare`. The per-block call never allocates, locks or makes syscalls, matching the real-time rules even though this is offline. Prove it with an allocation-counting test, as `xyn-recall` does.
- State the Big-O of `prepare` and of each block in doc comments.

Done when tests cover:

- An impulse down three paths with insert latencies 0, 64 and 1000 samples, summed at the master, landing on one sample with exactly the expected amplitude.
- Block-size invariance (1, 64, 1000 and 8192).
- Fade curve endpoints and midpoints.
- Equal-power pan at centre within 0.01 dB of -3.01 dB.
- Pre- and post-fader sends.
- Mute and solo.
- Automation ramps hitting their breakpoints exactly.
- Overlapping-clip crossfades.
- Cycle rejection.
- Exact output length.
- The zero-allocation block call.

Signals are generated in the tests. No downloads.
