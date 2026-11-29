# 03 — Components

Each component lists anatomy, states and behaviour. Sizes and colours refer to [tokens](02-tokens.md). The picture for all of them is [`components.png`](../../design/preview/components.png).

Shared states for every interactive control: **rest**, **hover** (`bg.hover`), **pressed** (one step darker, no movement), **focus** (2 px violet ring, 1 px offset), **disabled** (muted text, subtle border), **pending** (dim amber until the engine confirms).

## Mute light

The one on/off control for a channel, a playlist track and a mixer strip.

| State | Looks like | Also |
|---|---|---|
| On | Lit green with a soft glow | Name in primary text |
| Muted | Unlit, hollow ring | Name dims; clips lose their colour; the strip's meter stops |
| Solo | Lit yellow with an outer ring | Every other light goes out |

- Click toggles. Ctrl-click solos, and Ctrl-click again restores what was lit before. Right-click opens the menu with the same actions spelled out.
- 7 px drawn, 20 px hit area. `M` toggles the selected item from the keyboard.
- The same object everywhere: muting a channel in the rack mutes its strip and dims its playlist clips, because they are one track.

## Knob

Vector, by decision of the founder.

- **Anatomy:** value arc track (`bg.well`), value arc (amber), body (`bg.control` with `border.strong`), pointer line (`text.primary`), optional label under it (micro, uppercase) and mono readout.
- **Sizes:** 16 for rack rows, strip pan and insert mix; 24 for the top bar and sends; 32 for plugin parameters; 48 for a hero control.
- **Sweep:** 270°, minimum at 7 o'clock. **Bipolar** knobs (pan, pitch) draw the arc from 12 o'clock in violet so pan is never mistaken for level.
- **Behaviour:** drag vertically, 200 px for full range; Shift for fine; double-click or Alt-click resets; scroll wheel steps 1%; Enter to type a value. The readout appears in the hint line while dragging.
- **Rendered skin (optional):** a 64-frame filmstrip from Blender can replace the body and pointer; the arc is still drawn in vector on top.

## Editing tools

One palette, identical in the playlist and the piano roll. The current tool is filled amber.

| Tool | Key | Does |
|---|---|---|
| Draw | P | Click places one item; drag moves it |
| Paint | B | Drag places a run of items end to end |
| Delete | D | Click or drag removes. Right-click also deletes with any tool |
| Mute | T | Click silences a clip or note without removing it |
| Slip | S | Drag moves the content inside a clip without moving its edges |
| Slice | C | Drag a line across clips or notes to cut them |
| Select | E | Drag a box; Ctrl-drag does this from any tool |
| Zoom | Z | Drag a box to zoom into it |
| Audition | Y | Click and hold to hear from that point |

The letters are the ones FL Studio users already have in their hands. The icons are our own line drawings. The hint line names the tool and what the next click will do.

## Step button

- 14 × 22, radius 3. Groups of four alternate between slate and bronze so beats are countable at a glance.
- **Unlit:** `step.offA` or `offB`. **Lit:** silver (`onA`) or gold (`onB`). **Soft** (velocity under 50%): `softA` or `softB`.
- **Playing position:** a 2 px amber underline beneath the current column, lit or not.
- **Behaviour:** click lights; right-click clears; drag paints or clears a run. Alt-drag sets velocity. The graph button in the rack title bar opens per-step velocity, pan and pitch lanes under the selected channel.
- A Blender-rendered sprite sheet with soft shading is available as a skin: [asset pipeline](05-asset-pipeline.md).

## Channel rack row

`light · pan · level · mixer number · channel button · select bar · steps or note preview`

- **Light:** see Mute light.
- **Pan and level:** 16 px knobs; pan is bipolar.
- **Mixer number:** the strip this channel feeds, in a small well. Scroll or type to re-route.
- **Channel button:** 112 × 20, colour chip on the left, name. Click opens the instrument; drag reorders; right-click offers piano roll, rename and colour.
- **Select bar:** a thin bar that lights violet when the channel is selected. The selected channel's button also takes the violet outline.
- **Steps or preview:** a channel with only steps shows the grid. A channel with piano-roll notes shows a miniature of those notes in a well; clicking it opens the piano roll.
- Title bar: channel filter, swing knob, step view and graph view toggles. The last row is a `+` button; dropping a seed on the rack adds a channel.

