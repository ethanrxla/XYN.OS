# Phase 4 — March 2027: integrated operating system and beta

**Target:** v0.5 beta Mar 31. Leads O/S/A/Q; E/U/L/P. Prerequisite complete song workflow. Goal: boot directly into integrated musical desktop, switch musical views, restore projects, test native hardware and build ISO.

| Week | Issue / owner | Work and deliverable | Exit evidence |
|---|---|---|---|
| Mar 1–7 | M01 O/U | XynShell session starts DAW service/UI on login, musical view navigation, supporting app windows, configurable shortcuts and docking; no alternate desktop or OS mode. | T02; Compose→Mixer→Arrange and supporting app access preserve transport/project. |
| | M02 O/S | Implement safe device/buffer settings (P0), optional audio-only performance presets (P1), cgroups for own audio services and warnings. No OS mode manager. | T15; presets preserve project and defer disruptive changes, no background job killed without approval. |
| | M03 A/O | Runtime manifest/GC roots, archive approved engine/plugin builds, project trust UI, migration on copy. | T14 trial, missing deps explicit. |
| Mar 8–14 | M04 U/E | P1 Session View clip slots/scenes, quantized launch and arrangement capture; stop/override behavior. | T18, no double playback; cut if core unstable. |
| | M05 S/L | Trace/Patch refinements, global Recall shortcuts, MIDI/automation Recall P1, shell autocomplete and scripts. | T11/T12, permission tests. |
| | M06 P | Lab build registry watcher, A/B version test, validation and report export; open public fixtures. | T17, no production hot replacement. |
| Mar 15–21 | M07 O/Q | Build ISO, install disposable blank VMware disk, document bootloader safety. Human-approved external/dedicated SSD install if available. | T20; backup before physical install, Windows/Pop unchanged. |
| | M08 E/Q | Native Scarlett/MiniLab detection, GPU/editor compatibility, 64/128/32 buffer trials and real loopback measurements. | T15/T16 preliminary, device details; if no native hardware path mark release gate pending. |
| Mar 22–28 | M09 all | Fix critical integration, security and license issues; release docs and sample project; feature negotiation/unsupported list. | Full P0 regression, review P1 exclusions. |
| Mar 29–31 | M10 A/Q | Beta tag, freeze scope, release candidate plan, no new major features after March. | Beta demo + test dashboard; go/no-go and April owner list. |

**Dependencies:** M01/M02 use February engine; M03 depends on project save model; M04 conditional on stable transport; M07→M08. Native testing is indispensable for advertised latency, even though development occurs on Windows. Use external SSD only with backup and explicit human approval; no need to buy SSD before core development. If native install unavailable, release preview with no certified latency claims.

Integrate Rust XynShell and optional TUI into the one Music session. Test graphical editor lifecycle and TUI reconnect without changing audio routing or project state. No new compositor or non-music mode. Pin Rust closure/toolchain in runtime and ISO.
