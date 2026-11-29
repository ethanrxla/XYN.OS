# 02 — Tokens

The values live in [`design/tokens/xyn.tokens.json`](../../design/tokens/xyn.tokens.json). This page explains them; if the two disagree, the JSON wins. Sizes are logical pixels at scale 1.0 and multiply with the display scale.

![Component sheet](../../design/preview/components.png)

## Colour

### Surfaces, darkest to lightest

Gunmetal slate with a slight green-blue cast.

| Token | Hex | Use |
|---|---|---|
| `color.bg.well` | `#0D1113` | Meter troughs, fader slots, value fields, tool palettes, note previews |
| `color.bg.base` | `#14191C` | Window background, gaps between panels |
| `color.bg.panel` | `#1B2226` | Panels: browser, rack, mixer body |
| `color.bg.raised` | `#252E33` | Title bars, top bar, track tags, strips |
| `color.bg.control` | `#313C42` | Buttons, channel buttons, knob bodies |
| `color.bg.hover` | `#3D4A51` | Hover fill |
| `color.bg.overlay` | `#2A343A` | Menus, tooltips |

Depth comes from these steps, not from shadows; only floating windows cast a shadow.

### Lines and text

| Token | Hex | Use |
|---|---|---|
| `color.border.subtle` | `#293338` | Separators between rows and panels |
| `color.border.strong` | `#46545C` | Control outlines, floating window edge, ghost notes |
| `color.border.focus` | `#B09BEE` | 2 px keyboard focus ring |
| `color.text.primary` | `#E4E9EB` | Names, values (13.2:1 on panel) |
| `color.text.secondary` | `#A7B2B8` | Labels, tree items (7.4:1) |
| `color.text.muted` | `#84919A` | Units, placeholders, muted names (5.0:1). Never the only carrier of information |
| `color.text.onAccent` | `#1A1206` | Text on amber, on track colours and on notes |

### Meaning

| Token | Hex | Means |
|---|---|---|
| `color.accent.base` | `#FF9E3D` | Xyn amber, "active": current tool, playhead, knob arc, fader fill, open tab, primary button |
| `color.accent.hover` / `pressed` / `dim` | `#FFB566` / `#E07F1C` / `#5C3D1C` | Hover; pressed; pending |
| `color.select.base` / `fill` | `#B09BEE` / `#3A335C` | "Selected": outline, loop range, focus; selected row or strip fill |
| `color.state.play` | `#3DDC84` | Playing (engine-confirmed); the lit mute light |
| `color.state.record` | `#FF4D5E` | Record arm, recording, error |
| `color.state.solo` | `#FFD23F` | Solo light, warning |
| `color.meter.low` / `mid` / `high` / `clip` | green / yellow / amber / red | Below −12, −12 to −3, −3 to 0, and 0 dBFS or over |

There is no mute colour. Mute is the light going out.

### Steps

| Token | Hex | Use |
|---|---|---|
| `color.step.offA` / `offB` | `#39454B` / `#4A3F31` | Unlit step: slate group, bronze group |
| `color.step.onA` / `onB` | `#D3DCE0` / `#F2C78C` | Lit step: silver, gold (7.1:1 and 6.5:1 against unlit) |
| `color.step.softA` / `softB` | `#879399` / `#A78A62` | Lit at low velocity |
| `color.step.cursor` | `#FF9E3D` | Underline beneath the step that is playing |

### Grid and keys

`color.grid.lane` `#1B2429` and `laneAlt` `#182024` (black-key rows); lines `bar` `#394850`, `beat` `#28333A`, `sub` `#1F282D`; `barAlt` `#1F2A30` shades alternate four-bar blocks in the playlist. Piano keys: `color.key.white` `#B9C4C9`, `color.key.black` `#0D1113`.

### Track colours

Twelve hues at the same perceived lightness (OKLCH L 0.74, C 0.12), so the dark label colour reads on every one and no track shouts louder than another. Each has a `Dim` partner (L 0.45) for the clip body.

`red` `orange` `amber` `lime` `green` `teal` `cyan` `sky` `blue` `violet` `magenta` `pink`

New channels take the next colour in this order. A clip is a full-colour name bar over a dim body, with notes or waveform drawn in the full colour. Notes in the piano roll use the full colour.

## Type

| Token | Size | Face | Use |
|---|---|---|---|
| `font.size.display` | 20 | Mono | Tempo and position |
| `font.size.title` | 15 | UI | Dialog headings |
| `font.size.body` | 13 | UI | Lists, menus |
| `font.size.small` | 11 | UI | Channel and track names, labels, title bars and menus (uppercase, semibold) |
| `font.size.micro` | 10 | UI or Mono | Tabs, knob labels, scales, note names. Digits or uppercase only |

- UI face: **Inter** (`pkgs.inter`). Numeric face: **JetBrains Mono** (`pkgs.jetbrains-mono`). Both SIL OFL 1.1; add them to the SBOM when packaged.
- Weights 400, 500, 600. No italics, no light weights.
- Anything that changes while you watch it is mono with tabular figures.

## Space, shape, size

- Spacing scale: **2, 4, 8, 12, 16, 24, 32**. Nothing in between.
- Radius: 3 (steps), 4 (controls), 6 (windows). Borders 1 px; focus 2 px.
- Control heights: 20 compact, 24 default, 32 large. Minimum pointer target 20, except the light (7 px drawn, 20 px hit area).

| Thing | Size |
|---|---|
| Top bar | 64 high: 24 menu and hint row, 40 transport row |
| Status bar | 22 high |
| Browser | 240 wide; tabs 24, rows 22, info panel 88 |
| Knob tiny / small / medium / large | 16 / 24 / 32 / 48 |
| Step | 14 × 22, 2 gap, 5 between groups of four |
| Channel rack row / channel button | 26 high / 112 × 20 |
| Playlist picker / track tag | 132 wide / 104 wide |
| Playlist track row mini / small / medium / large | 20 / 34 / 56 / 96 high |
| Mixer strip slim / wide | 34 / 76 wide |
| Fader travel / cap | 120 / 16 × 24 |
| Meter bar | 4 wide, 1 gap between L and R |
| Tool button | 24 × 22 |
| Piano roll keys / row / velocity lane | 72 wide / 16 high / 96 high |

## Motion and audio constants

- `motion.instant` 0 ms for anything tied to audio; `fast` 80 ms for hover and press; `normal` 160 ms for panels.
- Knob sweep 270° starting at −135° (7 o'clock). Filmstrips, where used, have 64 frames.
- Meter floor −60 dB, peak hold 1.5 s, decay 20 dB/s. Display ballistics to confirm against the engine's metering once one is chosen.
- Fader tops out at +6 dB with 0 dB at three quarters of the travel.

## Other targets

- **KDE Plasma:** `design/kde/XynDark.colors`, generated. Window and header use `bg.raised`, views use `bg.panel`, selection is violet, hover decoration is amber.
- **Rust shell:** not generated yet because the toolkit (Iced or egui) is not chosen. Both take plain RGB and float sizes, so the generator will emit a `const` module when the spike picks one.
- **Terminal view (Ratatui):** use the same hex values as 24-bit colour. Fallback for 16-colour terminals: amber → yellow, violet → magenta, lit → green, record → red, solo → bright yellow, lit steps → white and yellow, surfaces → default background. A muted row prints its light as `○`, an active one as `●`.
