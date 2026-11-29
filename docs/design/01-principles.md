# 01 — Principles

## Who this is for

A trap and hip-hop producer who thinks in patterns: 808s, hi-hat rolls, a melody loop, a vocal. The screen should feel like a studio at night: dark, dense, quiet, with a few bright things that matter.

## What we take from each reference

Workflow and working habits only. See the imitation rule in the [README](README.md#rules-that-come-from-agentsmd).

| Reference | Weight | What XynOS borrows | What it leaves behind |
|---|---|---|---|
| FL Studio | **Lead** | The channel rack and its step grid; patterns painted onto a playlist from a picker; the piano roll as the main composing tool; one tool palette (draw, paint, delete, mute, slip, slice, select, zoom, audition) shared by playlist and piano roll; a light for mute on every row; an always-open browser; a hint line; floating, dockable windows; slim mixer strips with the insert rack for the selected strip beside them | Separate channel, playlist-track and mixer-track identities ([03 DAW](../03-daw.md) keeps one track); its artwork, icons and exact colours |
| Pro Tools | Second | Meters you can trust, with numeric peaks and a latched clip light; visible routing; a console view with inserts on every strip for mixing and tracking; record arm that is impossible to miss | Two rigid windows; modal tools as the only way to work |
| REAPER | Supporting | One universal track type; everything dockable and remappable; themes driven by plain files | The unstyled default look |
| Ableton Live | Supporting | Flat vector controls that scale to any DPI; clip colour as the main organising tool; Session grid | Tiny low-contrast text |

## Rules

1. **Sound first, chrome last.** The brightest things on screen are audio facts: lit steps, notes, clips, meters, the playhead. Panels, borders and labels stay quiet.
2. **One project, many views.** Rack, playlist, piano roll and mixer show the same tracks with the same colour and name. Muting Perc dims it in all of them at once.
3. **Amber is "active", violet is "selected".** Amber marks the thing in use: the current tool, the playhead, a knob's value, a fader's fill, the open tab. Violet marks what you picked: a channel, a strip, clips, notes, the loop range, keyboard focus.
4. **A light means on.** Every channel, playlist track and mixer strip has one small light. Lit green is on, unlit is muted, yellow with a ring is solo. Click toggles, Ctrl-click solos. There is no separate mute button anywhere.
5. **Steps are pale, not neon.** Lit steps are silver and gold on slate and bronze groups of four. The rack should read as a list of instruments with a rhythm beside each, not as a light show.
6. **Never colour alone.** Lit against unlit, a ring for solo, a glyph for record, numeric peaks beside meters, note names on notes.
7. **Tools are the same everywhere.** The nine tools, their order, their icons and their letters are identical in the playlist and the piano roll. Right-click deletes in both.
8. **Everything on the grid.** 4 px spacing grid, fixed row heights, fixed step and strip widths.
9. **Numbers are monospaced and stay put.** Time, tempo, dB and percentages use tabular figures so they do not jitter.
10. **Dense but legible.** 13 px body text, 11 px labels, 10 px only for scale marks and tabs. Primary text contrast is 7:1 or better; the generator enforces it.
11. **Every pointer action has a keyboard path** and a visible 2 px violet focus ring.
12. **Honest state.** Transport, record and meters reflect engine events, not button presses. A pending action shows as pending, an error as red with text.
13. **Motion only where it informs.** Meters, playhead and steps update instantly. Panels may ease for 160 ms. Nothing pulses for decoration.
14. **Vector first.** Knobs, steps and faders are drawn from tokens so they stay sharp at any scale and re-theme from one file. Blender renders are a skin on top, never a requirement.

## Vocabulary

| Word | Meaning |
|---|---|
| Seed | Anything you drag out of the browser: a sample, a loop, a preset, a pattern, a Recall capture |
| Channel rack | The list of instruments with a step grid or note preview per row |
| Playlist | The arrangement: patterns, audio and automation placed on tracks over time |
| Picker | The list at the left of the playlist that holds what you can paint: patterns, audio, automation |
| Strip | One mixer channel. The same object as the track, per [03 DAW](../03-daw.md) |
| Light | The small round on/off indicator on a channel, track or strip |
| Well | A sunken, darker area that holds a value: meter trough, fader slot, number field |
