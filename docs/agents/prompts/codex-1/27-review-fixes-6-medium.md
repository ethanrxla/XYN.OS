Effort: medium (block G, prompt 27)

# 27: a rejected render keeps its own report (#40, Ethan's decision)

Branch: fix on `codex/c1-render-export` (#40), one commit with its test, then merge forward into `codex/c1-midi-sched`. Push both. Never rebase or force-push. Line numbers are at `codex/c1-midi-sched` dcda87e.

Ethan decided (2026-11-29) that a render rejected for clipping must not touch the last good render's files. Today `run_with_staging_limit` in `crates/xyn-render/src/export/mod.rs` persists the report to `out.wav.json` (line 203) before checking `report.clipped` (line 204), so a rejected render overwrites the report that describes the `out.wav` still on disk.

1. When `report.clipped && !options.allow_clip`, publish the report to `out.wav.rejected.json` instead, and leave `out.wav` and `out.wav.json` untouched. The error names the rejected report's path.
2. Add `out.wav.rejected.json` to the collision check at lines 142-155, so it can never overwrite a render input.
3. When a render succeeds (clean, or clipped with `--allow-clip`), remove a stale `out.wav.rejected.json` under the same directory lock, so it can't be mistaken for the current state. Sync the directory after.
4. Update `crates/xyn-render/README.md` (around line 96, "The report is written to `out.wav.json`"): say where a rejected report goes and that a rejected render leaves the previous `out.wav` and `out.wav.json` as they were.

Tests (each fails before the fix):
- A clean render, then a clipping render to the same output without `--allow-clip`: `out.wav` and `out.wav.json` are byte-identical to the first render's, and `out.wav.rejected.json` exists with `clipped: true`.
- A clean render after that removes `out.wav.rejected.json`.
- A plan whose input is named `out.wav.rejected.json` is refused as a collision.

Done when the tests pass, both branches are pushed, and the notes file logs the commit. Then stop; there is no block after G yet.
