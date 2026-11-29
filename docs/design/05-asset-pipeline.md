# 05 — Asset pipeline: Blender, Figma and image models

## The short answer

**Can Blender on the RTX 5070 generate the design system? It generates the part you can see and touch.**

A design system is two things. The first is decisions written as text: colours, sizes, component rules, layout. Those live in the token file and these docs, and no renderer produces them. The second is the artwork that makes a control feel like an object. That is Blender's job, and the founder's instruction is to use it wherever it makes the OS more attractive.

So the rule is: **rendered where it shows, vector where it must stay sharp.**

| Rendered in Blender | Why | Stays vector | Why |
|---|---|---|---|
| Step buttons | The heart of the rack; depth is the whole point | Text, numbers | Must be live and sharp at every size |
| Fader caps | A cap with ridges and a shadow reads as hardware | Icons | Thin lines blur when rendered and scaled |
| Knob bodies | Satin body and soft shadow | Knob pointer and value arc | They move; vectors rotate for free |
| Lights | A domed lens looks lit, a flat dot does not | Meters, scope | They change sixty times a second |
| Piano keys | Black keys that cast a shadow on white ones | Grids, clips, notes, waveforms | Data, not decoration |
| Transport buttons | The three most-pressed buttons on screen | Channel buttons, track tags | Any width, any of twelve colours, any name |
| Wallpaper, boot splash, login background | Pure artwork | Window frames, menus | Drawn by KDE and the toolkit |
| Plugin faceplates, logo, promo renders | Pure artwork | | |

![Rendered sprites](../../design/preview/skin.png)

Every sprite above was produced by a script in `design/blender` and is used by the mockups as it is. Sizes and colours come from the token file, so a token change followed by a re-render keeps art and interface in step.

A rendered control costs something: it has to be rendered again when its size or colour changes. That is why each one also has a **vector fallback** built from the same tokens (shown in [`components.png`](../../design/preview/components.png) and at the foot of [`rack.png`](../../design/preview/rack.png)). The fallback is what the shell draws if a sprite is missing, and what the terminal view is based on.

The 5070 is far more than these jobs need. Each sprite is a few hundred pixels across, and a 4K wallpaper fits easily in 12 GB of video memory. No render time for that card is quoted here because none has been measured on it. On a four-core cloud CPU each of the six sprites took between 2 and 8 seconds at 3x and 192 samples.

## Where it runs

Render on the **host that owns the GPU** (Windows or Pop!_OS), not inside the VirtualBox guest; the guest has no access to the card. The scripts only read the repo and write PNG and JSON files. They write to `build/design/` (git-ignored) unless told otherwise; pass `--out design/assets/skin` to replace the committed sprites. The sprites are committed so the OS build never needs Blender or a GPU.

Use a current Blender release and a current NVIDIA driver. The scripts pick OptiX, then CUDA, then CPU, and print which one they used. If the line says `device CPU`, the card was not found.

## Scripts

All of them read `design/tokens/xyn.tokens.json`. Options after the `--`: `--out DIR`, `--samples N`, `--cpu`, and for the six sprite scripts `--scale N` (pixel density, default 3).

```sh
cd XYN.OS
for s in step_sprites fader_cap knob_body led_sprites key_sprites button_sprites; do
  blender --background --python design/blender/$s.py -- --scale 3 --samples 192 --out design/assets/skin
done
node design/preview/shot.js    # redraw the mockups with the new sprites
```

| Script | Output | What it is |
|---|---|---|
| `step_sprites.py` | `steps@3x.png` | Six cells: unlit, lit and soft for the slate group, then for the bronze group. A rounded cap in a dark socket with a slot that is white on the lit cells. 3 px of margin per cell for the shadow |
| `fader_cap.py` | `fader_cap@3x.png` | One cap, 18 × 28, two finger ridges and a white centre line. 5 px of margin |
| `knob_body.py` | `knob_body@3x.png` | One knob body with no pointer, in a 48 px cell. The interface draws pointer and arc on top, so one image serves every value; it is scaled down for the 32 and 24 px knobs |
| `led_sprites.py` | `leds@3x.png` | Four cells: off, on, solo, record. A domed lens in a dark bezel. 3 px of margin |
| `key_sprites.py` | `keys@3x.png` | One octave of the piano-roll keyboard, C at the bottom, 72 wide and twelve rows tall. It tiles vertically and its black keys sit exactly on the grid's black rows |
| `button_sprites.py` | `buttons@3x.png` | Four cells of the 28 px transport cap: up, down, playing (green), recording (red). 3 px of margin |
| `knob_filmstrip.py` | `knob_<size>.png` | A fully rendered knob with its own pointer, 64 frames stacked top to bottom. For plugin faceplates, where the knob is the artwork |
| `wallpaper.py` | `xyn_wallpaper_<w>x<h>.png` | An original step-sequencer landscape. `--seed` changes the pattern. Dark on purpose so panels read on top of it |
| `xyn_common.py` | | Shared helpers: token colours and sizes, GPU selection, the rounded-slab mesh, the sprite-sheet scene and its light, shadow clean-up |

