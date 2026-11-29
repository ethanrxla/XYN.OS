"""Render the transport button cap as one sprite sheet.

    blender --background --python design/blender/button_sprites.py -- --scale 3 --out design/assets/skin

Four cells, left to right: up, down, play, record. "down" is the cap pressed in; "play" and
"record" are the cap lit in the state colour while the engine is playing or recording.
The interface draws the icon on top. Cap size is size.transportButton, with PAD logical pixels
of margin. Writes buttons@<scale>x.png and buttons@<scale>x.json into --out.
"""
import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import xyn_common as xyn  # noqa: E402

PAD = 3
# state: (colour token, height of the cap, emission)
STATES = {
    "up": ("color.bg.control", 3.2, 0.0),
    "down": ("color.bg.raised", 1.4, 0.0),
    "play": ("color.state.play", 2.2, 0.25),
    "record": ("color.state.record", 2.2, 0.25),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scale", type=int, default=3, help="pixel density multiplier")
    args = xyn.script_args(parser)
    if args.scale < 1:
        parser.error("--scale must be at least 1")

    size = xyn.px("size.transportButton")
    cell = size + 2 * PAD
    scene, centre = xyn.sprite_sheet(args, cell, cell, len(STATES), args.scale)

    for i, (state, (token, depth, emission)) in enumerate(STATES.items()):
        cap = xyn.rounded_box(state, size, size, depth, 5.0, rim=min(1.4, depth * 0.45), location=(centre(i), 0, 0))
        cap.data.materials.append(xyn.material(state, xyn.colour(token), metallic=0.1, roughness=0.45, emission=emission))

    out = xyn.render_to(scene, args.out / f"buttons@{args.scale}x.png", alpha_floor=0.05)
    xyn.write_meta(args.out / f"buttons@{args.scale}x.json", image=out.name, scale=args.scale, cell=cell,
                   padding=PAD, size=size, states=list(STATES))
    print(f"[xyn] wrote {out}")


if __name__ == "__main__":
    main()
