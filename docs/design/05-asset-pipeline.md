# 05 — Asset pipeline: Blender, Figma and image models

## The short answer

**Can Blender on the RTX 5070 generate the design system? Partly.**

A design system is mostly decisions written as text: colours, sizes, component rules, layout. Those live in the token file and these docs, and no renderer produces them. What Blender is very good at is the **rendered art that sits on top**:

| Blender is the right tool for | Blender is the wrong tool for |
|---|---|
| Knob filmstrips with real lighting and shadow | Tokens, spacing, type |
| Fader caps, switches, screws, panel textures | Layout and component specs |
| Wallpaper, boot splash, login background | Icons (use vector) |
| Plugin faceplates for RXLA plugins | Text and meters (must stay live vector) |
| Logo and promo renders | Anything that must re-theme instantly |

Decided by the founder: **vector controls by default; Blender renders are an optional skin, plus wallpaper and plugin faceplates.** Vector controls are sharp at any scale, re-colour from one file and cost nothing to redraw. A rendered control looks richer but has to be re-rendered for every size, scale factor and colour change.

The extra depth that makes a rack feel like hardware (a soft bevel on each step, a shadow under it, a lit cap) is exactly what Blender adds. The step sprites below are the first example:

![Channel rack with vector and rendered steps](../../design/preview/rack_skin.png)

The 5070 is more than enough. A 64-frame knob at 96 px is a tiny job, and a 4K wallpaper fits easily in 12 GB of video memory. No render time is quoted here because none has been measured on that card.

## Where it runs

Render on the **host that owns the GPU** (Windows or Pop!_OS), not inside the VirtualBox guest; the guest has no access to the card. The scripts only read the repo and write to `build/design/`, which is git-ignored. Copy the results you want to keep into `design/assets/` and commit them, so the OS build never needs Blender or a GPU.

Use a current Blender release and a current NVIDIA driver. The scripts pick OptiX, then CUDA, then CPU, and print which one they used; if the line says `device CPU`, the card was not found.

## Starter scripts

All four read colours from `design/tokens/xyn.tokens.json`, so renders follow the tokens.

```sh
# Step button sprite sheet at 3x (six states). Writes steps@3x.png + steps@3x.json
blender --background --python design/blender/step_sprites.py -- --scale 3 --out design/assets/skin

# 64-frame knob filmstrip, 96 px frames (3x the 32 px knob). Writes knob_96.png + knob_96.json
blender --background --python design/blender/knob_filmstrip.py -- --size 96 --frames 64

# Fader cap sprite at 3x. Writes fader_cap@3x.png
blender --background --python design/blender/fader_cap.py -- --scale 3

# 4K wallpaper. Writes xyn_wallpaper_3840x2160.png
blender --background --python design/blender/wallpaper.py -- --width 3840 --height 2160 --samples 256
```

Common options after the `--`: `--out DIR`, `--samples N`, `--cpu`.

| Script | Output | Notes |
|---|---|---|
| `step_sprites.py` | One row of six cells: unlit, lit and soft for the slate group, then for the bronze group; 3 px of shadow padding per cell; a JSON file describing the cells | The committed `design/assets/skin/steps@3x.png` came from this script. `rack_skin.html` shows how a UI uses it |
| `knob_filmstrip.py` | Vertical strip, frame 0 (minimum) on top, transparent, plus a JSON file with frame size, count and sweep | The knob turns, the lights do not. Render one strip per size and scale you ship (24, 32, 48 at 1x, 2x, 3x) |
| `fader_cap.py` | One transparent sprite with 6 px of padding for its shadow | Cap size comes from the tokens |
| `wallpaper.py` | An original step-sequencer landscape: glowing lit steps, one violet playing column | `--seed` changes the pattern. Dark on purpose so panels read on top of it |
| `xyn_common.py` | Shared helpers | Token colours, GPU selection, camera, lights |

Test renders from this change (CPU, small sizes, Blender 5.3 as the `bpy` module on a cloud machine):

![Knob frames and fader cap](../../design/preview/blender_controls_test.png)
![Wallpaper test](../../design/preview/blender_wallpaper_test.jpg)

These are starting points to prove the pipeline, not final art. On the 5070 you can afford far more than these scenes use: real bevels, brushed metal, a slightly glowing lit cap. The knob geometry lives in `build_knob()` and each step is a few lines in `step_sprites.py`; replace them with your own models, or load a `.blend`, and keep the rest.

### Using the step sprite sheet

The JSON gives `cellWidth`, `cellHeight`, `padding` and the order of `states`. For a step in state *n*, draw the cell at `x = n × cellWidth` so that it overhangs the 14 × 22 step by `padding` on every side; the overhang is the shadow.

### Using a filmstrip in the shell

Frame index = `round(value × (frames − 1))`; draw the sub-rectangle `(0, index × frameHeight, frameWidth, frameHeight)`. Draw the amber value arc in vector on top. Both Iced and egui can draw a sub-rectangle of a texture; the exact call depends on the toolkit the spike chooses.

## Other tools

| Tool | Use it for | Notes |
|---|---|---|
| **HTML previews** in `design/preview/` | Fast, exact mockups from the real tokens | Already here. Edit, run `node design/preview/shot.js`, look |
| **Figma** | Exploring screens by hand, dragging things around, commenting | Proprietary and cloud-hosted, so keep it for exploration and keep the repo as the source of truth. The token JSON is in the standard format that Figma token plugins import |
| **Penpot** | The same job, open source and self-hostable | Good fit if you want to stay on free software |
| **Inkscape** | Icons, logo, any vector asset | A first set of line icons (tools, window toggles, browser kinds) is drawn as paths in `design/preview/preview.js`; redraw them as SVG files in `design/assets/icons/` when the shell needs them |
| **Image models on the 5070** (ComfyUI with SDXL or a Flux-class model) | Mood boards, wallpaper ideas, textures for Blender materials | 12 GB runs SDXL comfortably and larger models in reduced-precision builds. Not usable for UI specs: text and alignment come out wrong |
| **Claude** (this project) | Tokens, specs, mockups, Blender scripts, review | What produced this draft |

Rules for generated images:

- Check each model's licence before shipping its output; some weights are non-commercial.
- Do not prompt with DAW product names or feed in DAW screenshots to copy a look. That is the imitation AGENTS.md forbids.
- Record the model, prompt and seed next to any generated asset you commit.
- Generated art goes through the same token colours: grade it to the palette, do not let it introduce new UI colours.

## Suggested order of work

1. Accept or change the tokens and layout (what is [still open](README.md#still-open)).
2. Apply `XynDark.colors` in the VM and look at it on real Plasma.
3. Run the Blender scripts on the 5070, confirm the device line says OptiX, and push the step sprites further: this is where the FL-style depth comes from.
4. When the GUI toolkit spike picks Iced or egui, generate a Rust token module and build the knob, step button and meter first.
5. Design the missing views: automation, Session, Patch, the sampler window.
