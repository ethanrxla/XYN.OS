# XynOS design system

**Status:** Proposed, draft 2 (2026-11-29). Nothing here is implemented in a shell yet; the founder accepts or changes it. It refines the "dark neutral theme with color-coded tracks and readable meters" line in [03 DAW experience](../03-daw.md) and stays inside ADR 005 (Rust shell, Iced or egui undecided) and ADR 006 (KDE/Wayland base, one Music environment).

The look in one sentence: **FL Studio's workflow for a trap producer, kept honest by Pro Tools metering.** Gunmetal slate, a compact channel rack with silver and gold steps, a playlist you paint patterns onto, a clean piano roll, a lit LED for "on" everywhere, and a seeds browser that is always open.

![Shell layout mockup](../../design/preview/layout.png)

![Piano roll mockup](../../design/preview/pianoroll.png)

## Read in this order

| Doc | What it settles |
|---|---|
| [01 Principles](01-principles.md) | What we take from FL Studio, Pro Tools, REAPER and Ableton, and the rules every screen follows |
| [02 Tokens](02-tokens.md) | Colour, type, spacing, sizes, motion. The numbers |
| [03 Components](03-components.md) | Knob, mute light, tools, steps, channel rack, mixer strip, playlist track, clip, browser, top bar |
| [04 Layout](04-layout.md) | The founder's sketch turned into a measured shell layout |
| [05 Asset pipeline](05-asset-pipeline.md) | Blender on the RTX 5070, Figma, image models: what each is for and how to run it |
| [06 Piano roll](06-piano-roll.md) | Keys, grid, notes, ghost notes, slides, velocity lane |

## Files

| Path | Purpose |
|---|---|
| `design/tokens/xyn.tokens.json` | **Source of truth.** W3C design-token format. Edit only this |
| `design/tokens/xyn.tokens.css` | Generated CSS variables (used by the previews) |
| `design/kde/XynDark.colors` | Generated KDE Plasma colour scheme |
| `design/tools/build_tokens.py` | Generator and contrast checker. `--check` fails on stale output or a broken contrast rule |
| `design/preview/*.html`, `*.png` | Static mockups drawn only from the tokens. `node design/preview/shot.js` re-renders the PNGs |
| `design/blender/*.py` | Blender scripts: step sprites, knob filmstrip, fader cap, wallpaper |
| `design/assets/skin/` | Rendered sprites that are committed so the OS build never needs Blender |

Change a colour: edit the JSON, run `python3 design/tools/build_tokens.py`, run `node design/preview/shot.js`, look at the PNGs, commit all of it.

## Try the colour scheme in the VM

Not yet wired into the Nix modules (that is an OS-owner change to `modules/desktop`, untested here). By hand, inside the guest:

```sh
mkdir -p ~/.local/share/color-schemes
cp design/kde/XynDark.colors ~/.local/share/color-schemes/
plasma-apply-colorscheme XynDark
```

This is a per-user setting that a rebuild does not manage. It has **not** been applied in a VM from this change; treat it as pending until someone looks at the result.

## Evidence for this draft

- `python3 design/tools/build_tokens.py --check`: all 27 contrast rules and 24 track-colour label checks pass.
- `layout.png`, `pianoroll.png`, `components.png` and `rack_skin.png` in `design/preview/` were rendered with headless Chromium from the committed HTML.
- The four Blender scripts ran to completion on Blender 5.3 (the `bpy` Python module) using CPU rendering at small sizes. `design/assets/skin/steps@3x.png` is the output of `step_sprites.py`. **Not** run on the RTX 5070, in the Blender application, or inside the VM.

## Rules that come from AGENTS.md

- **FL Studio's workflow, not its skin.** The rack, playlist, tools, mute lights and shortcuts work the way an FL user expects. The colours, icons, artwork and exact proportions are our own. No proprietary DAW source, assets, icons, fonts or pixel-for-pixel layouts, and no feeding DAW screenshots to image models to clone a look. Reference screenshots stay out of the repository.
- Music only. No theme "modes"; one dark theme for v1. A light theme is not planned.
- State is never colour alone. Lit versus unlit, a ring for solo, a glyph for record.
- The UI shows playing or recording only after the engine confirms it.

## Decisions made by the founder (2026-11-29)

| Question | Decision |
|---|---|
| Overall direction | More FL Studio, with a trap producer's look. The first draft's step sequencer read as EDM |
| Seeds | Anything you drag out of the browser |
| Knobs | Vector by default. Blender renders are an optional skin |
| Top-bar knobs | Master, Monitor, Swing and three macros for now, with more controls in the bar in the manner of FL Studio |
| The block on the right of the sketch | The mixer |
| Mute | A light, as in FL Studio: lit is on, unlit is muted. The same light in the channel rack, the playlist and the mixer. No blue or orange mute button |
| Piano roll | Must be clean |
| Tools | Draw, paint, delete, mute, slip, slice, select, zoom and audition, as in FL Studio |

## Still open

1. **What else belongs in the top bar.** Draft 2 adds Pitch, tap tempo, pattern/song switch, a time-format switch, count-in, wait-for-input, overdub, loop record, an output scope and peak meter, and memory next to CPU. Say what is missing or unwanted.
2. **Solo.** With the mute button gone, solo is Ctrl-click on the light, and the light turns yellow with a ring. Confirm, or ask for a visible S button.
3. **Record arm** stays as a small red button at the foot of each mixer strip. It is needed for recording vocals and guitar.
4. **Steps are silver and gold** on slate and bronze groups. This is the "trap" palette; it is one token edit away from any other pair.
