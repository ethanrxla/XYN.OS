# D06 toolkit spike: the mixer in Iced and in egui

Work in progress. The roadmap asks for the GUI toolkit (Iced or egui) to be chosen after editor tests
(`phases/01-december.md`, D06). This spike draws the same slice of the mixer, the slim strips of the first window
of `design/preview/mixer.html`, with each toolkit, against a control session with a fake engine, so that the two
can be compared on the same work. It is a workspace of its own, so neither toolkit enters the main `Cargo.lock`.
CI does not build it.

| Part | What it is |
| --- | --- |
| `core` | What both prototypes share, with no toolkit in it: a control session (`xyn-control`) with an engine that accepts every command and plays nothing (`desk.rs`), the mixer's state as the session reports it (`mixer.rs`), and the strips as a list of plain shapes from the mockup's measures, the design's tokens and its rendered sprites, with what a pointer is on (`paint.rs`). |
| `mixer-iced` | The strips in Iced 0.14.0: a stack of canvases drawn by tiny-skia, without a graphics card. |
| `mixer-egui` | The strips in egui 0.37.0, in an eframe window drawn with OpenGL (glow). |
| `assets/fonts` | The label font (Barlow Semi Condensed 600 and 700, SIL Open Font License) as TTF, made from the WOFF2 files in `design/preview/fonts`, because neither toolkit reads WOFF2. |
| `tools` | `mockup.js` shoots the mockup's strips in Chromium; `measure.py` says how far a prototype's picture is from it. |

Only what the control API can do today works: a fader's level, arming a track, selecting a strip, and undo. The
light, the knobs and the other keys are pictures only, because the API has no call for them yet
(`docs/design/08-tracks.md`). A change is shown only once the session has applied it; a refused change leaves the
strip as it was, and the bar says why.

## Run it

```sh
cargo test --workspace             # 17 tests; the Iced tests also write target/shots/iced-strips-tiny-skia.png
cargo run -p xyn-spike-mixer-iced  # XYN_SPIKE_ANIMATE=1 moves the meters
cargo run -p xyn-spike-mixer-egui  # XYN_SPIKE_SHOT=out.png XYN_SPIKE_SCALE=2 writes a picture and stops
node tools/mockup.js target/shots/mockup-strips.png
python3 tools/measure.py target/shots/mockup-strips.png target/shots/iced-strips-tiny-skia.png
```

The mono and UI fonts (JetBrains Mono, Inter) are read from the system's font folders, or from the folders
`XYN_SPIKE_FONTS` names.

## Found so far

- Iced: laid over the mockup at twice its size, 77.7% of the pixels are the same, a colour value is off by 2.05 of
  255 on average, and 1.8% of the pixels differ by more than 32 (mostly the edges of letters and of the knob
  bodies). Iced draws a canvas layer's shapes, then its pictures, then its text, whatever order they were added
  in, so a mark that lies on a picture needs a layer above it: the strips are two canvases stacked under a third
  for the meters.
- egui: its own test harness drives the same presses and drag as the Iced tests. Its window has not been shot
  here yet.

Still to do: the egui picture, the cost of a frame without a graphics card, idle behaviour, build time, binary
size, dependency count and licences, and a write-up of what could not be tested here (a real Wayland session, the
RTX 5070, plugin editor windows, the VM).
