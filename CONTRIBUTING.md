# Contributing to XynOS

Read [AGENTS.md](AGENTS.md) first. It is binding for people and agents alike. The short version:

- v1 is music only. Every change must serve music creation, recording, mixing, audio processing,
  plugin development or the system needed to run them.
- One issue, one branch (`<owner>/<task-id>-<slug>`), one pull request. Pull requests are reviewed
  and merged by the founder; nothing merges automatically.
- Never touch the host OS, Windows, Pop!_OS or disk partitions from scripts or tests.
- Report only results you actually ran. VM/GUI checks nobody observed are marked pending.

## Environment

Any Linux with Nix (flakes enabled), including WSL2 Ubuntu. Then:

```
nix develop        # toolchain: Nix linters, C/C++ and Rust, PipeWire/JACK headers, sox
scripts/check      # evaluate everything, lint, build fixtures (seconds to minutes, no VM)
scripts/test-vm    # headless VM audio test (needs /dev/kvm)
nix fmt            # format Nix files
```

## Layout

| Path | What |
|---|---|
| `flake.nix` | inputs (ADR 016), hosts, checks, dev shell |
| `modules/` | reusable NixOS modules: `base`, `audio`, `desktop`, `security` (`xyn.*` options) |
| `hosts/` | `vm` (QEMU), `vbox` (VirtualBox OVA), `iso` (live/installer), `desktop` (native, not deployable yet) |
| `tests/` | `fixtures/` generated audio, `nixos/` VM tests |
| `scripts/` | build, test and guarded deploy helpers |
| `docs/` | spec (01–12), `adr/`, `runbooks/`, `status.md` |

## Pull requests

CI runs `nix flake check --no-build`, lint and fixtures on every PR that touches Nix, scripts or
tests. The VM test is started by hand (Actions → ci → Run workflow → vm_test) to save minutes.

Every PR description lists: task ID, what changed, tests run with the exact command and result,
known failures, licence impact, and how to roll back (AGENTS.md handoff).

## Licensing

Licences for Xyn code are not decided yet (docs/09). Don't add licence headers or a LICENSE file
until that decision is made. Don't commit third-party audio, SDKs or binaries.
