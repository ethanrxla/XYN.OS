Effort: xhigh (block X, prompt 45)

# 45: instrument tracks in the live engine

Branch: `codex/c2-live-instruments`, from 44's branch. Step 3 of the pattern playback plan (`docs/agents/wiring-plan.md` links it; the plan's text is summarised here).

An instrument track (`kind: instrument`) is refused by the adapter today. Build it:

- A Maolan track with one MIDI input and two audio outputs. Load Codex 1's Xyn Sampler by CLAP ID `org.xynos.sampler` (`TrackLoadClapPlugin`), clear Maolan's default passthrough, wire the track's MIDI into the sampler (`TrackConnectPluginMidi`) and the sampler's stereo out to the track outputs (`TrackConnectPluginAudio`), and route the track to the master like audio tracks.
- The sampler's state comes from 41a's sampler definition: turn each zone into the sampler's JSON state (absolute path from the asset store, SHA-256, key and velocity ranges, trims, envelope), with the adapter's existing source checks (hash, rate, regular file). Load it with `TrackClapRestoreState`.
- Known Maolan behaviour (checked by Claude): `maolan-plugin-host` activates a CLAP before `load_state` and ignores `request_restart`. So a changed definition reloads the plug-in instance (remove, load, restore, rewire) instead of loading state into an active one.
- Plug-in loads and state restores are refused by Maolan while the track processes audio. Creating an instrument track or changing its sound during playback is refused with "stop playback first"; don't queue it.
- An instrument track with no definition exists and is silent, and the adapter says so in `engine.status` (not an error).
- Gain, mute, pan, phase, FX off and solo as on audio tracks (44).
- Undo, redo, restore and restart rebuild instrument tracks and their state.

The sampler must be installed where Maolan finds it. Shipping `XynSampler.clap` and `maolan-plugin-host` in the OS image is Claude's (Nix side, step 2 of the plan); don't edit `modules/` or `flake.nix`. Your tests use the fake backend: record the request sequence and assert it (load, restore, wiring order; a reload on change; the refusal during playback). In your done entry, list what needs the VM.

Checks as in 44.

Then carry straight on to 46.
