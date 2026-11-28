# 11 — Upstream projects, repos and research catalogue

Research snapshot: 28 November 2026. **Verified** means the linked primary repository/documentation or its indexed content was inspected for a relevant claim in preparing this specification; it does not mean source was compiled, security-audited or exhaustively read. **Reference** means an upstream URL identified in discussion or an additional useful documentation pointer, not individually re-verified in this pass. Agents must resolve redirects, exact license text, supported features and maintenance status before adoption. No invented RXLA repo URLs. Do not import every candidate: use the disposition column. License claims are provisional until pinned source review.

## Elk and engines

| ID | Project / links | Disposition / relevant capability | Status |
|---|---|---|---|
| R01 | [Elk Audio organization](https://github.com/elk-audio), [docs](https://elk-audio.github.io/elk-docs/), [forum](https://forum.elk.audio/) | upstream collaboration, not whole embedded OS | Verified docs |
| R02 | [Sushi](https://github.com/elk-audio/sushi), [overview](https://elk-audio.github.io/elk-docs/html/sushi/sushi_overview.html), [releases](https://github.com/elk-audio/sushi/releases) | architectural reference/contingency; headless JACK, gRPC/OSC, plugins | Verified |
| R03 | [ElkPy](https://github.com/elk-audio/elkpy), [ElkCpp](https://github.com/elk-audio/elkcpp), [gRPC API](https://github.com/elk-audio/sushi-grpc-api) | reuse control clients/proto, pin compatible versions | Verified ElkPy/proto mention; ElkCpp reference |
| R04 | [Sushi GUI](https://github.com/elk-audio/sushi-gui), [Sushi Web UI](https://github.com/elk-audio/sushi-webui) | examples of remote control; not native plugin editor hosting | Verified |
| R05 | [TWINE](https://github.com/elk-audio/twine) | RT threading candidate if Sushi requires; no independent import until needed | Reference |
| R06 | [RASPA](https://github.com/elk-audio/raspa), [Sensei](https://github.com/elk-audio/sensei), [Meta-Elk](https://github.com/elk-audio/meta-elk), [OS builder](https://github.com/elk-audio/elk-audio-os-builder), [desktop devkit](https://github.com/elk-audio/desktop-devkit) | embedded/hardware references only, excluded from v1 | Verified desktop devkit; others reference |
| R07 | [Running Elk on computer](https://elk-audio.github.io/elk-docs/html/intro/getting_started_with_development_kit_software.html), [examples](https://elk-audio.github.io/elk-docs/html/sushi/elk_examples_overview.html) | initial smoke tests, desktop JACK | Verified |
| R08 | [Building plugins for Elk](https://elk-audio.github.io/elk-docs/html/embedded/building_plugins_for_elk.html) | native editor gap and timing API; no embedded work | Verified |
| R09 | [Elk licensing](https://elk-audio.github.io/elk-docs/html/intro/license.html) | AGPL/commercial and hosted plugin guidance | Verified |
| R10 | [Tracktion Engine](https://github.com/Tracktion/tracktion_engine), [features](https://github.com/Tracktion/tracktion_engine/blob/develop/FEATURES.md), [developer site](https://www.tracktion.com/develop/tracktion-engine) | C++ fallback engine, sequenced document model, recording, clips and delay compensation | Verified |
| R11 | [Tracktion license](https://github.com/Tracktion/tracktion_engine/blob/develop/LICENSE.md), [forum](https://forum.juce.com/c/tracktion-engine) | GPLv3+ or commercial; review transitive dependencies | Verified license |
| R12 | [JUCE](https://github.com/juce-framework/JUCE), [license](https://github.com/juce-framework/JUCE/blob/master/LICENSE.md), [docs](https://docs.juce.com/), [licensing](https://juce.com/legal/) | framework, native plugin hosting fallback; AGPL/commercial | Verified repo; full license audit pending |
| R13 | [pluginval](https://github.com/Tracktion/pluginval), [releases](https://github.com/Tracktion/pluginval/releases) | reuse validation CLI and CI | Verified |
| R14 | [Signalsmith Stretch](https://github.com/Signalsmith-Audio/signalsmith-stretch) | time stretch candidate used by Tracktion; no duplicate dependency | Verified Tracktion README mention |
| R15 | [Ardour](https://github.com/Ardour/ardour), [manual](https://manual.ardour.org/), [Lua scripting](https://manual.ardour.org/lua-scripting/) | fallback DAW source/architecture, recording and cue inspiration | Verified manual/Lua |
| R16 | [LMMS](https://github.com/LMMS/lmms), [site](https://lmms.io/) | beat rack, piano roll and sampler reference; possible reuse after audit | Reference |
| R17 | [Zrythm](https://github.com/zrythm/zrythm), [site](https://www.zrythm.org/) | modern DAW architecture/UI reference | Reference |
| R18 | [Carla](https://github.com/falkTX/Carla), [KXStudio](https://kx.studio/Applications:Carla) | reference/plugin-host fallback for lab; graph and native editor tests | Reference |

## OS, audio and desktop foundations

| ID | Project / links | Disposition | Status |
|---|---|---|---|
| R19 | [Nixpkgs](https://github.com/NixOS/nixpkgs), [Nix](https://github.com/NixOS/nix), [NixOS manual](https://nixos.org/manual/nixos/stable/), [Nix reference](https://nix.dev/manual/nix/latest/) | primary OS and packaging, pin not fork | Reference / verified rebuild docs R42 |
| R20 | [Musnix](https://github.com/musnix/musnix) | import realtime module, BSD-3-Clause | Verified |
| R21 | [PipeWire](https://gitlab.freedesktop.org/pipewire/pipewire), [docs](https://docs.pipewire.org/), [tools](https://docs.pipewire.org/pages.html) | system audio graph, diagnostics, JACK/Pulse compatibility | Verified docs |
| R22 | [WirePlumber](https://gitlab.freedesktop.org/pipewire/wireplumber), [docs](https://pipewire.pages.freedesktop.org/wireplumber/) | session manager/device policies | Reference |
| R23 | [ALSA](https://www.alsa-project.org/), [JACK](https://jackaudio.org/), [jack-example-tools](https://github.com/jackaudio/jack-example-tools) | hardware/compatibility and latency tools | Reference |
| R24 | [KDE Plasma](https://invent.kde.org/plasma/plasma-desktop), [GitHub mirror](https://github.com/KDE/plasma-desktop), [Qt](https://doc.qt.io/qt-6/), [Wayland](https://wayland.freedesktop.org/) | initial desktop foundation; Qt/JUCE upstream compatibility only; Rust GUI preferred | Reference |
| R25 | [Smithay](https://github.com/Smithay/smithay), [Tauri](https://github.com/tauri-apps/tauri) | optional custom compositor/alternative UI; deferred | Reference |
| R26 | [systemd](https://github.com/systemd/systemd), [resource control](https://www.freedesktop.org/software/systemd/man/latest/systemd.resource-control.html), [Linux RT](https://docs.kernel.org/core-api/real-time/index.html) | service lifecycle, cgroups and scheduling | Reference |
| R27 | [Caracal OS](https://caracal-os.org/), [repo](https://github.com/caracal-dev/caracal), [FAQ](https://caracal-os.org/faq/) | Fedora Kinoite/bootc immutable studio and curated installer inspiration; not base | Verified |
| R28 | [Ubuntu Studio](https://ubuntustudio.org/), [audio configuration](https://ubuntustudio.org/help/content/support/ubuntustudio-audioconfiguration/) | audio profile and desktop integration reference | Verified |
| R29 | [AV Linux](https://www.bandshed.net/avlinux/), [Fedora Jam](https://fedoraproject.org/labs/jam/), [Zynthian](https://zynthian.org/), [Zynthian repos](https://github.com/zynthian) | comparable audio distributions and instrument UI; no hardware project | Reference |
| R30 | [qpwgraph](https://github.com/rncbc/qpwgraph), [Helvum](https://gitlab.freedesktop.org/pipewire/helvum) | Trace/Patch UI and graph control reference | Reference |
| R31 | [echobuf](https://github.com/KohlJary/echobuf), [BUFFR](https://matari-audio.com/buffr/for/linux-music-production) | Recall candidate and commercial reference, no copy without license | Verified echobuf; BUFFR reference |
| R32 | [rtcqs](https://github.com/autostatic/rtcqs) | realtime system diagnostics | Reference |

## Languages, interoperability, formats and infrastructure

| ID | Project / links | Disposition | Status |
|---|---|---|---|
| R33 | [Rhai](https://github.com/rhaiscript/rhai), [book](https://rhai.rs/book/) | embedded interpreter candidate; custom musical syntax spike | Verified |
| R34 | [Strudel](https://strudel.cc/), [source](https://codeberg.org/uzu/strudel), [TidalCycles](https://tidalcycles.org/), [repo](https://github.com/tidalcycles/Tidal) | pattern language and live coding reference | Reference |
| R35 | [Sonic Pi](https://sonic-pi.net/), [repo](https://github.com/sonic-pi-net/sonic-pi), [SuperCollider](https://supercollider.github.io/), [repo](https://github.com/supercollider/supercollider) | readable live coding and separate synthesis server | Reference |
| R36 | [Glicol](https://github.com/chaosprint/glicol), [DawDreamer](https://github.com/DBraun/DawDreamer), [DawDreamer docs](https://dbraun.github.io/DawDreamer/) | graph language / offline programmatic audio reference | Verified |
| R37 | [Lua](https://www.lua.org/), [Python](https://www.python.org/), [Rust](https://www.rust-lang.org/), [CMake](https://cmake.org/), [gRPC](https://grpc.io/), [SQLite](https://sqlite.org/) | implementation tools/API/optional index | Reference |
| R38 | [VST3 SDK](https://github.com/steinbergmedia/vst3sdk), [VST3 docs](https://steinbergmedia.github.io/vst3_dev_portal/), [CLAP](https://github.com/free-audio/clap), [CLAP JUCE extensions](https://github.com/free-audio/clap-juce-extensions), [CLAP validator](https://github.com/free-audio/clap-validator), [LV2](https://lv2plug.in/) | host formats, validators, verify exact SDK licenses | Verified VST3/CLAP repos; validator/LV2 reference |
| R39 | [Ableton Link](https://github.com/Ableton/link), [MIDI Association](https://midi.org/), [OSC](https://opensoundcontrol.stanford.edu/) | synchronization and control, optional | Verified Link submodule mention; others reference |
| R40 | [Surge XT](https://github.com/surge-synthesizer/surge), [Airwindows](https://github.com/airwindows/airwindows), [Audacity](https://github.com/audacity/audacity) | test fixture candidates/independent audio inspection; license and format check | Reference |
| R41 | [Nix install / WSL2](https://nix.dev/install-nix), [WSL setup](https://learn.microsoft.com/en-us/windows/wsl/setup/environment), [WSL comparison](https://learn.microsoft.com/en-us/windows/wsl/wsl2-about), [filesystem guidance](https://learn.microsoft.com/en-us/windows/wsl/filesystems) | host dev instructions | Verified |
| R42 | [nixos-rebuild](https://wiki.nixos.org/wiki/Nixos-rebuild), [build-vm](https://wiki.nixos.org/wiki/NixOS:nixos-rebuild_build-vm), [remote provisioning](https://nix.dev/tutorials/nixos/provisioning-remote-machines.html), [NixOS tests](https://nix.dev/tutorials/nixos/integration-testing-using-virtual-machines.html) | builds/deploy/tests; commands depend on pinned version | Verified first three; tests reference |
| R43 | [QEMU](https://www.qemu.org/), [WHPX](https://www.qemu.org/docs/master/system/whpx.html), [KVM](https://linux-kvm.org/), [virt-manager](https://virt-manager.org/), [VirtualBox](https://www.virtualbox.org/) | optional CI/local alternatives; not required | Reference |
| R44 | [VMware Workstation](https://www.vmware.com/products/desktop-hypervisor/workstation-and-fusion), [Hyper-V](https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/hyper-v-overview), [NixOS download](https://nixos.org/download/) | preferred Windows guest, verify current download/licensing and WSL coexistence | Reference |
| R45 | [Git worktree](https://git-scm.com/docs/git-worktree), [GitHub Actions](https://docs.github.com/en/actions), [SPDX](https://spdx.dev/), [GNU licenses](https://www.gnu.org/licenses/) | agent workflow, CI, SBOM and license compliance | Reference |
| R46 | [Wine](https://www.winehq.org/), [Yabridge](https://github.com/robbert-vdh/yabridge), [Proton](https://github.com/ValveSoftware/Proton), [Flatpak](https://flatpak.org/), [Bubblewrap](https://github.com/containers/bubblewrap), [Btrfs](https://btrfs.readthedocs.io/) | optional compatibility/isolation/filesystem; no Windows VST v1 dependency | Reference |
| R47 | [Blender](https://www.blender.org/), [llama.cpp](https://github.com/ggml-org/llama.cpp), [CUDA](https://developer.nvidia.com/cuda-toolkit), [Tailscale](https://tailscale.com/) | historical references only; Blender may support plugin artwork outside the OS; AI, distributed compute and dedicated profiles excluded from v1 | Reference |

## Commercial DAW workflow references — study, not fork

| ID | Reference | Design lesson |
|---|---|---|
| R48 | [FL Studio manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/), [Image-Line](https://www.image-line.com/) | channel rack/patterns, piano roll, mixer routing, retrospective log |
| R49 | [Avid Pro Tools](https://www.avid.com/pro-tools), [Avid knowledge base](https://kb.avid.com/) | left-hand inserts/sends, recording/editing |
| R50 | [REAPER](https://www.reaper.fm/), [ReaScript API](https://www.reaper.fm/sdk/reascript/reascripthelp.html), [JSFX](https://www.reaper.fm/sdk/js/js.php), [reapy](https://github.com/RomeoDespres/reapy) | universal tracks, scripting/actions, efficient host; optional test/prototype; proprietary REAPER not forkable |
| R51 | [Ableton Live manual](https://www.ableton.com/en/live-manual/), [Session View](https://www.ableton.com/en/live-manual/12/session-view/) | scenes/clip launcher, quantization and arrangement capture |
| R52 | [Studio One / PreSonus](https://www.presonus.com/), [Bitwig](https://www.bitwig.com/), [Bitwig user guide](https://www.bitwig.com/userguide/latest/) | drag/drop, inspector, modular routing and isolation |
| R53 | [Akai MPC](https://www.akaipro.com/), [Ableton Push](https://www.ableton.com/en/push/) | integrated instrument experience only, hardware product out of scope |

All R48–R53 are reference-only in this pass; no claims that their proprietary code is available or that Xyn will support proprietary session formats. REAPER may be used as a licensed independent host or temporary prototype (not mandatory free dependency).

## Founder ecosystem — no external repo links supplied

RXLA: Eggplant EQ, Coconut Compressor, Robot Reverb, Snake Synth, Beetle Bus, Ape Automation. Xynprize: Ramwarden resource management, Threatwarden security, AI Studio, ScholarCal. Non-audio Xynprize product integrations are deferred beyond v1; no implementation tasks. RXLA testing and conditional Ape Automation mapping remain music-scope goals; use open equivalent plugins in public CI. Owner supplies authorized source links and licensing separately. No private repo searched or changed.

## Rust-first additions (revision 0.3)
| ID | Project / links | Intended use / status |
|---|---|---|
| R54 | [Maolan Engine](https://github.com/maolan/engine), [crate docs](https://docs.rs/crate/maolan-engine/latest), [Maolan GUI](https://github.com/maolan/maolan), [manual](https://doc.maolan.rs/) | Preferred engine spike; indexed upstream docs inspected; actual build and license pin pending |
| R55 | [SoundCraft](https://github.com/storytold/soundcraft), [roadmap](https://github.com/storytold/soundcraft/blob/main/ROADMAP.md) | Related candidate family; indexed upstream repo inspected; roadmap not evidence of implementation |
| R56 | [Transit](https://github.com/transit-audio/transit) | SoundCraft-derived alpha DAW; upstream README confirms fork and inherited hosts; differential Linux evaluation |
| R57 | [Firewheel](https://github.com/BillyDM/firewheel), [CPAL](https://github.com/RustAudio/cpal), [FunDSP](https://github.com/SamiPerttu/fundsp) | Audio graph/device/DSP building blocks; references, not selected full engine |
| R58 | [Symphonia](https://github.com/pdeljanov/Symphonia), [PipeWire-rs](https://gitlab.freedesktop.org/pipewire/pipewire-rs), [Hound](https://github.com/ruuda/hound) | Decode, audio graph bindings, WAV fixtures; reference |
| R59 | [Iced](https://github.com/iced-rs/iced), [egui](https://github.com/emilk/egui), [wgpu](https://github.com/gfx-rs/wgpu) | GUI candidates; choose one, benchmark editor lifecycle; reference |
| R60 | [Ratatui](https://github.com/ratatui/ratatui), [manual](https://ratatui.rs/), [Crossterm](https://github.com/crossterm-rs/crossterm) | TUI candidate; Ratatui documentation inspected; verify terminal backends |
| R61 | [Tokio](https://github.com/tokio-rs/tokio), [Serde](https://github.com/serde-rs/serde), [Rust API guidelines](https://rust-lang.github.io/api-guidelines/) | Control plane, serialization; not RT; reference |
| R62 | [Cargo book](https://doc.rust-lang.org/cargo/), [Rust Nomicon](https://doc.rust-lang.org/nomicon/), [cargo-deny](https://github.com/EmbarkStudios/cargo-deny), [RustSec](https://rustsec.org/) | Toolchain, FFI review, security/license CI; reference |
| R63 | [Clap CLI](https://github.com/clap-rs/clap), [reedline](https://github.com/nushell/reedline), [ringbuf](https://github.com/agerasev/ringbuf) | CLI parser (not audio CLAP), REPL and bounded ring candidate; reference |
| R64 | [Smithay](https://github.com/Smithay/smithay) | Rust compositor reference; deferred beyond v1; do not implement custom compositor |

All additions are candidates, not dependencies already installed. No engine was compiled or benchmarked for this revision. Exact revisions and legal terms remain Phase 1 work.
