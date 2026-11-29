# 04 — Shell layout

This turns the founder's sketch of 2026-11-29 into measurements, revised after the founder asked for a layout closer to FL Studio. The sketch showed: a row of knobs along the top, a column of seeds down the left, the playlist across the work area, a channel rack floating over the lower middle, and the mixer on the right.

Mockup: [`design/preview/layout.png`](../../design/preview/layout.png) (1920 × 1080), source `layout.html`.

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ XYN  menus │ hint line                              audio preset │ file name │ 24  menu row
│ knobs ×7 │ PAT/SONG ▶ ■ ● │ tempo TAP │ position │ pattern │ snap │ windows   │ 40  transport row
│                                    │ rec options │ scope + meter │ CPU MEM   │
├───────────┬──────────────────────────────────────────────────────────────────┤
│ tabs      │ PLAYLIST  title bar: tools, snap                                 │
│ search    │ picker │ track tags │ ruler: bars, loop, sections                │
│ SEEDS     │ 132    │ 104        │ lanes and clips                            │
│ tree      │        │            │                                            │
│ 240       │        │   ┌─ CHANNEL RACK ───────┐                              │
│           │        │   │ light pan vol # name │ steps     ┌─ MIXER ───────┐  │
│           │        │   └──────────────────────┘           │ strips │ rack │  │
│ info      │        │                                      └───────────────┘  │
├───────────┴──────────────────────────────────────────────────────────────────┤
│ engine · saved · sample rate · latency                     Recall · warnings │ 22  status bar
└──────────────────────────────────────────────────────────────────────────────┘
  KDE panel stays below (not part of the shell)
```

## Regions

| Region | Size | Contents | From the sketch |
|---|---|---|---|
| Top bar | 64 high, full width | See [Top bar](03-components.md#top-bar) | The yellow circles ("knobs") on the left and the yellow boxes on the right |
| Browser | 240 wide, resizable 180 to 400, collapsible | Tabs, search, tree, info panel | The blue "seeds" column |
| Playlist | Fills the rest, docked | Title bar with tools; picker; track tags; ruler; lanes | The red frame labelled "playlist" |
| Channel rack | Floating, about 490 wide, 26 px per channel | Rows of steps or note previews for the current pattern | The red box labelled "channel rack" |
| Mixer | Floating at the lower right, 34 px per strip plus a 196 px rack for the selected strip | Strips, insert rack, EQ | The red block on the right (confirmed as the mixer) |
| Piano roll | Floating or maximised over the playlist | See [06 Piano roll](06-piano-roll.md) | Not in the sketch |
| Status bar | 22 high | Engine state, save state, sample rate, latency, Recall, warnings | Not in the sketch; required by [03 DAW](../03-daw.md) |

## Windows

- The playlist is the docked background of the work area. The rack, mixer and piano roll are **floating windows** over it, as in the sketch. Each can be closed, moved, resized, **docked** to the bottom edge, or maximised over the work area.
- Floating windows have a strong border and the one shadow in the system. They snap to the 4 px grid and to each other, and stay inside the work area.
- The five window toggles in the top bar show and hide browser, playlist, piano roll, rack and mixer; each is lit when its window is open. Proposed keys: F5 playlist, F6 rack, F7 piano roll, F8 browser, F9 mixer, the ones FL Studio users know. Check them against KDE defaults before binding.
- Named layouts (Arrange, Compose, Mix) recall window positions. They are layouts of one project, not modes.
- Any window can detach to a second monitor as an ordinary KDE window.

## Sizes to support

| Screen | Behaviour |
|---|---|
| 1920 × 1080 (reference) | As in the mockup |
| 1366 × 768 (minimum) | Browser collapses to its tab strip; rack and mixer dock to the bottom as tabs; top bar drops macros first, then scope, then recording options |
| 2560 × 1440 and up | More lanes and strips; nothing scales up |
| HiDPI | Everything multiplies by the display scale; all controls are vector |

The VirtualBox window in the sketch is about 1280 × 800, so the minimum layout is what the VM will show most of the time.

## Stacking order

Playlist → docked windows → floating windows → menus and tooltips → modal dialogs. Native plugin editors are separate windows managed by KDE and are not part of this order.
