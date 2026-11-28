# 03 — DAW-native desktop and production workflows

## UX principle

Simple by default, unrestricted underneath. No requirement to use terminal. Avoid forced complexity of FL-style three separate track identities, but preserve multi-instrument patterns. All views show the same project, mixer and transport. Dock, resize, hide, detach to second monitor; keyboard focus and accessibility labels; dark neutral theme with color-coded tracks and readable meters. Initial KDE-based shell uses existing window manager and app launcher; browser/editor/files/settings available without exiting music engine. One Music environment only; views are dockable panels, not OS modes. Avoid custom compositor until after v1.

```
┌ XYN  [Play Stop Record] [BPM Key Time] [Audio preset] [CPU / xruns / device] ┐
│ Arrange | Compose | Session | Mixer | Patch | Lab | Recall        │
├ Browser ┬ Track header / inserts / sends ┬ Timeline / clip lanes ┤
│ samples │ Kick   [EQ] [Comp] [+]         │ ▒▒▒▒ ▒▒▒▒             │
│ plugins │ Vocal  [EQ] [Comp] [send]      │ ~~~~~   ~~~~~         │
│ recall  │ Guitar [Amp] [+]               │ ~~~~~                 │
├─────────┴────────────────────────────────┴───────────────────────┤
│ Dock: piano roll / step rack / inspector / mixer / terminal       │
│ xyn › selected.fx.add(eggplant)                                  │
└ Recall status / project save / sample rate / latency / warnings ─┘
```

## Domain model

- Track: universal REAPER-like identity, accepts audio/MIDI/instrument or bus use; stable UUID, display order, label, source, optional instrument, FX chain, input/output, sends, volume/pan, mute/solo, record arm, monitoring. UI may present an FL-style channel and an automatically linked mixer strip, but both reference same track by default.
- Mixer insert: in FL terminology an insert is a mixer track; in Xyn use `mixer[8]` for a strip and `track.fx[8]` for eighth plugin slot. Slot indexes 1-based in UI/DSL; UUID canonical. No ambiguous `insert8` shorthand unless explicit alias.
- Pattern: named reusable multi-track event collection. Step sequences and note data reference track IDs. Clip: placement referencing audio asset, pattern or MIDI, start/length/offset/loop/stretch metadata. Scene: per-track clip slots; bus: track with no source, routing/FX. Groups/folders separate from audio routing unless explicitly linked.
- Transport: one project clock, sample position, tempo/meter map, loop, play/stop/record. MIDI events use ticks plus precise scheduling; audio assets use sample offsets, transform at render boundary. UI edits never mutate RT graph directly.

## Compose (FL Studio inspiration)

P0 drag WAV into rack → sampler and track/strip ready with master output, audition, gain/pan/pitch, trim/reverse, editable step grid (16 steps default, scalable), per-step velocity and pattern length; piano roll add/move/delete/resize notes, select, copy/paste, snap, velocity, quantize, zoom and playback. Pattern blocks can contain multiple instruments and drag onto timeline. Duplicate linked pattern versus independent copy clearly labeled. P1 ghost notes, slides for supported instruments, chord/strum, swing, probability, ratchet, microtiming, per-note expression, slice, warp/stretch. No assumption every plugin supports native FL slide notes. P0 WAV + MIDI import where engine supports; MIDI export P1.

## Arrange (Pro Tools, Studio One, REAPER inspiration)

Horizontal timeline, left track header with input/output, arm/monitor, mute/solo and expandable insert/send columns; drag plugin from browser directly to insert slot; channel strip preset, copy/reorder/remove/bypass, reveal editor. Recording writes temporary take files then atomically registers clip; preserve original takes. Start/stop, loop record target P1, clip trim/split/move/fade/gain P0; non-destructive edit; comp lanes, punch, clip FX and crossfades P1. Waveform cache decoupled from audio engine. Automation lanes for plugin parameters, volume and pan; P0 read/write and basic envelope; touch/latch/trim P1. Export mix WAV and P1 stems/MIDI. Include loop region and sample rate, bit depth and tail options; warn clipping, not automatic normalize.

## Mixer and Session

Mixer vertical strips with input, inserts, sends, pan, mute/solo/arm, fader, stereo meter, output route, latency readout. Drag reorder affects same ordered effect list as Arrange. Group/bus sends explicit pre/post-fader and gains. Aux return for Robot Reverb; sidechain connections with correct channels. Meter tap pre/post selected. Master and monitor chain separate (monitor effects excluded from bounce by default).

Session is optional view toggled above mixer: columns = same tracks; rows = scenes; slots contain audio/MIDI/pattern clips; launch individual slot or entire row, tempo-quantized at next beat/bar, one playing slot per track, empty slots have explicit stop/no-change behavior. Session can override arrangement per track; `Back to arrangement` restores it; capture launch events into timeline without duplicating plugin chains. P1 gate: stable quantization, no double playback, stop safety, no live state loss. Performance-first, not a second DAW. Live band backing tracks and electronic loop improvisation are use cases; advanced follow actions/warping/Link after v1 if needed.

## Patch, Trace, Recall, Lab

Patch visual graph with typed ports (audio/MIDI/control), drag link, show valid destinations, reject unsafe feedback unless explicit delayed edge. Trace read-only overview of system and internal graph, node/port/device names, source application, stream latency and XRUN counters with attribution limitations. Recall timeline with selected streams, visible buffering, audition/trim/export/drag to sampler; do not record calls or mic by default. Lab opens test workspace, A/B builds, reference signals and results; no replacement of production instance without consent. See audio and plugin lab specifications.

## Customization and accessibility

Global command palette and terminal, shortcut mapping (proposed Super+R Recall, Super+M mixer, Super+P piano roll, Super+T terminal; check collisions with KDE), named layouts, theme tokens, high DPI, multi-monitor, MIDI mapping, user scripts, per-view layouts and audio device/preset settings. One action registry gives UI labels/help and CLI completions. Avoid mapping shortcuts that conflict with ordinary OS controls; allow explicit overrides. Native plugin editors may be separate windows; handle focus, DPI, close/reopen and XWayland. UI feedback for async operations, error/rollback, dirty project state, audio device disconnect and missing plugin. Never indicate recording/playing until confirmed by engine event.

## Rust shell and terminal UI
Evaluate Iced and egui/wgpu with native editor windows, DPI, keyboard focus and accessibility on the KDE/Wayland base; use one toolkit after spike. XynShell remains graphical by default. A Ratatui/Crossterm full-screen terminal view provides keyboard-first mixer, meters, step grid, plugin list, command history and inspect panels, with an ordinary text REPL fallback. It is a projection of the same project, not a separate sequencer. See [Rust/TUI](13-rust-tui.md).
