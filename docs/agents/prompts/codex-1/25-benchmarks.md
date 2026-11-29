Effort: medium (block F, prompts 24 to 26)

# 25: Benchmarks for the real-time-shaped crates

Branch: `codex/c1-benches`, from 24's branch.

Add Criterion benchmarks (Criterion is already a test-only dependency) for:

- `xyn-meter` process.
- `xyn-media` resampling.
- `xyn-render` per block, at a few track counts.
- `xyn-midi-sched` per block.

Each runs at 64, 256 and 1024 frames at 48 kHz. Results are labelled cloud-only with the machine they ran on. Never present them as native performance or as meeting a latency target. Record one run's numbers in the notes file with that label. Benchmarks don't run in `cargo test`, and they stay out of `scripts/check`.

Done when `cargo bench --no-run` builds them all, and the usual checks pass.