Each sprite has a JSON file beside it with the cell size, the margin and the order of the states.

### How the sprites are lit

One light rig for all of them, in `sprite_sheet()`: a camera looking straight down, one soft parallel light coming from the top of the screen, and a little even fill. Parallel light means every cell in a sheet is lit identically and every sprite on screen agrees about where the light is: highlights on upper edges, shadows falling below. The view transform is "Standard", so a flat face comes out very close to its token colour (lit steps within a few units per channel; dark faces a little lighter because of the highlight).

The shadow catcher leaves a faint haze over the empty part of a sprite. `render_to(..., alpha_floor=0.05)` removes it, so sprites can sit on any background.

### Using a sprite sheet

For a control in state *n* of a row of cells, draw the sub-rectangle `x = n × cellWidth` and place it so it overhangs the control's box by `padding` on every side; the overhang holds the shadow. A pressed control is the same picture moved down by `size.bevel.press`. `design/preview/preview.css` does exactly this with `background-position`; look for `.skin`.

For a knob: draw `knob_body` at the knob's size, then the value arc and the pointer line in vector on top (`knob()` in `design/preview/preview.js`).

Both Iced and egui can draw a sub-rectangle of a texture; the exact call depends on the toolkit the spike chooses.

### Taking it further on the 5070

These models are deliberately simple: a slab, a bevel, one light. They prove the pipeline and set the proportions. With the card you can afford to push the art without touching the interface code, as long as the cell sizes in the JSON stay the same:

- Real materials: brushed aluminium on the fader cap, soft-touch rubber on the step caps, a translucent lens with a visible emitter on the lights.
- A slightly curved top on the step caps and transport buttons, so the highlight rolls.
- A pressed cell for each step state, rendered with the cap actually lower in its socket, instead of moving the picture.
- 4x sprites for very dense displays.
- Shading maps for coloured buttons: render a channel button in neutral grey once, then let the interface tint it with any of the twelve track colours. Not done yet; channel buttons are vector for now.
- The wallpaper redone with the same caps as the rack, a boot splash, a login background, a 3D logo.
- Faceplates for RXLA plugins.

Replace the geometry in a script with your own models, or load a `.blend`, and keep the camera, light and output code.

Earlier wallpaper test (CPU, small size, rendered with an earlier palette):

![Wallpaper test](../../design/preview/blender_wallpaper_test.jpg)

## Other tools

| Tool | Use it for | Notes |
|---|---|---|
| **HTML previews** in `design/preview/` | Fast, exact mockups from the real tokens and sprites | Already here. Edit, run `node design/preview/shot.js`, look |
| **Figma** | Exploring screens by hand, dragging things around, commenting | Proprietary and cloud-hosted, so keep it for exploration and keep the repo as the source of truth. The token JSON is in the standard format that Figma token plugins import |
| **Penpot** | The same job, open source and self-hostable | Good fit if you want to stay on free software |
| **Inkscape** | Icons, logo, any vector asset | A first set of line icons (tools, window toggles, browser kinds) is drawn as paths in `design/preview/preview.js`; redraw them as SVG files in `design/assets/icons/` when the shell needs them |
| **Image models on the 5070** (ComfyUI with SDXL or a Flux-class model) | Mood boards, wallpaper ideas, textures for Blender materials | 12 GB runs SDXL comfortably and larger models in reduced-precision builds. Not usable for UI specs or sprites: text, alignment and exact sizes come out wrong |
| **Claude** (this project) | Tokens, specs, mockups, Blender scripts, review | What produced this draft |

Rules for generated images:

- Check each model's licence before shipping its output; some weights are non-commercial.
- Do not prompt with DAW product names or feed in DAW screenshots to copy a look. That is the imitation AGENTS.md forbids.
- Record the model, prompt and seed next to any generated asset you commit.
- Generated art goes through the same token colours: grade it to the palette, do not let it introduce new UI colours.

## Suggested order of work

1. Accept or change the look (what is [still open](README.md#still-open)).
2. Run the six sprite scripts on the 5070, confirm the device line says OptiX, and compare the result with the committed sprites. They should match apart from noise.
3. Apply `XynDark.colors` in the VM and look at it on real Plasma.
4. Push the materials and models further, one sprite at a time, starting with the step caps.
5. When the GUI toolkit spike picks Iced or egui, generate a Rust token module and build the step button, the light, the knob and the fader first, each with its sprite and its vector fallback.
6. Design the missing views: automation, Session, Patch, the sampler window.
