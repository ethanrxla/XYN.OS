# 02 — Tokens

The values live in [`design/tokens/xyn.tokens.json`](../../design/tokens/xyn.tokens.json). This page explains them; if the two disagree, the JSON wins. Sizes are logical pixels at scale 1.0 and multiply with the display scale.

![Component sheet](../../design/preview/components.png)

## Colour

### Surfaces, darkest to lightest

| Token | Hex | Use |
|---|---|---|
| `color.bg.well` | `#0F1115` | Meter troughs, fader slots, value fields, alternate off-steps |
| `color.bg.base` | `#14161B` | Window background, empty timeline, gaps between panels |
| `color.bg.panel` | `#1B1E25` | Docked panels: browser, rack, mixer body |
| `color.bg.raised` | `#242832` | Track headers, toolbars, strips, panel title bars |
| `color.bg.control` | `#2E3340` | Buttons, off-steps, knob bodies |
| `color.bg.hover` | `#3A4050` | Hover fill |
| `color.bg.overlay` | `#2A2F3B` | Menus, tooltips, floating panels |

The greys lean slightly blue-violet so they sit comfortably with the amber accent. Depth comes from these steps, not from shadows; only floating panels cast a shadow.

### Lines and text

| Token | Hex | Use |
|---|---|---|
| `color.border.subtle` | `#2A2E39` | Separators between rows and panels |
| `color.border.strong` | `#454C5E` | Control outlines, floating panel edge |
| `color.border.focus` | `#B09BEE` | 2 px keyboard focus ring |
| `color.text.primary` | `#E6E8EE` | Names, values (13.6:1 on panel) |
| `color.text.secondary` | `#A9AFBF` | Labels, routing text (7.6:1) |
| `color.text.muted` | `#8189A0` | Units, placeholders, disabled (4.8:1). Never the only carrier of information |
| `color.text.onAccent` | `#1A1206` | Text on amber, on state colours and on track colours |

### Meaning

| Token | Hex | Means |
|---|---|---|
| `color.accent.base` | `#FF9E3D` | Xyn amber: lit step, knob arc, fader fill, playhead, primary button |
| `color.accent.hover` / `pressed` / `dim` | `#FFB566` / `#E07F1C` / `#5C3D1C` | Hover; pressed and low-velocity step; pending |
| `color.select.base` / `fill` | `#B09BEE` / `#3A335C` | Selection outline, loop region, focus; selected row fill |
| `color.state.play` | `#3DDC84` | Playing (engine-confirmed), OK |
| `color.state.record` | `#FF4D5E` | Record arm, recording, error |
| `color.state.solo` | `#FFD23F` | Solo, warning |
| `color.state.mute` | `#5B9DFF` | Mute |
| `color.meter.low` / `mid` / `high` / `clip` | green / yellow / amber / red | Below −12, −12 to −3, −3 to 0, and 0 dBFS or over |

### Grid

`color.grid.bar` `#3A4050`, `beat` `#2C313D`, `sub` `#20242C`; `laneAlt` `#181B21` tints every second lane and every second group of four steps.

### Track colours

Twelve hues at the same perceived lightness (OKLCH L 0.74, C 0.12), so the dark label colour reads on every one and no track shouts louder than another. Each has a `Dim` partner (L 0.45) for the clip body.

`red` `orange` `amber` `lime` `green` `teal` `cyan` `sky` `blue` `violet` `magenta` `pink`

New tracks take the next colour in this order. A clip is a full-colour name bar over a dim body, with notes or waveform drawn in the full colour.

## Type

| Token | Size | Face | Use |
|---|---|---|---|
| `font.size.display` | 20 | Mono | Transport time and tempo |
| `font.size.title` | 15 | UI | Dialog and panel headings |
| `font.size.body` | 13 | UI | Lists, menus, names |
| `font.size.small` | 11 | UI | Knob and strip labels, status bar, panel title bars (uppercase, semibold) |
| `font.size.micro` | 10 | UI or Mono | Meter scales, units. Digits or uppercase only |

- UI face: **Inter** (`pkgs.inter`). Numeric face: **JetBrains Mono** (`pkgs.jetbrains-mono`). Both SIL OFL 1.1; add them to the SBOM when packaged.
- Weights 400, 500, 600. No italics, no light weights.
- Anything that changes while you watch it is mono with tabular figures.

## Space, shape, size

- Spacing scale: **2, 4, 8, 12, 16, 24, 32**. Nothing in between.
- Radius: 2 (steps), 4 (controls), 6 (panels). Borders 1 px; focus 2 px.
- Control heights: 20 compact, 24 default, 32 large (transport). Minimum pointer target 20; a future touch layout uses 40.

| Thing | Size |
|---|---|
| Top bar / status bar | 56 / 24 high |
| Browser rail / list / row | 40 wide / 232 wide / 24 high |
| Knob small / medium / large | 24 / 32 / 48 |
| Step | 22 × 28, 2 gap, 6 between groups of four |
| Channel rack row | 32 high |
| Track row mini / small / medium / large | 24 / 48 / 72 / 120 high |
| Track header | 200 wide |
| Mixer strip narrow / default | 40 / 76 wide |
| Fader travel / cap | 160 / 28 × 14 |
| Meter bar | 5 wide, 1 gap between L and R |

## Motion and audio constants

- `motion.instant` 0 ms for anything tied to audio; `fast` 80 ms for hover and press; `normal` 160 ms for panels.
- Knob sweep 270° starting at −135° (7 o'clock). Filmstrips use 64 frames.
- Meter floor −60 dB, peak hold 1.5 s, decay 20 dB/s. These are display ballistics to confirm against the engine's metering once one is chosen.
- Fader tops out at +6 dB with 0 dB at three quarters of the travel.

## Other targets

- **KDE Plasma:** `design/kde/XynDark.colors`, generated. Window and header use `bg.raised`, views use `bg.panel`, selection is violet, hover decoration is amber.
- **Rust shell:** not generated yet because the toolkit (Iced or egui) is not chosen. Both take plain RGB and float sizes, so the generator will emit a `const` module when the spike picks one.
- **Terminal view (Ratatui):** use the same hex values as 24-bit colour. Fallback for 16-colour terminals: amber → yellow, violet → magenta, play → green, record → red, solo → bright yellow, mute → blue, surfaces → default background, and keep the letters.
