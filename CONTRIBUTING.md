# Contributing to XynOS

Read [AGENTS.md](AGENTS.md) first. It is binding for people and agents alike. The short version:

- v1 is music only. Every change must serve music creation, recording, mixing, audio processing,
  plugin development or the system needed to run them.
- One issue, one branch (`<owner>/<task-id>-<slug>`), one pull request. Pull requests are reviewed
  and merged by the founder; nothing merges automatically.
- Never touch the host OS, Windows, Pop!_OS or disk partitions from scripts or tests.
- Report only results you actually ran. VM/GUI checks nobody observed are marked pending.
- New Xyn-owned code is Rust (AGENTS rule 7). No `unsafe` outside small reviewed modules; the
  workspace forbids it by default. Nothing that allocates, locks or blocks runs on an audio thread.

## Licence

XynOS is licensed AGPL-3.0-or-later ([LICENSE](LICENSE), [ADR 018](docs/adr/018-license.md)). By
sending a pull request you license your change under the same terms. Third-party code keeps its
own licence and needs the provenance note required by AGENTS rule 2.

## Environment

Any Linux with Nix (flakes enabled), including WSL2 Ubuntu. Then:

```
nix develop        # pinned Rust toolchain, Nix linters, PipeWire/JACK/ALSA headers, sox
scripts/check      # evaluate everything, Nix lint, Rust fmt/clippy/test, fixtures (no VM)
scripts/test-vm    # headless VM audio test (needs /dev/kvm)
nix fmt            # format Nix files
cargo fmt --all    # format Rust
```

Day to day inside `nix develop`, the usual Cargo loop works:
`cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.

## Layout

| Path | What |
|---|---|
| `flake.nix` | inputs (ADR 016), hosts, checks, dev shell |
| `Cargo.toml`, `crates/` | Rust workspace (docs/13): `xyn-model` (project types), `xyn-protocol` (Control API envelopes) |
| `rust-toolchain.toml`, `rust.nix` | pinned toolchain (must equal nixpkgs rustc) and offline Nix builds of the workspace |
| `modules/` | reusable NixOS modules: `base`, `audio`, `desktop`, `security` (`xyn.*` options) |
| `hosts/` | `vm` (QEMU), `vbox` (VirtualBox OVA), `iso` (live only for now), `desktop` (native, not deployable yet) |
| `tests/` | `fixtures/` generated audio, `nixos/` VM tests |
| `scripts/` | build, test and guarded deploy helpers |
| `docs/` | spec (01–12), `adr/`, `runbooks/`, `status.md` |

## Pull requests

CI runs `nix flake check --no-build` and `scripts/check` on every PR that touches Nix, Rust,
scripts or tests. The VM test is started by hand (Actions → ci → Run workflow → vm_test) to save minutes.

Every PR description lists: task ID, what changed, tests run with the exact command and result,
known failures, licence impact, and how to roll back (AGENTS.md handoff).

## Licensing

Licences for Xyn code are not decided yet (docs/09). Don't add licence headers or a LICENSE file
until that decision is made. Don't commit third-party audio, SDKs or binaries.
