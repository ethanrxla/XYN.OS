# XynOS design system

**Status:** Proposed, draft 4 (2026-11-29), with a first draft of the logo, a first draft of tracks (plug-in slots on every playlist row and a mixer redrawn to match) and the founder's hand-and-coins drawing traced for the boot screen and stood up as a 3D relief in Blender. Nothing here is implemented in a shell yet; the founder accepts or changes it. It refines the "dark neutral theme with color-coded tracks and readable meters" line in [03 DAW experience](../03-daw.md) and stays inside ADR 005 (Rust shell, Iced or egui undecided) and ADR 006 (KDE/Wayland base, one Music environment).

The look in one sentence: **the workflow and feel of FL Studio 12 for a trap producer, kept honest by Pro Tools metering.** Steel-blue slate, grey tool windows that read as hardware sitting on the arrangement, a channel rack of chunky buttons you want to press, a playlist you paint patterns onto, a clean piano roll, a light for "on" everywhere, and a seeds browser that is always open. Parts that look better as objects (step buttons, fader caps, knob bodies, lights, piano keys, transport buttons) are rendered in Blender; everything else is vector.

![Shell layout mockup](../../design/preview/layout.png)

![Channel rack close-up](../../design/preview/rack.png)

![Mixer close-up](../../design/preview/mixer.png)

![Piano roll mockup](../../design/preview/pianoroll.png)

## Read in this order

| Doc | What it settles |
|---|---|
| [01 Principles](01-principles.md) | What we take from FL Studio, Pro Tools, REAPER and Ableton, and the rules every screen follows |
| [02 Tokens](02-tokens.md) | Colour, type, spacing, sizes, motion. The numbers |
| [03 Components](03-components.md) | Mute light, knob, tools, step button, channel rack, mixer strip, fader, playlist track, clip, browser, top bar |
| [04 Layout](04-layout.md) | The founder's sketch turned into a measured shell layout |
| [05 Asset pipeline](05-asset-pipeline.md) | What is rendered in Blender and what stays vector, how to run it on the RTX 5070, and where Figma and image models fit |
| [06 Piano roll](06-piano-roll.md) | Keys, grid, notes, ghost notes, slides, velocity lane |
| [07 Brand](07-brand.md) | The Xyn.OS logo: what is the founder's artwork, how the .OS was drawn, the files and how to use them |
| [08 Tracks](08-tracks.md) | One track in the playlist, the rack and the mixer: numbering, a bus as a folder, insert and send slots on every playlist row, the mixer's docks, receive keys and track panel, and what the engine cannot hold yet |
| [09 Hand and coins](09-hand-and-coins.md) | The founder's drawing for the boot screen, traced into curves: what his picture is, how it was traced without losing a hatch stroke, the layers and the three coins, the colouring chosen for Xyn.OS, and how the trace was checked |
| [10 The hand and coins in 3D](10-hand-relief.md) | That drawing as a relief in Blender: the height each part is given, where one coin ends on another, why the coins lean, the lights and finishes, and how the relief is checked against the drawing |

## Files

| Path | Purpose |
|---|---|
| `design/tokens/xyn.tokens.json` | **Source of truth.** W3C design-token format. Edit only this |
| `design/tokens/xyn.tokens.css` | Generated CSS variables (used by the previews) |
| `design/kde/XynDark.colors` | Generated KDE Plasma colour scheme |
| `design/tools/build_tokens.py` | Generator and contrast checker. `--check` fails on stale output or a broken contrast rule |
| `design/preview/*.html`, `*.png` | Static mockups drawn from the tokens and the sprites: `layout`, `rack`, `mixer`, `tracks`, `pianoroll`, `components`, `skin`, the logo sheet `brand` and the hand-and-coins sheet `hand`. `node design/preview/shot.js` re-renders the PNGs. `hand_relief_still.jpg` and `hand_relief_close.jpg` are the two Blender pictures of the hand and coins in 3D |
| `design/preview/check.js` | Opens the rendered mockups and fails if the playlist, the rack and the mixer disagree about a track, if a name is cut off, if a part is a different size on one page, if a floating window hides a track row, if a level meter does not turn yellow and amber where its scale says, if a strip, a wide strip and the panel disagree about phase, swap, separation or the effects key, if a track with its effects off does not show its plug-ins held, or if a strip's parts are not in the same places on whole pixels on every page |
| `design/preview/fonts/` | Barlow Semi Condensed (SIL OFL 1.1) for the previews, with its licence |
| `design/blender/*.py` | Blender scripts: step buttons, fader cap, knob body, lights, piano keys, transport buttons, knob filmstrip, wallpaper, and the hand and coins as a relief |
| `design/assets/skin/` | The rendered sprites and a JSON description of each. Committed, so the OS build never needs Blender |
| `design/brand/` | The Xyn.OS logo as SVG: on dark, on light, one colour, the stroke alone, the icon. `src/xyn-os.paths.json` holds the two outlines traced from the founder's artwork. Also the hand-and-coins picture: as made, in the colours chosen for Xyn.OS, lines only, and a guide to its coins. `src/hand-coins.paths.json` holds its five traced layers |
| `design/tools/build_brand.py` | Builds the logo files and the hand-and-coins files. `--check` fails on stale output |
| `design/tools/trace_brand_source.py`, `outline_fit.py` | Made the traced outlines from the founder's source file. Needed again only if the artwork changes |
| `design/tools/trace_hand_source.py`, `check_hand_trace.py` | Traced the hand-and-coins picture, and check the built files against it. Both need the founder's picture, which is not in the repository |
| `design/tools/check_hand_relief.py` | Renders the 3D hand and coins from straight above and fails if that is not the drawing in `design/brand/hand-coins-on-dark.svg`. Needs Blender |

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

