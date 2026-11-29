# Offline reference renderer

Build a `RenderPlan` with decoded mono or stereo `Arc<[f32]>` sources at
the plan's sample rate. Add tracks and buses, call `prepare`, then pull
stereo frames with `Renderer::next_block` until it returns an empty slice.
The final block can be short. The configured length includes initial
delay and cuts the render at that exact frame count. Read the compensated
master delay from `latency_samples`.

Track and clip gains are linear amplitude multipliers. Mono sources
feed both channels. Audio tracks default to constant-power pan with a
−3.0103 dB centre, and stereo sources use those same gains as a balance.
A custom centre setting retains the unity pan endpoints. Buses and the
master default to unity on both channels. Gain and pan lanes replace their
static values, interpolate linearly, and hold the first and last values
outside the lane. Their frame coordinates follow the program even after
insert and routing delays.

Clips use half-open timeline ranges. A fade spans its first and last
included samples. Equal-power fades use the square root of progress.
Exponential fades use `(2^(4 * progress) - 1) / 15`. A one-sample fade
silences that endpoint. Overlapping clips transition at equal power from
the earlier mix to the newer clip. A clip contained in earlier material
also fades back to the underlying mix. Clips with the same start follow
plan order. One-sample overlaps use the equal-power midpoint.

A track's main output is post-fader and defaults to the master. Sends
can tap after the inserts and before fader and pan, or after fader and
pan. At each node the renderer mixes the local clips first, then sums
receives by source track ID. Routes from the same track sum its main
output first, followed by sends in plan order. A muted node silences
both taps. Solo preserves the buses along audible paths. Soloing a bus
includes its upstream mix while excluding unrelated routes from those
upstream tracks.

Use the built-in gain, polarity and fixed delay inserts for reference
fixtures. Custom `Processor` implementations must keep latency constant
through a render and do their allocation in `prepare`. They must process
frames without I/O, locks, allocations or syscalls. Run the renderer
offline with in-memory sources and test processors. Its input model is independent
of the Control API.

The generated fixtures for the T08 length and headroom reference and the
T10 alignment reference run with `cargo test -p xyn-render --locked`. The
three-path impulse test requires zero samples of alignment error. The
allocation test uses the workspace's already-locked MIT-compatible
`allocation-counter` dev dependency. The crate has no runtime dependencies.
