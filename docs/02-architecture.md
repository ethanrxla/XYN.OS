# 02 — Architecture and design decisions

## Logical architecture

```mermaid
flowchart TD
  UI[Integrated XynShell / DAW views] --> API[Xyn Control API]
  CLI[XynScript REPL / xyn CLI] --> API
  MIDI[MIDI mappings / authorized script clients] --> API
  API --> MODEL[Canonical project service / undo / scheduler]
  MODEL --> ADAPTER[Primary engine adapter]
  ADAPTER --> RT[Real-time engine / plugin host]
  RT <--> PW[PipeWire / JACK compatibility / ALSA]
  RECALL[XynRecall] <-->|opt-in taps| PW
  TRACE[XynTrace / Patch] <-->|graph and policy| PW
  LAB[Plugin Lab / isolated scanner] --> API
  MODEL --> STORE[Project files / SQLite index / assets]
  RUNTIME[XynRuntime / pinned Nix closures] --> MODEL
  PW --> HW[Desktop audio hardware]
  OS[NixOS / Musnix / systemd / KDE Wayland] -. configures .-> PW
  OS -. starts .-> API
```

One persistent per-user service owns authoritative project state, commands, engine lifecycle and transport. GUI is a session client, not the owner of recording. For v1 one active project engine per user; the system mixer is PipeWire, not another competing DAW transport. Recall and graph observation can run without an open song. UI attaches to engine-owned plugin editor windows where required. A plugin UI may demand the engine process's GUI message loop, therefore headless and native editor compatibility must be demonstrated, not assumed. Do not move audio processing into the desktop compositor.

## Decisions (ADR register)

| ADR | Status | Decision / rationale |
|---|---|---|
| 001 | Accepted direction | NixOS modules/flakes; do not fork nixpkgs wholesale. Upstream security fixes and reproducible build/rollback. |
| 002 | Accepted direction | Import Musnix for realtime configuration; not a DAW engine. Verify compatibility with pinned NixOS release. |
| 003 | Accepted direction | PipeWire + WirePlumber; ALSA devices and JACK compatibility. Avoid independent daemons competing for same hardware. |
| 004 | Pending spike | Sushi fork/adaptor preferred to explore, Tracktion Engine alternative. One primary engine by Dec 15; criterion native plugin GUI and recording feasibility. |
| 005 | Proposed | C++20 engine adapter, Qt6/QML or JUCE native shell, Rust for XynScript/services. Choose UI toolkit after editor integration; don't run two full UI frameworks unnecessarily. |
| 006 | Accepted direction | DAW is OS experience, not separate product. KDE/Wayland foundation with integrated Music shell; ordinary supporting app windows available without a separate desktop mode. Custom compositor deferred. |
| 007 | Proposed | Local versioned control protocol (Unix socket, framed JSON-RPC or protobuf); gRPC adapter for Sushi; no direct remote engine port on LAN. |
| 008 | Proposed | Canonical logical model with stable UUIDs and independent file format; backend maps IDs to engine IDs. Engine may own derived runtime state; never two authoritative project models. |
| 009 | Accepted direction | Project version pins via Nix, separate mutable project/assets and backup; no automatic project code execution. |
| 010 | Accepted direction | Open source, upstream-first; no embedded products, no mandatory proprietary DAW/paid dependency. Copyleft review before distributing. |
| 011 | Accepted direction | Windows 11 + WSL2 agents + VMware guest; QEMU optional CI, native SSD for real timing. |
| 012 | Proposed | Use CPU-first DSP, GPU for UI and justified local offline audio processing only; no AI or distributed compute integration in v1. |
| 013 | Proposed | VST3 mandatory; LV2/CLAP capability gated; no AAX/AU on Linux. |
| 014 | Proposed | P0 functionality gate dominates date; April 30 candidate, preview if not ready. |
| 015 | Accepted direction | One Music operating environment. Musical views share transport/project state; optional audio performance presets change audio settings only. No alternate OS modes or mode manager in v1. |

## Engine selection

### Sushi (Elk Audio)

