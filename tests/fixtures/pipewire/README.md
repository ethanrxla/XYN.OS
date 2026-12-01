# Synthetic PipeWire graph fixtures

These hand-written `pw-dump`-shaped excerpts use synthetic devices, streams and ports. Each fixture is dedicated to the public domain under CC0-1.0.

The JSON links point to the crate's test assets so the Cargo tests can also run
inside the Nix Rust build, which stages the Cargo workspace without this directory.

The handwritten `top-batch.txt` and `profiler.json-stream` fixtures use
CC0-1.0 and follow the PipeWire batch and profiler JSON layouts.

The profiler name, activation, and partial-clock regressions use
handwritten CC0-1.0 samples.

`monitor-synthetic.json-stream` wraps the engine dump in monitor batches
and adds a metadata update and a link removal and restoration. It is
synthetic replay evidence. VM recording remains pending.