![Channel rack with vector and rendered steps](../../design/preview/rack_skin.png)

## Mixer strip

**Slim** (34 wide, default), top to bottom: colour bar · strip number · name written vertically · light · pan knob · fader beside a stereo meter · numeric level · record-arm button · routing arrow (amber when the strip feeds the master).

- The selected strip takes the violet outline and fill, and the panel to the right of the strips shows **its** rack: input, eight insert slots each with a light and a mix knob, a small EQ, output and latency.
- The master is the first strip and looks like the others.
- **Wide** (76 wide) is the console view for tracking and mixdown: three insert slots at the top of every strip and a name plate in the track colour at the foot. Same light, same fader.

## Fader and meter

- Fader: 4 px slot in a well, amber fill from the bottom to the cap, cap 16 × 24 with a centre line. 0 dB at 75% of travel, +6 at the top. Double-click resets; Shift for fine; the level field is editable.
- Meter: two 4 px bars the height of the fader travel. Green below −12, yellow to −3, amber to 0. A 1 px peak line holds 1.5 s; a red clip block latches until clicked. The numeric peak is under the strip.
- The output meter in the top bar is the same thing laid on its side, next to a scope.

## Playlist

- **Picker** (132 wide): everything you can paint, grouped as Patterns, Audio and Automation, each row with its colour and an icon for its kind. The selected row is what Draw and Paint place.
- **Track tag** (104 wide): colour chip, name, light. Unused tracks are numbered and dim. Rows are 34 high by default.
- **Ruler:** bar numbers, a violet bar for the loop range, and coloured section markers (Intro, Hook, Verse).
- **Grid:** bar and beat lines, with alternate four-bar blocks shaded.
- **Clip:** name bar in the full track colour with dark 9 px text; body in the dim colour; notes, hits, waveform or automation curve drawn in the full colour. Selected: 2 px light outline. Muted: grey name bar and body.
- **Playhead:** a 1 px amber line through ruler and lanes.

## Browser

- Tabs across the top: All, Seeds, Plugins, Project, Recall. The open tab has an amber underline.
- A search field, then a tree with 22 px rows: folders with a disclosure triangle, seeds with a waveform icon. The selected row uses `select.fill`.
- An info panel at the bottom shows the selected seed: waveform, name, length, sample rate, bit depth, detected root note and location.
- Click auditions through the preview bus; drag drops onto the rack (new channel), the playlist (audio clip), a channel button (replace sample) or an insert slot (plugin or preset).

## Top bar

Two rows.

1. **Menu and hint row (24):** logo, menus, the hint line, then the audio preset and device, then the project file name.
2. **Transport row (40):** seven knobs (Master, Monitor, Pitch, Swing, three macros) · Pattern/Song switch · Play, Stop, Record · tempo and Tap · position with a bars or minutes switch · pattern selector and `+` · snap · window toggles (browser, playlist, piano roll, rack, mixer; lit when open) · recording options (metronome, count-in, wait for input, overdub, loop record) · output scope and peak meter · CPU, memory and xruns.

Play fills green only while the engine reports playing. An xrun count above zero turns yellow and stays until clicked.

## Buttons, fields, menus

- Button: 24 high, 4 radius, 11 px semibold. One **primary** (amber, dark text) per dialog at most.
- Field and dropdown: a well with a 1 px subtle border; mono for numbers; a small triangle marks a dropdown.
- Menus and tooltips: `bg.overlay`, strong border, floating shadow, 22 px rows.

## Not designed yet

Automation editing, Session grid, Patch graph, Lab and Recall views, the instrument and sampler window, and dialogs. They should be built from the parts above; each needs its own pass.
