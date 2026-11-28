# 06 — Plugin Lab, RXLA and compatibility

## Essential workflow (P0)

Developer selects plugin project/build artifact, registers immutable version (content hash, commit, format, architecture, ABI, plugin UID, version, build time, dependencies). Compile on WSL2/Linux via pinned Nix dev shell/CMake; build Linux x86_64 VST3, not Windows DLL or macOS bundle. Deploy to guest via restricted build path; discover new artifacts via explicit registration or file watcher after atomic publication. No partially built files scanned. Scanner runs separately with timeout, captures metadata/ports/parameters and quarantines crashes. Maintain whitelist of known-good and explicit retry. Use actual native editor, not just auto-generated controls. Test editor open, resize, DPI, GUI interaction, save/reopen, close/reopen, multi-instance; test Wayland/XWayland and chosen host integration. Headless fallback parameter editor is useful but cannot satisfy native GUI gate.

Lab is a dedicated test project and separate instance from production; A/B compare previous and new build, preserve compatible parameter state only with confirmation. Do not replace loaded plugin binary in place; unload/reload or start separate worker at safe transport boundary. Never hot-swap while recording; state incompatibility resets on a copy. Detect duplicate vendor UID/version and resolve by build hash in project runtime; only select old version if backend supports it. Do not promise simultaneous versions if plugin global state/library collisions; separate process/environment may be necessary.

## Test fixture library

| Fixture | Test |
|---|---|
| Sine/log sweep | frequency response, distortion, phase (linear time-invariant conditions) |
| Impulse / clicks | delay, impulse response, tails and ringing |
| Pink/white noise | spectral processing, stability |
| Silence | denormals, noise floor, idle CPU and tails |
| Drum loop / kick | transients, compression, clipping |
| Vocal, guitar DI | subjective EQ/dynamics/reverb and monitoring |
| MIDI chord/note sweep | synth tuning, polyphony, envelopes, note-off behavior |
| Stress project | 1/16/100 instances as hardware permits, buffer/sample-rate changes |

Use self-recorded/generated or redistributable licensed audio; manifest each fixture's checksum, format, gain, license and generator seed. Distinguish test signal metrics from subjective quality. A/B level match optional, preserve dry/wet and settings, blind toggle P1. Do not compare random/nonlinear processing using simple null tests without controlling seeds/time. CPU measurement: callback time vs deadline, p50/p95/p99/max, total process CPU/RSS, xruns, plugin reported vs measured latency; no per-plugin CPU claims without instrumentation. Report machine and exact build versions. Export JSON/CSV and audio evidence locally.

## Validation

Reuse pluginval (headless CLI; inspect pinned version help because CLI changes), VST3 SDK validator, CLAP validator if supported. Test state serialization, parameter roundtrip, sample rate 44.1/48/96 and 32/64/128/256/512 blocks where supported, zero-length or variable block only per format contract, mono/stereo, automation, MIDI timing, bypass/tail, output finite (NaN/Inf), open/close, scanner crash and recover. Run sanitizers in non-RT test builds, never conflate sanitizer timings with release performance. Offline renders golden fixtures with tolerances; verify with independent host (REAPER Linux/Windows, FL Studio Windows/macOS, other supported DAW). No paid license required for public demo; use openly licensed test plugin e.g. SDK example, Surge XT or Airwindows after distribution review.

## RXLA integration matrix (projects discussed; readiness not assumed)

| Product | Integration / special tests |
|---|---|
| Eggplant EQ | stat/dyn/spec, band IDs, analog mode, HP/LP, linear phase latency and compensation; verify native Blender-derived GUI |
| Coconut Compressor | threshold/ratio/attack/release/mix, supported range, sidechain, gain reduction, knee and state |
| Robot Reverb | lanes, multi-input routing, tails, lane bypass/suspension, sends, CPU idle behavior |
| Snake Synth | wavetable/oscillators/filters/mod matrix/arp, MIDI, preset state, polyphony, note-off |
| Beetle Bus | spectral shaping/transient and resonance suppression, latency, sidechain if available |
| Ape Automation | controller detection and mapping, parameter IDs, event capture, reusable mappings |

Plugin manifests describe stable IDs, units, aliases and custom methods; plugin metadata is versioned. Use normal plugin state APIs for third-party; no hidden private API assumptions. Native Xyn methods `compress`, `eq`, `reverb` map to configured default role, not hardcoded proprietary dependency. Include open fallback for public use. RXLA repository URLs were not supplied in this discussion; owner must add exact authorized repositories/build instructions privately. Keep paid assets, license credentials and signing keys outside public repo. Commercial JUCE or Elk licensing may apply to distributed proprietary plugins; see licensing doc.

Rust-first hosting must load existing C/C++-compiled Linux VST3 binaries unchanged. Evaluate Maolan worker protocol and native editors, or reuse a qualified alternative. Verify plugin ABI, editor event loop ownership, state roundtrip and worker deadline behavior. Do not mistake a plugin-authoring crate for a host SDK. Keep optional CLAP/LV2 and native UI evidence per format. Existing RXLA languages are not changed by this revision.
