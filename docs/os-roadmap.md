# Where the OS stands and what's left

Snapshot for 29 Nov 2026. [status.md](status.md) stays the record of what was actually run; this page
is the plain-language map of what is built, what is in flight, and what remains before XynOS is a
working audio OS. Phase files and [12 Roadmap](12-roadmap.md) remain the plan of record.

## In one paragraph

The operating system foundation is real: one Nix flake builds a VirtualBox appliance, a QEMU/VMware
guest, a live ISO and a (not yet deployable) desktop profile, all sharing a tuned PipeWire + musnix
audio stack on KDE Plasma 6. You have that appliance booting to the desktop on your PC. What does not
exist yet is the part you'd make music in: no audio engine is selected, no Music shell replaces the
plain Plasma desktop, nothing has run on your real hardware, and there is no XynOS installer. A large
amount of the DAW's brain (project model, control API, XynScript, journal, automation) is written and
waiting in open pull requests.

## 1. Built and on `main`

| Area | What exists | Evidence |
|---|---|---|
| Flake and hosts | `xyn-vm`, `xyn-vbox`, `xyn-iso`, `xyn-desktop` from shared modules; nixpkgs 26.11 and musnix pinned | `nix flake check`, [status.md](status.md) |
| Audio stack | PipeWire + WirePlumber only (no separate Pulse/JACK daemon), 48 kHz / 128 samples, 44.1–96 kHz allowed, `pw-jack` for JACK apps | `audio-smoke` VM test played and captured a 1 kHz tone |
| Realtime tuning | musnix: `threadirqs`, performance governor, swappiness 10, rtprio 99 / unlimited memlock for `audio`, rtkit, `rtcqs` checker | Evaluated from the current config, 29 Nov |
| Desktop | Plasma 6 on Wayland, SDDM, auto-login on test guests, qpwgraph / Helvum / pavucontrol | Your VirtualBox screenshot, 29 Nov |
| Security | Key-only SSH, no root login, firewall on, sudo with password | Config review |
| Rust workspace | `xyn-model`, `xyn-protocol`, `xyn-control` (Control API v1 over a Unix socket and MCP) | CI `scripts/check` on GitHub |
| CI | GitHub Actions runs eval, Nix lint, cargo fmt/clippy/test, fixtures on every PR | Recent runs on GitHub are green |
| Docs | Spec rev 0.3, phase plans, ADRs 016–018, Windows/WSL/VirtualBox runbook, this guide and [config-guide.md](config-guide.md) | |

## 2. In flight (open pull requests)

As of today there are 24 open PRs (#4 to #28). Roughly:

- **Engine spike (#4).** Maolan 0.4.29: no-go as shipped, but kept as the lead candidate on a pinned
  fork with three patches (offline bounce, JACK track creation, Linux VST3 loading and editors).
  Still to prove: MIDI playback/render, capture alignment on real hardware, editor acknowledgement.
- **Control API chain (#5 to #16).** Transactions, undo/redo, track clone, save/open, patterns and
  clips, transport, malformed-input tests, audio-thread no-allocation tests, plugin manifests.
- **XynScript (#17 to #19) and the `xyn` CLI/REPL (#20).**
- **Project safety and editing (#21 to #24).** Journal, crash recovery and writer lock; audio clips,
  assets, tempo map; automation; input hardening.
- **Media and metering (#25 to #28).** Meters, audio import with waveform caches, sample-rate
  conversion and WAV export, MIDI file import/export.
- **Mixer buses and sends (#10), XynRecall capture ring (#9).**

The biggest practical risk right now is this queue, not missing code. Many of these PRs stack on each
other, so `main` falls further behind every day they stay open. Reviewing and merging them in chain
order (lowest number in each chain first) is the most valuable non-coding work this week.

## 3. What's left for the OS

Ordered roughly by the critical path in [12 Roadmap](12-roadmap.md). Items marked with a phase ID
come from the phase files; the rest are gaps this review found.

### A. Audio engine and plugins (December)

- [ ] Engine decision: ADR 004 accepted with real evidence, due 15 Dec (D07).
- [ ] Engine runs as a per-user systemd service that starts with the session and survives the GUI
      crashing (D08).
- [ ] Plugin scanner in its own process, plugin registry, pluginval (D09).
- [ ] Plugin search paths set system-wide for NixOS (VST3/LV2/CLAP). Gap: the Maolan scanner finds
      nothing on NixOS today without a workaround.
- [ ] Native plugin editors open on Plasma Wayland (XWayland fallback if needed).

### B. The Music shell: making the DAW *the* desktop (January to March)

- [ ] GUI toolkit decision (Iced vs egui) after editor tests (D06).
- [ ] The Music shell launches as the session instead of a bare Plasma desktop, with Compose /
      Arrange / Mixer / Patch views over one project. This is where the FL Studio + Pro Tools
      design lands (design system work is in `docs/design/`, a separate thread).
- [ ] Branding module: OS name (`system.nixos.distroName`), Plymouth boot splash, SDDM theme,
      colour scheme, wallpaper, fonts, all as Nix packages so the look is reproducible.
- [ ] Trim Plasma to what a studio needs (no unrelated default apps, no notification noise during
      recording).

### C. Real hardware (needs you and your approval)

- [ ] Finish T01 on your PC: SSH into the appliance and collect logs (boot to desktop is done).
- [ ] Generate the real `hardware-configuration.nix` on a dedicated XynOS SSD, after a backup and your
      explicit go-ahead.
- [ ] Verify the RTX 5070 on the open NVIDIA module (currently driver 620.73.04, kernel 6.18.65):
      Wayland session, multi-monitor, no audio dropouts from GPU interrupts.
- [ ] Your USB audio interface and MIDI controller: class-compliant check, USB autosuspend off,
      the hardware test in the Maolan spike's `HARDWARE-TEST.md`.
- [ ] Measure round-trip latency with a wired loopback (`jack_iodelay`) and xruns under load (T07,
      T10, T16). Compare stock kernel with `xyn.audio.realtimeKernel = true` and keep whichever
      measures better.

### D. Installing and updating XynOS (March)

- [ ] A XynOS install profile, so the ISO installs XynOS rather than stock NixOS (T20).
- [ ] Build the ISO in CI and boot it in a VM.
- [ ] An update path: how a running XynOS gets a new generation from Git (today: `deploy-vm` for
      test guests only).
- [ ] Optional: a binary cache for XynOS's own packages (engine, shell) so a rebuild downloads them
      instead of compiling. Free-tier options exist; no paid service is required by the spec.

### E. Your data

- [ ] Projects, samples and plugin state live in your home folder, outside the Nix store, with a
      documented backup. OS rollback never restores project files (docs/07).

## 4. Suggested next steps

1. Review and merge the open PR chains, starting with #5 and the Control API chain.
2. Prepare the 15 Dec engine decision from the #4 evidence plus the D05 SoundCraft/Transit and
   Tracktion spikes (not started).
3. Small, safe config PRs from the proposals in [config-guide.md](config-guide.md) Part 7: your time
   zone, then the branding module once the design system has colours and a logo.
4. When you're ready for hardware: a backup, a spare SSD, and the hardware test checklist.
