# 03 — Components

Each component lists anatomy, states and behaviour. Sizes and colours refer to [tokens](02-tokens.md). The picture for all of them is [`components.png`](../../design/preview/components.png).

Shared states for every interactive control: **rest**, **hover** (`bg.hover`), **pressed** (one step darker, no movement), **focus** (2 px violet ring, 1 px offset), **disabled** (muted text, subtle border, no fill change on hover), **pending** (dim amber until the engine confirms).

## Knob

- **Anatomy:** value arc track (`bg.well`), value arc (amber), body (`bg.control` with `border.strong`), pointer line (`text.primary`), label under it (micro, uppercase), optional mono readout.
- **Sizes:** 24 for rack rows and sends, 32 for the top bar and plugin parameters, 48 for a hero control.
- **Sweep:** 270°, minimum at 7 o'clock. **Bipolar** knobs (pan, detune) draw the arc from 12 o'clock and use violet for the arc so pan is never mistaken for level.
- **Behaviour:** drag vertically, 200 px for full range; Shift for fine (×0.1); double-click resets to default; scroll wheel steps 1%; type a value after Enter. Arrow keys when focused. The readout appears on hover and while dragging.
- **Rendered skin (optional):** a 64-frame vertical filmstrip from Blender replaces the body and pointer; the arc is still drawn in vector on top so value colour stays token-driven.

## Fader

- **Anatomy:** slot (4 px, `bg.well`), amber fill from the bottom to the cap, cap 28 × 14 with a centre line, dB scale to the left, numeric value under it.
- **Scale:** +6 at the top, 0 dB at 75% of travel, −∞ at the bottom. Marks at +6, 0, −6, −12, −24, −48, −∞.
- **Behaviour:** drag the cap; click in the slot moves by a step, not a jump; double-click resets to 0 dB; Shift for fine. The value field is editable.

## Meter

- Two 5 px bars (L, R) in a well, the same height as the fader travel. Green below −12, yellow to −3, amber to 0.
- A 1 px peak line holds for 1.5 s. A red clip block at the top latches until clicked.
- A numeric peak value sits under the strip; the meter is never the only readout.
- Updates every frame with no easing. Track-header meters are a single narrow pair.

## Step button

- 22 × 28, radius 2. **Off:** `bg.control`; groups of four alternate with `bg.well` plus a subtle border so beats are countable at a glance.
- **On:** amber with a small highlight bar at the top. **Soft** (velocity under 50%): `accent.pressed`. Velocity is also shown as fill height in the detail lane, so brightness is not the only cue.
- **Playing position:** a 1 px light outline on the current column, lit or not.
- **Behaviour:** click toggles; drag paints; right-drag erases; Alt-drag sets velocity. Arrow keys move, Space toggles.

## Channel rack row

`LED · pan knob · level knob · channel button · steps · mixer target`

- **LED:** green when the channel is active; click to mute. Hollow when muted, and the name dims.
- **Channel button:** 124 wide, track-colour chip on the left, name. Selected: violet border and `select.fill`. Click selects and opens the instrument; drag reorders.
- **Mixer target:** `→ 3` shows the strip this channel feeds. One track by default, per the domain model.
- The last row is a drop target: "Drop a seed or add a channel".

## Mixer strip

Top to bottom: insert slots (16 high, `+` when empty) · pan knob · **M S ●** · fader with scale and meters · numeric value · name plate in the track colour with dark text.

- 76 wide by default, 40 narrow (meters and name only).
- **M** fills blue, **S** yellow, **●** red. Letters stay visible in every state.
- The master strip is first and visually identical so nothing has to be relearned.
- Reordering inserts here reorders the same list in the track header.

## Track header (playlist)

200 wide: 4 px colour chip · name · **M S ●** · I/O line in muted text · insert chips with `+` · narrow meter. Row heights 24, 48, 72, 120; inserts and I/O hide at the two smallest sizes.

## Clip

- Name bar in the full track colour with dark 10 px semibold text; body in the dim colour; notes or waveform drawn in the full colour.
- **Selected:** 2 px light outline. **Muted:** body only, name bar goes grey. **Linked pattern copies** share a name; an independent copy gets a new name, as [03 DAW](../03-daw.md) requires.
- The playhead is a 1 px amber line with a triangle in the ruler. The loop region is a violet bar in the ruler.

## Browser (Seeds)

- A 40 px rail of categories (Seeds, Plugins, Projects, Recall) and a 232 px list.
- Rows are 24 high: folder rows are semibold with a disclosure triangle; item rows have a colour chip, a name and a tiny waveform.
- Click auditions (through the engine's preview bus), Enter loads, drag drops onto the rack, a track or an insert slot. The selected row uses `select.fill`.
- A search field stays pinned at the top.

## Transport and readouts

- Buttons are 32 square: Play (fills green only while the engine reports playing), Stop, Record (red glyph when idle, red fill when recording), Loop (violet when on).
- Readouts are wells with a micro label over a 20 px mono value: position, tempo, signature, key, current pattern.
- System readouts on the right: audio preset, CPU and xruns. An xrun count above zero turns yellow and stays until cleared.

## Buttons, fields, menus

- Button: 24 high, 4 radius, 11 px semibold. One **primary** (amber, dark text) per dialog at most.
- Field: a well with a 1 px subtle border; mono for numbers.
- Menus and tooltips: `bg.overlay`, strong border, floating shadow, 24 px rows.

## Not designed yet

Piano roll, automation lanes, Session grid, Patch graph, Lab and Recall views, icons, and dialogs. They should be built from the parts above; each needs its own pass.
