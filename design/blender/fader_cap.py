"""Render the mixer fader cap as a single transparent sprite.

    blender --background --python design/blender/fader_cap.py -- --scale 3 --out design/assets/skin

A console-style cap: two finger ridges and a bright centre line. Drawn at the token size
(size.fader.capWidth x capHeight) times --scale, with PAD logical pixels of margin for the shadow.
Writes fader_cap@<scale>x.png and fader_cap@<scale>x.json into --out.
"""
import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import xyn_common as xyn  # noqa: E402

PAD = 5


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scale", type=int, default=3, help="pixel density multiplier")
    args = xyn.script_args(parser)
    if args.scale < 1:
        parser.error("--scale must be at least 1")

    w, h = xyn.px("size.fader.capWidth"), xyn.px("size.fader.capHeight")
    scene, centre = xyn.sprite_sheet(args, w + 2 * PAD, h + 2 * PAD, 1, args.scale)

    metal = xyn.material("cap", xyn.colour("color.bg.hover"), metallic=0.55, roughness=0.42)
    xyn.rounded_box("body", w, h, 4.0, 2.5, rim=1.2).data.materials.append(metal)
    ridge_h = h * 0.3
    for side in (1, -1):
        y = side * (h / 2 - ridge_h / 2 - 1.0)
        xyn.rounded_box("ridge", w - 2, ridge_h, 2.2, 2.0, rim=1.0, location=(0, y, 3.6)).data.materials.append(metal)
    line = xyn.rounded_box("line", w - 4, 2.0, 0.3, 0.8, location=(0, 0, 3.95))
    line.data.materials.append(xyn.material("line", xyn.colour("color.text.primary"), emission=0.9))

    out = xyn.render_to(scene, args.out / f"fader_cap@{args.scale}x.png", alpha_floor=0.05)
    xyn.write_meta(args.out / f"fader_cap@{args.scale}x.json", image=out.name, scale=args.scale,
                   capWidth=w, capHeight=h, padding=PAD)
    print(f"[xyn] wrote {out}")


if __name__ == "__main__":
    main()