Use the upstream Linux desktop build with JACK, RPC and test configurations. Sushi has an API-oriented headless host, VST3/LV2, native gRPC/OSC/MIDI control, timing facilities and desktop JACK backend. Upstream documentation explicitly says plugin native editors are not displayed. Existing Sushi GUI/Web UI are controllers, not embedded plugin editors. It is not a complete timeline editor or pattern DAW. Do not equate Elk embedded real-time results with x86 desktop. Prototype GUI editor ownership/lifecycle, transport, sample and MIDI playback, recording and latency compensation; budget for missing functionality. Avoid RASPA, Sensei, Yocto, embedded hardware in v1. Upstream links [R01–R09](11-references.md).

### Tracktion Engine

JUCE module with sequenced document model, recording, clips, automation, rendering, plugin hosting, delay compensation and clip launching documented upstream. Custom user-facing UI and control service required. Native editor lifecycle, process separation, state cloning and Linux Wayland/XWayland compatibility still need tests. Engine's GPLv3+ or commercial license and the chosen JUCE version must be evaluated. Reuse engine's timeline/undo/playback machinery rather than rewriting. Link [R10–R14](11-references.md).

### Comparison plan (Dec 7–15)

Same plugin binaries, same build machine/guest, reference WAV/MIDI, same sample rate/block size, logs and UI screenshot. First hard gates: build cleanly from pinned source; play/render sample and MIDI; host and display a Linux VST3 native editor and change a parameter; serialize/restore state; capture input; safe restart; license path documented. Score 0–5 on each criterion after gates, multiply by weight: native editor & plugin lab 25%, recording/timeline/automation 25%, persistent API architecture 20%, RT reliability/diagnostics 15%, maintenance and implementation effort 10%, licensing fit 5%. Scores require evidence, not assumptions; no winner declared yet. If neither passes, prototype Ardour adaptation or a JUCE AudioPluginHost-based minimal lab, and replan timeline. If Sushi fails GUI/timeline effort, prefer Tracktion with Xyn service wrapper. If Sushi succeeds, fork only missing pieces and submit general fixes upstream. Do not ship both engines unless an ADR demonstrates independent system processing use case, clock ownership, latency budgets and operational benefits.

## Processes, data and ownership

| Process/module | Responsibility | Boundary |
|---|---|---|
| xyn-session | Model, transport commands, persistence, event journal | per-user, one writer |
| xyn-engine | Adapter, RT graph, audio I/O, plugin host | control thread + RT threads; can be same process initially if ADR explains crash boundary |
| xyn-shell | Compose/Arrange/Session/Mixer/Patch/Lab/Recall/Terminal, supporting app windows | attach/reconnect via API |
| xyn-script | REPL, parser, type/units, command translation | no RT execution |
| xyn-recall | bounded capture buffers and export workers | explicit authorized sources |
| xyn-trace | PipeWire registry observation and diagnostic graph | read-only default; changes validated |
| xyn-plugin-scan | disposable scanner, manifest and quarantine | separate process, timeout, restricted FS |
| xyn-lab | build registry, test runner and metrics | isolated test project; no production hot replace |
| xyn-runtime | immutable environment resolver and GC roots | user approval for code/install |

## Repository layout (target)

```
flake.nix / flake.lock / AGENTS.md / CLAUDE.md
hosts/{vm,desktop,iso}/
modules/{audio,desktop,services,security}/
packages/{engine,shell,script,recall,trace,lab}/
engine/{adapters,rt,tests}/
core/{model,commands,storage}/
shell/{compose,arrange,session,mixer,patch,terminal}/
xynscript/{lexer,parser,units,runtime,repl}/
services/{recall,trace,runtime,lab}/
contracts/  docs/  phases/  examples/
upstream/{patches,licenses}/  scripts/  tests/  benchmarks/
```

Avoid nested forks as unpinned checkout. Use Nix inputs/fixed source hashes, local overlays and small patch sets; separate fork repo only if meaningful modifications cannot be upstreamed immediately. API contract before parallel GUI/language work; schema changes require tests and migration.
