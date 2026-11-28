# 08 — Development host, build, VM and agent infrastructure

## Chosen workflow

Windows 11 is the daily host. WSL2 Ubuntu holds the agents (Codex/Claude Code), canonical Git checkout, Nix package manager, dev shells and builds. VMware Workstation Pro runs an ordinary x86_64 NixOS guest on Windows; VirtualBox/Hyper-V fallback. QEMU not required for local workflow, optional generated VM and NixOS test driver on a suitable Linux/KVM runner. WSL2 is not the test OS: it uses Microsoft's kernel and different audio/display environment. Keep source under `~/projects/xynos` on Linux filesystem, not `/mnt/c`. Keep VM virtual disk on fast external SSD if capacity permits; preserve other data, use growable disk, keep free-space headroom. Do not repartition internal SSD. Native Pop!_OS retained for troubleshooting, and external/dedicated SSD XynOS for late timing tests only after human backup/approval.

```mermaid
flowchart LR
  W[Windows 11] --> L[WSL2 Ubuntu: agents / Git / Nix]
  W --> V[VMware: XynOS guest]
  L -->|SSH / Nix closure / logs| V
  L --> G[GitHub source / CI]
  G --> T[Linux runner / optional QEMU tests]
  G --> N[Approved bare-metal XynOS profile]
```

## Human bootstrap (once)

1. Enable AMD SVM if necessary; install/update WSL2 from admin PowerShell (`wsl --install -d Ubuntu`, `wsl --update`, `wsl -l -v`). Verify Ubuntu version 2 and adequate disk. Install Nix following official WSL2 instructions [R41]; verify `nix --version`, build and flakes support; enable flakes/nix-command in appropriate user config if needed. Ensure systemd/daemon method matches chosen installer. Do not let agents install arbitrary curl scripts or elevate on host.
2. Install current VMware Workstation from official source [R44]; verify coexistence with WSL2/Hyper-V active (performance and features can differ); no disabling host security for speed. Create guest: UEFI, x86_64, 6–8 vCPUs, 8–10 GB RAM, growable 100–150 GB disk on SSD, NAT, virtual audio, graphics acceleration only if stable. On 32 GB host initial WSL2 limit ~10–12 GB, guest ~8–10 GB, leave 10+ GB for Windows and overhead; reduce build jobs when pressure rises. Future 64 GB optional, not required. Don't allocate all RAM. WSL2 `.wslconfig` is human-managed and requires `wsl --shutdown` to apply; adjust only after measurement.
3. Download official NixOS x86_64 graphical ISO OR build custom ISO from flake once defined; install only virtual disk. Guest has unprivileged `developer` account, SSH public key, no root/password login, NAT/private networking, restricted sudo for approved activation only. Keep guest disk snapshots pre-deploy, not sole backups. Configure VMware NAT/host-only address reachable from WSL; verify using `ssh developer@<guest-address>` with host-key pinning. Never open public port forwards. If direct WSL route fails, use approved Windows SSH forwarding or guest console; record setup.
4. Create repository and copy this pack to root. Initialize git, set remote explicitly, set agent worktrees. `flake.lock` and all build manifests committed. Store private credentials separately. Install coding agents per their official instructions, grant repo-only write scope, no blanket sudo. Agent boots/deploys guest and test results via SSH; use VM console/manual screenshot for GUI listening tests.

## Target flake design (not implemented)

`nixosConfigurations.xyn-vm`, `xyn-desktop`, `xyn-iso` share modules; per-host hardware config, bootloader, graphics, device and user options separate. Outputs `packages.x86_64-linux`, `devShells`, `checks`, `apps` for test/lab. Pin NixOS stable release selected during Phase 1, Musnix revision, engine sources and toolchains; avoid unsupported unstable mixes without test. All input hashes lock after successful build. Use Nix derivation for Rust/Cargo package builds (CMake only for approved upstream or ABI compatibility dependencies), fixed inputs, no network from build sandbox, clean logs. Enable PipeWire/PulseAudio compatibility/ALSA/JACK as appropriate; do not run independent PulseAudio/JACK servers by default. Pin system and test plugin packages. Hardware support test NVIDIA driver, kernel pairing, Secure Boot, interface driver only on native profile.

## Daily deployment (examples for agents to implement and validate)

```bash
# WSL2 repo, after flake is implemented
nix develop
nix flake check
nix build .#nixosConfigurations.xyn-vm.config.system.build.toplevel
# copy built closure to authorized guest; SSH server and Nix trust configured
nix copy --to ssh://developer@GUEST ./result
# alternative nixos-rebuild remote activation if tool installed and approved:
nixos-rebuild test --flake .#xyn-vm --target-host developer@GUEST --sudo
# verify service health first, then explicit switch to persist
```

Actual remote tool flags and trust configuration must match pinned Nix/nixos-rebuild version; use supported `nixos-rebuild` tooling from Nix shell or guest when unavailable on WSL. `test` activation is temporary, `switch` persists; never deploy to bare metal by default. Nix store trust may require signed closures or authorized restricted deployment user; do not disable signature checks globally. Fallback: git checkout exact commit inside guest and build there with Nix, repo remains authoritative. Guest rebuild must not mutate source. ISO output expected `nix build .#nixosConfigurations.xyn-iso.config.system.build.isoImage` after module created. Optional QEMU `nix build .#nixosConfigurations.xyn-vm.config.system.build.vm` on compatible Linux, not required to run in WSL. Tests can use headless Linux CI and manual VMware GUI checks. Use scripts `scripts/check`, `scripts/build-vm`, `scripts/deploy-vm`, `scripts/test-vm`, `scripts/build-iso` with safe host allowlist and dry-run; no destructive commands. Agents must implement and test these scripts.

## CI and release

PR checks: cargo fmt/clippy/test and unit tests for any approved C/C++ bridge, schema/DSL fixtures, Nix eval/build, offline audio render, pluginval tests with open test plugin, dependency/SBOM and secret scan. Integration: guest boot and session API smoke, CLI/GUI state sync, capture/export/reopen, crash recovery; QEMU NixOS test driver on Linux if available, VMware manual/SSH otherwise. Cache build closures only trusted/signature verified; no paid plugin binaries or private credentials in CI. CI uses bounded jobs, avoid uncontrolled paid runners; local builds fallback. Nightly test jobs optional. Release ISO, checksum/signature, source commit, lockfile, licenses and notices, SBOM, supported device matrix, known limitations and rollback/backup guide. Publish only after human approval.

## Agent coordination

Architect creates issue IDs with dependencies and acceptance IDs; branch/worktree per issue, merge queue; no simultaneous edits to contract without review. One agent may fill roles; WSL build and guest tests scheduled, no parallel guest activation. QA independent from implementation where possible. Maintain `docs/adr/`, `docs/status.md`, `benchmarks/results/<date>-<commit>.json`, `tests/fixtures/`. Manual check owner listens to audio and verifies GUI; agents report actual commands/results and blockers. Source, not VM, is authority.

## Rust workspace and CI
Use a pinned toolchain in Nix and rust-toolchain.toml; commit Cargo.lock and flake.lock. Package with Nix rustPlatform/buildRustPackage or another reviewed reproducible Cargo integration, including fixed git/source hashes and vendored dependencies for offline builds. Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `cargo build --workspace --locked` and `nix flake check` where configured; record commands and feature sets. Native audio/GUI integration requires actual guest or native runs; no cloud-only claims. Cloud agents may prepare branches/CI, then deploy through SSH to VMware when the founder is available. Limit concurrent builds to available RAM/disk. See docs/13-rust-tui.md.
