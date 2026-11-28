# 01 — Product, scope and requirements

## Purpose

XynOS is the DAW. It boots directly into a single integrated Music environment. Compose, Arrange, Mixer, Session, Patch, Recall, Plugin Lab and Terminal are musical views/panels of the same environment. Essential files, system settings, browser and editor access are permitted without leaving the studio; there is no alternate operating mode. Plugin development is part of music production, not a separate Developer mode. Audio is a first-class resource: routable, inspectable, recordable with consent, programmable and recoverable. The audio engine survives workspace changes and, within a user session, GUI crashes. No separate XynDAW/Xyn Studio product branding. Internal processes remain modular. Primary user is the creator of RXLA plugins, with a Ryzen 7 9700X / RTX 5070 desktop, currently 32 GB RAM, Scarlett Solo and Arturia MiniLab as intended test hardware; exact device generations must be identified before hardware certification. Windows and Pop!_OS remain intact during development. User may test RXLA on FL Studio and other DAWs on other machines; independent host compatibility is not guaranteed by Xyn testing.

## Product principles

1. FL Studio speed: make beats immediately, pattern/step sequencing and powerful piano roll.
2. Pro Tools editing: record and mix with track-level inserts, input/output and sends available beside timeline.
3. REAPER flexibility: universal tracks, low overhead, actions/scripts, customizable shortcuts, routing.
4. Ableton Session View: launch clips/scenes in sync and capture live performances into arrangement; Studio One: drag/drop, dockable inspector and low friction; Bitwig: modular routing and safe plugin hosting.
5. Nix reproducibility: pin toolchain, DAW and plugin builds independently of mutable song data; preserve old environments as feasible.
6. Visual, physical and programmatic interaction share a single project model. Terminal is optional; it must be quicker than clicks for common tasks.
7. Free/open-source OS foundation; no mandatory cloud services, paid DAW or pirated dependency. Proprietary RXLA packages may be separately installed only after licensing review; open test plugins provide a complete public demonstration.

## Requirements and priorities

| ID | Priority | Requirement / measurable user outcome |
|---|---|---|
| OS-01 | P0 | Boot from reproducible NixOS image into integrated studio shell; user can switch musical views and open/close ordinary supporting applications without reloading the project or stopping audio. |
| OS-02 | P0 | Persistent per-user audio service, shell reconnect after crash; offline core operation. |
| OS-03 | P0 | Declarative Nix configuration and separate test guest/native profiles; no host partition writes in agent workflow. |
| OS-04 | P1 | Optional audio-only performance presets (Compose/Record/Mix/Master/Live) with user override; no operating-mode switching or workspace replacement. Baseline safe audio device and buffer settings remain P0 under AUD-01. |
| PL-01 | P0 | Scan and host Linux x86_64 VST3 FX + instruments with actual native editors, audio and MIDI; preserve state. |
| PL-02 | P0 | Plugin lab loads a development build, dry/wet A/B, repeatable source, metrics and validation. |
| PL-03 | P1 | CLAP and LV2 native support depending on engine; report capabilities accurately. |
| DAW-01 | P0 | Drag sample → ready playable track, mixer and sequencer; 16-step patterns, editable MIDI notes. |
| DAW-02 | P0 | Arrangement timeline with clips, track inserts, mute/solo, volume/pan, buses/sends and export. |
| DAW-03 | P0 | Record microphone/guitar, monitor, playback, trim/split/fade, save/reopen. |
| DAW-04 | P0 | Automation for host parameters, plugin delay compensation, undo/redo and transport. |
| DAW-05 | P1 | Session clip/scene launcher with quantized launch, loop, record performance into arrangement. |
| DAW-06 | P1 | Advanced piano-roll tools, stretch/slice, comping, freeze, MIDI export; prioritize according to engine capabilities. |
| LANG-01 | P0 | Terminal sample/channel creation, effect insert/remove/reorder, copy, parameter settings, playback, inspect, undo. |
| LANG-02 | P0 | Musical units, steps, notes, basic pattern/arrangement commands, GUI state sync, helpful errors and completion. |
| LANG-03 | P1 | Loops/functions, filter/sort collections, templates, scheduled commands, macro library and richer plugin manifest. |
| AUD-01 | P0 | PipeWire routing and reliable hardware configuration; stable low-latency operation on supported native profile. |
| AUD-02 | P0 | XynRecall rolling opt-in audio history, preview, select, save WAV or drag into arrangement/sampler. |
| AUD-03 | P0 | XynTrace source/device inspection, stream attribution and diagnostics. |
| AUD-04 | P1 | XynPatch graph editing, sidechain, MIDI capture, Recall automation history, controller mapping. |
| RUNTIME-01 | P0 | Save/reopen project with assets, plugin state, software version manifest, missing-plugin handling. |
| RUNTIME-02 | P1 | Pin per-project engine/dependencies, archive local builds and reopen old environment; basic snapshots. |
| QA-01 | P0 | Verified installation, recovery, state consistency, plugin and latency tests, docs and licenses. |

