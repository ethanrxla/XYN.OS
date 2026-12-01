Effort: xhigh (block X, prompt 44)

# 44: the mixer strip plays in the live engine

Branch: `codex/c2-live-strip`, from 43's branch. **First merge `origin/main`, or `origin/claude/project-thread-i968zg` (PR #105) if it hasn't merged yet, into this branch:** #105 changes `adapter.rs` (`recover`, `rebuild`, `Live`, `transport()`: a timeout or stalled device now starts a fresh engine and rebuilds by itself). After that merge, #110's `engine_restart_recovers_a_stopped_engine` fails with `restarts == 2` until it also calls `fake.fail_on("restart", BackendError::Timeout("session path"))`; any test that injects a `Timeout` and expects `failed` needs the same.

Read `44-maolan-strip-notes.md` next to this prompt before writing code. The adapter thread mapped pan, phase and FX off once already; its diff is `44-maolan-strip-reference.patch`, for reference only (it was cut before #105, so don't apply it blindly).

This chain moves you into `engine/maolan/` (the Maolan adapter, its own Cargo workspace with its own `Cargo.lock`). Read `engine/maolan/README.md`, `docs/adr/004*` and `src/state.rs`, `src/adapter.rs`, `src/backend.rs`, `src/fake.rs` first. The adapter keeps a mirror of the project and turns each applied edit into Maolan requests; `fake.rs` is the test backend. Rules there: keep `refuse_*` checks before commit so a refused edit never half-applies, never block the audio thread, and every new behaviour gets a fake-backend test.

Today `refuse_unplayed_strip_fields` in `state.rs` refuses every strip field that the engine can't play (solo, pan, input monitor, bus kind, main output, phase, swap, separation, FX off). Make the ones Maolan 0.4.29 can do actually play, and keep the rest refused with a clearer message:

1. **Pan**: an exact match with the export. Maolan's balance is linear (left `1 − b`, right `1 + b`, clamped) and `TrackLevel` scales both, so with `L` and `R` as `xyn-render`'s channel gains: `level_db = gain_db + 20·log10(max(L, R))`, `b = 1 − L/R` if `R ≥ L`, else `R/L − 1`. Exports pan every audio track (`Track::audio` sets `Some(0)`), so an unset pan is centre, about 3 dB below today's live level; that is intended. Cross-check against `xyn_render` for several gain and pan pairs, including hard left, centre and hard right, and fix every test that expects the old plain level.
2. **Phase invert**: Maolan has only `TrackTogglePhase`. Keep the held state in the mirror and toggle only on change. A fresh engine starts not inverted, so restore, undo, redo, `engine.restart` and the crash takeover toggle once per inverted track. Test each path.
3. **FX off**: inserts are still refused in the adapter, so hold the flag in the mirror and replay it when inserts are wired; nothing audible changes yet. Say so in the contract.
4. **Solo**: solo-in-place as the model defines it, `soloSafe` tracks never muted by someone else's solo, master never muted. Implement it in the adapter as computed mutes on top of the user's own mute, so unsoloing restores each track's own mute state.
5. **Master**: gain and mute only. Refuse balance (pan) and phase on the master: Maolan's `hw:out` ignores `TrackTogglePhase`.
6. **Swap L/R and stereo separation**: Maolan 0.4.29 has no such control. Keep them refused with "not in the live engine yet; exports apply it" (check what `xyn-render` does and say the truth). Don't patch `maolan-engine` in this prompt.
7. **Input monitor, bus kind, main output other than master**: stay refused (buses and recording are later chains).

8. **Meters.** The control side streams meters (36: `EngineControl::meter_bus` and `meter_track`, `events.subscribe` with `kinds: ["meters"]`), but the adapter uses the default methods, so the window gets nothing. Feed the `MeterBus` from the live engine: per track and the master, sample peak, RMS, true peak and clip count for each channel at the track's `meterTap` (pre or post fader). Use Maolan's own track metering if 0.4.29 exposes it to the host; if it doesn't, measure in the adapter only if that can be done off the audio thread without copying audio, otherwise keep the default methods, write it in your notes as an upstream item, and say so in the contract. Clear slots on track remove, project switch and tap change as the contract says. Test with the fake backend.

Also make the adapter play the routes 40 and 43 added: `audioClip.remove` and `audioClip.move` (same Maolan calls as place and remove), and refuse pattern clip edits with the same message as `clip.place` until 46.

Restore, undo, redo and the engine restart path (`Adapter::restart`, the crash takeover that rebuilds the mirror) must replay the strip state. Add tests: each field through `track.set`, restore of a saved project with them set, restart keeps them, a refused field leaves the mirror untouched.

Checks: in `engine/maolan`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --locked`. Update `engine/maolan/Cargo.lock` if you add a dependency, and add any new path crate to the `lib.fileset` list in `engine/maolan/default.nix` (the Nix build sees only listed paths). This crate needs Linux audio headers and may not build on Windows: if it doesn't, push and let the `engine-maolan` CI job be your test run, and say so in the done entry.

Then carry straight on to 45.
