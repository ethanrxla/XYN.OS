# ADR 016 — Pin nixpkgs to the NixOS 26.11 channel tarball

**Status:** Proposed (28 Nov 2026)

## Context

ADR 001/002 require a pinned NixOS release that Musnix supports. On 28 Nov 2026 the current stable
release is 26.05 (end of life 31 Dec 2026) and 26.11 is in beta, due as final at the end of November.
Fetching `github:` flake inputs needs the GitHub API, which rate-limits anonymous CI and is not
reachable from every build environment we use.

## Decision

- `nixpkgs` input: `https://channels.nixos.org/nixos-26.11/nixexprs.tar.xz`. `flake.lock` records the
  immutable `releases.nixos.org` URL and hash, so builds are reproducible until someone re-locks.
- `musnix` input: `git+https://github.com/musnix/musnix`, following our nixpkgs.
- `system.stateVersion = "26.11"`.

## Consequences

- The lock currently points at a 26.11 beta (`26.11beta285`). Re-lock with
  `nix flake update nixpkgs` once 26.11 final ships, then re-run `scripts/check` and the VM test.
- Updates are deliberate: one PR per re-lock, with the evaluation and VM-test results in the PR.
- Switching back to `github:NixOS/nixpkgs/nixos-26.11` later is a one-line change.
