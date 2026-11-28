# Phase 2 — January 2027: beatmaking and XynScript

**Target:** v0.2 Jan 31. Leads U/E/L, P/Q. Prerequisite December engine decision and stable model/API. Goal: make beat with sample rack, MIDI melody, mixer and terminal, save/reopen and render basic arrangement.

| Week | Issue / owner | Work and deliverable | Exit evidence |
|---|---|---|---|
| Jan 1–7 | J01 E/A | Track/pattern/clip schema, sampler, event scheduling, MIDI timing, one authoritative project clock, reversible commands. | Deterministic fixture render and API snapshots. |
| | J02 L | Lexer/AST/typed units, method chains and alias registry, error spans, mock adapter tests. | Valid ratio/dB/notes; rejects ambiguous/invalid units (T07). |
| | J03 U | Compose UI: browser, drag WAV, channel rack, 16-step grid, mixer strips and transport. | Drop sample creates one linked track, audible step sequence. |
| Jan 8–14 | J04 E/U | Piano roll note add/resize/delete, quantize/snap, velocity, pattern selection and basic placement. | MIDI playback and timing fixture, no stuck notes. |
| | J05 E/P | FX chain add/remove/move/bypass, clone state and bus routing; native editors accessible from mixer. | T03/T06; shared bus semantics preserved. |
| | J06 L | REPL and `xyn` CLI; compile `sample`, `insert`, `compress`, `channel2=channel1`, `except`, `.fx` methods to transactions. | Same GUI/CLI mutations (T05), undo/redo (T06). |
| Jan 15–21 | J07 U/E | Arrangement skeleton with pattern blocks, selection, loop, playhead; mixer fader/pan/solo/mute, output and send routing. | Create simple song without manual duplicate track mapping. |
| | J08 L/U | Autocomplete, history, selected track context, short commands, inspect, error feedback. | Terminal common ops fewer steps than navigating UI; measure lightweight command p95. |
| | J09 Q/P | Validate sampler pitch/trim/reverse, multi-instance plugins, audio export sanity and crash scan. | Reference recordings and tests, no fabricated latency. |
| Jan 22–28 | J10 E/O | Atomic project save/reopen schema, asset import and missing plugin placeholder; autosave foundation. | T08, T13 subset, persistent data outside store. |
| | J11 L | Pattern/notes/arrange DSL; P1 loops and functions only if core complete. | Run example beat on actual engine, expected event list. |
| Jan 29–31 | J12 all | Founder makes beat from blank project, mixes with RXLA/open fixture, saves and reopens; tag 0.2. | T05–T08 evidence; manual usability notes and February handoff. |

**Dependencies:** J01→J03/J04/J05/J07/J10; J02→J06→J08/J11. UI and language may use mock API while engine work ongoing. At Jan 15 review timeline recording feasibility and reduce advanced GUI work if needed. **Cut first:** advanced piano-roll tools, randomization, arbitrary scripting, clip warping. Required core steps, notes, routing, inserts, terminal, save/reopen.

Rust implementation addendum: use shared crates for model, API, parser and UI actions; add Ratatui TUI step grid/mixer, keyboard navigation, live transport and completion after basic REPL passes (T24 P1). No new audio engine or local terminal project state. Test terminal resize/exit and GUI/CLI/TUI parity. Keep beat milestone and core tests unchanged.
