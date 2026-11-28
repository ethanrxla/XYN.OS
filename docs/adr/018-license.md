# ADR 018: Xyn-owned code is licensed AGPL-3.0-or-later

- **Status:** Accepted by the founder, 28 Nov 2026
- **Settles:** the open licence question in [09 Security & licensing](../09-security-licensing.md) and
  [13 Rust & TUI](../13-rust-tui.md) for code written in this repository

## Decision

Code, Nix modules, scripts and docs written for XynOS in this repository are licensed under the
GNU Affero General Public License, version 3 or (at your option) any later version
(SPDX `AGPL-3.0-or-later`). The full text is in [LICENSE](../../LICENSE). Rust crates declare it
through `license.workspace = true`.

The founder chose AGPL. The "or later" variant is the FSF's recommended default. It can still be
narrowed to `AGPL-3.0-only` before the first external contribution, because all code so far is
the founder's.

## Scope and limits

- Third-party components keep their own licences. Maolan (BSD-2-Clause, reported), SoundCraft and
  Transit (MIT/Apache-2.0, reported), JUCE (AGPLv3/commercial), Sushi (AGPLv3/commercial) and
  every crate still go through the per-revision audit and SBOM in docs/09. Permissive code can be
  combined into an AGPL work. The reverse is not true.
- Generated test fixtures in `tests/fixtures/` stay CC0-1.0.
- Proprietary RXLA plugins are separate works that the user installs. Hosting them is not a
  licence grant either way, and the docs/09 rule stands: get clarification before distributing
  them alongside XynOS. This ADR is not legal advice.
- AGPL section 13 applies when users interact with a modified XynOS over a network (for example
  the Control API exposed to remote clients). Such builds must offer their source.

## Consequences

- Contributors license their contributions under the same terms (see CONTRIBUTING).
- Engine spike crates and adapters written here are AGPL even when they wrap a permissive engine.
