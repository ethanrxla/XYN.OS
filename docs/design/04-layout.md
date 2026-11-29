# 04 — Shell layout

This turns the founder's sketch of 2026-11-29 into measurements. The sketch showed: a row of knobs along the top, a column of "seeds" down the left, the playlist across the top of the work area, a channel rack floating over the lower middle, and a block to the right under the playlist. It agrees with the frame already drawn in [03 DAW](../03-daw.md); this adds sizes.

Mockup: [`design/preview/layout.png`](../../design/preview/layout.png) (1920 × 1080), source `layout.html`.

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ XYN  (knobs ×6) │ ▶ ■ ● ⟲ │ position tempo sig key pattern │ views │ audio CPU │ 56  top bar
├────┬───────────┬─────────────────────────────────────────────────────────────┤
│rail│  SEEDS    │  PLAYLIST   ruler                                           │
│ 40 │  232      │  track headers 200 │ lanes and clips                        │
│    │  search   │                    │                                        │
│    │  folders  │                    │                                        │
│    │  items    │        ┌─ CHANNEL RACK ──────────┐   ┌─ MIXER ────────────┐ │
│    │           │        │ led pan vol name  steps │   │ strips             │ │
│    │           │        └─────────────────────────┘   └────────────────────┘ │
├────┴───────────┴─────────────────────────────────────────────────────────────┤
│ engine · saved · sample rate · latency                     Recall · warnings │ 24  status bar
└──────────────────────────────────────────────────────────────────────────────┘
  KDE panel stays below (not part of the shell)
```

## Regions

| Region | Size | Contents | From the sketch |
|---|---|---|---|
| Top bar | 56 high, full width | Logo; six 32 px knobs; transport; readouts; view switch; audio preset; CPU and xruns | The yellow circles ("knobs") on the left and the yellow boxes on the right |
| Browser rail | 40 wide | Category buttons: Seeds, Plugins, Projects, Recall | The yellow vertical line at the far left |
| Browser list | 232 wide, resizable 180 to 400, collapsible | Search, folder tree, seed rows | The blue "seeds" column |
| Playlist | Fills the rest | 24 px ruler, 200 px track headers, lanes | The red frame labelled "playlist" |
| Channel rack | Floating, default 760 wide, 32 px per channel | Rows of steps for the current pattern | The red box labelled "channel rack" |
| Mixer | Floating or docked bottom, 76 px per strip | Strips | The red block at the right, under the playlist (*my reading; to confirm*) |
| Status bar | 24 high | Engine state, save state, sample rate, latency, Recall, warnings | Not in the sketch; required by [03 DAW](../03-daw.md) |

## Top-bar knobs

Left to right in this draft: **Master**, **Monitor**, **Swing**, **Macro 1 to 3**. Macros are assignable to any parameter through the same action registry as MIDI mapping. To confirm with the founder; the slot count and size are what matter for layout.

## Docking and floating

- The rack and mixer start **floating** over the playlist, as drawn. Each can be **docked** to the bottom edge (full width, playlist shrinks) or closed. Docked is the better default on small screens.
- Floating panels have a strong border and the one shadow in the system. They snap to the 4 px grid and to each other, and stay inside the work area.
- The view buttons in the top bar (Arrange, Compose, Mixer, Patch, Lab, Recall) recall named layouts of these same panels. They are layouts of one project, not modes.
- Any panel can detach to a second monitor as an ordinary KDE window.

## Sizes to support

| Screen | Behaviour |
|---|---|
| 1920 × 1080 (reference) | As in the mockup |
| 1366 × 768 (minimum) | Browser list collapses to the rail; rack and mixer dock to the bottom as tabs; top-bar macros hide first, then key and signature |
| 2560 × 1440 and up | More lanes and strips; nothing scales up |
| HiDPI | Everything multiplies by the display scale; all controls are vector |

The VirtualBox window in the sketch is about 1280 × 800, so the minimum layout is what the VM will show most of the time.

## Stacking order

Playlist → docked panels → floating panels → menus and tooltips → modal dialogs. Native plugin editors are separate windows managed by KDE and are not part of this order.

## Keyboard

Proposed in [03 DAW](../03-daw.md): Super+M mixer, Super+P piano roll, Super+R Recall, Super+T terminal. This layout adds no new global shortcuts. Inside the shell, F5 to F9 for the view layouts is a suggestion to check against KDE defaults.
