Effort: xhigh (block X, prompt 44)

# 44: the mixer strip plays in the live engine

Branch: `codex/c2-live-strip`, from 43's branch.

This chain moves you into `engine/maolan/` (the Maolan adapter, its own Cargo workspace with its own `Cargo.lock`). Read `engine/maolan/README.md`, `docs/adr/004*` and `src/state.rs`, `src/adapter.rs`, `src/backend.rs`, `src/fake.rs` first. The adapter keeps a mirror of the project and turns each applied edit into Maolan requests; `fake.rs` is the test backend. Rules there: keep `refuse_*` checks before commit so a refused edit never half-applies, never block the audio thread, and every new behaviour gets a fake-backend test.

Today `refuse_unplayed_strip_fields` in `state.rs` refuses every strip field that the engine can't play (solo, pan, input monitor, bus kind, main output, phase, swap, separation, FX off). Make the ones Maolan 0.4.29 can do actually play, and keep the rest refused with a clearer message:

1. **Pan**: as the export renders it (`xyn-render`, the same pan law, so a centred track is the same level live and exported). Map onto Maolan's track balance; if its law differs, correct the gain so the live level matches the export within 0.1 dB at hard left, centre and hard right, and test those three points against `xyn-render`'s numbers.
2. **Phase invert**: both channels inverted. If Maolan has no per-track polarity, refuse it as now and write that in your notes as an upstream item.
3. **FX off**: holds every insert of the track without changing any insert's own bypass, and releasing it restores each insert exactly as it was.
4. **Solo**: solo-in-place as the model defines it, `soloSafe` tracks never muted by someone else's solo, master never muted. Implement it in the adapter as computed mutes on top of the user's own mute, so unsoloing restores each track's own mute state.
5. **Master pan** stays refused (as today).
6. **Swap L/R and stereo separation**: Maolan 0.4.29 has no such control. Keep them refused with "not in the live engine yet; exports apply it" (check what `xyn-render` does and say the truth). Don't patch `maolan-engine` in this prompt.
7. **Input monitor, bus kind, main output other than master**: stay refused (buses and recording are later chains).

Also make the adapter play the routes 40 and 43 added: `audioClip.remove` and `audioClip.move` (same Maolan calls as place and remove), and refuse pattern clip edits with the same message as `clip.place` until 46.

Restore, undo, redo and the engine restart path (`Adapter::restart`, the crash takeover that rebuilds the mirror) must replay the strip state. Add tests: each field through `track.set`, restore of a saved project with them set, restart keeps them, a refused field leaves the mirror untouched.

Checks: in `engine/maolan`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --locked`. Update `engine/maolan/Cargo.lock` if you add a dependency, and add any new path crate to the `lib.fileset` list in `engine/maolan/default.nix` (the Nix build sees only listed paths). This crate needs Linux audio headers and may not build on Windows: if it doesn't, push and let the `engine-maolan` CI job be your test run, and say so in the done entry.

Then carry straight on to 45.
