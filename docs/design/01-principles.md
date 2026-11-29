# 01 — Principles

## What we take from each reference

Ideas and working habits only. See the imitation rule in the [README](README.md#rules-that-come-from-agentsmd).

| Reference | Weight | What XynOS borrows | What it leaves behind |
|---|---|---|---|
| FL Studio | Primary | Step sequencer as the fastest way to start a beat; patterns you paint onto a playlist; a browser that is always open; coloured, named everything; a hint line that explains what is under the pointer | Separate channel, playlist-track and mixer-track identities ([03 DAW](../03-daw.md) already rejects this); floating windows that get lost |
| Pro Tools | Primary | Strict track rows; inserts, sends and I/O visible on the track; unmistakable mute, solo and record; neutral grey that lets clip colour carry meaning; trustworthy meters | Two rigid windows; modal edit tools as the only way to work |
| REAPER | Supporting | One universal track type; density; everything dockable and remappable; themes driven by plain files | The unstyled default look |
| Ableton Live | Supporting | Flat vector controls that scale to any DPI; one window; clip colour as the main organising tool; Session grid | Tiny low-contrast text |

## Rules

1. **Sound first, chrome last.** The brightest things on screen are audio facts: lit steps, meters, clips, the playhead. Panels, borders and labels stay quiet. If chrome is more saturated than content, it is wrong.
2. **One project, many views.** Rack, playlist and mixer show the same tracks with the same colour and name. Selecting a channel in the rack selects its strip and its track header.
3. **Amber means "this will sound" or "this is the value".** Lit steps, knob arcs, fader fill, the playhead. Violet means "selected or focused". Nothing else uses those two colours.
4. **Fixed colours for fixed meanings.** Play green, record red, solo yellow, mute blue, clip red. They never change with track colour or theme.
5. **Never colour alone.** M, S and ● letters and glyphs, a different shape for the playing step, numeric peak readouts next to meters. Works for colour-blind users and in the terminal view.
6. **Everything on the grid.** 4 px spacing grid, fixed row heights, fixed strip widths. Panels resize in whole rows and whole steps where possible.
7. **Numbers are monospaced and stay put.** Time, tempo, dB and percentages use tabular figures so they do not jitter while they change.
8. **Dense but legible.** 13 px body text, 11 px labels, 10 px only for scale marks. Primary text contrast is 7:1 or better; the generator enforces it.
9. **Every pointer action has a keyboard path** and a visible 2 px violet focus ring. Smallest pointer target is 20 px.
10. **Honest state.** Transport, record and meters reflect engine events, not button presses. A pending action shows as pending (dimmed amber), an error as red with text.
11. **Motion only where it informs.** Meters, playhead and steps update instantly. Panels may ease for 160 ms. Nothing bounces, glows or pulses for decoration.
12. **Vector first.** Controls are drawn from tokens so they stay sharp at any scale and re-theme from one file. Rendered 3D art is a skin on top, never a requirement.

## Vocabulary

| Word | Meaning |
|---|---|
| Seed | Anything draggable from the browser that starts a sound: sample, preset, pattern, Recall capture. *Assumed from the sketch; to confirm* |
| Channel rack | The Compose view's list of instruments with a step grid per row |
| Playlist | The Arrange timeline of clips and pattern blocks |
| Strip | One vertical mixer channel. Same object as the track, per [03 DAW](../03-daw.md) |
| Well | A sunken, darker area that holds a value: meter trough, fader slot, number field |
