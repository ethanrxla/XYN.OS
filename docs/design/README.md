# XynOS design system

**Status:** Proposed (first draft, 2026-11-29). Nothing here is implemented in a shell yet; the founder accepts or changes it. It refines the "dark neutral theme with color-coded tracks and readable meters" line in [03 DAW experience](../03-daw.md) and stays inside ADR 005 (Rust shell, Iced or egui undecided) and ADR 006 (KDE/Wayland base, one Music environment).

The look in one sentence: **Pro Tools discipline with FL Studio energy.** Neutral blue-grey surfaces, strict rows and columns and honest meters, with an amber step sequencer, colourful pattern clips and a fast browser of "seeds".

![Shell layout mockup](../../design/preview/layout.png)

## Read in this order

| Doc | What it settles |
|---|---|
| [01 Principles](01-principles.md) | What we take from FL Studio, Pro Tools, REAPER and Ableton, and the rules every screen follows |
| [02 Tokens](02-tokens.md) | Colour, type, spacing, sizes, motion. The numbers |
| [03 Components](03-components.md) | Knob, fader, meter, step button, channel rack row, mixer strip, track header, clip, browser, transport |
| [04 Layout](04-layout.md) | The founder's sketch turned into a measured shell layout |
| [05 Asset pipeline](05-asset-pipeline.md) | Blender on the RTX 5070, Figma, image models: what each is for and how to run it |

## Files

| Path | Purpose |
|---|---|
| `design/tokens/xyn.tokens.json` | **Source of truth.** W3C design-token format. Edit only this |
| `design/tokens/xyn.tokens.css` | Generated CSS variables (used by the previews) |
| `design/kde/XynDark.colors` | Generated KDE Plasma colour scheme |
| `design/tools/build_tokens.py` | Generator and contrast checker. `--check` fails on stale output or a broken contrast rule |
| `design/preview/*.html`, `*.png` | Static mockups drawn only from the tokens. `node design/preview/shot.js` re-renders the PNGs |
| `design/blender/*.py` | Starter Blender scripts: knob filmstrip, fader cap, wallpaper |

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

- `python3 design/tools/build_tokens.py --check`: all 19 contrast rules and 24 track-colour label checks pass.
- `design/preview/layout.png` and `components.png` rendered with headless Chromium from the committed HTML.
- The three Blender scripts ran to completion on Blender 5.3 (the `bpy` Python module) using CPU rendering at small sizes. **Not** run on the RTX 5070, in the Blender application, or inside the VM. Test renders: `design/preview/blender_controls_test.png`, `blender_wallpaper_test.jpg`.

## Rules that come from AGENTS.md

- Inspiration, never imitation. No proprietary DAW source, assets, icons, fonts or pixel-for-pixel layouts. Do not feed DAW screenshots to image models to clone a skin.
- Music only. No theme "modes"; one dark theme for v1. A light theme is not planned.
- State is never colour alone. Every coloured state also has a letter, icon or position.
- The UI shows playing or recording only after the engine confirms it.

## Open questions for the founder

1. **Seeds.** This draft treats "seeds" as the XynOS word for anything you can drag out of the browser to start a sound: samples, presets, patterns, Recall captures. Confirm or correct.
2. **Top-bar knobs.** The sketch shows six round controls on the left. This draft makes them Master, Monitor, Swing and three assignable macros. Say which controls you actually want there.
3. **The right-hand block in the sketch** (under the playlist) is read here as the Mixer peek. It could equally be an inspector.
4. **Mute is blue** so it never looks like the amber accent. Pro Tools users expect orange. Easy to swap in the token file.
5. **Rendered or vector knobs** as the default. This draft says vector by default, Blender filmstrips as an optional skin ([05](05-asset-pipeline.md#the-short-answer)).
