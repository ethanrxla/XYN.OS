Effort: high (block B, prompts 16a, 16b, 17, 18 and 19)

# 17: Audio clips, assets and the tempo map (T09 model half)

Branch: `codex/c2-audio-clips`, from 16a's commits on `codex/c2-journal`.

- An asset registry: audio files referenced by SHA-256 and a path relative to the project root, never absolute by default. `asset.register` validates the path stays inside the root.
- `audioClip.place`, `audioClip.trim`, `audioClip.split`, `audioClip.fade`: non-destructive edits on a clip referencing an asset (offset, length, fade in and out with a curve). Clips can't overlap on one track. Split gives two clips with fresh IDs and no lost samples.
- A tempo map with tempo and meter changes at tick positions (960 PPQ). Exact integer conversion between ticks and sample positions at a given sample rate, with the rounding rule documented. Existing `transport.setTempo` stays the transport tempo; document how it relates to the map.
- Undoable, transactions, saved with a schema bump and migration test.

Done when: tests cover each edit, split and trim leaving the asset untouched, overlap rejection, a path escape, tick-sample round trips across tempo changes at 44.1, 48 and 96 kHz, undo and save/reopen.
