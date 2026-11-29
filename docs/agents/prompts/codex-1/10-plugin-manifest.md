# 10: Plugin parameter manifests

Branch: `codex/c1-manifests`, from 09's branch.

Define a versioned plugin parameter manifest (docs/04: role such as compressor or EQ, stable parameter IDs, display name, unit, range, type, display-to-normalized conversion, version compatibility). Add an open test manifest under `tests/fixtures/manifests/` for a made-up compressor and EQ, licensed CC0-1.0, shaped like an RXLA plugin (one MCP-controllable instance per track, multi-input, sidechain). Add `fx.setParamValue` that takes a unit value (for example `-24 dB`, `5:1`, `100 %`), validates it against the manifest, converts to normalized, and rejects unit mismatches, NaN and out-of-range values with no silent clamping. Plugins without a manifest keep using normalized `fx.setParam` only.

Done when: tests cover each unit type, rejection cases, and manifest version mismatch. List open RXLA manifest questions in the notes file.