- `python3 design/tools/build_tokens.py --check`: all 48 contrast rules, 11 darker-than checks and 24 track-colour label checks pass, and the generated files are current.
- `node design/preview/check.js`: all 36 checks pass. What they cover, and how the check was shown to be able to fail, is in [08](08-tracks.md#evidence).
- The nine PNGs in `design/preview/` were rendered with headless Chromium from the committed HTML. The top bar of `layout.html` was measured in the browser and fits 1920 px with about 10 px to spare.
- All eight Blender scripts ran to completion on Blender 5.3 (the `bpy` Python module) with **CPU** rendering. The six files in `design/assets/skin/` are their direct output at 3x and 192 samples, re-rendered for draft 4 with the deeper lighting described in [05](05-asset-pipeline.md#how-the-sprites-are-lit). `knob_filmstrip.py` and `wallpaper.py` were re-run at small sizes only, to confirm they still work with the shared helpers.
- `python3 design/tools/build_brand.py --check` passes. How closely the traced logo matches the founder's artwork is measured in [07](07-brand.md#evidence).
- `python3 design/tools/check_hand_trace.py` on the founder's picture: all 10 checks pass. None of the drawing's 276 shapes is lost or made up, and no pixel of the built file is more than 39 of 255 from his picture in brightness. The figures, and the eleven kinds of damage the check was shown to catch, are in [09](09-hand-and-coins.md#evidence).
- `python3 design/tools/check_hand_relief.py`: all six checks pass. Seen from straight above, the 3D hand and coins is the drawing: every pixel well inside a shape is exactly its colour, and no pixel at an edge is more than 50 of 255 off. Eleven planted faults fail the check or stop the script. `hand_relief.py` ran on the CPU like the other scripts; its still took 192 seconds and its close-up 366 at 1920 × 1080 and 128 samples. The figures, and what the comparison cannot see, are in [10](10-hand-relief.md#evidence).
- **Not** done: nothing has run on the RTX 5070, in the Blender application, or inside the VM. The colour scheme has not been applied to Plasma. No sprite has been drawn by a real toolkit; the previews are HTML.

## Rules that come from AGENTS.md

- **FL Studio's workflow and feel, not its pixels.** The rack, playlist, tools, mute lights and shortcuts work the way an FL Studio 12 user expects, and the controls have the same button-like build. The founder's FL Studio 12 screenshots were studied for structure, proportions and how light or dark each area is; the three FL Studio mixer pictures he sent later were used for structure and behaviour only, and [08](08-tracks.md#from-the-three-fl-studio-mixer-references) lists what was taken from them and what was not. The colours, icons, typeface and artwork are our own: no value in the tokens is copied from FL Studio, every sprite is modelled from scratch in `design/blender`, and the icons are original line drawings. No proprietary DAW source, assets, icons, fonts or pixel-for-pixel layouts, and no feeding DAW screenshots to image models to clone a look. Reference screenshots stay out of the repository.
- Music only. No theme "modes"; one dark theme for v1. A light theme is not planned.
- State is never colour alone. Lit versus unlit, a ring for solo, a glyph for record, a lit slot on a lit step.
- The UI shows playing or recording only after the engine confirms it.

## Decisions made by the founder (2026-11-29)

| Question | Decision |
|---|---|
| Overall direction | More FL Studio, with a trap producer's look. The first draft's step sequencer read as EDM |
| Which FL Studio | **FL Studio 12.** Look closely at it, the channel rack above all, which "should have a video game like feel" |
| Rendered assets | Render in Blender wherever it makes the OS more attractive ("example faders"), and take advantage of the RTX 5070 for whatever looks better rendered. This replaces the earlier "vector knobs" answer: knob bodies are now rendered, with a vector pointer and arc |
| Seeds | Anything you drag out of the browser |
| Top-bar knobs | Master, Monitor, Swing and three macros for now, with more controls in the bar in the manner of FL Studio |
| The block on the right of the sketch | The mixer |
| Mute | A light, as in FL Studio: lit is on, unlit is muted. The same light in the channel rack, the playlist and the mixer. No blue or orange mute button |
| Solo | **Right-click the light** |
| Depth of the renders | "The shades look more grey than black and the brown looks a bit washed"; he prefers the contours and shading of the vector drawing but the realism of the render. Draft 4: unlit steps, knob bodies and transport buttons are near black, the bronze is richer, and every rendered cap has a black outline, a light top edge and a dark lip |
| Logo | Take the XynPrize logo, "cut the Prize and add a cool .OS to it". Done in [07](07-brand.md): his X-y stroke and n are traced, the .OS is drawn to match, and the dot is the accent amber. Of the two tail lengths shown to him he chose the one shortened to the new word |
| Boot screen picture | The hand and coins, in 3D ("go 3d that would be sick"), with "something fresh" in the redrawing, but "the original has some detail we dont want to lose". [09](09-hand-and-coins.md) traces his picture shape for shape and offers a second colouring in the interface's slate, bronze, silver and gold. He chose that colouring for the boot screen; his neon original is kept. On 2026-11-29 he chose the 3D hand and coins as the next piece to build, and [10](10-hand-relief.md) is its first draft |
| Strip extras | Asked which of FL Studio's extra strip controls he uses (invert phase, swap left and right, stereo separation, all effects off), he answered "all of them". All four are on the mixer strip, on the wide strip and in the track panel: a separation knob under pan, phase and swap keys above the fader, an `FX` key beside arm. See [08](08-tracks.md#the-four-strip-extras) |
| Piano roll | Must be clean |
| Tools | Draw, paint, delete, mute, slip, slice, select, zoom and audition, as in FL Studio |

## Still open

1. **"Video game like feel."** Draft 3 reads this as: controls are chunky objects you press (rounded caps in sockets, bevelled buttons with a lip, a slot that lights on a lit step), matte like FL Studio 12, with no glow except the small lights. If it should go further (movement, sound, bolder colour), say how.
2. **Playing-step indicator.** Draft 2 underlined the step that is playing. FL Studio 12's rack shows nothing of the kind in the reference shots, so draft 3 removes it. It is easy to bring back.
3. **What else belongs in the top bar.** It has seven knobs, pattern/song, transport, tempo and tap, position, pattern selector, snap, window toggles, recording options, a scope and peak meter, CPU, memory and xruns. Say what is missing or unwanted.
4. **Record arm** stays as a small button with a red dot at the foot of each mixer strip. It is needed for recording vocals and guitar.
5. **Steps are silver and gold** on black slate and dark bronze groups. This is the "trap" palette. FL Studio 12 uses grey and red-brown groups with a pale blue lit step; ours is one token edit and one re-render away from any other pair. The **fader cap is satin metal**, the one light cap in the system, so a fader's position reads against its dark slot; a black cap was tried and was harder to read.
6. **Label typeface.** Names on buttons, tags and strips use Barlow Semi Condensed, a narrow bold face in the spirit of FL Studio 12's labels. Its nixpkgs attribute still has to be checked before it is packaged.
7. **Right-click on the light** used to open a menu in draft 2. With solo on right-click, the menu (rename, colour, route) moves to right-click on the name.
8. **The logo** has three open points of its own: its licence, the original typeface and how the name is spelled in text. They are listed in [07](07-brand.md#still-open).
9. **Tracks and the mixer.** The founder asked whether the playlist's tracks line up with the mixer and where a plug-in goes on a track, then sent three FL Studio mixer pictures. [08](08-tracks.md) is the proposal that answers him. He has not accepted it yet. He has answered one of its open points: all four of FL Studio's extra strip controls go on the strip, and they are drawn. Three choices inside them are his to confirm: which way the separation knob turns, the output label leaving the slim strip to make room, and the `FX` key being lit while effects run.
10. **Window names.** The SoundCraft review (PR 34) points out that "Channel rack" and "Playlist" are FL Studio's names and suggests Xyn names in the interface. The mockups still say Channel rack and Playlist. The names are the founder's to choose.
11. **The hand and coins** has three open points of its own, the first being its licence. They are listed in [09](09-hand-and-coins.md#still-open).
12. **The hand and coins in 3D.** The camera, the lights, the finishes and the depth of the relief are a first proposal for the founder to accept or change. A coin that lifts or turns needs artwork the drawing does not have. See [10](10-hand-relief.md#still-open).