## Definition of v1 and scope controls

Minimum April release: a usable personal studio plus reproducible install, plugin development workflow, foundational beatmaking and recording, basic terminal, audio capture and tracing, and saved projects. P1 items are explicitly conditional. A basic Session View is a planned target, not a promise. If a P0 fails, do not market it as stable v1. Release as preview/beta or defer. v1 is not commercial DAW feature parity. Do not promise below-5-ms latency on all hardware. 

**Out of scope:** physical instrument/pedal products; embedded Yocto/Elk distribution fork; custom kernel/compositor; proprietary Windows plugin bridging as core; AAX/AU hosting on Linux; FLP/PTX project import; cloud marketplace/collab; distributed live DSP; full AI mixing; advanced branch merging. No dedicated AI, gaming, hobby, creative, developer or conventional desktop modes; no mode manager, Steam integration, AI inference/assistant integration, distributed compute or general-purpose workflow features in v1. Ordinary system utilities and audio-development tools are allowed only as supporting capabilities. Historical reference links are not implementation requirements. Any expansion beyond music is a separate future scope decision. Advanced automation and full scripting ecosystem are subsequent releases.

## Main user stories

- Developer boots into Xyn, compiles Eggplant EQ on a separate build path, sees a new test build, listens to the same reference loop, opens its native editor, compares old/new versions and reports latency/CPU without disturbing the production project.
- Beatmaker drags kick.wav, enters steps and notes via GUI or terminal, changes mixer FX via `kick.compress(...)`, saves and exports a song.
- Vocalist/guitarist selects Scarlett input, monitors with safe latency, records, edits, adds inserts directly from arrangement, routes to a bus and exports WAV.
- Live user launches scenes with a MIDI controller, records arrangement; if not ready in v1, timeline production remains intact.
- User hears selected browser audio, opens Recall, auditions and samples a recent range (only authorized sources; use recordings lawfully).
- User opens an old project with pinned build references; missing plugin is explicit, original state preserved, optional dry/frozen fallback and migration on a copy.

## Rust-first implementation requirement (LANGSYS-01, P0)
Xyn-owned engine adapters, canonical project service, graphical shell, CLI/TUI, XynScript, Recall, Trace, runtime and Lab SHOULD use Rust; exceptions require an ADR demonstrating reuse, compatibility or delivery need. Existing NixOS and native plugin dependencies are exempt; no Linux kernel or RXLA rewrite. The engine preference is Rust, subject to the native-editor, recording and reliability gates. TUI-01 (P1): accessible keyboard-first full-screen terminal client with live transport, track meters, FX operations, step grid and REPL; basic command prompt remains P0 under LANG-01/02. Graphical studio remains the default boot experience; terminal is an integrated view, not a new mode.
