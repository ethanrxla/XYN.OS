# 13 — Rust-first engineering and XynShell terminal UI

**Status:** Rust-first is accepted product direction. Engine, GUI toolkit, exact crate versions and final license remain open. TUI is an integrated musical view, P1, not an OS mode or replacement for GUI. Keep v1 April 30 conditional.

## Language boundaries

| Area | Default | Boundary |
|---|---|---|
| Xyn session, project model, command scheduler | Rust | sole authoritative state; typed events |
| Engine and adapters | Rust preferred | reuse Maolan or qualified related engine; Tracktion C++ fallback requires ADR |
| XynShell GUI | Rust / Iced or egui | native plugin window ownership tested |
| TUI and CLI | Rust / Ratatui, Crossterm; clap/reedline candidates | same command registry, API and parser |
| XynScript | Rust parser/interpreter | Rhai candidate, custom grammar as needed |
| Recall/Trace/Patch/Lab/Runtime | Rust | PipeWire bindings, native plugin ABI, Nix CLI integration |
| OS configuration | Nix | Linux, KDE, systemd, PipeWire, Musnix unchanged |
| Existing RXLA plugins | existing implementation | standard plugin binary ABI; no mandated rewrite |

Use a Cargo workspace with packages such as `xyn-model`, `xyn-protocol`, `xyn-session`, `xyn-engine-adapter`, `xyn-shell`, `xyn-tui`, `xyn-script`, `xyn-recall`, `xyn-trace`, `xyn-runtime`, `xyn-lab` and `xyn-plugin-scan`. Names/layout proposed; retain existing repository paths or document mapping. `xyn-model` must not import UI or engine-specific types; `xyn-protocol` defines versioned commands/events; adapters translate to one selected backend. Cargo dependencies use locked versions; Nix packages include fixed source hashes and offline Cargo dependencies. Do not clone all upstream sources into the monorepo. Use minimal patches and upstream PRs.

## Real-time and FFI rules

- Audio callback may perform bounded preallocated DSP and event handling only. No async runtime, allocation/free, lock waits, file access, parsing, unbounded iteration or plugin discovery. Audit hidden allocation, final reference-count drops, destructor behavior and FFI blocking; recycle/reclaim outside RT. No arbitrary panic unwinding across C ABI. Use bounded nonblocking queues with explicit overflow policy; control plane prepares graph and parameters before safe boundary. Measure worst-case callback time, not only average CPU.
- Prefer safe Rust; isolate unsafe code in small reviewed modules. Each unsafe operation has a SAFETY comment, documented ownership/alignment/lifetime/threading invariants, tests where possible. Validate foreign pointers/lengths and shared-memory message headers; never trust third-party plugin metadata. Keep buffers alive until all workers acknowledge. No Rust native ABI across independently compiled modules; use versioned IPC or `repr(C)` narrow bridge, explicit ownership/free functions and error codes. Plugin process isolation still needs deadlines and recovery, not just memory safety.
- Use Tokio for control-plane IO only. UI meters are downsampled snapshots, not a lossless stream. Instrument tests for allocations and missed deadlines; run Miri on compatible pure-Rust modules and sanitizers/fuzzing where supported. Native latency still requires physical interface measurement. CPU-first DSP; GPU for GUI and justified offline audio only.

## XynShell TUI — design target

A full-screen terminal workspace accessible from Music shell or a regular terminal (`xyn tui`, proposed); plain `xyn` REPL and noninteractive CLI remain available. Use Ratatui with Crossterm first; no custom terminal emulator or replacement Linux login shell required. It is a client of the persistent service; exiting it does not stop audio.

```text
 XYN / Music   140 BPM  4/4   PLAY   48k / 64   XRUN 0
 ┌ Tracks ──────────┬ Mixer / FX ──────────────────┐
 │ > Kick   M S     │ 01 Eggplant EQ       [ON]    │
 │   Clap           │ 02 Coconut Comp      [ON]    │
 │   Hi-hat         │ + Add effect                 │
 │   Bass           │ gain -6 dB  ▂▄▆█▆  -12 dBFS │
 ├ Pattern 01 ──────┴──────────────────────────────┤
 │ Kick    x--- --x- x--- --x-                     │
 │ Clap    ---- x--- ---- x---                     │
 │ Hat     x-x- x-x- x-x- xxxx                     │
 ├ Console ────────────────────────────────────────┤
 │ xyn> kick.compress(threshold=-24db, ratio=5:1)   │
 │ OK · Coconut Compressor updated · undo: 1       │
 └ Tab: panel  ?: help  Esc: command  Ctrl+C: exit ─┘
```

Illustrative mock, not implemented or measured. User-selectable theme, consistent color/labels, no color-only state, Unicode and ASCII fallback, compact layout for small terminals. Panels: transport/sample rate/quantum/xruns; track list and live meters; FX chain with bypass/reorder/add/remove; step sequencer; command history and autocomplete; optional routing/Recall inspector and Lab results as later P1. First iteration needs only keyboard navigation, gain, effect chain, steps and REPL. Use text search and direct commands to avoid excessive menus. Do not make terminal play/stop state optimistic: show acknowledged transport event. Optional mouse support, not required. Native VST3 editor opens in graphical session as separate window; headless SSH users get parameter list and clear unavailable-editor error. Terminal raw mode/alternate screen restored on normal exit, handled signal and error paths; handle resize and reconnect. Do not bind normal typed space to playback while editing a command. Meter updates capped initially around 15–30 Hz, drop stale UI updates, never block engine. No sensitive capture data in default logs.

## Milestones and ownership

December D01/D03: Rust toolchain, workspace and CI, API contracts and shared fixture harness. D04/D05/D05b: engine comparison; D06: GUI toolkit and TUI mock spike. D07: engine ADR, owner signoff. D10: plain REPL and basic mixer. January: keyboard-first TUI against real service if beat workflow on track. February: RT audit, plugin worker failure and recording reliability. March: integrated terminal launch, reconnect, native editor behavior and accessibility. April: T23–T26 evidence; cut TUI polish/P1 before compromising core. U/L own TUI, E owns adapter/RT, A owns architecture, O owns Nix/Cargo, Q reviews. Every handoff includes source pin, commands, output, failed/blocked checks and next action.

## Upstream links

See [reference catalogue R54–R64](11-references.md). In particular [Maolan](https://github.com/maolan/engine), [SoundCraft](https://github.com/storytold/soundcraft), [Transit](https://github.com/transit-audio/transit), [Ratatui](https://ratatui.rs/), [Crossterm](https://github.com/crossterm-rs/crossterm), [Iced](https://github.com/iced-rs/iced), [egui](https://github.com/emilk/egui), [Rust Nomicon](https://doc.rust-lang.org/nomicon/). The references are not a mandate to import every crate.
